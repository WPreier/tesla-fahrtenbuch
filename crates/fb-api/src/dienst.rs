//! Wege, Rechte und Regeln.

mod tesla;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use fb_export::{Auswahl, Buch, kosten};
use fb_ledger::journal::{self, Antrag};
use fb_ledger::schluessel::Hauptschluessel;
use fb_ledger::verbindung;
use fb_sicht::laden::nachlesen;
use fb_sicht::ladung::{Ladeort, Ladung};
use fb_sicht::vorschlag::{Regel, Vorschlag};
use fb_sicht::{Art, Fahrt, Kategorie, Quelle, Sicht, zeit};
use jiff::{SignedDuration, Timestamp};
use postgres::{Client, GenericClient};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::Nein;
use crate::webauthn::Partei;
use crate::zugang::{self, Nachweis, NeuerPasskey, Person, Rolle, Zeichner};

pub const COOKIE: &str = "__Host-fb";

/// Eine Anfrage, unabhängig vom Webserver.
#[derive(Debug, Clone)]
pub struct Anfrage {
    pub methode: String,
    /// Ohne `/api` und ohne Abfrage.
    pub pfad: String,
    pub abfrage: String,
    pub origin: Option<String>,
    /// Kopfzeile `X-FB-Zeichen`.
    pub zeichen: Option<String>,
    pub cookie: Option<String>,
    pub inhalt: Vec<u8>,
    pub jetzt: Timestamp,
}

impl Anfrage {
    fn wert(&self, name: &str) -> Option<&str> {
        self.abfrage
            .split('&')
            .find_map(|t| t.split_once('=').filter(|(n, _)| *n == name))
            .map(|(_, w)| w)
    }

    fn monat(&self) -> Result<&str, Nein> {
        self.wert("monat")
            .filter(|m| zeit::monat_gueltig(m))
            .ok_or(Nein::neu(400, "form"))
    }

    fn als_csv(&self) -> Result<bool, Nein> {
        match self.wert("format") {
            Some("csv") => Ok(true),
            None | Some("pdf") => Ok(false),
            _ => Err(Nein::neu(400, "form")),
        }
    }

    fn lesen<T: serde::de::DeserializeOwned>(&self) -> Result<T, Nein> {
        serde_json::from_slice(&self.inhalt).map_err(|_| Nein::neu(400, "form"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antwort {
    pub status: u16,
    pub inhalt: Value,
    /// Neuer Wert für das Sitzungscookie; leer = löschen.
    pub cookie: Option<String>,
    /// Statt `inhalt` eine Datei zum Herunterladen.
    pub datei: Option<Datei>,
    /// Weiterleitung im Browser (Status 303).
    pub weiter: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datei {
    pub name: String,
    pub typ: &'static str,
    pub inhalt: Vec<u8>,
}

impl From<Value> for Antwort {
    fn from(inhalt: Value) -> Self {
        Self {
            status: 200,
            inhalt,
            cookie: None,
            datei: None,
            weiter: None,
        }
    }
}

/// Feste Angaben des Dienstes.
#[derive(Debug)]
pub struct Angaben {
    pub adresse: String,
    pub mandant: String,
    pub haupt: Hauptschluessel,
    pub partei: Partei,
    /// Tesla-App des Betreibers, sobald sie eingerichtet ist.
    pub tesla: Option<TeslaApp>,
}

#[derive(Debug, Clone)]
pub struct TeslaApp {
    pub client_id: String,
    /// Adresse der Anmeldung ohne `/oauth2/v3/authorize`.
    pub anmeldung: String,
}

struct Innen {
    db: Option<Client>,
    sicht: Sicht,
    zeichner: Zeichner,
}

pub struct Dienst {
    a: Angaben,
    innen: Mutex<Innen>,
}

impl std::fmt::Debug for Dienst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Dienst({:?})", self.a)
    }
}

/// Alles, was ein Weg braucht.
struct Lauf<'a> {
    a: &'a Angaben,
    db: &'a mut Client,
    sicht: &'a mut Sicht,
    zeichner: &'a mut Zeichner,
    jetzt: Timestamp,
}

impl Dienst {
    /// Öffnet die Datenbank und liest das Journal; ohne beides kein Start.
    pub fn neu(a: Angaben) -> Result<Self, String> {
        let zeichner = Zeichner::neu(&a.haupt);
        let d = Self {
            a,
            innen: Mutex::new(Innen {
                db: None,
                sicht: Sicht::default(),
                zeichner,
            }),
        };
        d.mit(Timestamp::now(), |_| Ok(()))
            .map_err(|n| n.intern.unwrap_or_else(|| n.grund.into()))?;
        Ok(d)
    }

    fn sperren(&self) -> MutexGuard<'_, Innen> {
        self.innen.lock().unwrap_or_else(|e| {
            // Mitten in der Arbeit abgestürzt: Stand neu lesen.
            let mut g = e.into_inner();
            g.db = None;
            g.sicht = Sicht::default();
            self.innen.clear_poison();
            g
        })
    }

    fn mit<T>(
        &self,
        jetzt: Timestamp,
        f: impl FnOnce(&mut Lauf<'_>) -> Result<T, Nein>,
    ) -> Result<T, Nein> {
        let mut g = self.sperren();
        let innen = &mut *g;
        let offen = innen.db.take();
        let offen = offen.and_then(|mut c| c.simple_query("").is_ok().then_some(c));
        let mut db = match offen {
            Some(c) => c,
            None => verbindung::verbinden(&self.a.adresse).map_err(Nein::intern)?,
        };
        nachlesen(&mut db, &self.a.haupt, &self.a.mandant, &mut innen.sicht)?;
        let e = f(&mut Lauf {
            a: &self.a,
            db: &mut db,
            sicht: &mut innen.sicht,
            zeichner: &mut innen.zeichner,
            jetzt,
        });
        innen.db = Some(db);
        e
    }

    pub fn behandeln(&self, a: &Anfrage) -> Antwort {
        match self.mit(a.jetzt, |l| l.verteilen(a)) {
            Ok(x) => x,
            Err(n) => {
                if let Some(i) = &n.intern {
                    // Weder Adresse noch Inhalt der Anfrage: beides kann Personen nennen.
                    eprintln!("{} {}: {i}", n.status, n.grund);
                }
                Antwort {
                    status: n.status,
                    ..n.inhalt().into()
                }
            }
        }
    }

    /// Regelmäßiger Lauf: Abgelaufenes löschen, fällige Monate abschließen.
    /// Gibt die abgeschlossenen Monate zurück.
    pub fn takt(&self, jetzt: Timestamp) -> Result<Vec<String>, Nein> {
        self.mit(jetzt, |l| {
            l.db.execute("SELECT zugang.wartung()", &[])?;
            let mut faellig: Vec<String> = l
                .sicht
                .fahrten
                .values()
                .map(|f| f.monat.clone())
                .chain(l.sicht.ladungen.values().map(|x| x.monat.clone()))
                .filter(|m| {
                    !l.sicht.abgeschlossen.contains_key(m) && zeit::abschluss_faellig(m, jetzt)
                })
                .collect();
            faellig.sort();
            faellig.dedup();
            for m in &faellig {
                l.abschliessen(m, None)?;
            }
            Ok(faellig)
        })
    }

    /// Legt eine Person an und gibt die Einladung zurück (Befehlszeile).
    pub fn person_anlegen(&self, name: &str, rolle: Rolle) -> Result<String, Nein> {
        self.mit(Timestamp::now(), |l| l.person_neu(name, rolle, None))
    }

    /// Offene Einladungen: Name und Ablauf (Befehlszeile).
    pub fn einladungen(&self) -> Result<Vec<(String, Timestamp)>, Nein> {
        let jetzt = Timestamp::now();
        self.mit(jetzt, |l| {
            Ok(zugang::einladungen(l.db, jetzt)?
                .into_iter()
                .map(|(p, bis)| (l.name(Some(p)).unwrap_or_default().to_string(), bis))
                .collect())
        })
    }

    /// Zieht eine offene Einladung zurück, gefunden über den Link oder den
    /// Namen, und sperrt, wer noch keinen Passkey hat. Gibt die Zahl der
    /// zurückgezogenen Einladungen zurück (Befehlszeile).
    pub fn einladung_zurueckziehen(&self, gesucht: &str) -> Result<usize, Nein> {
        let jetzt = Timestamp::now();
        self.mit(jetzt, |l| {
            let personen: Vec<Uuid> = match gesucht.rsplit_once("#einladung/") {
                Some((_, zeichen)) => match zugang::eingeladen(l.db, zeichen, jetzt) {
                    Ok(p) => vec![p],
                    Err(n) if n.intern.is_none() => Vec::new(),
                    Err(n) => return Err(n),
                },
                None => zugang::einladungen(l.db, jetzt)?
                    .into_iter()
                    .map(|(p, _)| p)
                    .filter(|p| l.name(Some(*p)) == Some(gesucht.trim()))
                    .collect(),
            };
            let mut tx = l.db.transaction()?;
            for id in &personen {
                tx.execute("DELETE FROM zugang.einladung WHERE person = $1", &[id])?;
                let p = zugang::person(&mut tx, *id)?.ok_or(FEHLT)?;
                let aktiv = p.passkeys > 0;
                if !aktiv {
                    tx.execute(
                        "UPDATE zugang.person SET aktiv = false WHERE id = $1",
                        &[id],
                    )?;
                }
                let i = json!({"person": id, "was": "einladung_zurueckgezogen", "rolle": p.rolle,
                               "aktiv": aktiv, "durch": durch(None)});
                buchen(&mut tx, l.a, jetzt, "ZUGANG_GEAENDERT", None, i)?;
            }
            tx.commit()?;
            Ok(personen.len())
        })
    }
}

#[derive(Deserialize)]
struct Bestaetigt<T> {
    nachweis: Nachweis,
    #[serde(flatten)]
    rest: T,
}

fn text(v: &str, max: usize) -> Result<String, Nein> {
    let v = v.trim();
    if v.chars().count() > max || v.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Nein::neu(400, "text"));
    }
    Ok(v.into())
}

