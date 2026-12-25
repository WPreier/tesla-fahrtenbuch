//! Aufträge ausführen, Token frisch halten, einmal am Tag abgleichen.

use std::collections::BTreeSet;
use std::time::Duration;

use fb_ledger::fleet::{ZWECK_CODE, ZWECK_FAHRZEUGE, ZWECK_TOKEN, adresse_gueltig, ruecksprung};
use fb_ledger::journal::{self, Antrag};
use fb_ledger::schluessel::{Hauptschluessel, entschluesseln, verschluesseln};
use fb_ledger::{Fehler, verbindung};
use fb_texte::text;
use jiff::{SignedDuration, Timestamp};
use postgres::Client;
use serde_json::json;
use zeroize::Zeroizing;

use crate::ladung::{self, Buchung};
use crate::tesla::{Absage, Tesla, Token};

/// Nur ein `fb-fleet` je Datenbank ('FBFL'): Zwei würden sich gegenseitig die
/// Refresh-Token ungültig machen.
const SPERRE: i64 = 0x4642_464C;
const TAG: SignedDuration = SignedDuration::from_hours(24);
/// Rechnungen erscheinen manchmal Tage später; gebucht wird trotzdem nur einmal.
const RUECKBLICK: SignedDuration = SignedDuration::from_hours(45 * 24);
/// Erste Wiederholung nach einer Störung, danach jeweils doppelt so lang.
const WARTEN: Duration = Duration::from_secs(300);
const WARTEN_MAX: Duration = Duration::from_secs(6 * 3600);
/// So lange vor dem Ablauf wird das Zugriffstoken erneuert.
const VORLAUF: SignedDuration = SignedDuration::from_mins(5);

/// Einstellungen aus der Umgebung (docs/21).
#[derive(Debug)]
pub struct Einstellungen {
    pub adresse: String,
    pub mandant: String,
    pub haupt: Hauptschluessel,
    pub tesla: Tesla,
    /// Nur für diese Fahrzeuge werden Ladungen gebucht.
    pub vins: BTreeSet<String>,
}

fn wert(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|w| !w.is_empty())
}

fn pflicht(name: &str) -> Result<String, String> {
    wert(name).ok_or_else(|| text("ledger.umgebung", &[("name", &name)]))
}

fn adresse(name: &str, sonst: &str) -> Result<String, String> {
    let a = wert(name).unwrap_or_else(|| sonst.into());
    if adresse_gueltig(&a) {
        Ok(a)
    } else {
        Err(text("fleet.adresse", &[("name", &name), ("wert", &a)]))
    }
}

/// Das Client Secret kommt nur als Datei, nie als Umgebungsvariable.
fn geheimnis() -> Result<Zeroizing<String>, String> {
    let pfad = match (
        wert("FB_FLEET_GEHEIMNIS"),
        std::env::var_os("CREDENTIALS_DIRECTORY"),
    ) {
        (Some(p), _) => p.into(),
        (None, Some(d)) => std::path::Path::new(&d).join("tesla-geheimnis"),
        _ => {
            return Err(text("ledger.umgebung", &[("name", &"FB_FLEET_GEHEIMNIS")]));
        }
    };
    let t = Zeroizing::new(
        std::fs::read_to_string(&pfad).map_err(|e| format!("{}: {e}", pfad.display()))?,
    );
    Ok(Zeroizing::new(t.trim().to_string()))
}

impl Einstellungen {
    pub fn aus_umgebung() -> Result<Self, String> {
        let api = adresse(
            "FB_FLEET_API",
            "https://fleet-api.prd.eu.vn.cloud.tesla.com",
        )?;
        Ok(Self {
            adresse: pflicht("FB_DATABASE_URL")?,
            mandant: pflicht("FB_MANDANT")?,
            haupt: Hauptschluessel::aus_umgebung()?,
            vins: wert("FB_FLEET_VINS")
                .unwrap_or_default()
                .split(',')
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .collect(),
            tesla: Tesla {
                agent: fb_netz::client(&fb_netz::Einstellung::default())?,
                anmeldung: adresse(
                    "FB_FLEET_TOKEN",
                    "https://fleet-auth.prd.vn.cloud.tesla.com",
                )?,
                audience: wert("FB_FLEET_AUDIENCE").unwrap_or_else(|| api.clone()),
                api,
                client_id: pflicht("FB_TESLA_CLIENT_ID")?,
                geheimnis: geheimnis()?,
                ruecksprung: ruecksprung(&adresse("FB_API_ORIGIN", "")?),
            },
        })
    }
}

