//! Vorschläge für Art, Zweck und Kunde einer Fahrt (docs/06).
//!
//! Ein Vorschlag ändert nichts. Er zählt erst, wenn die Person ihn übernimmt,
//! und das Ereignis nennt dann die Regel. Gelernt wird nur aus Fahrten
//! derselben Person: Sonst verriete ein Vorschlag, wohin andere privat fahren.

use jiff::Timestamp;

use crate::zeit::{frei, wien};
use crate::{Fahrt, Kategorie, Ort, Quelle, Sicht};

/// So nah beieinander gelten zwei Orte als derselbe.
const UMKREIS_M: i64 = 250;
/// Kürzere Kundennamen kämen zufällig in Zielen vor.
const KUNDE_MIN: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regel {
    /// So eingetragen bei einer früheren Fahrt an denselben Ort.
    Frueher,
    /// Das Ziel nennt einen bekannten Kunden.
    Kunde,
    /// Samstag, Sonntag oder Feiertag.
    Frei,
}

impl Regel {
    pub fn wort(self) -> &'static str {
        match self {
            Self::Frueher => "frueher",
            Self::Kunde => "kunde",
            Self::Frei => "frei",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vorschlag {
    pub regel: Regel,
    pub kategorie: Kategorie,
    /// Leer, wenn schon eingetragen oder nicht bekannt.
    pub zweck: String,
    pub kunde: String,
    /// Beginn der früheren Fahrt, auf die sich `Frueher` stützt.
    pub wie: Option<Timestamp>,
}

/// Liegen beide Orte höchstens `UMKREIS_M` auseinander? Gerechnet wird in
/// ganzen Metern auf der Ebene, das reicht für diese Entfernung.
fn nahe(a: Ort, b: Ort) -> bool {
    let meter = |e6: i64| e6 * 111_195 / 1_000_000;
    // Näherung von Bhaskara: cos x° = (32400 - 4x²) / (32400 + x²), hier in Tausendstel Grad.
    let quadrat = (a.lat_e6 / 1000).pow(2);
    let (zaehler, nenner) = (32_400_000_000 - 4 * quadrat, 32_400_000_000 + quadrat);
    let dy = meter(a.lat_e6 - b.lat_e6);
    let dx = meter(a.lon_e6 - b.lon_e6);
    if dy.abs() > UMKREIS_M || dx.abs() > 100 * UMKREIS_M {
        return false;
    }
    let dx = dx * (zaehler / 1000) / (nenner / 1000);
    dx.pow(2) + dy.pow(2) <= UMKREIS_M.pow(2)
}

fn gleich(a: &str, b: &str) -> bool {
    !a.is_empty() && a.to_lowercase() == b.to_lowercase()
}

/// Ein Ende einer Fahrt: Koordinaten, wenn das Fahrzeug sie gemeldet hat, und Name.
type Punkt<'a> = (Option<Ort>, &'a str);

fn derselbe(a: Punkt<'_>, b: Punkt<'_>) -> bool {
    match (a.0, b.0) {
        (Some(x), Some(y)) => nahe(x, y),
        _ => gleich(a.1, b.1),
    }
}

fn von(f: &Fahrt) -> Punkt<'_> {
    (f.von.ort, &f.angaben.start)
}

fn bis(f: &Fahrt) -> Punkt<'_> {
    (f.bis.ort, &f.angaben.ziel)
}

/// Hat ein Mensch die Art dieser Fahrt bestimmt, nicht nur die Grundregel?
fn bestimmt(f: &Fahrt) -> bool {
    f.ignoriert.is_none()
        && match f.kategorie_quelle {
            Some(Quelle::Eingabe) => true,
            Some(Quelle::Checkin) => !f.angaben.zweck.is_empty(),
            Some(Quelle::Stammfahrer) | None => false,
        }
}

