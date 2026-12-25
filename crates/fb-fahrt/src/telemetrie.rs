//! Liest die Nachrichten von `fleet-telemetry` (`protos/vehicle_data.proto`).
//!
//! Die Daten kommen von außen und gelten als unzuverlässig: Unlesbares wird
//! abgelehnt, unmögliche Werte werden wie „nicht gesendet“ behandelt.

use jiff::Timestamp;
use prost::Message;
use prost::encoding::{DecodeContext, decode_key, skip_field};
use serde::{Deserialize, Serialize};

/// Ort in Millionstel Grad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ort {
    pub lat_e6: i64,
    pub lon_e6: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gang {
    P,
    R,
    N,
    D,
}

/// Was eine Nachricht enthält. `None` = in dieser Nachricht nicht gesendet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Werte {
    pub gang: Option<Gang>,
    pub km_stand_m: Option<i64>,
    pub ort: Option<Ort>,
    /// Hundertstel Prozent.
    pub ladestand_e2: Option<i64>,
    /// Seit Auslieferung entnommene Energie.
    pub energie_wh: Option<i64>,
    /// `Some(None)` = keine Navigation aktiv.
    pub ziel_name: Option<Option<String>>,
    pub ziel_ort: Option<Option<Ort>>,
}

impl Werte {
    /// Alle Grundwerte auf einmal sendet das Fahrzeug nur nach einem Neustart.
    pub fn vollstaendig(&self) -> bool {
        self.gang.is_some()
            && self.km_stand_m.is_some()
            && self.ladestand_e2.is_some()
            && self.energie_wh.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meldung {
    pub vin: String,
    /// Zeitpunkt der Messung im Fahrzeug.
    pub zeit: Timestamp,
    pub werte: Werte,
}

#[derive(Clone, PartialEq, Message)]
struct Payload {
    #[prost(message, repeated, tag = "1")]
    data: Vec<Datum>,
    #[prost(message, optional, tag = "2")]
    created_at: Option<Zeitpunkt>,
    #[prost(string, tag = "3")]
    vin: String,
}

#[derive(Clone, Copy, PartialEq, Message)]
struct Zeitpunkt {
    #[prost(int64, tag = "1")]
    seconds: i64,
    #[prost(int32, tag = "2")]
    nanos: i32,
}

#[derive(Clone, PartialEq, Message)]
struct Datum {
    #[prost(int32, tag = "1")]
    key: i32,
    #[prost(message, optional, tag = "2")]
    value: Option<Value>,
}

#[derive(Clone, PartialEq, Message)]
struct Value {
    #[prost(oneof = "Wert", tags = "1, 2, 3, 4, 5, 7, 9, 10")]
    value: Option<Wert>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
enum Wert {
    #[prost(string, tag = "1")]
    Text(String),
    #[prost(int32, tag = "2")]
    Ganz(i32),
    #[prost(int64, tag = "3")]
    Lang(i64),
    #[prost(float, tag = "4")]
    Kurz(f32),
    #[prost(double, tag = "5")]
    Zahl(f64),
    #[prost(message, tag = "7")]
    Ort(LocationValue),
    #[prost(int32, tag = "9")]
    Gang(i32),
    #[prost(bool, tag = "10")]
    Ungueltig(bool),
}

#[derive(Clone, Copy, PartialEq, Message)]
struct LocationValue {
    #[prost(double, tag = "1")]
    latitude: f64,
    #[prost(double, tag = "2")]
    longitude: f64,
}

/// Längster Name eines Navigationsziels in Zeichen.
const MAX_ZIEL: usize = 200;

/// Liest eine Nachricht. `None`, wenn sie unlesbar ist oder die Zeit fehlt.
pub fn lesen(protobuf: &[u8]) -> Option<Meldung> {
    let p = Payload::decode(protobuf).ok()?;
    let z = p.created_at?;
    let zeit = Timestamp::new(z.seconds, z.nanos).ok()?;
    let mut w = Werte::default();
    for d in p.data {
        let Some(wert) = d.value.and_then(|v| v.value) else {
            continue;
        };
        // Nummern aus `enum Field`, siehe tesla/telemetrie-felder.md.
        match d.key {
            10 => {
                w.gang = match wert {
                    Wert::Gang(2) => Some(Gang::P),
                    Wert::Gang(3) => Some(Gang::R),
                    Wert::Gang(4) => Some(Gang::N),
                    Wert::Gang(5) => Some(Gang::D),
                    // „kein Gang“ (Fahrzeug schläft) ist weder Beginn noch Ende.
                    _ => None,
                }
            }
            // Meilen → Meter; bis 10 Millionen km.
            5 => w.km_stand_m = zahl(&wert, 1_609.344, 10_000_000_000),
            8 => w.ladestand_e2 = zahl(&wert, 100.0, 10_000),
            // kWh → Wh
            102 => w.energie_wh = zahl(&wert, 1_000.0, 10_000_000_000),
            21 => w.ort = ort(&wert),
            163 => {
                w.ziel_name = match wert {
                    Wert::Text(t) => {
                        let t: String = t
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(MAX_ZIEL)
                            .collect();
                        Some(Some(t).filter(|t| !t.trim().is_empty()))
                    }
                    Wert::Ungueltig(_) => Some(None),
                    _ => None,
                }
            }
            112 => {
                w.ziel_ort = match wert {
                    Wert::Ungueltig(_) => Some(None),
                    w => ort(&w).map(Some),
                }
            }
            _ => {}
        }
    }
    Some(Meldung {
        vin: p.vin,
        zeit,
        werte: w,
    })
}

/// Die Nachricht ohne den Vermerk `is_resend` (Feld 4). Sendet das Fahrzeug
/// eine unbestätigte Nachricht noch einmal, unterscheidet sie sich nur darin.
pub fn ohne_wiederholung(protobuf: &[u8]) -> Vec<u8> {
    let mut rest = protobuf;
    let mut aus = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let vorher = rest;
        let Ok((feld, art)) = decode_key(&mut rest) else {
            aus.extend(vorher);
            break;
        };
        if skip_field(art, feld, &mut rest, DecodeContext::default()).is_err() {
            aus.extend(vorher);
            break;
        }
        if feld != 4 {
            aus.extend(&vorher[..vorher.len() - rest.len()]);
        }
    }
    aus
}

/// Rechnet `wert · faktor` auf ganze Zahlen von 0 bis `max` um.
#[allow(
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]
fn zahl(wert: &Wert, faktor: f64, max: i64) -> Option<i64> {
    let z = match wert {
        Wert::Zahl(z) => *z,
        Wert::Kurz(z) => f64::from(*z),
        Wert::Ganz(z) => f64::from(*z),
        Wert::Lang(z) => *z as f64,
        _ => return None,
    };
    let z = (z * faktor).round();
    // NaN und Unendlich fallen hier durch.
    (z >= 0.0 && z <= max as f64).then_some(z as i64)
}

#[allow(clippy::float_arithmetic, clippy::cast_possible_truncation)]
fn ort(wert: &Wert) -> Option<Ort> {
    let Wert::Ort(o) = wert else { return None };
    let gut = |w: f64, grenze: f64| w.is_finite() && w.abs() <= grenze;
    // 0/0 liegt im Atlantik und heißt „kein GPS“.
    let null = o.latitude == 0.0 && o.longitude == 0.0;
    (gut(o.latitude, 90.0) && gut(o.longitude, 180.0) && !null).then(|| Ort {
        lat_e6: (o.latitude * 1e6).round() as i64,
        lon_e6: (o.longitude * 1e6).round() as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nachricht(key: i32, w: Wert) -> Vec<u8> {
        Payload {
            data: vec![Datum {
                key,
                value: Some(Value { value: Some(w) }),
            }],
            created_at: Some(Zeitpunkt {
                seconds: 1_800_000_000,
                nanos: 0,
            }),
            vin: "XP7YGTEST00000001".into(),
        }
        .encode_to_vec()
    }

    #[test]
    fn meilen_werden_meter() {
        let m = lesen(&nachricht(5, Wert::Zahl(100.0))).unwrap();
        assert_eq!(m.werte.km_stand_m, Some(160_934));
    }

    #[test]
    fn unmoegliche_werte_gelten_als_nicht_gesendet() {
        for z in [f64::NAN, f64::INFINITY, -1.0, 1e300] {
            let m = lesen(&nachricht(5, Wert::Zahl(z))).unwrap();
            assert_eq!(m.werte, Werte::default(), "{z}");
        }
        for (latitude, longitude) in [(0.0, 0.0), (91.0, 0.0), (f64::NAN, 16.0), (47.0, 181.0)] {
            let w = Wert::Ort(LocationValue {
                latitude,
                longitude,
            });
            assert_eq!(lesen(&nachricht(21, w)).unwrap().werte.ort, None);
        }
        // Falscher Typ und „kein Gang“.
        let m = lesen(&nachricht(10, Wert::Text("P".into()))).unwrap();
        assert_eq!(m.werte.gang, None);
        assert_eq!(
            lesen(&nachricht(10, Wert::Gang(6))).unwrap().werte.gang,
            None
        );
    }

    #[test]
    fn unlesbares_ist_kein_absturz() {
        assert_eq!(lesen(b""), None, "ohne Zeit");
        let n = nachricht(163, Wert::Text("Büro\u{0}\n".into()));
        assert_eq!(
            lesen(&n).unwrap().werte.ziel_name,
            Some(Some("Büro".into()))
        );
        for i in 0..n.len() {
            let _ = lesen(&n[..i]);
            let _ = ohne_wiederholung(&n[..i]);
            for wert in [0, 0x7f, 0xff] {
                let mut k = n.clone();
                k[i] = wert;
                let _ = lesen(&k);
            }
        }
    }

    #[test]
    fn wiederholung_ist_dieselbe_nachricht() {
        let n = nachricht(5, Wert::Zahl(100.0));
        let wiederholt = [n.as_slice(), &[4 << 3, 1]].concat();
        assert_ne!(wiederholt, n);
        assert_eq!(ohne_wiederholung(&wiederholt), n);
        assert_eq!(ohne_wiederholung(&n), n);
        // Unlesbares bleibt, wie es ist.
        assert_eq!(ohne_wiederholung(b"\xff\xff"), b"\xff\xff");
    }
}
