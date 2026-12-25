//! Kilometergeld für dienstliche Fahrten mit dem eigenen Auto (docs/12).
//!
//! Für Fahrzeuge des Unternehmens gibt es keines: Es ersetzt die Kosten, die
//! jemand mit dem privaten Auto selbst trägt.

use uuid::Uuid;

use crate::{Fahrt, Sicht};

/// Kilometer im Kalenderjahr, bis zu denen es steuerfrei ist.
pub const GRENZE_M: i64 = 30_000_000;

/// Amtliche Sätze für Pkw in Cent je Kilometer, neueste zuerst: ab welchem
/// Monat. Quelle: wko.at und oeamtc.at, abgerufen am 25.12.2026.
const SAETZE: [(&str, i64); 2] = [("2025-01", 50), ("2011-01", 42)];

pub fn satz_cent(monat: &str) -> i64 {
    let satz = SAETZE.iter().find(|(ab, _)| monat >= *ab);
    satz.map_or(0, |(_, cent)| *cent)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kilometergeld<'a> {
    pub person: Uuid,
    /// Dienstliche Fahrten des Monats mit dem eigenen Auto, vollständig ausgefüllt.
    pub fahrten: Vec<&'a Fahrt>,
    /// Fahrten mit dem eigenen Auto, denen noch Angaben fehlen; sie zählen nicht.
    pub offen: usize,
    pub strecke_m: i64,
    /// Im selben Jahr schon vor diesem Monat abgerechnet.
    pub vorher_m: i64,
    /// Teil von `strecke_m` innerhalb der Jahresgrenze.
    pub frei_m: i64,
    pub satz_cent: i64,
    pub cent: i64,
}

impl Sicht {
    /// Wem das Fahrzeug in diesem Monat privat gehört. In abgeschlossenen
    /// Monaten zählt, was beim Abschluss eingetragen war.
    pub fn privat_von(&self, vin: &str, monat: &str) -> Option<Uuid> {
        let bis = self.abgeschlossen.get(monat).map_or(u64::MAX, |a| a.seq);
        self.halter
            .get(vin)?
            .iter()
            .rfind(|(seq, _)| *seq <= bis)?
            .1
    }

    fn eigene(&self, monat: &str, person: Uuid) -> Vec<&Fahrt> {
        let mut l = self.monat(monat);
        l.retain(|f| {
            f.fahrer == Some(person)
                && f.ignoriert.is_none()
                && self.privat_von(&f.vin, monat) == Some(person)
        });
        l
    }

    /// `None`, wenn die Person in diesem Monat nicht mit dem eigenen Auto fuhr.
    pub fn kilometergeld(&self, monat: &str, person: Uuid) -> Option<Kilometergeld<'_>> {
        let zaehlt = |f: &&Fahrt| f.betrieblich() && f.ende.is_some() && !f.offen();
        let meter = |l: &[&Fahrt]| l.iter().filter_map(|f| f.strecke_m).sum::<i64>();
        let mut fahrten = self.eigene(monat, person);
        if fahrten.is_empty() {
            return None;
        }
        let offen = fahrten.iter().filter(|f| f.offen()).count();
        fahrten.retain(zaehlt);
        let strecke_m = meter(&fahrten);
        let jahr = monat.get(..4)?;
        let vorher_m: i64 = (1..=12)
            .map(|m| format!("{jahr}-{m:02}"))
            .take_while(|m| m != monat)
            .map(|m| {
                let mut l = self.eigene(&m, person);
                l.retain(zaehlt);
                meter(&l)
            })
            .sum();
        let frei_m = strecke_m.min((GRENZE_M - vorher_m).max(0));
        let satz_cent = satz_cent(monat);
        Some(Kilometergeld {
            person,
            fahrten,
            offen,
            strecke_m,
            vorher_m,
            frei_m,
            satz_cent,
            cent: (frei_m * satz_cent + 500) / 1000,
        })
    }
}
