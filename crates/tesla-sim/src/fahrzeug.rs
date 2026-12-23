//! Zustand eines Fahrzeugs in jeder Sekunde eines Szenarios.

use crate::szenario::{Fahrzeug, Ladeart, Ort, Schritt};

/// Nutzbare Batterie der simulierten Fahrzeuge.
const BATTERIE_WH: i64 = 75_000;
/// Verbrauch beim Fahren.
const WH_JE_KM: i64 = 180;
/// Anteil der Energie, der beim AC-Laden in der Batterie ankommt (Prozent).
const AC_WIRKUNGSGRAD: i64 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gang {
    P,
    D,
}

/// Nummern wie `DetailedChargeStateValue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ladezustand {
    Getrennt = 1,
    Beginnt = 3,
    Laedt = 4,
    Fertig = 5,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zustand {
    pub gang: Gang,
    pub km_stand_m: i64,
    pub ort: Ort,
    pub kmh: i64,
    /// Energie in der Batterie.
    pub batterie_wh: i64,
    /// Seit Auslieferung entnommene Energie.
    pub verbraucht_wh: i64,
    pub ziel: Option<(String, Ort)>,
    pub laden: Ladezustand,
    pub ladeart: Option<Ladeart>,
    pub watt: i64,
    /// Seit Ladebeginn von Säule oder Wallbox geliefert.
    pub geladen_wh: i64,
    /// Davon in der Batterie angekommen.
    pub geladen_batterie_wh: i64,
    pub zuhause: bool,
    pub firma: bool,
}

/// Ein Ladevorgang mit Beginn und Ende in Sekunden ab Szenario-Beginn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ladevorgang {
    pub ab_s: i64,
    pub bis_s: i64,
    pub ladeart: Ladeart,
    pub wh: i64,
    pub ort_name: String,
    pub cent_je_kwh: i64,
}

#[derive(Debug, Clone)]
pub struct Verlauf {
    /// Ein Zustand je Sekunde; der letzte gilt danach weiter.
    pub zustaende: Vec<Zustand>,
    pub ladevorgaenge: Vec<Ladevorgang>,
}

impl Verlauf {
    pub fn bei(&self, sekunde: i64) -> &Zustand {
        let i = usize::try_from(sekunde.max(0)).unwrap_or(usize::MAX);
        &self.zustaende[i.min(self.zustaende.len() - 1)]
    }
}

impl Zustand {
    /// Ladestand in Hundertstel Prozent.
    pub fn ladestand_e2(&self) -> i64 {
        self.batterie_wh * 10_000 / BATTERIE_WH
    }

    /// Reichweite in Metern beim simulierten Verbrauch.
    pub fn reichweite_m(&self) -> i64 {
        self.batterie_wh * 1000 / WH_JE_KM
    }
}

/// Bis rund 100 m gilt als „am Ort“.
fn nahe(a: Ort, b: Option<Ort>) -> bool {
    b.is_some_and(|b| (a.lat_e6 - b.lat_e6).abs() <= 900 && (a.lon_e6 - b.lon_e6).abs() <= 1300)
}

