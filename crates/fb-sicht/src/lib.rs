//! `fb-sicht`: der Stand des Fahrtenbuchs, berechnet aus dem Journal.
//!
//! Das Journal ist die einzige Quelle; hier wird nichts gespeichert. Jedes
//! Ereignis wird genau einmal in Reihenfolge angewendet, das Ergebnis hängt
//! nur vom Journal ab. Regeln für Fahrer und Kategorie: docs/06, docs/09.

pub mod kilometergeld;
pub mod laden;
pub mod ladung;
pub mod luecke;
pub mod vorschlag;
pub mod zeit;

use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};
use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use ladung::Ladung;

/// So lange wartet eine Anmeldung auf die Fahrt. Danach zählt wieder der
/// Stammfahrer, damit eine vergessene Anmeldung keine fremde Fahrt trifft.
pub const CHECKIN_GILT: SignedDuration = SignedDuration::from_hours(12);
/// Wer sich erst beim Losfahren anmeldet, ist trotzdem gemeint; außerdem gehen
/// die Uhren von Fahrzeug und Server nicht ganz gleich.
pub const CHECKIN_SPIELRAUM: SignedDuration = SignedDuration::from_secs(60);
/// Später nachgetragene Zwecke sind im Export gekennzeichnet.
pub const VERSPAETET_NACH: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Kopf eines Ereignisses, soweit die Sicht ihn braucht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kopf {
    pub seq: u64,
    pub id: Uuid,
    pub monat: String,
    pub typ: String,
    pub zeit: Timestamp,
    pub bezug: Option<Uuid>,
    /// Hash des Ereignisses in der Kette, als Hex.
    pub hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kategorie {
    Betrieblich,
    Privat,
    Arbeitsweg,
}

impl Kategorie {
    pub fn aus_wort(w: &str) -> Option<Self> {
        Some(match w {
            "betrieblich" => Self::Betrieblich,
            "privat" => Self::Privat,
            "arbeitsweg" => Self::Arbeitsweg,
            _ => return None,
        })
    }

    pub fn wort(self) -> &'static str {
        match self {
            Self::Betrieblich => "betrieblich",
            Self::Privat => "privat",
            Self::Arbeitsweg => "arbeitsweg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Art {
    /// Vom Fahrzeug gemeldet.
    Telemetrie,
    /// Kilometer ohne Aufzeichnung.
    Luecke,
    /// Von Hand hinzugefügt.
    Manuell,
}

/// Woher Fahrer und Kategorie kommen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quelle {
    Stammfahrer,
    Checkin,
    Eingabe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Ort {
    pub lat_e6: i64,
    pub lon_e6: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Stand {
    pub km_stand_m: Option<i64>,
    pub ort: Option<Ort>,
    /// Hundertstel Prozent.
    pub ladestand_e2: Option<i64>,
}

impl Stand {
    fn aus(v: &Value) -> Self {
        Self {
            km_stand_m: v["km_stand_m"].as_i64(),
            ort: ort(&v["ort"]),
            ladestand_e2: v["ladestand_e2"].as_i64(),
        }
    }
}

fn ort(v: &Value) -> Option<Ort> {
    Some(Ort {
        lat_e6: v["lat_e6"].as_i64()?,
        lon_e6: v["lon_e6"].as_i64()?,
    })
}

/// Was sich an einer Fahrt ändern lässt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Angaben {
    pub kategorie: Option<Kategorie>,
    pub zweck: String,
    pub kunde: String,
    pub notiz: String,
    pub start: String,
    pub ziel: String,
}

/// Eine Änderung nach der Aufzeichnung, für das Korrekturprotokoll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aenderung {
    pub zeit: Timestamp,
    /// `None`: der Dienst selbst.
    pub person: Option<Uuid>,
    pub feld: String,
    pub alt: String,
    pub neu: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fahrt {
    /// Kennung des Ereignisses, mit dem die Fahrt entstand.
    pub id: Uuid,
    pub vin: String,
    pub monat: String,
    pub art: Art,
    pub beginn: Timestamp,
    /// `None`, solange die Fahrt läuft.
    pub ende: Option<Timestamp>,
    pub von: Stand,
    pub bis: Stand,
    pub strecke_m: Option<i64>,
    pub energie_wh: Option<i64>,
    /// Navigationsziel aus dem Fahrzeug, unverändert.
    pub navi_ziel: Option<String>,
    pub ohne_parken: bool,
    pub kurzer_halt_nach: Option<Uuid>,
    pub fahrer: Option<Uuid>,
    pub fahrer_quelle: Option<Quelle>,
    pub kategorie_quelle: Option<Quelle>,
    pub angaben: Angaben,
    /// Wann erstmals ein Zweck eingetragen wurde.
    pub zweck_seit: Option<Timestamp>,
    /// Grund, wenn die Fahrt nicht zählt.
    pub ignoriert: Option<String>,
    pub aenderungen: Vec<Aenderung>,
}

impl Fahrt {
    pub fn betrieblich(&self) -> bool {
        self.angaben.kategorie == Some(Kategorie::Betrieblich)
    }

    /// Was ein Mensch noch ergänzen muss.
    pub fn fehlt(&self) -> Vec<&'static str> {
        if self.ignoriert.is_some() || self.ende.is_none() {
            return Vec::new();
        }
        [
            ("fahrer", self.fahrer.is_none()),
            ("kategorie", self.angaben.kategorie.is_none()),
            ("zweck", self.betrieblich() && self.angaben.zweck.is_empty()),
        ]
        .into_iter()
        .filter_map(|(was, fehlt)| fehlt.then_some(was))
        .collect()
    }

    pub fn offen(&self) -> bool {
        !self.fehlt().is_empty()
    }

    pub fn verspaetet(&self) -> bool {
        self.betrieblich()
            && self
                .zweck_seit
                .zip(self.ende)
                .is_some_and(|(z, e)| z.duration_since(e) > VERSPAETET_NACH)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Fahrzeug {
    pub vin: String,
    pub name: String,
    pub kennzeichen: String,
    pub modell: String,
    /// Wem es privat gehört; `None` ist das Unternehmen.
    pub privat_von: Option<Uuid>,
}

/// Wer für die nächste Fahrt angemeldet ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anmeldung {
    pub person: Uuid,
    pub zeit: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abschluss {
    pub zeit: Timestamp,
    pub person: Option<Uuid>,
    /// Ereignis des Abschlusses im Journal.
    pub seq: u64,
    pub hash: String,
}

/// Der ganze Stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sicht {
    pub seq: u64,
    /// Hash des letzten Ereignisses `seq`.
    pub hash: String,
    pub fahrzeuge: BTreeMap<String, Fahrzeug>,
    /// Anzeigenamen.
    pub personen: BTreeMap<Uuid, String>,
    pub fahrten: BTreeMap<Uuid, Fahrt>,
    pub abgeschlossen: BTreeMap<String, Abschluss>,
    /// SHA-256 der Exporte, die schon im Journal stehen.
    pub exporte: BTreeSet<String>,
    /// Ereignisse, die nicht zu lesen waren (falsche Form).
    pub unlesbar: BTreeSet<u64>,
    pub ladungen: BTreeMap<Uuid, Ladung>,
    stammfahrer: BTreeMap<String, Vec<(Timestamp, Option<Uuid>)>>,
    /// Privater Halter je Fahrzeug, mit dem Ereignis, seit dem er gilt.
    halter: BTreeMap<String, Vec<(u64, Option<Uuid>)>>,
    anmeldungen: BTreeMap<String, Anmeldung>,
    /// Personen, die in einem Ereignis vorkommen, das nicht nur ihren eigenen
    /// Zugang betrifft.
    verwendet: BTreeSet<Uuid>,
}

fn wort(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn kennung(v: &Value) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}

fn zeitpunkt(v: &Value) -> Option<Timestamp> {
    v.as_str()?.parse().ok()
}

impl Sicht {
    /// Fahrer, dem das Fahrzeug zu diesem Zeitpunkt gehört.
    pub fn stammfahrer(&self, vin: &str, um: Timestamp) -> Option<Uuid> {
        self.stammfahrer
            .get(vin)?
            .iter()
            .rfind(|(ab, _)| *ab <= um)?
            .1
    }

    /// Anmeldung, die für eine Fahrt mit diesem Beginn gilt.
    pub fn anmeldung(&self, vin: &str, um: Timestamp) -> Option<Anmeldung> {
        self.anmeldungen.get(vin).copied().filter(|a| {
            let seit = um.duration_since(a.zeit);
            -CHECKIN_SPIELRAUM <= seit && seit <= CHECKIN_GILT
        })
    }

    /// Die laufende Fahrt eines Fahrzeugs.
    pub fn laufend(&self, vin: &str) -> Option<&Fahrt> {
        self.fahrten
            .values()
            .filter(|f| f.vin == vin && f.ende.is_none())
            .max_by_key(|f| f.beginn)
    }

    /// Fahrten eines Monats nach Beginn.
    pub fn monat(&self, monat: &str) -> Vec<&Fahrt> {
        let mut l: Vec<&Fahrt> = self.fahrten.values().filter(|f| f.monat == monat).collect();
        l.sort_by_key(|f| (f.beginn, f.id));
        l
    }

    /// Wendet das nächste Ereignis an. Was nicht zu lesen ist, wird vermerkt
    /// und ausgelassen: Ein einzelner Fehler darf das Fahrtenbuch nicht sperren.
    pub fn anwenden(&mut self, k: &Kopf, v: &Value) {
        self.vermerken(&k.typ, v);
        if self.eins(k, v).is_none() {
            self.unlesbar.insert(k.seq);
        }
        self.seq = k.seq;
        self.hash.clone_from(&k.hash);
    }

    /// Kommt die Person irgendwo im Fahrtenbuch vor, etwa als Fahrer, als
    /// Stammfahrer, als Besitzer eines Autos oder weil sie etwas geändert hat?
    pub fn verwendet(&self, person: Uuid) -> bool {
        self.verwendet.contains(&person)
    }

    fn vermerken(&mut self, typ: &str, v: &Value) {
        // Name und Zugang einer Person sagen noch nichts über ihre Tätigkeit.
        let selbst = match typ {
            "STAMMDATEN_GEAENDERT" if v["tabelle"] == "person" => kennung(&v["schluessel"]),
            "ZUGANG_GEAENDERT" => kennung(&v["person"]),
            _ => None,
        };
        let mut offen = vec![v];
        while let Some(v) = offen.pop() {
            match v {
                Value::Array(l) => offen.extend(l),
                Value::Object(o) => offen.extend(o.values()),
                _ => {
                    if let Some(p) = kennung(v)
                        && Some(p) != selbst
                        && self.personen.contains_key(&p)
                    {
                        self.verwendet.insert(p);
                    }
                }
            }
        }
    }

    fn eins(&mut self, k: &Kopf, v: &Value) -> Option<()> {
        match k.typ.as_str() {
            "FAHRT_BEGONNEN" => {
                let vin = v["vin"].as_str()?;
                let mut f = neue_fahrt(k, vin, Art::Telemetrie, zeitpunkt(&v["zeit"])?);
                f.von = Stand::aus(&v["stand"]);
                f.kurzer_halt_nach = kennung(&v["kurzer_halt_nach"]);
                let a = self.anmeldung(vin, f.beginn);
                if let Some(a) = a {
                    self.anmeldungen.remove(vin);
                    f.fahrer = Some(a.person);
                    f.fahrer_quelle = Some(Quelle::Checkin);
                    f.angaben.kategorie = Some(Kategorie::Betrieblich);
                    f.kategorie_quelle = Some(Quelle::Checkin);
                } else if let Some(p) = self.stammfahrer(vin, f.beginn) {
                    f.fahrer = Some(p);
                    f.fahrer_quelle = Some(Quelle::Stammfahrer);
                    f.angaben.kategorie = Some(Kategorie::Privat);
                    f.kategorie_quelle = Some(Quelle::Stammfahrer);
                }
                self.fahrten.insert(f.id, f);
            }
            "FAHRT_BEENDET" => {
                let f = self.fahrten.get_mut(&k.bezug?)?;
                f.ende = Some(zeitpunkt(&v["zeit"])?);
                f.bis = Stand::aus(&v["stand"]);
                f.strecke_m = v["strecke_m"].as_i64();
                f.energie_wh = v["energie_wh"].as_i64();
                f.navi_ziel = v["ziel"]["name"].as_str().map(String::from);
                if f.angaben.ziel.is_empty() {
                    f.angaben.ziel = f.navi_ziel.clone().unwrap_or_default();
                }
                f.ohne_parken = v["ohne_parken"].as_bool().unwrap_or(false);
            }
            "LUECKE_ERKANNT" => {
                let vin = v["vin"].as_str()?;
                let mut f = neue_fahrt(k, vin, Art::Luecke, zeitpunkt(&v["von"])?);
                f.ende = Some(zeitpunkt(&v["bis"])?);
                f.von = Stand::aus(&v["stand_von"]);
                f.bis = Stand::aus(&v["stand_bis"]);
                f.strecke_m = v["strecke_m"].as_i64();
                // Die Kategorie bleibt offen: Von dieser Fahrt weiß niemand etwas.
                f.fahrer = self.stammfahrer(vin, f.beginn);
                f.fahrer_quelle = f.fahrer.map(|_| Quelle::Stammfahrer);
                self.fahrten.insert(f.id, f);
            }
            "FAHRT_HINZUGEFUEGT" => {
                let mut f = neue_fahrt(
                    k,
                    v["vin"].as_str()?,
                    Art::Manuell,
                    zeitpunkt(&v["beginn"])?,
                );
                f.ende = Some(zeitpunkt(&v["ende"])?);
                f.strecke_m = Some(v["strecke_m"].as_i64()?);
                f.von.km_stand_m = v["km_beginn_m"].as_i64();
                f.bis.km_stand_m = f.von.km_stand_m.zip(f.strecke_m).map(|(a, b)| a + b);
                f.fahrer = kennung(&v["fahrer"]);
                f.fahrer_quelle = Some(Quelle::Eingabe);
                f.kategorie_quelle = Some(Quelle::Eingabe);
                setzen(&mut f, v.as_object()?, k, None);
                self.fahrten.insert(f.id, f);
            }
            "ZWECK_GESETZT" => {
                let f = self.fahrten.get_mut(&k.bezug?)?;
                setzen(f, v["neu"].as_object()?, k, Some(kennung(&v["durch"])));
            }
            "KORREKTUR" | "ZIEL_GEAENDERT" => {
                let f = self.fahrten.get_mut(&k.bezug?)?;
                setzen(f, v["neu"].as_object()?, k, Some(kennung(&v["durch"])));
            }
            "FAHRER_ZUGEORDNET" => {
                let neu = kennung(&v["neu"]);
                let name = |p: Option<Uuid>, s: &Self| {
                    p.and_then(|p| s.personen.get(&p).cloned())
                        .unwrap_or_default()
                };
                let alt = self.fahrten.get(&k.bezug?)?.fahrer;
                let (alt, neu_name) = (name(alt, self), name(neu, self));
                let f = self.fahrten.get_mut(&k.bezug?)?;
                f.fahrer = neu;
                f.fahrer_quelle = Some(Quelle::Eingabe);
                f.aenderungen.push(Aenderung {
                    zeit: k.zeit,
                    person: kennung(&v["durch"]),
                    feld: "fahrer".into(),
                    alt,
                    neu: neu_name,
                });
            }
            "FAHRT_IGNORIERT" | "FAHRT_WIEDER_AUFGENOMMEN" => {
                let f = self.fahrten.get_mut(&k.bezug?)?;
                let neu = (k.typ == "FAHRT_IGNORIERT").then(|| wort(&v["grund"]));
                f.aenderungen.push(Aenderung {
                    zeit: k.zeit,
                    person: kennung(&v["durch"]),
                    feld: "ignoriert".into(),
                    alt: f.ignoriert.clone().unwrap_or_default(),
                    neu: neu.clone().unwrap_or_default(),
                });
                f.ignoriert = neu;
            }
            "FAHRER_ANGEMELDET" => {
                let a = Anmeldung {
                    person: kennung(&v["person"])?,
                    zeit: zeitpunkt(&v["zeit"])?,
                };
                self.anmeldungen.insert(wort(&v["vin"]), a);
            }
            "FAHRER_ABGEMELDET" => {
                self.anmeldungen.remove(v["vin"].as_str()?);
            }
            "STAMMFAHRER_GESETZT" => {
                let ab = zeitpunkt(&v["ab"])?;
                self.stammfahrer
                    .entry(wort(&v["vin"]))
                    .or_default()
                    .push((ab, kennung(&v["person"])));
            }
            "STAMMDATEN_GEAENDERT" => {
                let (schluessel, neu) = (v["schluessel"].as_str()?, &v["neu"]);
                match v["tabelle"].as_str()? {
                    "fahrzeug" => {
                        let privat_von = kennung(&neu["privat_von"]);
                        self.halter
                            .entry(schluessel.into())
                            .or_default()
                            .push((k.seq, privat_von));
                        self.fahrzeuge.insert(
                            schluessel.into(),
                            Fahrzeug {
                                vin: schluessel.into(),
                                name: wort(&neu["name"]),
                                kennzeichen: wort(&neu["kennzeichen"]),
                                modell: wort(&neu["modell"]),
                                privat_von,
                            },
                        );
                    }
                    "person" => {
                        self.personen
                            .insert(schluessel.parse().ok()?, wort(&neu["name"]));
                    }
                    // Von einer neueren Programmversion.
                    _ => {}
                }
            }
            "ZUGANG_GEAENDERT" if v["was"] == "geloescht" => {
                self.personen.remove(&kennung(&v["person"])?);
            }
            "MONAT_ABGESCHLOSSEN" => {
                self.abgeschlossen.insert(
                    k.monat.clone(),
                    Abschluss {
                        zeit: k.zeit,
                        person: kennung(&v["durch"]),
                        seq: k.seq,
                        hash: k.hash.clone(),
                    },
                );
            }
            "SUPERCHARGER_SITZUNG" => {
                self.ladungen.insert(k.id, Ladung::supercharger(k, v)?);
            }
            "LADUNG_HINZUGEFUEGT" => {
                self.ladungen.insert(k.id, Ladung::hinzugefuegt(k, v)?);
            }
            "LADUNG_STORNIERT" => {
                let l = self.ladungen.get_mut(&k.bezug?)?;
                l.storniert = Some(wort(&v["grund"]));
            }
            "EXPORT_ERSTELLT" => {
                self.exporte.insert(v["pdf_sha256"].as_str()?.into());
            }
            // Alles andere ändert an den Fahrten nichts.
            _ => {}
        }
        Some(())
    }
}

fn neue_fahrt(k: &Kopf, vin: &str, art: Art, beginn: Timestamp) -> Fahrt {
    Fahrt {
        id: k.id,
        vin: vin.into(),
        monat: k.monat.clone(),
        art,
        beginn,
        ende: None,
        von: Stand::default(),
        bis: Stand::default(),
        strecke_m: None,
        energie_wh: None,
        navi_ziel: None,
        ohne_parken: false,
        kurzer_halt_nach: None,
        fahrer: None,
        fahrer_quelle: None,
        kategorie_quelle: None,
        angaben: Angaben::default(),
        zweck_seit: None,
        ignoriert: None,
        aenderungen: Vec::new(),
    }
}

/// Übernimmt die vorhandenen Felder. `durch`: Änderung ins Protokoll schreiben.
fn setzen(f: &mut Fahrt, neu: &Map<String, Value>, k: &Kopf, durch: Option<Option<Uuid>>) {
    let vorher = f.angaben.clone();
    let a = &mut f.angaben;
    let mut geaendert = Vec::new();
    if let Some(w) = neu.get("kategorie") {
        let w = w.as_str().and_then(Kategorie::aus_wort);
        let als_wort = |k: Option<Kategorie>| k.map_or("", Kategorie::wort).to_string();
        geaendert.push(("kategorie", als_wort(a.kategorie), als_wort(w)));
        // Auch wer nur bestätigt, was schon dasteht, hat sich entschieden.
        f.kategorie_quelle = Some(Quelle::Eingabe);
        a.kategorie = w;
    }
    for (name, feld) in [
        ("zweck", &mut a.zweck),
        ("kunde", &mut a.kunde),
        ("notiz", &mut a.notiz),
        ("start", &mut a.start),
        ("ziel", &mut a.ziel),
    ] {
        if let Some(w) = neu.get(name) {
            let w = wort(w);
            geaendert.push((name, std::mem::replace(feld, w.clone()), w));
        }
    }
    if vorher.zweck.is_empty() && !a.zweck.is_empty() && f.zweck_seit.is_none() {
        f.zweck_seit = Some(k.zeit);
    }
    if let Some(person) = durch {
        f.aenderungen.extend(
            geaendert
                .into_iter()
                .filter(|(_, alt, neu)| alt != neu)
                .map(|(feld, alt, neu)| Aenderung {
                    zeit: k.zeit,
                    person,
                    feld: feld.into(),
                    alt,
                    neu,
                }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const VIN: &str = "XP7YGTEST00000001";

    struct Bau(Sicht);

    impl Bau {
        fn dazu(&mut self, typ: &str, bezug: Option<Uuid>, um: &str, v: Value) -> Uuid {
            let id = Uuid::new_v4();
            let k = Kopf {
                seq: self.0.seq + 1,
                id,
                monat: um[..7].into(),
                typ: typ.into(),
                zeit: um.parse().unwrap(),
                bezug,
                hash: String::new(),
            };
            self.0.anwenden(&k, &v);
            assert!(self.0.unlesbar.is_empty(), "{typ}");
            id
        }

        fn fahrt(&mut self, von: &str, bis: &str) -> Uuid {
            let id = self.dazu(
                "FAHRT_BEGONNEN",
                None,
                von,
                json!({"vin": VIN, "zeit": von}),
            );
            self.dazu(
                "FAHRT_BEENDET",
                Some(id),
                bis,
                json!({"zeit": bis, "strecke_m": 1000, "ziel": {"name": "Wien"}}),
            );
            id
        }
    }

    fn stamm() -> (Bau, Uuid, Uuid) {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut s = Bau(Sicht::default());
        s.dazu(
            "STAMMFAHRER_GESETZT",
            None,
            "2026-11-01T00:00:00Z",
            json!({"vin": VIN, "person": a, "ab": "2026-11-01T00:00:00Z"}),
        );
        (s, a, b)
    }

    fn anmelden(s: &mut Bau, wer: Uuid, um: &str) {
        s.dazu(
            "FAHRER_ANGEMELDET",
            None,
            um,
            json!({"vin": VIN, "person": wer, "zeit": um}),
        );
    }

    #[test]
    fn anmeldung_gilt_fuer_genau_eine_fahrt() {
        let (mut s, a, b) = stamm();
        anmelden(&mut s, b, "2026-11-02T07:00:00Z");
        let eins = s.fahrt("2026-11-02T07:05:00Z", "2026-11-02T08:00:00Z");
        let zwei = s.fahrt("2026-11-02T09:00:00Z", "2026-11-02T09:30:00Z");
        let f = &s.0.fahrten;
        assert_eq!((f[&eins].fahrer, f[&zwei].fahrer), (Some(b), Some(a)));
        assert!(f[&eins].betrieblich() && f[&eins].offen(), "Zweck fehlt");
        assert_eq!(f[&zwei].angaben.kategorie, Some(Kategorie::Privat));
        assert!(!f[&zwei].offen());
        assert_eq!(f[&eins].angaben.ziel, "Wien");
    }

    #[test]
    fn anmeldung_beim_losfahren_zaehlt() {
        let (mut s, a, b) = stamm();
        anmelden(&mut s, b, "2026-11-02T07:05:59Z");
        let id = s.fahrt("2026-11-02T07:05:00Z", "2026-11-02T08:00:00Z");
        assert_eq!(s.0.fahrten[&id].fahrer, Some(b));
        anmelden(&mut s, b, "2026-11-02T10:01:01Z");
        let id = s.fahrt("2026-11-02T10:00:00Z", "2026-11-02T10:30:00Z");
        assert_eq!(s.0.fahrten[&id].fahrer, Some(a));
    }

    #[test]
    fn vergessene_und_spaetere_anmeldung_zaehlen_nicht() {
        let (mut s, a, b) = stamm();
        anmelden(&mut s, b, "2026-11-02T18:00:00Z");
        // Nachgelieferte Fahrt von vorher verbraucht die Anmeldung nicht.
        let vorher = s.fahrt("2026-11-02T17:00:00Z", "2026-11-02T17:30:00Z");
        assert_eq!(s.0.fahrten[&vorher].fahrer, Some(a));
        let naechster_tag = s.fahrt("2026-11-03T06:30:00Z", "2026-11-03T07:00:00Z");
        assert_eq!(s.0.fahrten[&naechster_tag].fahrer, Some(a));
    }

    #[test]
    fn aenderungen_bleiben_sichtbar() {
        let (mut s, _, b) = stamm();
        let id = s.fahrt("2026-11-02T07:05:00Z", "2026-11-02T08:00:00Z");
        s.dazu(
            "ZWECK_GESETZT",
            Some(id),
            "2026-11-10T08:00:00Z",
            json!({"neu": {"kategorie": "betrieblich", "zweck": "Besuch"}, "durch": b}),
        );
        let f = &s.0.fahrten[&id];
        assert!(f.verspaetet() && !f.offen());
        assert_eq!(f.kategorie_quelle, Some(Quelle::Eingabe));
        assert_eq!(f.aenderungen.len(), 2);
        assert_eq!(f.aenderungen[0].alt, "privat");
        s.dazu(
            "FAHRT_IGNORIERT",
            Some(id),
            "2026-11-11T08:00:00Z",
            json!({"grund": "Rangieren", "durch": b}),
        );
        assert_eq!(s.0.fahrten[&id].ignoriert.as_deref(), Some("Rangieren"));
    }

    #[test]
    fn ohne_stammfahrer_bleibt_die_fahrt_offen() {
        let mut s = Bau(Sicht::default());
        let id = s.fahrt("2026-11-02T07:05:00Z", "2026-11-02T08:00:00Z");
        assert!(s.0.fahrten[&id].offen());
        assert_eq!(s.0.fahrten[&id].fahrer, None);
    }

    #[test]
    fn kaputtes_haelt_nichts_auf() {
        let mut s = Sicht::default();
        let k = Kopf {
            seq: 1,
            id: Uuid::nil(),
            monat: "2026-11".into(),
            typ: "FAHRT_BEGONNEN".into(),
            zeit: Timestamp::UNIX_EPOCH,
            bezug: None,
            hash: String::new(),
        };
        s.anwenden(&k, &json!({}));
        assert_eq!((s.seq, s.unlesbar.len()), (1, 1));
    }

    fn auto(s: &mut Bau, privat_von: Option<Uuid>) {
        s.dazu(
            "STAMMDATEN_GEAENDERT",
            None,
            "2026-11-01T00:00:00Z",
            json!({"tabelle": "fahrzeug", "schluessel": VIN, "neu": {"name": "Hedwig", "privat_von": privat_von}}),
        );
    }

    #[test]
    fn ladekosten_je_fahrzeug() {
        let (mut s, _, b) = stamm();
        auto(&mut s, None);
        let ladung = |cent: i64, waehrung: &str| {
            json!({"vin": VIN, "beginn": "2026-11-03T10:00:00Z", "ort": "Graz", "art": "fremd",
                   "wh": 40_000, "cent": cent, "waehrung": waehrung, "bezahlt": true, "durch": b})
        };
        let um = "2026-11-03T10:00:00Z";
        s.dazu("SUPERCHARGER_SITZUNG", None, um, ladung(2080, "EUR"));
        s.dazu("LADUNG_HINZUGEFUEGT", None, um, ladung(1000, "CHF"));
        let falsch = s.dazu("LADUNG_HINZUGEFUEGT", None, um, ladung(9999, "EUR"));
        s.dazu(
            "LADUNG_STORNIERT",
            Some(falsch),
            um,
            json!({"grund": "doppelt"}),
        );
        for (tag, m, art) in [(4, 15_000, "privat"), (5, 45_000, "betrieblich")] {
            let um = format!("2026-11-0{tag}T08:00:00Z");
            s.dazu(
                "FAHRT_HINZUGEFUEGT",
                None,
                &um,
                json!({"vin": VIN, "beginn": um, "ende": um, "strecke_m": m, "kategorie": art}),
            );
        }
        let l = s.0.ladekosten("2026-11");
        assert_eq!(l.len(), 1);
        let k = &l[0];
        assert_eq!((k.ladungen.len(), k.wh, k.eur_cent), (3, 80_000, 2080));
        assert_eq!(k.andere["CHF"], 1000);
        assert_eq!(k.cent_je_100_km(), Some(3467));
        assert_eq!(k.privat_cent(), Some(520));
        assert!(s.0.ladekosten("2026-12").is_empty());
    }

    #[test]
    fn kilometergeld_nur_fuer_das_eigene_auto() {
        let (mut s, a, b) = stamm();
        let fahrt = |s: &mut Bau, um: &str, wer: Uuid, m: i64, zweck: &str| {
            s.dazu(
                "FAHRT_HINZUGEFUEGT",
                None,
                um,
                json!({"vin": VIN, "beginn": um, "ende": um, "strecke_m": m, "fahrer": wer,
                       "kategorie": "betrieblich", "zweck": zweck}),
            );
        };
        auto(&mut s, None);
        fahrt(&mut s, "2026-10-05T08:00:00Z", a, 29_990_000, "Tour");
        fahrt(&mut s, "2026-11-05T08:00:00Z", a, 25_333, "Besuch");
        fahrt(&mut s, "2026-11-06T08:00:00Z", a, 1_000, "");
        fahrt(&mut s, "2026-11-07T08:00:00Z", b, 7_000, "Besuch");
        assert_eq!(s.0.kilometergeld("2026-11", a), None, "Firmenauto");
        auto(&mut s, Some(a));
        assert_eq!(s.0.kilometergeld("2026-11", b), None, "fremdes Auto");
        let k = s.0.kilometergeld("2026-11", a).unwrap();
        assert_eq!((k.fahrten.len(), k.offen, k.strecke_m), (1, 1, 25_333));
        // Bis zur Jahresgrenze sind noch 10 km frei.
        assert_eq!((k.vorher_m, k.frei_m, k.cent), (29_990_000, 10_000, 500));
        assert_eq!(s.0.kilometergeld("2026-10", a).unwrap().cent, 1_499_500);

        // Nach dem Abschluss ändert ein Verkauf an die Firma nichts mehr.
        s.dazu(
            "MONAT_ABGESCHLOSSEN",
            None,
            "2026-11-30T23:00:00Z",
            json!({}),
        );
        auto(&mut s, None);
        assert_eq!(s.0.kilometergeld("2026-11", a).unwrap().fahrten.len(), 1);
        assert_eq!(s.0.kilometergeld("2026-10", a), None);
        assert_eq!(kilometergeld::satz_cent("2024-12"), 42);
    }
}