/// Etwas, das im Protokoll des Servers stehen soll. Ohne Namen und VIN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hinweis {
    Verbunden,
    Getrennt,
    Abgeglichen {
        fahrzeuge: usize,
        neu: usize,
    },
    Abgelehnt(String),
    /// Kennwort aus [`Absage::wort`].
    Fehler(&'static str),
}

pub struct Dienst {
    e: Einstellungen,
    db: Client,
    zugriff: Option<(Zeroizing<String>, Timestamp)>,
    naechster: Timestamp,
    warten: Duration,
}

impl std::fmt::Debug for Dienst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Dienst({:?})", self.e.tesla)
    }
}

/// Störung der Datenbank: Der Dienst beendet sich, systemd startet ihn neu.
type Db<T> = Result<T, String>;

fn db(e: postgres::Error) -> String {
    Fehler::from(e).to_string()
}

impl Dienst {
    pub fn neu(e: Einstellungen) -> Db<Self> {
        let mut db = verbindung::verbinden(&e.adresse)?;
        let frei: bool = db
            .query_one("SELECT pg_try_advisory_lock($1)", &[&SPERRE])
            .map_err(self::db)?
            .get(0);
        if !frei {
            return Err(text("fleet.doppelt", &[]));
        }
        Ok(Self {
            e,
            db,
            zugriff: None,
            naechster: Timestamp::MIN,
            warten: WARTEN,
        })
    }

    /// Ein Durchgang: alle Aufträge, dann der Abgleich, wenn er fällig ist.
    pub fn schritt(&mut self, jetzt: Timestamp) -> Db<Vec<Hinweis>> {
        let mut l = Vec::new();
        while let Some(h) = self.auftrag(jetzt)? {
            l.extend(h);
        }
        if jetzt >= self.naechster && self.verbunden()? {
            match self.abgleichen(jetzt)? {
                Ok(h) => {
                    l.extend(h);
                    self.warten = WARTEN;
                    self.naechster = jetzt + TAG;
                }
                Err(a) => l.push(self.misslungen(&a, jetzt)?),
            }
        }
        Ok(l)
    }

    fn verbunden(&mut self) -> Db<bool> {
        Ok(self
            .db
            .query_one("SELECT zustand = 'verbunden' FROM fleet.stand", &[])
            .map_err(db)?
            .get(0))
    }

    /// Der nächste Auftrag; `None`, wenn keiner da ist.
    fn auftrag(&mut self, jetzt: Timestamp) -> Db<Option<Option<Hinweis>>> {
        // Zuerst löschen: Der Code gilt bei Tesla ohnehin nur einmal.
        let z = self
            .db
            .query_opt(
                "DELETE FROM fleet.auftrag WHERE id = (SELECT min(id) FROM fleet.auftrag)
                 RETURNING art, code, angelegt < clock_timestamp() - interval '10 minutes'",
                &[],
            )
            .map_err(db)?;
        let Some(z) = z else { return Ok(None) };
        let (art, code, alt): (String, Option<Vec<u8>>, bool) = (z.get(0), z.get(1), z.get(2));
        Ok(Some(match (&*art, code) {
            ("verbinden", Some(_)) if alt => {
                self.vermerken(Some("anmeldung"))?;
                Some(Hinweis::Fehler("anmeldung"))
            }
            ("verbinden", Some(c)) => {
                let schluessel = self.e.haupt.ableiten(ZWECK_CODE);
                let code = entschluesseln(&schluessel, ZWECK_CODE.as_bytes(), &c)?;
                match self.e.tesla.einloesen(&String::from_utf8_lossy(&code)) {
                    Ok(t) => {
                        self.speichern(&t, jetzt, true)?;
                        self.naechster = jetzt;
                        self.warten = WARTEN;
                        Some(Hinweis::Verbunden)
                    }
                    Err(a) => {
                        // Eine bestehende Verbindung bleibt, wie sie ist.
                        self.vermerken(Some(a.wort()))?;
                        Some(Hinweis::Fehler(a.wort()))
                    }
                }
            }
            ("trennen", _) => {
                self.loesen("getrennt", None)?;
                Some(Hinweis::Getrennt)
            }
            _ => {
                self.naechster = jetzt;
                None
            }
        }))
    }

