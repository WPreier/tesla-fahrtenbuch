//! CSV nach österreichischer Gewohnheit: UTF-8 mit BOM, Strichpunkt,
//! Dezimalkomma. Die Kilometer stehen auf den Meter genau.

use fb_sicht::zeit::wien;
use jiff::Timestamp;

use crate::buch::{Buch, kategorie, km};

const KOPF: [&str; 18] = [
    "Nr",
    "Beginn",
    "Ende",
    "Fahrzeug",
    "Kennzeichen",
    "Fahrer",
    "Start",
    "Ziel",
    "Kilometerstand Beginn",
    "Kilometerstand Ende",
    "Kilometer",
    "Art der Fahrt",
    "Zweck",
    "Kunde",
    "Hinweise",
    "Zählt",
    "Kennung",
    "Format",
];

fn feld(w: &str) -> String {
    // Excel führt Zellen aus, die so beginnen; ein Zweck darf keine Formel sein.
    let w = if w.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{w}")
    } else {
        w.to_string()
    };
    if w.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", w.replace('"', "\"\""))
    } else {
        w
    }
}

/// Eine Tabelle im Entstehen.
pub(crate) struct Tabelle(String);

impl Tabelle {
    pub(crate) fn neu(kopf: &[&str]) -> Self {
        let mut t = Self(String::from("\u{feff}"));
        t.zeile(&kopf.iter().map(ToString::to_string).collect::<Vec<_>>());
        t
    }

    pub(crate) fn zeile(&mut self, l: &[String]) {
        let l: Vec<String> = l.iter().map(|w| feld(w)).collect();
        self.0.push_str(&l.join(";"));
        self.0.push_str("\r\n");
    }

    pub(crate) fn fertig(self) -> Vec<u8> {
        self.0.into_bytes()
    }
}

pub(crate) fn zeit(t: Timestamp) -> String {
    wien(t).strftime("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn schreiben(b: &Buch) -> Vec<u8> {
    let mut aus = Tabelle::neu(&KOPF);
    let genau = |m: Option<i64>| m.map(|m| km(m, 3)).unwrap_or_default();
    for z in &b.zeilen {
        aus.zeile(&[
            z.nr.to_string(),
            zeit(z.beginn),
            zeit(z.ende),
            z.fahrzeug.clone(),
            z.kennzeichen.clone(),
            z.fahrer.clone(),
            z.start.clone(),
            z.ziel.clone(),
            genau(z.km_beginn_m),
            genau(z.km_ende_m),
            genau(Some(z.strecke_m)),
            kategorie(z.kategorie).into(),
            z.zweck.clone(),
            z.kunde.clone(),
            z.hinweise.join(", "),
            if z.zaehlt { "ja" } else { "nein" }.into(),
            z.id.to_string(),
            crate::FORMAT.into(),
        ]);
    }
    aus.fertig()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn felder() {
        assert_eq!(feld("a;\"b\""), "\"a;\"\"b\"\"\"");
        assert_eq!(feld("=1+1"), "'=1+1");
        assert_eq!(feld("Wien"), "Wien");
    }
}