fn pflichttext(v: &str, max: usize) -> Result<String, Nein> {
    let t = text(v, max)?;
    if t.is_empty() {
        return Err(Nein::neu(400, "text"));
    }
    Ok(t)
}

/// Kein Name beginnt mit einem Strich, ein vertippter Schalter schon.
fn personenname(v: &str) -> Result<String, Nein> {
    let t = pflichttext(v, 80)?;
    if t.starts_with('-') {
        return Err(Nein::neu(400, "text"));
    }
    Ok(t)
}

fn kategorie(w: &str) -> Result<Kategorie, Nein> {
    Kategorie::aus_wort(w).ok_or(Nein::neu(400, "form"))
}

/// Wer etwas tut; `None` ist der Dienst selbst.
fn durch(p: Option<Uuid>) -> Value {
    p.map_or(json!("dienst"), |p| json!(p.to_string()))
}

const FEHLT: Nein = Nein {
    status: 404,
    grund: "unbekannt",
    intern: None,
};
const VERBOTEN: Nein = Nein {
    status: 403,
    grund: "verboten",
    intern: None,
};

impl Lauf<'_> {
    fn verteilen(&mut self, a: &Anfrage) -> Result<Antwort, Nein> {
        let teile: Vec<&str> = a.pfad.split('/').filter(|t| !t.is_empty()).collect();
        let schreibt = match a.methode.as_str() {
            "GET" => false,
            "POST" => true,
            _ => return Err(Nein::neu(405, "form")),
        };
        // Fremde Seiten dürfen nichts auslösen.
        if schreibt
            && !a
                .origin
                .as_ref()
                .is_some_and(|o| self.a.partei.origins.contains(o))
        {
            return Err(Nein::neu(403, "herkunft"));
        }
        match (schreibt, teile.as_slice()) {
            (true, ["anmelden", "beginnen"]) => return self.aufgabe("anmelden"),
            (true, ["anmelden"]) => {
                let n: Nachweis = a.lesen()?;
                let p = self.zeichner.nachweisen(
                    self.db,
                    &self.a.partei,
                    "anmelden",
                    &n,
                    self.jetzt,
                )?;
                return self.sitzung_neu(p);
            }
            (true, ["einladung", "beginnen"]) => return self.einladung_beginnen(a),
            (true, ["einladung"]) => return self.einladung_annehmen(a),
            (false, ["tesla", "callback"]) => return self.tesla_zurueck(a),
            _ => {}
        }

        let cookie = a.cookie.as_deref().unwrap_or_default();
        let ich = zugang::sitzung(self.db, cookie, self.jetzt)?
            .ok_or(Nein::neu(401, "nicht_angemeldet"))?;
        if schreibt && a.zeichen.as_deref() != Some(&*self.zeichner.sitzung(cookie)) {
            return Err(Nein::neu(403, "herkunft"));
        }
        let verwaltung = || {
            if ich.rolle == Rolle::Verwaltung {
                Ok(())
            } else {
                Err(VERBOTEN)
            }
        };
        match (schreibt, teile.as_slice()) {
            (false, ["ich"]) => Ok(json!({
                "id": ich.id, "name": self.name(Some(ich.id)), "rolle": ich.rolle,
                "pin": ich.hat_pin, "passkeys": ich.passkeys,
                "zeichen": self.zeichner.sitzung(cookie),
                "monat": zeit::monat(self.jetzt),
            })
            .into()),
            (true, ["abmelden"]) => {
                #[derive(Deserialize)]
                struct E {
                    #[serde(default)]
                    ueberall: bool,
                }
                let e: E = a.lesen()?;
                zugang::sitzung_beenden(self.db, cookie, e.ueberall.then_some(ich.id))?;
                Ok(Antwort {
                    cookie: Some(String::new()),
                    ..json!({}).into()
                })
            }
            (true, ["bestaetigen"]) => self.aufgabe(&format!("bestaetigen:{}", ich.id)),
            (true, ["passkey", "beginnen"]) => {
                self.aufgabe_neu(&format!("passkey:{}", ich.id), ich.id)
            }
            (true, ["passkey"]) => {
                #[derive(Deserialize)]
                struct E {
                    passkey: NeuerPasskey,
                }
                let e: Bestaetigt<E> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                let zweck = format!("passkey:{}", ich.id);
                let mut tx = self.db.transaction()?;
                self.zeichner.registrieren(
                    &mut tx,
                    &self.a.partei,
                    &zweck,
                    ich.id,
                    &e.rest.passkey,
                    self.jetzt,
                )?;
                let i =
                    json!({"person": ich.id, "was": "passkey_neu", "durch": durch(Some(ich.id))});
                buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
                tx.commit()?;
                Ok(json!({}).into())
            }
            (true, ["pin"]) => {
                #[derive(Deserialize)]
                struct E {
                    pin: String,
                }
                let e: Bestaetigt<E> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                zugang::pin_setzen(self.db, ich.id, &e.rest.pin)?;
                Ok(json!({}).into())
            }
            (false, ["zugriffe"]) => self.zugriffe(ich),

            (false, ["fahrzeuge"]) => Ok(self.fahrzeuge(ich).into()),
            (true, ["fahrzeuge"]) => {
                verwaltung()?;
                self.fahrzeug_setzen(ich, a)
            }
            (true, ["fahrzeuge", f, "stammfahrer"]) => {
                verwaltung()?;
                self.stammfahrer_setzen(ich, f, a)
            }
            (true, ["checkin"]) => self.checkin(ich, a),
            (true, ["checkout"]) => self.checkout(ich, a),

            (false, ["fahrten"]) => self.fahrten(ich, a),
            (false, ["fahrtenbuch"]) => self.fahrtenbuch(ich, a),
            (true, ["fahrten"]) => self.fahrt_hinzufuegen(ich, a),
            (false, ["kosten"]) => self.kosten(ich, a),
            (false, ["ladekosten"]) => {
                verwaltung()?;
                self.ladekosten(a)
            }
            (false, ["kilometergeld"]) => self.kilometergeld(ich, a),
            (true, ["ladungen"]) => self.ladung_hinzufuegen(ich, a),
            (true, ["ladungen", id, "storno"]) => self.ladung_stornieren(ich, id, a),
            (true, ["vorschlaege"]) => self.vorschlaege_uebernehmen(ich, a),
            (true, ["fahrten", id]) => {
                let f = self.fahrt(ich, id)?;
                self.fahrt_aendern(ich, &f, a)
            }
            (true, ["fahrten", id, "fahrer"]) => {
                verwaltung()?;
                let f = self.fahrt(ich, id)?;
                self.fahrer_zuordnen(ich, &f, a)
            }
            (true, ["fahrten", id, "ignorieren"]) => {
                #[derive(Deserialize)]
                struct E {
                    grund: String,
                }
                let f = self.fahrt(ich, id)?;
                if f.ignoriert.is_some() {
                    return Err(Nein::neu(409, "schon_geschehen"));
                }
                let grund = pflichttext(&a.lesen::<E>()?.grund, 200)?;
                let i = json!({"grund": grund, "durch": durch(Some(ich.id))});
                self.zur_fahrt(&f, "FAHRT_IGNORIERT", i)
            }
            (true, ["fahrten", id, "aufnehmen"]) => {
                let f = self.fahrt(ich, id)?;
                if f.ignoriert.is_none() {
                    return Err(Nein::neu(409, "schon_geschehen"));
                }
                let i = json!({"durch": durch(Some(ich.id))});
                self.zur_fahrt(&f, "FAHRT_WIEDER_AUFGENOMMEN", i)
            }
            (true, ["monate", m, "abschluss"]) => {
                verwaltung()?;
                let e: Bestaetigt<Value> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                if !zeit::vorbei(m, self.jetzt) {
                    return Err(Nein::neu(409, "monat_laeuft"));
                }
                if self.sicht.abgeschlossen.contains_key(*m) {
                    return Err(Nein::neu(409, "monat_abgeschlossen"));
                }
                if self.sicht.monat(m).iter().any(|f| f.ende.is_none()) {
                    return Err(Nein::neu(409, "fahrt_laeuft"));
                }
                self.abschliessen(m, Some(ich.id))?;
                Ok(json!({}).into())
            }

            (_, ["tesla", rest @ ..]) => {
                verwaltung()?;
                self.tesla(ich, schreibt, rest, a)
            }

            (false, ["personen"]) => {
                verwaltung()?;
                self.personen()
            }
            (true, ["personen"]) => {
                verwaltung()?;
                #[derive(Deserialize)]
                struct E {
                    name: String,
                    rolle: Rolle,
                }
                let e: Bestaetigt<E> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                let link = self.person_neu(&e.rest.name, e.rest.rolle, Some(ich.id))?;
                Ok(json!({"einladung": link}).into())
            }
            (true, ["personen", id]) => {
                verwaltung()?;
                self.person_aendern(ich, id, a)
            }
            (true, ["personen", id, "loeschen"]) => {
                verwaltung()?;
                let e: Bestaetigt<Value> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                self.person_loeschen(ich, id.parse().map_err(|_| FEHLT)?)
            }
            (true, ["personen", id, "einladung"]) => {
                verwaltung()?;
                let e: Bestaetigt<Value> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                let id = id.parse().map_err(|_| FEHLT)?;
                zugang::person(self.db, id)?
                    .filter(|p| p.aktiv)
                    .ok_or(FEHLT)?;
                let mut tx = self.db.transaction()?;
                let z = zugang::einladen(&mut tx, id, self.jetzt)?;
                let i = json!({"person": id, "was": "eingeladen", "durch": durch(Some(ich.id))});
                buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
                tx.commit()?;
                Ok(json!({"einladung": self.einladungslink(&z)}).into())
            }
            _ => Err(FEHLT),
        }
    }

    // ---- Anmeldung ----

    fn aufgabe(&mut self, zweck: &str) -> Result<Antwort, Nein> {
        Ok(json!({
            "aufgabe": self.zeichner.aufgabe(zweck, self.jetzt)?,
            "rp": self.a.partei.rp_id,
        })
        .into())
    }

    /// Aufgabe zum Anlegen eines Passkeys, mit den Angaben für den Browser.
    fn aufgabe_neu(&mut self, zweck: &str, person: Uuid) -> Result<Antwort, Nein> {
        let mut a = self.aufgabe(zweck)?;
        let vorhanden: Vec<String> = self
            .db
            .query(
                "SELECT kennung FROM zugang.passkey WHERE person = $1",
                &[&person],
            )?
            .iter()
            .map(|z| crate::b64::encode(z.get(0)))
            .collect();
        a.inhalt["person"] = json!(crate::b64::encode(person.as_bytes()));
        a.inhalt["name"] = json!(self.name(Some(person)));
        a.inhalt["vorhanden"] = json!(vorhanden);
        Ok(a)
    }

    fn sitzung_neu(&mut self, person: Uuid) -> Result<Antwort, Nein> {
        let z = zugang::sitzung_anlegen(self.db, person, self.jetzt)?;
        Ok(Antwort {
            cookie: Some(z),
            ..json!({}).into()
        })
    }

    fn einladung_beginnen(&mut self, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            einladung: String,
        }
        let e: E = a.lesen()?;
        let p = zugang::eingeladen(self.db, &e.einladung, self.jetzt)?;
        self.aufgabe_neu(&format!("einladung:{p}"), p)
    }

    fn einladung_annehmen(&mut self, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            einladung: String,
            passkey: NeuerPasskey,
        }
        let e: E = a.lesen()?;
        let p = zugang::eingeladen(self.db, &e.einladung, self.jetzt)?;
        let mut tx = self.db.transaction()?;
        zugang::einladung_verbrauchen(&mut tx, &e.einladung)?;
        self.zeichner.registrieren(
            &mut tx,
            &self.a.partei,
            &format!("einladung:{p}"),
            p,
            &e.passkey,
            self.jetzt,
        )?;
        let i = json!({"person": p, "was": "passkey_neu", "durch": p});
        buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
        tx.commit()?;
        self.sitzung_neu(p)
    }

    /// Heikle Schritte bestätigt die Person noch einmal mit ihrem Passkey.
    fn bestaetigt(&mut self, ich: Person, n: &Nachweis) -> Result<(), Nein> {
        let zweck = format!("bestaetigen:{}", ich.id);
        let p = self
            .zeichner
            .nachweisen(self.db, &self.a.partei, &zweck, n, self.jetzt)?;
        if p == ich.id { Ok(()) } else { Err(VERBOTEN) }
    }

    fn einladungslink(&self, zeichen: &str) -> String {
        format!("{}/app/#einladung/{zeichen}", self.a.partei.origins[0])
    }

    // ---- Personen und Fahrzeuge ----

    fn name(&self, p: Option<Uuid>) -> Option<&str> {
        self.sicht.personen.get(&p?).map(String::as_str)
    }

    fn person_neu(&mut self, name: &str, rolle: Rolle, von: Option<Uuid>) -> Result<String, Nein> {
        let name = personenname(name)?;
        let id = Uuid::new_v4();
        let mut tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO zugang.person (id, rolle) VALUES ($1, $2)",
            &[&id, &rolle.wort()],
        )?;
        let i = json!({"tabelle": "person", "schluessel": id, "alt": null,
                       "neu": {"name": name}, "durch": durch(von)});
        buchen(&mut tx, self.a, self.jetzt, "STAMMDATEN_GEAENDERT", None, i)?;
        let i = json!({"person": id, "was": "angelegt", "rolle": rolle, "aktiv": true,
                       "durch": durch(von)});
        buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
        let z = zugang::einladen(&mut tx, id, self.jetzt)?;
        tx.commit()?;
        Ok(self.einladungslink(&z))
    }

    fn person_aendern(&mut self, ich: Person, id: &str, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            name: String,
            rolle: Rolle,
            aktiv: bool,
        }
        let e: Bestaetigt<E> = a.lesen()?;
        self.bestaetigt(ich, &e.nachweis)?;
        let e = e.rest;
        let id: Uuid = id.parse().map_err(|_| FEHLT)?;
        let name = personenname(&e.name)?;
        let alle = zugang::personen(self.db)?;
        let alt = alle.iter().find(|p| p.id == id).ok_or(FEHLT)?;
        // Sonst käme niemand mehr an die Verwaltung heran.
        let bleibt = alle
            .iter()
            .any(|p| p.id != id && p.aktiv && p.rolle == Rolle::Verwaltung && p.passkeys > 0);
        if !bleibt && !(e.aktiv && e.rolle == Rolle::Verwaltung) {
            return Err(Nein::neu(409, "letzte_verwaltung"));
        }
        let alter_name = self.name(Some(id)).map(String::from);
        let mut tx = self.db.transaction()?;
        tx.execute(
            "UPDATE zugang.person SET rolle = $2, aktiv = $3 WHERE id = $1",
            &[&id, &e.rolle.wort(), &e.aktiv],
        )?;
        if !e.aktiv {
            tx.execute("DELETE FROM zugang.sitzung WHERE person = $1", &[&id])?;
            tx.execute("DELETE FROM zugang.passkey WHERE person = $1", &[&id])?;
            tx.execute("DELETE FROM zugang.einladung WHERE person = $1", &[&id])?;
        }
        if alter_name.as_deref() != Some(&name) {
            let i = json!({"tabelle": "person", "schluessel": id, "alt": {"name": alter_name},
                           "neu": {"name": name}, "durch": durch(Some(ich.id))});
            buchen(&mut tx, self.a, self.jetzt, "STAMMDATEN_GEAENDERT", None, i)?;
        }
        if (alt.rolle, alt.aktiv) != (e.rolle, e.aktiv) {
            let i = json!({"person": id, "was": "geaendert", "rolle": e.rolle, "aktiv": e.aktiv,
                           "durch": durch(Some(ich.id))});
            buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
        }
        tx.commit()?;
        Ok(json!({}).into())
    }

    /// Löscht eine gesperrte Person, die nirgends vorkommt. Alle anderen
    /// bleiben, damit das Fahrtenbuch vollständig ist.
    fn person_loeschen(&mut self, ich: Person, id: Uuid) -> Result<Antwort, Nein> {
        let p = zugang::person(self.db, id)?.ok_or(FEHLT)?;
        if p.aktiv {
            return Err(Nein::neu(409, "person_aktiv"));
        }
        let mut tx = self.db.transaction()?;
        let vermerkt: bool = tx
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM protokoll.zugriff WHERE wer = $1 OR wessen = $1)",
                &[&id],
            )?
            .get(0);
        if vermerkt || self.sicht.verwendet(id) {
            return Err(Nein::neu(409, "person_verwendet"));
        }
        for tabelle in [
            "zugang.sitzung",
            "zugang.passkey",
            "zugang.einladung",
            "fleet.versuch",
        ] {
            tx.execute(&format!("DELETE FROM {tabelle} WHERE person = $1"), &[&id])?;
        }
        tx.execute("DELETE FROM zugang.person WHERE id = $1", &[&id])?;
        let i = json!({"person": id, "was": "geloescht", "rolle": p.rolle, "aktiv": false,
                       "durch": durch(Some(ich.id))});
        buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
        tx.commit()?;
        Ok(json!({}).into())
    }

    fn personen(&mut self) -> Result<Antwort, Nein> {
        let l: Vec<Value> = zugang::personen(self.db)?
            .iter()
            .map(|p| {
                json!({"id": p.id, "name": self.name(Some(p.id)), "rolle": p.rolle,
                       "aktiv": p.aktiv, "pin": p.hat_pin, "passkeys": p.passkeys})
            })
            .collect();
        Ok(json!({ "personen": l }).into())
    }

    fn aktive_person(&mut self, id: Uuid) -> Result<(), Nein> {
        zugang::person(self.db, id)?
            .filter(|p| p.aktiv)
            .map(|_| ())
            .ok_or(Nein::neu(400, "person"))
    }

    fn vin(&self, kennung: &str) -> Result<String, Nein> {
        self.sicht
            .fahrzeuge
            .keys()
            .find(|v| self.zeichner.fahrzeug(v) == kennung)
            .cloned()
            .ok_or(Nein::neu(404, "fahrzeug"))
    }

    fn fahrzeug_kurz(&self, vin: &str) -> Value {
        let f = self.sicht.fahrzeuge.get(vin);
        json!({
            "id": self.zeichner.fahrzeug(vin),
            "name": f.map(|f| &f.name), "kennzeichen": f.map(|f| &f.kennzeichen),
        })
    }

    fn fahrzeuge(&self, ich: Person) -> Value {
        let l: Vec<Value> = self
            .sicht
            .fahrzeuge
            .values()
            .map(|f| {
                let angemeldet = self.sicht.anmeldung(&f.vin, self.jetzt);
                let faehrt = self.sicht.laufend(&f.vin).is_some();
                let stamm = self.sicht.stammfahrer(&f.vin, self.jetzt);
                let mut v = json!({
                    "id": self.zeichner.fahrzeug(&f.vin), "name": f.name,
                    "kennzeichen": f.kennzeichen, "modell": f.modell,
                    "ich_angemeldet": angemeldet.is_some_and(|a| a.person == ich.id),
                    "belegt": faehrt || angemeldet.is_some_and(|a| a.person != ich.id),
                    "mein": stamm == Some(ich.id),
                });
                if ich.rolle == Rolle::Verwaltung {
                    v["vin"] = json!(f.vin);
                    v["faehrt"] = json!(faehrt);
                    v["angemeldet"] = json!(self.name(angemeldet.map(|a| a.person)));
                    v["stammfahrer"] = json!(stamm);
                    v["privat_von"] = json!(f.privat_von);
                }
                v
            })
            .collect();
        // Fahrzeuge, die senden, aber noch keine Stammdaten haben.
        let mut neu: Vec<&str> = Vec::new();
        if ich.rolle == Rolle::Verwaltung {
            neu = self
                .sicht
                .fahrten
                .values()
                .map(|f| f.vin.as_str())
                .filter(|v| !self.sicht.fahrzeuge.contains_key(*v))
                .collect();
            neu.sort_unstable();
            neu.dedup();
        }
        json!({"fahrzeuge": l, "unbekannt": neu})
    }

    fn fahrzeug_setzen(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            vin: String,
            name: String,
            #[serde(default)]
            kennzeichen: String,
            #[serde(default)]
            modell: String,
            /// Person, der es privat gehört; leer ist das Unternehmen. Fehlt die
            /// Angabe, bleibt es, wie es ist.
            privat_von: Option<String>,
        }
        let e: E = a.lesen()?;
        let vin = e.vin.trim().to_ascii_uppercase();
        let gut = vin.len() == 17
            && vin.bytes().all(|b| {
                b.is_ascii_digit() || (b.is_ascii_uppercase() && !matches!(b, b'I' | b'O' | b'Q'))
            });
        if !gut {
            return Err(Nein::neu(400, "vin"));
        }
        let bisher = self.sicht.fahrzeuge.get(&vin).and_then(|f| f.privat_von);
        let privat_von: Option<Uuid> = match e.privat_von.as_deref() {
            None => bisher,
            Some("") => None,
            Some(p) => Some(p.parse().map_err(|_| Nein::neu(400, "person"))?),
        };
        if let Some(p) = privat_von.filter(|_| privat_von != bisher) {
            self.aktive_person(p)?;
        }
        let neu = json!({
            "name": pflichttext(&e.name, 40)?, "kennzeichen": text(&e.kennzeichen, 20)?,
            "modell": text(&e.modell, 60)?, "privat_von": privat_von,
        });
        let alt = self.sicht.fahrzeuge.get(&vin).map(|f| {
            json!({"name": f.name, "kennzeichen": f.kennzeichen, "modell": f.modell,
                             "privat_von": f.privat_von})
        });
        if alt.as_ref() != Some(&neu) {
            let i = json!({"tabelle": "fahrzeug", "schluessel": vin, "alt": alt, "neu": neu,
                           "durch": durch(Some(ich.id))});
            buchen(self.db, self.a, self.jetzt, "STAMMDATEN_GEAENDERT", None, i)?;
        }
        Ok(json!({"id": self.zeichner.fahrzeug(&vin)}).into())
    }

    /// Gilt ab sofort; schon erfasste Fahrten ändern sich nicht.
    fn stammfahrer_setzen(&mut self, ich: Person, f: &str, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            person: Option<Uuid>,
        }
        let e: E = a.lesen()?;
        let vin = self.vin(f)?;
        if let Some(p) = e.person {
            self.aktive_person(p)?;
        }
        let i = json!({"vin": vin, "person": e.person, "ab": self.jetzt.to_string(),
                       "durch": durch(Some(ich.id))});
        buchen(self.db, self.a, self.jetzt, "STAMMFAHRER_GESETZT", None, i)?;
        Ok(json!({}).into())
    }

    // ---- Check-in ----

    fn checkin(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            fahrzeug: String,
            pin: String,
            /// Über den Aufkleber im Fahrzeug geöffnet.
            #[serde(default)]
            nfc: bool,
        }
        let e: E = a.lesen()?;
        let vin = self.vin(&e.fahrzeug)?;
        zugang::pin_pruefen(self.db, ich.id, &e.pin, self.jetzt)?;
        if self.sicht.laufend(&vin).is_some() {
            return Err(Nein::neu(409, "fahrt_laeuft"));
        }
        // Wer in ein anderes Fahrzeug umsteigt, gibt das vorige frei.
        let andere: Vec<String> = self
            .sicht
            .fahrzeuge
            .keys()
            .filter(|v| **v != vin)
            .filter(|v| {
                self.sicht
                    .anmeldung(v, self.jetzt)
                    .is_some_and(|x| x.person == ich.id)
            })
            .cloned()
            .collect();
        let mut tx = self.db.transaction()?;
        for v in andere {
            abmelden(&mut tx, self.a, self.jetzt, &v, ich.id)?;
        }
        let i = json!({"vin": vin, "person": ich.id, "zeit": self.jetzt.to_string(),
                       "quelle": if e.nfc { "nfc" } else { "web" }});
        buchen(&mut tx, self.a, self.jetzt, "FAHRER_ANGEMELDET", None, i)?;
        tx.commit()?;
        Ok(json!({}).into())
    }

    fn checkout(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            fahrzeug: String,
        }
        let vin = self.vin(&a.lesen::<E>()?.fahrzeug)?;
        match self.sicht.anmeldung(&vin, self.jetzt) {
            Some(x) if x.person == ich.id || ich.rolle == Rolle::Verwaltung => {
                abmelden(self.db, self.a, self.jetzt, &vin, ich.id)?;
                Ok(json!({}).into())
            }
            _ => Err(Nein::neu(409, "nicht_eingecheckt")),
        }
    }

    // ---- Fahrten ----

    /// Eine Fahrt, die diese Person ändern darf.
    fn fahrt(&self, ich: Person, id: &str) -> Result<Fahrt, Nein> {
        let id: Uuid = id.parse().map_err(|_| FEHLT)?;
        let f = self
            .sicht
            .fahrten
            .get(&id)
            // Wer sie nicht sehen darf, erfährt auch nicht, dass es sie gibt.
            .filter(|f| ich.rolle == Rolle::Verwaltung || f.fahrer == Some(ich.id))
            .ok_or(FEHLT)?;
        if self.sicht.abgeschlossen.contains_key(&f.monat) {
            return Err(Nein::neu(409, "monat_abgeschlossen"));
        }
        if f.ende.is_none() {
            return Err(Nein::neu(409, "fahrt_laeuft"));
        }
        Ok(f.clone())
    }

    fn zur_fahrt(&mut self, f: &Fahrt, typ: &str, i: Value) -> Result<Antwort, Nein> {
        buchen(self.db, self.a, self.jetzt, typ, Some((f.id, &f.monat)), i)?;
        Ok(json!({}).into())
    }

    fn fahrten(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        let monat = a.monat()?;
        let fahrzeug = a.wert("fahrzeug").map(|f| self.vin(f)).transpose()?;
        let person: Option<Uuid> = a
            .wert("person")
            .map(|p| p.parse().map_err(|_| FEHLT))
            .transpose()?;
        // Ohne Auswahl die eigene Fahrerseite; alles andere nur für die Verwaltung.
        let alle = a.wert("alle").is_some();
        let fremd = alle || fahrzeug.is_some() || person.is_some_and(|p| p != ich.id);
        if fremd && ich.rolle != Rolle::Verwaltung {
            return Err(VERBOTEN);
        }
        let person = if fremd { person } else { Some(ich.id) };
        let passt = |f: &Fahrt| {
            fahrzeug.as_ref().is_none_or(|v| *v == f.vin)
                && (person.is_none() || f.fahrer == person)
        };
        let liste: Vec<&Fahrt> = self
            .sicht
            .monat(monat)
            .into_iter()
            .filter(|f| passt(f))
            .collect();
        let andere = self.andere_monate(monat, passt);
        // Der Kilometerstand läuft über alle Fahrer; für eine Person allein sagt er nichts.
        let luecken = if fremd && person.is_none() {
            self.luecken(monat, fahrzeug.as_ref())
        } else {
            Vec::new()
        };
        let gesehen: Vec<Uuid> = liste.iter().filter_map(|f| f.fahrer).collect();
        let werte: Vec<Value> = liste.iter().map(|f| self.zeigen(ich, f)).collect();
        self.zugriff_vermerken(ich, gesehen, "fahrten", monat)?;
        let abschluss = self.sicht.abgeschlossen.get(monat);
        Ok(json!({
            "monat": monat, "fahrten": werte,
            "abgeschlossen": abschluss.map(|x| x.zeit.to_string()),
            "vorbei": zeit::vorbei(monat, self.jetzt),
            "frist": zeit::frist(monat).map(|d| d.to_string()),
            "andere_monate": andere, "luecken": luecken,
        })
        .into())
    }

    /// Wer fremde Fahrten sieht, steht im Protokoll der betroffenen Person.
    fn zugriff_vermerken(
        &mut self,
        ich: Person,
        mut wessen: Vec<Uuid>,
        was: &str,
        monat: &str,
    ) -> Result<(), Nein> {
        wessen.sort_unstable();
        wessen.dedup();
        for p in wessen.into_iter().filter(|p| *p != ich.id) {
            self.db.execute(
                "INSERT INTO protokoll.zugriff (zeit, wer, wessen, was, monat)
                 VALUES ($1::text::timestamptz, $2, $3, $4, $5)",
                &[&self.jetzt.to_string(), &ich.id, &p, &was, &monat],
            )?;
        }
        Ok(())
    }

    /// Monats-Fahrtenbuch als PDF oder CSV: für ein Fahrzeug, eine Person oder
    /// ohne Auswahl für die eigenen Fahrten.
    fn fahrtenbuch(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        let monat = a.monat()?;
        let wahl = match (a.wert("fahrzeug"), a.wert("person")) {
            (Some(f), None) => Auswahl::Fahrzeug(self.vin(f)?),
            (None, Some(p)) => Auswahl::Person(p.parse().map_err(|_| FEHLT)?),
            (None, None) => Auswahl::Person(ich.id),
            _ => return Err(Nein::neu(400, "form")),
        };
        if wahl != Auswahl::Person(ich.id) && ich.rolle != Rolle::Verwaltung {
            return Err(VERBOTEN);
        }
        let als_csv = a.als_csv()?;
        let buch = Buch::neu(self.sicht, monat, &wahl, self.jetzt).ok_or(FEHLT)?;
        let e = fb_export::erzeugen(&buch).map_err(Nein::intern)?;

        let gesehen = match &wahl {
            Auswahl::Person(p) => vec![*p],
            Auswahl::Fahrzeug(vin) => self
                .sicht
                .monat(monat)
                .iter()
                .filter(|f| f.vin == *vin)
                .filter_map(|f| f.fahrer)
                .collect(),
        };
        self.zugriff_vermerken(ich, gesehen, "fahrtenbuch", monat)?;
        let (was, wert) = match &wahl {
            Auswahl::Fahrzeug(v) => ("vin", v.clone()),
            Auswahl::Person(p) => ("person", p.to_string()),
        };
        self.export(fb_export::FORMAT, monat, Some((was, wert)), e, als_csv)
    }

    /// Gibt eine der beiden Dateien aus. Nur Endgültiges kommt ins Journal, und
    /// jede Datei nur einmal.
    fn export(
        &mut self,
        art: &str,
        monat: &str,
        wovon: Option<(&str, String)>,
        e: fb_export::Export,
        als_csv: bool,
    ) -> Result<Antwort, Nein> {
        let pdf_sha256 = fb_export::sha256(&e.pdf);
        if let Some(schluss) = self.sicht.abgeschlossen.get(monat)
            && !self.sicht.exporte.contains(&pdf_sha256)
        {
            let mut i = json!({"art": art, "monat": monat, "pdf_sha256": pdf_sha256,
                               "csv_sha256": fb_export::sha256(&e.csv), "stand": schluss.seq});
            if let Some((was, wert)) = wovon {
                i[was] = json!(wert);
            }
            buchen(self.db, self.a, self.jetzt, "EXPORT_ERSTELLT", None, i)?;
        }
        let (endung, typ, inhalt) = if als_csv {
            ("csv", "text/csv; charset=utf-8", e.csv)
        } else {
            ("pdf", "application/pdf", e.pdf)
        };
        Ok(Antwort {
            datei: Some(Datei {
                name: format!("{}.{endung}", e.name),
                typ,
                inhalt,
            }),
            ..json!({}).into()
        })
    }

    // ---- Kosten ----

    /// Was ein Monat gekostet hat: der Verwaltung alles, sonst nur das Eigene.
    fn kosten(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        let monat = a.monat()?;
        let verwaltung = ich.rolle == Rolle::Verwaltung;
        let fahrzeuge: Vec<Value> = self
            .sicht
            .ladekosten(monat)
            .iter()
            .filter_map(|k| {
                let sichtbar = |l: &&Ladung| verwaltung || l.person == Some(ich.id);
                let ladungen: Vec<Value> = k
                    .ladungen
                    .iter()
                    .filter(sichtbar)
                    .map(|l| self.ladung_zeigen(ich, l))
                    .collect();
                let mut v = json!({"fahrzeug": self.fahrzeug_kurz(&k.vin), "ladungen": ladungen});
                if verwaltung {
                    v["summe"] = json!({
                        "wh": k.wh, "cent": k.eur_cent, "andere": k.andere, "gefahren_m": k.gefahren_m,
                        "cent_je_100_km": k.cent_je_100_km(), "privat_cent": k.privat_cent(),
                    });
                }
                (verwaltung || !ladungen.is_empty()).then_some(v)
            })
            .collect();
        let personen: Vec<Uuid> = if verwaltung {
            self.sicht.personen.keys().copied().collect()
        } else {
            vec![ich.id]
        };
        let geld: Vec<Value> = personen
            .into_iter()
            .filter_map(|p| self.sicht.kilometergeld(monat, p))
            .map(|g| {
                json!({"person": g.person, "name": self.name(Some(g.person)),
                       "fahrten": g.fahrten.len(), "offen": g.offen, "strecke_m": g.strecke_m,
                       "frei_m": g.frei_m, "satz_cent": g.satz_cent, "cent": g.cent})
            })
            .collect();
        Ok(json!({
            "monat": monat, "fahrzeuge": fahrzeuge, "kilometergeld": geld,
            "abgeschlossen": self.sicht.abgeschlossen.get(monat).map(|x| x.zeit.to_string()),
        })
        .into())
    }

    fn ladung_zeigen(&self, ich: Person, l: &Ladung) -> Value {
        json!({
            "id": l.id, "beginn": l.beginn.to_string(), "art": l.art, "ort": l.ort, "wh": l.wh,
            "cent": l.cent, "waehrung": l.waehrung, "bezahlt": l.bezahlt,
            "person": self.name(l.person), "storniert": l.storniert,
            "aenderbar": l.storniert.is_none() && l.person.is_some()
                && (l.person == Some(ich.id) || ich.rolle == Rolle::Verwaltung)
                && !self.sicht.abgeschlossen.contains_key(&l.monat),
        })
    }

    fn ladekosten(&mut self, a: &Anfrage) -> Result<Antwort, Nein> {
        let (monat, als_csv) = (a.monat()?, a.als_csv()?);
        let e = kosten::ladekosten(self.sicht, monat, self.jetzt).map_err(Nein::intern)?;
        self.export(kosten::FORMAT_LADEN, monat, None, e, als_csv)
    }

    fn kilometergeld(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        let (monat, als_csv) = (a.monat()?, a.als_csv()?);
        let person = match a.wert("person") {
            Some(p) => p.parse().map_err(|_| FEHLT)?,
            None => ich.id,
        };
        if person != ich.id && ich.rolle != Rolle::Verwaltung {
            return Err(VERBOTEN);
        }
        let e = kosten::kilometergeld(self.sicht, monat, person, self.jetzt)
            .ok_or(FEHLT)?
            .map_err(Nein::intern)?;
        self.zugriff_vermerken(ich, vec![person], "kilometergeld", monat)?;
        self.export(
            kosten::FORMAT_KILOMETERGELD,
            monat,
            Some(("person", person.to_string())),
            e,
            als_csv,
        )
    }

    fn ladung_hinzufuegen(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            /// Vom Browser vergeben, damit ein zweiter Versuch nichts verdoppelt.
            id: Uuid,
            fahrzeug: String,
            beginn: String,
            art: String,
            #[serde(default)]
            ort: String,
            wh: i64,
            cent: i64,
        }
        let e: E = a.lesen()?;
        let vin = self.vin(&e.fahrzeug)?;
        let beginn: Timestamp = e.beginn.parse().map_err(|_| Nein::neu(400, "form"))?;
        let gut = Ladeort::aus_wort(&e.art).is_some()
            && beginn <= self.jetzt
            && (1..=1_000_000).contains(&e.wh)
            && (0..=100_000).contains(&e.cent);
        if !gut {
            return Err(Nein::neu(400, "ladung"));
        }
        let monat = zeit::monat(beginn);
        if self.sicht.abgeschlossen.contains_key(&monat) {
            return Err(Nein::neu(409, "monat_abgeschlossen"));
        }
        let i = json!({"vin": vin, "beginn": beginn.to_string(), "art": e.art,
                       "ort": text(&e.ort, 200)?, "wh": e.wh, "cent": e.cent, "waehrung": "EUR",
                       "durch": durch(Some(ich.id))});
        let antrag = Antrag {
            event_id: e.id,
            monat,
            ..antrag(self.a, self.jetzt, "LADUNG_HINZUGEFUEGT", None, i)
        };
        journal::buchen(self.db, &self.a.haupt, &antrag)?;
        Ok(json!({}).into())
    }

    /// Nimmt eine eingetragene Ladung zurück; sie bleibt sichtbar. Was Tesla
    /// abgerechnet hat, lässt sich nicht zurücknehmen.
    fn ladung_stornieren(&mut self, ich: Person, id: &str, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            grund: String,
        }
        let id: Uuid = id.parse().map_err(|_| FEHLT)?;
        let l = self
            .sicht
            .ladungen
            .get(&id)
            .filter(|l| l.person.is_some())
            .filter(|l| ich.rolle == Rolle::Verwaltung || l.person == Some(ich.id))
            .ok_or(FEHLT)?;
        if self.sicht.abgeschlossen.contains_key(&l.monat) {
            return Err(Nein::neu(409, "monat_abgeschlossen"));
        }
        if l.storniert.is_some() {
            return Err(Nein::neu(409, "schon_geschehen"));
        }
        let monat = l.monat.clone();
        let grund = pflichttext(&a.lesen::<E>()?.grund, 200)?;
        let i = json!({"grund": grund, "durch": durch(Some(ich.id))});
        buchen(
            self.db,
            self.a,
            self.jetzt,
            "LADUNG_STORNIERT",
            Some((id, &monat)),
            i,
        )?;
        Ok(json!({}).into())
    }

    fn zeigen(&self, ich: Person, f: &Fahrt) -> Value {
        let mut v = json!({
            "id": f.id, "art": f.art, "fahrzeug": self.fahrzeug_kurz(&f.vin),
            "beginn": f.beginn.to_string(), "ende": f.ende.map(|e| e.to_string()),
            "km_beginn_m": f.von.km_stand_m, "km_ende_m": f.bis.km_stand_m,
            "strecke_m": f.strecke_m, "kategorie": f.angaben.kategorie,
            "kategorie_quelle": f.kategorie_quelle,
            "fahrer": f.fahrer, "fahrer_name": self.name(f.fahrer),
            "fahrer_quelle": f.fahrer_quelle,
            "offen": f.offen(), "fehlt": f.fehlt(),
            "vorschlag": self.vorschlag(ich, f).as_ref().map(vorschlag_zeigen),
            "verspaetet": f.verspaetet(),
            "ignoriert": f.ignoriert.is_some(), "ohne_parken": f.ohne_parken,
            "kurzer_halt": f.kurzer_halt_nach.is_some(),
        });
        let verdeckt = verdeckt(ich, f);
        v["verdeckt"] = json!(verdeckt);
        if !verdeckt {
            let aenderungen: Vec<Value> = f
                .aenderungen
                .iter()
                .map(|x| {
                    json!({"zeit": x.zeit.to_string(), "person": self.name(x.person),
                           "feld": x.feld, "alt": x.alt, "neu": x.neu})
                })
                .collect();
            for (k, w) in [
                ("ort_beginn", json!(f.von.ort)),
                ("ort_ende", json!(f.bis.ort)),
                ("energie_wh", json!(f.energie_wh)),
                ("start", json!(f.angaben.start)),
                ("ziel", json!(f.angaben.ziel)),
                ("zweck", json!(f.angaben.zweck)),
                ("kunde", json!(f.angaben.kunde)),
                ("notiz", json!(f.angaben.notiz)),
                ("ignoriert_grund", json!(f.ignoriert)),
                ("aenderungen", json!(aenderungen)),
            ] {
                v[k] = w;
            }
        }
        v
    }

    fn fahrt_aendern(&mut self, ich: Person, f: &Fahrt, a: &Anfrage) -> Result<Antwort, Nein> {
        let e: Map<String, Value> = a.lesen()?;
        let mut felder = felder_lesen(&e)?;
        if verdeckt(ich, f) && felder.keys().any(|k| k != "kategorie") {
            return Err(Nein::neu(403, "verdeckt"));
        }
        // Dieselbe Art noch einmal ist nichts Neues, außer sie bestätigt eine Vermutung.
        let vermutet = f.kategorie_quelle == Some(Quelle::Stammfahrer);
        let alt = angaben(f);
        felder.retain(|k, w| alt[k.as_str()] != *w || (vermutet && k == "kategorie"));
        let mut tx = self.db.transaction()?;
        angaben_buchen(&mut tx, self.a, self.jetzt, ich, f, &felder, None)?;
        tx.commit()?;
        Ok(json!({}).into())
    }

    /// Übernimmt Vorschläge, einen oder alle auf einmal. Jeder muss noch so
    /// gelten, wie ihn die Person gesehen hat.
    fn vorschlaege_uebernehmen(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            liste: Vec<Gesehen>,
        }
        #[derive(Deserialize)]
        struct Gesehen {
            id: String,
            vorschlag: Value,
        }
        let e: E = a.lesen()?;
        if e.liste.is_empty() || e.liste.len() > 500 {
            return Err(Nein::neu(400, "form"));
        }
        let mut ids: Vec<&str> = e.liste.iter().map(|g| g.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != e.liste.len() {
            return Err(Nein::neu(400, "form"));
        }
        let mut l = Vec::new();
        for g in &e.liste {
            let f = self.fahrt(ich, &g.id)?;
            let v = self
                .vorschlag(ich, &f)
                .filter(|v| vorschlag_zeigen(v) == g.vorschlag)
                .ok_or(Nein::neu(409, "vorschlag_alt"))?;
            l.push((f, v));
        }
        let mut tx = self.db.transaction()?;
        for (f, v) in &l {
            let mut felder = Map::new();
            if f.angaben.kategorie != Some(v.kategorie) {
                felder.insert("kategorie".into(), json!(v.kategorie));
            }
            for (k, w) in [("zweck", &v.zweck), ("kunde", &v.kunde)] {
                if !w.is_empty() {
                    felder.insert(k.into(), json!(w));
                }
            }
            angaben_buchen(&mut tx, self.a, self.jetzt, ich, f, &felder, Some(v.regel))?;
        }
        tx.commit()?;
        Ok(json!({ "uebernommen": l.len() }).into())
    }

    /// Vorschläge bekommt nur, wer gefahren ist: Sie stützen sich auf die
    /// eigenen Fahrten.
    fn vorschlag(&self, ich: Person, f: &Fahrt) -> Option<Vorschlag> {
        (f.fahrer == Some(ich.id))
            .then(|| self.sicht.vorschlag(f))
            .flatten()
    }

    /// Andere offene Monate, in denen noch Angaben fehlen, mit Frist.
    fn andere_monate(&self, monat: &str, passt: impl Fn(&Fahrt) -> bool) -> Vec<Value> {
        let mut l: BTreeMap<&str, usize> = BTreeMap::new();
        for f in self.sicht.fahrten.values() {
            if f.monat != monat
                && !self.sicht.abgeschlossen.contains_key(&f.monat)
                && passt(f)
                && f.offen()
            {
                *l.entry(&f.monat).or_default() += 1;
            }
        }
        l.into_iter()
            .map(|(m, n)| {
                json!({"monat": m, "offen": n, "frist": zeit::frist(m).map(|d| d.to_string())})
            })
            .collect()
    }

    /// Kilometer ohne Fahrt, für die Verwaltung.
    fn luecken(&self, monat: &str, fahrzeug: Option<&String>) -> Vec<Value> {
        let vins = self.sicht.fahrzeuge.keys();
        vins.filter(|v| fahrzeug.is_none_or(|x| x == *v))
            .flat_map(|v| self.sicht.luecken(v))
            .filter_map(|l| {
                let (davor, danach) = (
                    self.sicht.fahrten.get(&l.nach)?,
                    self.sicht.fahrten.get(&l.vor)?,
                );
                (danach.monat == monat).then(|| {
                    json!({"fahrzeug": self.fahrzeug_kurz(&danach.vin), "vor": l.vor,
                           "von": davor.ende.map(|e| e.to_string()), "bis": danach.beginn.to_string(),
                           "von_m": l.von_m, "bis_m": l.bis_m, "fehlt_m": l.fehlt_m})
                })
            })
            .collect()
    }

    fn fahrer_zuordnen(&mut self, ich: Person, f: &Fahrt, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            person: Uuid,
        }
        let e: E = a.lesen()?;
        self.aktive_person(e.person)?;
        if f.fahrer == Some(e.person) {
            return Ok(json!({}).into());
        }
        let i = json!({"alt": f.fahrer, "neu": e.person, "quelle": "nachtrag",
                       "durch": durch(Some(ich.id))});
        self.zur_fahrt(f, "FAHRER_ZUGEORDNET", i)
    }

    fn fahrt_hinzufuegen(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            /// Vom Browser vergeben, damit ein zweiter Versuch nichts verdoppelt.
            id: Uuid,
            fahrzeug: String,
            person: Option<Uuid>,
            beginn: String,
            ende: String,
            strecke_m: i64,
            #[serde(default)]
            km_beginn_m: Option<i64>,
            angaben: Map<String, Value>,
        }
        let e: E = a.lesen()?;
        let vin = self.vin(&e.fahrzeug)?;
        let person = e.person.unwrap_or(ich.id);
        if person != ich.id && ich.rolle != Rolle::Verwaltung {
            return Err(VERBOTEN);
        }
        self.aktive_person(person)?;
        let um = |t: &str| t.parse::<Timestamp>().map_err(|_| Nein::neu(400, "form"));
        let (beginn, ende) = (um(&e.beginn)?, um(&e.ende)?);
        let dauer = ende.duration_since(beginn);
        let gut = dauer > SignedDuration::ZERO
            && dauer <= SignedDuration::from_hours(48)
            && ende <= self.jetzt
            && (1..=3_000_000).contains(&e.strecke_m)
            && e.km_beginn_m
                .is_none_or(|k| (0..=5_000_000_000).contains(&k));
        if !gut {
            return Err(Nein::neu(400, "fahrt"));
        }
        let ueberschneidet = self.sicht.fahrten.values().any(|f| {
            f.vin == vin
                && f.id != e.id
                && f.art != Art::Luecke
                && f.ignoriert.is_none()
                && f.beginn < ende
                && f.ende.is_none_or(|x| x > beginn)
        });
        if ueberschneidet {
            return Err(Nein::neu(409, "ueberschneidung"));
        }
        let mut i = felder_lesen(&e.angaben)?;
        for k in ["start", "ziel", "kategorie"] {
            if i.get(k).is_none_or(|w| *w == json!("")) {
                return Err(Nein::neu(400, "text"));
            }
        }
        for (k, w) in [
            ("vin", json!(vin)),
            ("fahrer", json!(person)),
            ("beginn", json!(beginn.to_string())),
            ("ende", json!(ende.to_string())),
            ("strecke_m", json!(e.strecke_m)),
            ("km_beginn_m", json!(e.km_beginn_m)),
            ("durch", durch(Some(ich.id))),
        ] {
            i.insert(k.into(), w);
        }
        let monat = zeit::monat(beginn);
        if self.sicht.abgeschlossen.contains_key(&monat) {
            return Err(Nein::neu(409, "monat_abgeschlossen"));
        }
        let antrag = Antrag {
            event_id: e.id,
            monat,
            ..antrag(
                self.a,
                self.jetzt,
                "FAHRT_HINZUGEFUEGT",
                None,
                Value::Object(i),
            )
        };
        journal::buchen(self.db, &self.a.haupt, &antrag)?;
        Ok(json!({}).into())
    }

    fn abschliessen(&mut self, monat: &str, person: Option<Uuid>) -> Result<(), Nein> {
        let l = self.sicht.monat(monat);
        let offen: Vec<Uuid> = l
            .iter()
            .filter(|f| f.offen() || f.ende.is_none())
            .map(|f| f.id)
            .collect();
        let i = json!({"fahrten": l.len(), "offen": offen, "durch": durch(person)});
        let antrag = Antrag {
            monat: monat.into(),
            ..antrag(self.a, self.jetzt, "MONAT_ABGESCHLOSSEN", None, i)
        };
        journal::buchen(self.db, &self.a.haupt, &antrag)?;
        Ok(())
    }

    /// „Wer hat meine Fahrten gesehen?“, die letzten 200 Zugriffe.
    fn zugriffe(&mut self, ich: Person) -> Result<Antwort, Nein> {
        let zeilen = self.db.query(
            "SELECT (extract(epoch FROM zeit))::bigint, wer, was, monat FROM protokoll.zugriff
              WHERE wessen = $1 ORDER BY zeit DESC LIMIT 200",
            &[&ich.id],
        )?;
        let l: Vec<Value> = zeilen
            .iter()
            .map(|z| {
                let zeit = Timestamp::from_second(z.get(0)).unwrap_or_default();
                json!({"zeit": zeit.to_string(), "wer": self.name(Some(z.get(1))),
                       "was": z.get::<_, String>(2), "monat": z.get::<_, String>(3)})
            })
            .collect();
        Ok(json!({ "zugriffe": l }).into())
    }
}