    fn vermerken(&mut self, fehler: Option<&str>) -> Db<()> {
        self.db
            .execute("UPDATE fleet.stand SET fehler = $1", &[&fehler])
            .map(|_| ())
            .map_err(db)
    }

    fn loesen(&mut self, zustand: &str, fehler: Option<&str>) -> Db<()> {
        self.zugriff = None;
        let mut tx = self.db.transaction().map_err(db)?;
        tx.execute("DELETE FROM fleet.zugang", &[]).map_err(db)?;
        tx.execute(
            "UPDATE fleet.stand SET zustand = $1, fehler = $2, seit = clock_timestamp(), fahrzeuge = NULL",
            &[&zustand, &fehler],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }

    /// Erst speichern, dann verwenden: Geht das neue Refresh-Token verloren,
    /// gilt bei Tesla nur noch kurz das alte.
    fn speichern(&mut self, t: &Token, jetzt: Timestamp, neu: bool) -> Db<()> {
        let c = verschluesseln(
            &self.e.haupt.ableiten(ZWECK_TOKEN),
            ZWECK_TOKEN.as_bytes(),
            t.erneuern.as_bytes(),
        )?;
        let mut tx = self.db.transaction().map_err(db)?;
        tx.execute(
            "INSERT INTO fleet.zugang (chiffrat) VALUES ($1)
             ON CONFLICT (einzig) DO UPDATE SET chiffrat = $1, erneuert = clock_timestamp(),
                 seit = CASE WHEN $2 THEN clock_timestamp() ELSE fleet.zugang.seit END",
            &[&c, &neu],
        )
        .map_err(db)?;
        if neu {
            tx.execute(
                "UPDATE fleet.stand SET zustand = 'verbunden', fehler = NULL, seit = clock_timestamp()",
                &[],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)?;
        let gilt = SignedDuration::try_from(t.gilt).unwrap_or_default();
        self.zugriff = Some((t.zugriff.clone(), jetzt + gilt - VORLAUF));
        Ok(())
    }

    fn zugriff(&mut self, jetzt: Timestamp) -> Db<Result<Zeroizing<String>, Absage>> {
        if let Some((t, bis)) = &self.zugriff
            && jetzt < *bis
        {
            return Ok(Ok(t.clone()));
        }
        let c: Vec<u8> = match self
            .db
            .query_opt("SELECT chiffrat FROM fleet.zugang", &[])
            .map_err(db)?
        {
            Some(z) => z.get(0),
            None => return Ok(Err(Absage::Anmeldung)),
        };
        let alt = entschluesseln(
            &self.e.haupt.ableiten(ZWECK_TOKEN),
            ZWECK_TOKEN.as_bytes(),
            &c,
        )?;
        let alt = Zeroizing::new(String::from_utf8_lossy(&alt).into_owned());
        match self.e.tesla.erneuern(&alt) {
            Ok(t) => {
                self.speichern(&t, jetzt, false)?;
                Ok(Ok(t.zugriff))
            }
            Err(a) => Ok(Err(a)),
        }
    }

    fn misslungen(&mut self, a: &Absage, jetzt: Timestamp) -> Db<Hinweis> {
        if *a == Absage::Anmeldung {
            self.loesen("neu_anmelden", Some(a.wort()))?;
            return Ok(Hinweis::Fehler(a.wort()));
        }
        self.vermerken(Some(a.wort()))?;
        let mut warten = self.warten;
        if let Absage::Spaeter {
            warten: Some(w), ..
        } = a
        {
            warten = warten.max(*w).min(WARTEN_MAX);
        }
        self.naechster = jetzt + SignedDuration::try_from(warten).unwrap_or(TAG);
        self.warten = (self.warten * 2).min(WARTEN_MAX);
        Ok(Hinweis::Fehler(a.wort()))
    }

    fn abgleichen(&mut self, jetzt: Timestamp) -> Db<Result<Vec<Hinweis>, Absage>> {
        let mut versucht = false;
        let (fahrzeuge, ladungen) = loop {
            let t = match self.zugriff(jetzt)? {
                Ok(t) => t,
                Err(a) => return Ok(Err(a)),
            };
            let r = self.e.tesla.fahrzeuge(&t).and_then(|f| {
                let l = self.e.tesla.ladungen(&t, jetzt - RUECKBLICK)?;
                Ok((f, l))
            });
            match r {
                Ok(x) => break x,
                // Zugriffstoken vorzeitig ungültig: einmal frisch holen.
                Err(Absage::Anmeldung) if !versucht => {
                    versucht = true;
                    self.zugriff = None;
                }
                Err(a) => return Ok(Err(a)),
            }
        };
        let mut l = Vec::new();
        let mut neu = 0;
        for b in ladungen
            .iter()
            .filter_map(|s| ladung::buchung(s, jetzt))
            .filter(|b| self.e.vins.contains(&b.vin))
            .collect::<Vec<_>>()
        {
            match self.buchen(&b, jetzt)? {
                Ok(true) => neu += 1,
                Ok(false) => {}
                Err(grund) => l.push(Hinweis::Abgelehnt(grund)),
            }
        }
        let liste: Vec<_> = fahrzeuge
            .iter()
            .map(|(vin, name)| json!({"vin": vin, "name": name}))
            .collect();
        let c = verschluesseln(
            &self.e.haupt.ableiten(ZWECK_FAHRZEUGE),
            ZWECK_FAHRZEUGE.as_bytes(),
            json!(liste).to_string().as_bytes(),
        )?;
        self.db
            .execute(
                "UPDATE fleet.stand SET abgeglichen = clock_timestamp(), fehler = NULL, fahrzeuge = $1",
                &[&c],
            )
            .map_err(db)?;
        l.push(Hinweis::Abgeglichen {
            fahrzeuge: fahrzeuge.len(),
            neu,
        });
        Ok(Ok(l))
    }

    /// `Ok(true)`: neu gebucht. Der innere Fehler liegt am Inhalt.
    fn buchen(&mut self, b: &Buchung, jetzt: Timestamp) -> Db<Result<bool, String>> {
        let jetzt = ladung::monat(jetzt);
        let mut antrag = Antrag {
            event_id: b.event_id,
            mandant: self.e.mandant.clone(),
            monat: b.monat.clone(),
            typ: "SUPERCHARGER_SITZUNG".into(),
            schema: 1,
            inhalt: b.inhalt.clone(),
            bezug: None,
            belege: Vec::new(),
        };
        loop {
            let mut tx = self.db.transaction().map_err(db)?;
            let e = match journal::buchen(&mut tx, &self.e.haupt, &antrag) {
                Ok(g) => {
                    tx.commit().map_err(db)?;
                    return Ok(Ok(g.neu));
                }
                Err(e) => e,
            };
            tx.rollback().map_err(db)?;
            match e {
                // Tesla hat etwas nachgetragen. Gebucht bleibt die erste Fassung.
                Fehler::AndererInhalt(_) => return Ok(Ok(false)),
                Fehler::Datenbank(d) if d.code().is_some_and(|c| c.code().starts_with("23")) => {
                    // Monat schon abgeschlossen: im laufenden nachtragen.
                    if antrag.monat < jetzt {
                        antrag.monat.clone_from(&jetzt);
                        continue;
                    }
                    return Ok(Err(Fehler::Datenbank(d).to_string()));
                }
                Fehler::Datenbank(d) => return Err(db(d)),
                e => return Ok(Err(e.to_string())),
            }
        }
    }
}
