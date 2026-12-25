//! Inhalt des Fahrtenbuchs für einen Monat und ein Fahrzeug oder eine Person.

use std::collections::BTreeMap;

use fb_sicht::zeit::wien;
use fb_sicht::{Art, Fahrt, Kategorie, Ort, Sicht, Stand};
use jiff::Timestamp;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auswahl {
    /// Alle Fahrten eines Fahrzeugs, egal wer fährt.
    Fahrzeug(String),
    /// Alle Fahrten einer Person, egal womit.
    Person(Uuid),
}

/// Eine Fahrt, so wie sie im Export steht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zeile {
    /// Laufende Nummer im Export; das Änderungsprotokoll verweist darauf.
    pub nr: usize,
    /// Kennung der Fahrt im Journal.
    pub id: Uuid,
    pub beginn: Timestamp,
    pub ende: Timestamp,
    pub fahrzeug: String,
    pub kennzeichen: String,
    pub fahrer: String,
    pub start: String,
    pub ziel: String,
    pub km_beginn_m: Option<i64>,
    pub km_ende_m: Option<i64>,
    pub strecke_m: i64,
    pub kategorie: Option<Kategorie>,
    pub zweck: String,
    pub kunde: String,
    pub hinweise: Vec<String>,
    /// Ausgenommene Fahrten stehen im Buch, zählen aber nicht.
    pub zaehlt: bool,
}

/// Eine nachträgliche Änderung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aenderung {
    pub nr: usize,
    pub zeit: Timestamp,
    pub person: String,
    pub feld: String,
    pub alt: String,
    pub neu: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summen {
    pub gesamt_m: i64,
    pub betrieblich_m: i64,
    pub privat_m: i64,
    pub arbeitsweg_m: i64,
    /// Noch ohne Art der Fahrt.
    pub offen_m: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buch {
    pub monat: String,
    /// Bezeichnung und Wert für den Kopf, etwa „Fahrzeug“ und „Hedwig“.
    pub kopf: Vec<(String, String)>,
    kurzname: String,
    pub zeilen: Vec<Zeile>,
    pub summen: Summen,
    pub aenderungen: Vec<Aenderung>,
    /// Fahrten, denen noch Angaben fehlen.
    pub offen: usize,
    /// Fahrten, die beim Erzeugen noch liefen und deshalb fehlen.
    pub laufend: usize,
    /// Zeitpunkt des Monatsabschlusses; ohne ihn ist der Export vorläufig.
    pub abgeschlossen: Option<Timestamp>,
    /// Letztes berücksichtigtes Ereignis im Journal und sein Hash.
    pub stand_seq: u64,
    pub stand_hash: String,
    /// Bei abgeschlossenen Monaten der Zeitpunkt des Abschlusses.
    pub erstellt: Timestamp,
}

const MONATE: [&str; 12] = [
    "Jänner",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// `2026-12` als „Dezember 2026“.
pub fn monatsname(m: &str) -> String {
    let name = m
        .get(5..)
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| MONATE.get(n.wrapping_sub(1)));
    match (name, m.get(..4)) {
        (Some(n), Some(jahr)) => format!("{n} {jahr}"),
        _ => m.into(),
    }
}

pub fn kategorie(k: Option<Kategorie>) -> &'static str {
    match k {
        Some(Kategorie::Betrieblich) => "betrieblich",
        Some(Kategorie::Privat) => "privat",
        Some(Kategorie::Arbeitsweg) => "Arbeitsweg",
        None => "offen",
    }
}

fn koordinaten(o: Ort) -> String {
    // Vier Stellen sind rund zehn Meter.
    let grad = |e6: i64| {
        let v = if e6 < 0 { "-" } else { "" };
        let e4 = (e6.abs() + 50) / 100;
        format!("{v}{}.{:04}", e4 / 10_000, e4 % 10_000)
    };
    format!("{}, {}", grad(o.lat_e6), grad(o.lon_e6))
}

pub(crate) fn ort(name: &str, s: &Stand) -> String {
    if name.is_empty() {
        s.ort.map(koordinaten).unwrap_or_default()
    } else {
        name.into()
    }
}

/// Privatfahrten stehen mit Zeit, Kilometern und Fahrer im Export, ohne Ort
/// und Text (docs/06). Im Journal bleibt alles erhalten.
fn privat(f: &Fahrt) -> bool {
    f.angaben.kategorie == Some(Kategorie::Privat)
}

/// Ein leeres Feld zum ersten Mal ausfüllen ist noch keine Korrektur.
fn ist_korrektur(a: &fb_sicht::Aenderung) -> bool {
    !a.alt.is_empty() || matches!(a.feld.as_str(), "fahrer" | "kategorie" | "ignoriert")
}