fn angaben(f: &Fahrt) -> Value {
    json!({
        "kategorie": f.angaben.kategorie, "zweck": f.angaben.zweck, "kunde": f.angaben.kunde,
        "notiz": f.angaben.notiz, "start": f.angaben.start, "ziel": f.angaben.ziel,
    })
}

/// Bucht geänderte Angaben; Orte stehen in einem eigenen Ereignis.
fn angaben_buchen<C: GenericClient>(
    c: &mut C,
    a: &Angaben,
    jetzt: Timestamp,
    ich: Person,
    f: &Fahrt,
    felder: &Map<String, Value>,
    regel: Option<Regel>,
) -> Result<(), Nein> {
    let alt = angaben(f);
    for orte in [false, true] {
        let neu: Map<String, Value> = felder
            .iter()
            .filter(|(k, _)| matches!(k.as_str(), "start" | "ziel") == orte)
            .map(|(k, w)| (k.clone(), w.clone()))
            .collect();
        if neu.is_empty() {
            continue;
        }
        let vorher: Map<String, Value> = neu
            .keys()
            .map(|k| (k.clone(), alt[k.as_str()].clone()))
            .collect();
        let typ = if orte {
            "ZIEL_GEAENDERT"
        } else if f.zweck_seit.is_none() {
            "ZWECK_GESETZT"
        } else {
            "KORREKTUR"
        };
        let mut i = json!({"alt": vorher, "neu": neu, "durch": durch(Some(ich.id))});
        if let Some(r) = regel {
            i["vorschlag"] = json!(r.wort());
        }
        buchen(c, a, jetzt, typ, Some((f.id, &f.monat)), i)?;
    }
    Ok(())
}