/// Rechnet das Szenario eines Fahrzeugs durch. Gleiche Eingabe, gleiches Ergebnis.
pub fn verlauf(f: &Fahrzeug) -> Verlauf {
    let mut z = Zustand {
        gang: Gang::P,
        km_stand_m: f.km_stand_m,
        ort: f.ort,
        kmh: 0,
        batterie_wh: f.ladestand_e2 * BATTERIE_WH / 10_000,
        verbraucht_wh: f.km_stand_m * WH_JE_KM / 1000,
        ziel: None,
        laden: Ladezustand::Getrennt,
        ladeart: None,
        watt: 0,
        geladen_wh: 0,
        geladen_batterie_wh: 0,
        zuhause: false,
        firma: false,
    };
    let mut zustaende = Vec::new();
    let mut ladevorgaenge = Vec::new();
    let mut merken = |z: &Zustand| {
        let mut z = z.clone();
        z.zuhause = nahe(z.ort, f.zuhause);
        z.firma = nahe(z.ort, f.firma);
        zustaende.push(z);
    };
    let mut beginn = 0i64;
    for schritt in &f.ablauf {
        let dauer = schritt.sekunden();
        let a = z.clone(); // Zustand am Beginn des Schritts
        match schritt {
            Schritt::Parken { .. } => {
                z.laden = Ladezustand::Getrennt;
                z.ladeart = None;
                (0..dauer).for_each(|_| merken(&z));
            }
            Schritt::Fahren {
                nach,
                meter,
                kmh,
                ziel,
            } => {
                z.gang = Gang::D;
                z.laden = Ladezustand::Getrennt;
                z.ladeart = None;
                z.ziel = ziel.clone().map(|n| (n, *nach));
                for s in 0..dauer {
                    // In der ersten Sekunde steht das Fahrzeug noch.
                    z.kmh = if s == 0 { 0 } else { *kmh };
                    fahren(&mut z, &a, *nach, meter * s / dauer, *meter);
                    merken(&z);
                }
                fahren(&mut z, &a, *nach, *meter, *meter);
                z.gang = Gang::P;
                z.kmh = 0;
                z.ziel = None;
            }
            Schritt::Laden {
                ladeart,
                watt,
                wh,
                ort_name,
                cent_je_kwh,
            } => {
                z.ladeart = Some(*ladeart);
                for s in 0..dauer {
                    z.laden = if s == 0 {
                        Ladezustand::Beginnt
                    } else {
                        Ladezustand::Laedt
                    };
                    z.watt = if s == 0 { 0 } else { *watt };
                    laden(&mut z, &a, *ladeart, (watt * s / 3600).min(*wh));
                    merken(&z);
                }
                laden(&mut z, &a, *ladeart, *wh);
                z.laden = Ladezustand::Fertig;
                z.watt = 0;
                ladevorgaenge.push(Ladevorgang {
                    ab_s: beginn,
                    bis_s: beginn + dauer,
                    ladeart: *ladeart,
                    wh: *wh,
                    ort_name: ort_name.clone(),
                    cent_je_kwh: *cent_je_kwh,
                });
            }
        }
        beginn += dauer;
    }
    merken(&z);
    Verlauf {
        zustaende,
        ladevorgaenge,
    }
}

/// Setzt Ort, Kilometerstand und Energie nach `gefahren` von `gesamt` Metern.
fn fahren(z: &mut Zustand, a: &Zustand, nach: Ort, gefahren: i64, gesamt: i64) {
    let anteil = |von: i64, bis: i64| von + (bis - von) * gefahren / gesamt;
    z.ort = Ort {
        lat_e6: anteil(a.ort.lat_e6, nach.lat_e6),
        lon_e6: anteil(a.ort.lon_e6, nach.lon_e6),
    };
    z.km_stand_m = a.km_stand_m + gefahren;
    let wh = gefahren * WH_JE_KM / 1000;
    z.verbraucht_wh = a.verbraucht_wh + wh;
    z.batterie_wh = (a.batterie_wh - wh).max(0);
}

/// Setzt die Ladewerte, nachdem `wh` geliefert wurden.
fn laden(z: &mut Zustand, a: &Zustand, ladeart: Ladeart, wh: i64) {
    z.geladen_wh = wh;
    z.geladen_batterie_wh = match ladeart {
        Ladeart::Wallbox => wh * AC_WIRKUNGSGRAD / 100,
        Ladeart::Supercharger | Ladeart::Fremd => wh,
    };
    z.batterie_wh = (a.batterie_wh + z.geladen_batterie_wh).min(BATTERIE_WH);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::szenario::{Szenario, eingebaute};

    #[test]
    fn km_stand_nie_rueckwaerts_und_genau() {
        for s in eingebaute().unwrap() {
            for f in &s.fahrzeuge {
                let v = verlauf(f);
                assert!(
                    v.zustaende
                        .windows(2)
                        .all(|w| w[0].km_stand_m <= w[1].km_stand_m)
                );
                let meter: i64 = f
                    .ablauf
                    .iter()
                    .map(|s| match s {
                        Schritt::Fahren { meter, .. } => *meter,
                        _ => 0,
                    })
                    .sum();
                let ende = v.zustaende.last().unwrap();
                assert_eq!(ende.km_stand_m, f.km_stand_m + meter, "{}", s.kennung);
                assert_eq!(ende.gang, Gang::P);
                let dauer: i64 = f.ablauf.iter().map(Schritt::sekunden).sum();
                assert_eq!(v.zustaende.len() as i64, dauer + 1);
            }
        }
    }

    #[test]
    fn ladevorgang_liegt_an_der_richtigen_stelle() {
        let s = Szenario::laden("T-LADEN-01").unwrap();
        let v = verlauf(&s.fahrzeuge[0]);
        let l = &v.ladevorgaenge[0];
        assert_eq!(v.bei(l.ab_s).laden, Ladezustand::Beginnt);
        assert_ne!(v.bei(l.ab_s - 1).laden, Ladezustand::Beginnt);
        assert_eq!(v.bei(l.bis_s - 1).laden, Ladezustand::Laedt);
        assert_eq!(v.bei(l.bis_s).geladen_wh, l.wh);
    }
}