fn hinweise(f: &Fahrt) -> Vec<String> {
    let mut l = Vec::new();
    let mut wenn = |b: bool, t: &str| {
        if b {
            l.push(t.to_string());
        }
    };
    wenn(f.art == Art::Luecke, "ohne Aufzeichnung");
    wenn(f.art == Art::Manuell, "von Hand eingetragen");
    wenn(f.ohne_parken, "Ende geschätzt");
    wenn(f.offen(), "Angaben fehlen");
    wenn(f.verspaetet(), "verspätet ergänzt");
    wenn(f.aenderungen.iter().any(ist_korrektur), "geändert");
    if let Some(g) = &f.ignoriert {
        l.push(if privat(f) {
            "ausgenommen".into()
        } else {
            format!("ausgenommen: {g}")
        });
    }
    l
}

fn luecke(fehlt_m: i64) -> String {
    if fehlt_m > 0 {
        format!("davor {} km ohne Fahrt", km(fehlt_m, 1))
    } else {
        format!("Kilometerstand davor um {} km höher", km(-fehlt_m, 1))
    }
}

impl Buch {
    /// `None`, wenn es das Fahrzeug oder die Person nicht gibt.
    pub fn neu(s: &Sicht, monat: &str, wahl: &Auswahl, jetzt: Timestamp) -> Option<Self> {
        let (kopf, kurzname) = match wahl {
            Auswahl::Fahrzeug(vin) => {
                let f = s.fahrzeuge.get(vin)?;
                let mut k = vec![("Fahrzeug", f.name.clone())];
                k.push(("Kennzeichen", f.kennzeichen.clone()));
                k.push(("Modell", f.modell.clone()));
                k.push(("Fahrgestellnummer", vin.clone()));
                (k, f.name.clone())
            }
            Auswahl::Person(p) => {
                let n = s.personen.get(p)?.clone();
                (vec![("Fahrer", n.clone())], n)
            }
        };
        let name = |p: Option<Uuid>| {
            p.and_then(|p| s.personen.get(&p).cloned())
                .unwrap_or_default()
        };
        let mut b = Self {
            monat: monat.into(),
            kopf: kopf
                .into_iter()
                .filter(|(_, w)| !w.is_empty())
                .map(|(k, w)| (k.into(), w))
                .collect(),
            kurzname,
            zeilen: Vec::new(),
            summen: Summen::default(),
            aenderungen: Vec::new(),
            offen: 0,
            laufend: 0,
            abgeschlossen: None,
            stand_seq: s.seq,
            stand_hash: s.hash.clone(),
            erstellt: jetzt,
        };
        if let Some(a) = s.abgeschlossen.get(monat) {
            b.abgeschlossen = Some(a.zeit);
            b.erstellt = a.zeit;
            b.stand_seq = a.seq;
            b.stand_hash.clone_from(&a.hash);
        }
        // Nur je Fahrzeug: Eine Person fährt nicht jeden Kilometer eines Fahrzeugs.
        let luecken: BTreeMap<Uuid, i64> = match wahl {
            Auswahl::Fahrzeug(vin) => s.luecken(vin).iter().map(|l| (l.vor, l.fehlt_m)).collect(),
            Auswahl::Person(_) => BTreeMap::new(),
        };
        for f in s.monat(monat) {
            let dabei = match wahl {
                Auswahl::Fahrzeug(vin) => f.vin == *vin,
                Auswahl::Person(p) => f.fahrer == Some(*p),
            };
            if !dabei {
                continue;
            }
            let Some(ende) = f.ende else {
                b.laufend += 1;
                continue;
            };
            let nr = b.zeilen.len() + 1;
            let zaehlt = f.ignoriert.is_none();
            let strecke_m = f.strecke_m.unwrap_or_default();
            if zaehlt {
                b.summen.gesamt_m += strecke_m;
                *match f.angaben.kategorie {
                    Some(Kategorie::Betrieblich) => &mut b.summen.betrieblich_m,
                    Some(Kategorie::Privat) => &mut b.summen.privat_m,
                    Some(Kategorie::Arbeitsweg) => &mut b.summen.arbeitsweg_m,
                    None => &mut b.summen.offen_m,
                } += strecke_m;
            }
            b.offen += usize::from(f.offen());
            let zeigen = |t: String| if privat(f) { String::new() } else { t };
            let auto = s.fahrzeuge.get(&f.vin);
            b.zeilen.push(Zeile {
                nr,
                id: f.id,
                beginn: f.beginn,
                ende,
                fahrzeug: auto.map_or_else(|| f.vin.clone(), |a| a.name.clone()),
                kennzeichen: auto.map(|a| a.kennzeichen.clone()).unwrap_or_default(),
                fahrer: name(f.fahrer),
                start: zeigen(ort(&f.angaben.start, &f.von)),
                ziel: zeigen(ort(&f.angaben.ziel, &f.bis)),
                km_beginn_m: f.von.km_stand_m,
                km_ende_m: f.bis.km_stand_m,
                strecke_m,
                kategorie: f.angaben.kategorie,
                zweck: zeigen(f.angaben.zweck.clone()),
                kunde: zeigen(f.angaben.kunde.clone()),
                hinweise: hinweise(f)
                    .into_iter()
                    .chain(luecken.get(&f.id).map(|m| luecke(*m)))
                    .collect(),
                zaehlt,
            });
            for a in f.aenderungen.iter().filter(|a| ist_korrektur(a)) {
                // Wer fuhr und welche Art es war, steht ohnehin in der Zeile.
                let offen = !privat(f) || matches!(a.feld.as_str(), "fahrer" | "kategorie");
                let wert = |w: &str| {
                    if !offen {
                        return "(privat)".to_string();
                    }
                    match (a.feld.as_str(), w) {
                        ("kategorie", w) => kategorie(Kategorie::aus_wort(w)).into(),
                        (_, w) => w.to_string(),
                    }
                };
                b.aenderungen.push(Aenderung {
                    nr,
                    zeit: a.zeit,
                    person: a.person.map_or_else(|| "Dienst".into(), |p| name(Some(p))),
                    feld: feldname(&a.feld).into(),
                    alt: wert(&a.alt),
                    neu: wert(&a.neu),
                });
            }
        }
        Some(b)
    }