/// Passt die frühere Fahrt `g` zu `f`? Ein Arbeitsweg zählt in beide Richtungen,
/// sonst genügt dasselbe Ziel.
fn passt(f: &Fahrt, g: &Fahrt) -> bool {
    if g.angaben.kategorie == Some(Kategorie::Arbeitsweg) {
        (derselbe(von(f), von(g)) && derselbe(bis(f), bis(g)))
            || (derselbe(von(f), bis(g)) && derselbe(bis(f), von(g)))
    } else {
        derselbe(bis(f), bis(g))
    }
}

impl Sicht {
    /// Vorschlag für eine Fahrt, bei der noch etwas fehlt oder bei der nur die
    /// Grundregel „ohne Anmeldung privat“ gegriffen hat. `None`, wenn nichts
    /// vorzuschlagen ist oder der Vorschlag nichts ändern würde.
    pub fn vorschlag(&self, f: &Fahrt) -> Option<Vorschlag> {
        let vermutet = f.kategorie_quelle == Some(Quelle::Stammfahrer);
        if f.fahrer.is_none()
            || f.ende.is_none()
            || f.ignoriert.is_some()
            || !(f.offen() || vermutet)
            || self.abgeschlossen.contains_key(&f.monat)
        {
            return None;
        }
        // Was ein Mensch bestimmt hat, stellt kein Vorschlag in Frage.
        let fest = f.angaben.kategorie.filter(|_| !vermutet);
        let v = self
            .wie_frueher(f, fest)
            .or_else(|| self.ziel_ist_kunde(f, fest))
            .or_else(|| {
                let v = Vorschlag {
                    regel: Regel::Frei,
                    kategorie: Kategorie::Privat,
                    zweck: String::new(),
                    kunde: String::new(),
                    wie: None,
                };
                (f.angaben.kategorie.is_none() && frei(wien(f.beginn).date())).then_some(v)
            })?;
        let neu =
            f.angaben.kategorie != Some(v.kategorie) || !v.zweck.is_empty() || !v.kunde.is_empty();
        neu.then_some(v)
    }

    fn wie_frueher(&self, f: &Fahrt, fest: Option<Kategorie>) -> Option<Vorschlag> {
        let mut l: Vec<(&Fahrt, Kategorie)> = self
            .fahrten
            .values()
            .filter(|g| g.id != f.id && g.fahrer == f.fahrer && bestimmt(g))
            .filter_map(|g| Some((g, g.angaben.kategorie?)))
            .filter(|(_, k)| fest.is_none_or(|x| x == *k))
            .filter(|(g, _)| passt(f, g))
            .collect();
        l.sort_by_key(|(g, _)| (g.beginn.duration_since(f.beginn).abs(), g.id));
        let (g, kategorie) = *l.first()?;
        // Einmal so, einmal anders: Dann weiß es nur die Person selbst.
        if l.get(1).is_some_and(|(_, k)| *k != kategorie) {
            return None;
        }
        // Zu privaten Fahrten steht kein Zweck im Fahrtenbuch.
        let text = |leer: &str, w: &str| {
            if kategorie == Kategorie::Betrieblich && leer.is_empty() {
                w.to_string()
            } else {
                String::new()
            }
        };
        Some(Vorschlag {
            regel: Regel::Frueher,
            kategorie,
            zweck: text(&f.angaben.zweck, &g.angaben.zweck),
            kunde: text(&f.angaben.kunde, &g.angaben.kunde),
            wie: Some(g.beginn),
        })
    }