fn vorschlag_zeigen(v: &Vorschlag) -> Value {
    json!({"regel": v.regel.wort(), "kategorie": v.kategorie, "zweck": v.zweck,
           "kunde": v.kunde, "wie": v.wie.map(|t| t.to_string())})
}

/// Von fremden Privatfahrten sieht die Verwaltung nur Zeit und Kilometer.
fn verdeckt(ich: Person, f: &Fahrt) -> bool {
    f.fahrer.is_some_and(|p| p != ich.id) && f.angaben.kategorie == Some(Kategorie::Privat)
}

fn felder_lesen(e: &Map<String, Value>) -> Result<Map<String, Value>, Nein> {
    let mut aus = Map::new();
    for (k, w) in e {
        let w = w.as_str().ok_or(Nein::neu(400, "form"))?;
        let w = match k.as_str() {
            "kategorie" => kategorie(w)?.wort().into(),
            "zweck" | "kunde" | "start" | "ziel" => text(w, 200)?,
            "notiz" => text(w, 1000)?,
            _ => return Err(Nein::neu(400, "form")),
        };
        aus.insert(k.clone(), json!(w));
    }
    Ok(aus)
}

fn antrag(
    a: &Angaben,
    jetzt: Timestamp,
    typ: &str,
    fahrt: Option<(Uuid, &str)>,
    inhalt: Value,
) -> Antrag {
    Antrag {
        event_id: Uuid::new_v4(),
        mandant: a.mandant.clone(),
        // Was zu einer Fahrt gehört, steht in deren Monat und wird mit ihm geschlossen.
        monat: fahrt.map_or_else(|| zeit::monat(jetzt), |(_, m)| m.into()),
        typ: typ.into(),
        schema: 1,
        inhalt,
        bezug: fahrt.map(|(id, _)| id),
        belege: Vec::new(),
    }
}

fn buchen<C: GenericClient>(
    c: &mut C,
    a: &Angaben,
    jetzt: Timestamp,
    typ: &str,
    fahrt: Option<(Uuid, &str)>,
    inhalt: Value,
) -> Result<(), Nein> {
    journal::buchen(c, &a.haupt, &antrag(a, jetzt, typ, fahrt, inhalt))?;
    Ok(())
}

fn abmelden<C: GenericClient>(
    c: &mut C,
    a: &Angaben,
    jetzt: Timestamp,
    vin: &str,
    wer: Uuid,
) -> Result<(), Nein> {
    let i = json!({"vin": vin, "zeit": jetzt.to_string(), "durch": wer});
    buchen(c, a, jetzt, "FAHRER_ABGEMELDET", None, i)
}