    /// Etwa `fahrtenbuch-2026-12-hedwig` oder mit `-vorlaeufig` am Ende.
    pub fn dateiname(&self) -> String {
        let n = kurz(&self.kurzname);
        let trenner = if n.is_empty() { "" } else { "-" };
        let ende = if self.abgeschlossen.is_some() {
            ""
        } else {
            "-vorlaeufig"
        };
        format!("fahrtenbuch-{}{trenner}{n}{ende}", self.monat)
    }
}

/// Name als Teil eines Dateinamens.
pub(crate) fn kurz(name: &str) -> String {
    let mut n = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            'ä' => n.push_str("ae"),
            'ö' => n.push_str("oe"),
            'ü' => n.push_str("ue"),
            'ß' => n.push_str("ss"),
            c if c.is_ascii_alphanumeric() => n.push(c),
            _ if !n.is_empty() && !n.ends_with('-') => n.push('-'),
            _ => {}
        }
    }
    n.trim_end_matches('-').into()
}

fn feldname(f: &str) -> &str {
    match f {
        "kategorie" => "Art der Fahrt",
        "zweck" => "Zweck",
        "kunde" => "Kunde",
        "notiz" => "Notiz",
        "start" => "Start",
        "ziel" => "Ziel",
        "fahrer" => "Fahrer",
        "ignoriert" => "Ausgenommen",
        f => f,
    }
}

/// Meter als Kilometer mit Komma: `stellen` 1 rundet, 3 ist genau.
pub fn km(m: i64, stellen: u32) -> String {
    let teiler = 10_i64.pow(3 - stellen.min(3));
    let w = (m + teiler / 2).div_euclid(teiler);
    let basis = 10_i64.pow(stellen.min(3));
    let ganz = (w / basis).to_string();
    let mut mit_punkt = String::new();
    for (i, c) in ganz.chars().enumerate() {
        if stellen < 3 && i > 0 && (ganz.len() - i).is_multiple_of(3) {
            mit_punkt.push('.');
        }
        mit_punkt.push(c);
    }
    if stellen == 0 {
        return mit_punkt;
    }
    format!("{mit_punkt},{:0b$}", w % basis, b = stellen as usize)
}

/// Anteil in Prozent mit einer Stelle.
pub fn anteil(teil: i64, ganzes: i64) -> String {
    if ganzes <= 0 {
        return "–".into();
    }
    let p = (teil * 1000 + ganzes / 2) / ganzes;
    format!("{},{} %", p / 10, p % 10)
}

pub fn tag(t: Timestamp) -> String {
    wien(t).strftime("%d.%m.%Y").to_string()
}

pub fn uhr(t: Timestamp) -> String {
    wien(t).strftime("%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen() {
        assert_eq!(km(107_107_049, 1), "107.107,0");
        assert_eq!(km(107_107_050, 1), "107.107,1");
        assert_eq!(km(949, 0), "1");
        assert_eq!(km(1_234_005, 3), "1234,005");
        assert_eq!(km(0, 1), "0,0");
        assert_eq!(anteil(1, 3), "33,3 %");
        assert_eq!(anteil(0, 0), "–");
        assert_eq!(monatsname("2027-01"), "Jänner 2027");
        let o = |lat_e6, lon_e6| koordinaten(Ort { lat_e6, lon_e6 });
        assert_eq!(o(47_433_333, -16_050), "47.4333, -0.0161");
    }
}