    fn ziel_ist_kunde(&self, f: &Fahrt, fest: Option<Kategorie>) -> Option<Vorschlag> {
        if fest.is_some_and(|k| k != Kategorie::Betrieblich) || !f.angaben.kunde.is_empty() {
            return None;
        }
        let ziele = [
            f.angaben.ziel.to_lowercase(),
            f.navi_ziel.clone().unwrap_or_default().to_lowercase(),
        ];
        let kunde = self
            .fahrten
            .values()
            .filter(|g| g.betrieblich() && g.ignoriert.is_none())
            .map(|g| g.angaben.kunde.trim())
            .filter(|k| k.chars().count() >= KUNDE_MIN)
            .filter(|k| ziele.iter().any(|z| z.contains(&k.to_lowercase())))
            // Der längste Name ist der genaueste.
            .max_by_key(|k| (k.chars().count(), *k))?;
        Some(Vorschlag {
            regel: Regel::Kunde,
            kategorie: Kategorie::Betrieblich,
            zweck: String::new(),
            kunde: kunde.into(),
            wie: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Art, Kopf, neue_fahrt};
    use uuid::Uuid;

    const FIRMA: Ort = ort(48_208_500, 16_372_500);
    const DAHEIM: Ort = ort(47_350_000, 16_340_000);
    const KUNDE: Ort = ort(48_300_000, 14_290_000);

    const fn ort(lat_e6: i64, lon_e6: i64) -> Ort {
        Ort { lat_e6, lon_e6 }
    }

    struct Bau(Sicht);

    impl Bau {
        /// Eine beendete Fahrt der Person 1 als Stammfahrer.
        fn fahrt(&mut self, um: &str, von: Ort, bis: Ort) -> Uuid {
            let id = Uuid::from_u128(self.0.fahrten.len() as u128 + 1);
            let beginn: Timestamp = um.parse().unwrap();
            let k = Kopf {
                seq: 0,
                id,
                monat: crate::zeit::monat(beginn),
                typ: String::new(),
                zeit: beginn,
                bezug: None,
                hash: String::new(),
            };
            let mut f = neue_fahrt(&k, "V", Art::Telemetrie, beginn);
            f.ende = Some(beginn + jiff::SignedDuration::from_mins(40));
            f.von.ort = Some(von);
            f.bis.ort = Some(bis);
            f.fahrer = Some(Uuid::from_u128(1));
            f.angaben.kategorie = Some(Kategorie::Privat);
            f.kategorie_quelle = Some(Quelle::Stammfahrer);
            self.0.fahrten.insert(id, f);
            id
        }

        fn art(&mut self, id: Uuid, k: Kategorie, zweck: &str) {
            let f = self.0.fahrten.get_mut(&id).unwrap();
            f.angaben.kategorie = Some(k);
            f.angaben.zweck = zweck.into();
            f.kategorie_quelle = Some(Quelle::Eingabe);
        }

        fn vorschlag(&self, id: Uuid) -> Option<Vorschlag> {
            self.0.vorschlag(&self.0.fahrten[&id])
        }
    }

    #[test]
    fn umkreis() {
        // 0,002 Grad Breite sind 222 m, dieselbe Zahl in der Länge in Wien 148 m.
        assert!(nahe(FIRMA, ort(48_210_500, 16_372_500)));
        assert!(!nahe(FIRMA, ort(48_211_000, 16_372_500)));
        assert!(nahe(FIRMA, ort(48_208_500, 16_375_800)));
        assert!(!nahe(FIRMA, ort(48_208_500, 16_376_000)));
        assert!(!nahe(FIRMA, ort(-90_000_000, 180_000_000)));
    }

    #[test]
    fn wie_beim_letzten_mal() {
        let mut b = Bau(Sicht::default());
        let eins = b.fahrt("2026-12-01T08:00:00Z", FIRMA, KUNDE);
        let zwei = b.fahrt("2026-12-08T08:00:00Z", DAHEIM, ort(48_300_900, 14_290_500));
        assert_eq!(b.vorschlag(zwei), None, "noch nichts bekannt");
        b.art(eins, Kategorie::Betrieblich, "Wartung");
        let v = b.vorschlag(zwei).unwrap();
        assert_eq!(
            (v.regel, v.kategorie),
            (Regel::Frueher, Kategorie::Betrieblich)
        );
        assert_eq!(v.zweck, "Wartung");
        assert_eq!(v.wie, Some("2026-12-01T08:00:00Z".parse().unwrap()));
        // Bestätigt die Person „privat“, ist Ruhe.
        b.art(zwei, Kategorie::Privat, "");
        assert_eq!(b.vorschlag(zwei), None);
        // Jetzt gibt es zweierlei Erfahrung mit diesem Ziel.
        let drei = b.fahrt("2026-12-09T08:00:00Z", FIRMA, KUNDE);
        assert_eq!(b.vorschlag(drei), None);
    }

    #[test]
    fn arbeitsweg_in_beide_richtungen() {
        let mut b = Bau(Sicht::default());
        let hin = b.fahrt("2026-12-01T06:00:00Z", DAHEIM, FIRMA);
        b.art(hin, Kategorie::Arbeitsweg, "");
        let her = b.fahrt("2026-12-01T16:00:00Z", FIRMA, DAHEIM);
        assert_eq!(b.vorschlag(her).unwrap().kategorie, Kategorie::Arbeitsweg);
        // Vom Kunden in die Firma ist kein Arbeitsweg.
        let andere = b.fahrt("2026-12-02T09:00:00Z", KUNDE, FIRMA);
        assert_eq!(b.vorschlag(andere), None);
    }

    #[test]
    fn nur_eigene_erfahrung() {
        let mut b = Bau(Sicht::default());
        let eins = b.fahrt("2026-12-01T08:00:00Z", FIRMA, KUNDE);
        b.art(eins, Kategorie::Privat, "");
        b.0.fahrten.get_mut(&eins).unwrap().fahrer = Some(Uuid::from_u128(2));
        let zwei = b.fahrt("2026-12-02T08:00:00Z", FIRMA, KUNDE);
        b.0.fahrten.get_mut(&zwei).unwrap().angaben.kategorie = None;
        assert_eq!(b.vorschlag(zwei), None);
    }

    #[test]
    fn kunde_im_ziel_und_freier_tag() {
        let mut b = Bau(Sicht::default());
        let eins = b.fahrt("2026-12-01T08:00:00Z", FIRMA, KUNDE);
        b.art(eins, Kategorie::Betrieblich, "Besuch");
        b.0.fahrten.get_mut(&eins).unwrap().angaben.kunde = "Muster GmbH".into();
        let zwei = b.fahrt("2026-12-09T08:00:00Z", FIRMA, DAHEIM);
        b.0.fahrten.get_mut(&zwei).unwrap().navi_ziel = Some("Lager MUSTER GmbH Graz".into());
        let v = b.vorschlag(zwei).unwrap();
        assert_eq!((v.regel, &*v.kunde), (Regel::Kunde, "Muster GmbH"));

        // Freier Tag zählt nur, solange die Art offen ist. Der 8. Dezember ist Feiertag.
        let drei = b.fahrt("2026-12-08T08:00:00Z", FIRMA, DAHEIM);
        assert_eq!(b.vorschlag(drei), None);
        b.0.fahrten.get_mut(&drei).unwrap().angaben.kategorie = None;
        assert_eq!(b.vorschlag(drei).unwrap().regel, Regel::Frei);
    }

    #[test]
    fn anmeldung_bleibt_betrieblich() {
        let mut b = Bau(Sicht::default());
        let eins = b.fahrt("2026-12-01T08:00:00Z", FIRMA, KUNDE);
        b.art(eins, Kategorie::Privat, "");
        let zwei = b.fahrt("2026-12-02T08:00:00Z", FIRMA, KUNDE);
        let f = b.0.fahrten.get_mut(&zwei).unwrap();
        f.kategorie_quelle = Some(Quelle::Checkin);
        f.angaben.kategorie = Some(Kategorie::Betrieblich);
        assert_eq!(b.vorschlag(zwei), None);
    }
}
