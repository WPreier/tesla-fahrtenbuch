//! Lücken im Kilometerstand (docs/06): Jeder Kilometer eines Fahrzeugs soll zu
//! einer Fahrt gehören. Längere Lücken bucht `fb-fahrt` als eigene Fahrt, hier
//! geht es um den Rest, der sonst nirgends auffiele.

use uuid::Uuid;

use crate::{Fahrt, Sicht};

/// Kleinere Unterschiede sind Rundung.
const AB_M: i64 = 100;

/// Zwischen zwei Fahrten passt der Kilometerstand nicht zusammen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Luecke {
    /// Fahrt davor und danach.
    pub nach: Uuid,
    pub vor: Uuid,
    pub von_m: i64,
    pub bis_m: i64,
    /// Kilometer ohne Fahrt; negativ, wenn der Stand zurückspringt.
    pub fehlt_m: i64,
}

impl Sicht {
    /// Alle Lücken eines Fahrzeugs, nach Zeit. Ausgenommene Fahrten zählen mit:
    /// Gefahren sind sie trotzdem.
    pub fn luecken(&self, vin: &str) -> Vec<Luecke> {
        let mut l: Vec<&Fahrt> = self.fahrten.values().filter(|f| f.vin == vin).collect();
        l.sort_by_key(|f| (f.beginn, f.id));
        let mut aus = Vec::new();
        let mut davor: Option<(Uuid, i64)> = None;
        // Von Hand eingetragene Fahrten ohne Kilometerstand füllen Lücken.
        let mut nachgetragen_m = 0;
        for f in l {
            if let (Some((nach, von_m)), Some(bis_m)) = (davor, f.von.km_stand_m) {
                let fehlt_m = bis_m - von_m - nachgetragen_m;
                if fehlt_m.abs() >= AB_M {
                    aus.push(Luecke {
                        nach,
                        vor: f.id,
                        von_m,
                        bis_m,
                        fehlt_m,
                    });
                }
            }
            match f.bis.km_stand_m {
                Some(stand) => {
                    davor = Some((f.id, stand));
                    nachgetragen_m = 0;
                }
                None => nachgetragen_m += f.strecke_m.unwrap_or_default(),
            }
        }
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Art, Kopf, neue_fahrt};
    use jiff::Timestamp;

    /// Beginn, Kilometerstand vorher und nachher, Strecke.
    type Probe<'a> = (&'a str, Option<(i64, i64)>, i64);

    fn sicht(fahrten: &[Probe<'_>]) -> Sicht {
        let mut s = Sicht::default();
        for (n, (um, stand, strecke)) in fahrten.iter().enumerate() {
            let beginn: Timestamp = um.parse().unwrap();
            let k = Kopf {
                seq: 0,
                id: Uuid::from_u128(n as u128 + 1),
                monat: String::new(),
                typ: String::new(),
                zeit: beginn,
                bezug: None,
                hash: String::new(),
            };
            let mut f = neue_fahrt(&k, "V", Art::Telemetrie, beginn);
            f.von.km_stand_m = stand.map(|x| x.0);
            f.bis.km_stand_m = stand.map(|x| x.1);
            f.strecke_m = Some(*strecke);
            s.fahrten.insert(k.id, f);
        }
        s
    }

    #[test]
    fn unterschiede() {
        let s = sicht(&[
            ("2026-12-01T08:00:00Z", Some((1000, 5000)), 4000),
            ("2026-12-02T08:00:00Z", Some((5099, 9000)), 3901),
            ("2026-12-03T08:00:00Z", Some((9400, 9900)), 500),
            ("2026-12-04T08:00:00Z", Some((9800, 9950)), 150),
        ]);
        let l = s.luecken("V");
        let kurz: Vec<_> = l.iter().map(|x| (x.nach.as_u128(), x.fehlt_m)).collect();
        assert_eq!(kurz, [(2, 400), (3, -100)]);
        assert!(s.luecken("W").is_empty());
    }

    #[test]
    fn nachgetragenes_fuellt_auf() {
        let s = sicht(&[
            ("2026-12-01T08:00:00Z", Some((1000, 5000)), 4000),
            ("2026-12-02T08:00:00Z", None, 3000),
            ("2026-12-03T08:00:00Z", Some((8000, 9000)), 1000),
        ]);
        assert!(s.luecken("V").is_empty());
    }
}
