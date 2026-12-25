//! Vom Fahrzeugzustand zu den gesendeten Nachrichten.
//!
//! Regeln nach Teslas Beschreibung von Fleet Telemetry: Ein Feld wird gesendet,
//! wenn sein Takt abgelaufen **und** der Wert anders ist; der erste Wert sofort.
//! Ohne Verbindung puffert das Fahrzeug 5000 Nachrichten und liefert sie nach.

use std::collections::{BTreeMap, VecDeque};

use jiff::{SignedDuration, Timestamp};
use prost::Message;
use serde::Deserialize;

use crate::draht::{Datum, LocationValue, Payload, Value, Wert, Zeitpunkt};
use crate::fahrzeug::{Gang, Ladezustand, Verlauf, Zustand, verlauf};
use crate::szenario::{Fahrzeug, Ladeart, Ort, Szenario};
use crate::{MM_JE_MEILE, bruch};

type Lesen = fn(&Zustand) -> Wert;

/// Name, Nummer und Einheit aller Felder aus `tesla/telemetrie-felder.md`.
const FELDER: [(&str, i32, Lesen); 30] = [
    ("Gear", 10, |z| {
        Wert::Gang(match z.gang {
            Gang::P => 2,
            Gang::D => 5,
        })
    }),
    ("Odometer", 5, |z| Wert::Zahl(meilen(z.km_stand_m))),
    ("Location", 21, |z| ort(z.ort)),
    ("VehicleSpeed", 4, |z| {
        Wert::Zahl(bruch(z.kmh * 1_000_000, MM_JE_MEILE))
    }),
    ("Soc", 8, |z| Wert::Zahl(bruch(z.ladestand_e2(), 100))),
    ("EstBatteryRange", 40, |z| {
        Wert::Zahl(meilen(z.reichweite_m()))
    }),
    ("LifetimeEnergyUsed", 102, |z| kwh(z.verbraucht_wh)),
    ("DestinationName", 163, |z| {
        z.ziel
            .as_ref()
            .map_or(Wert::Ungueltig(true), |(n, _)| Wert::Text(n.clone()))
    }),
    ("DestinationLocation", 112, |z| {
        z.ziel
            .as_ref()
            .map_or(Wert::Ungueltig(true), |(_, o)| ort(*o))
    }),
    ("DetailedChargeState", 179, |z| {
        Wert::Ladezustand(z.laden as i32)
    }),
    ("ACChargingEnergyIn", 36, |z| {
        kwh(if ac(z) { z.geladen_wh } else { 0 })
    }),
    ("DCChargingEnergyIn", 34, |z| kwh(z.geladen_batterie_wh)),
    ("ACChargingPower", 37, |z| {
        kwh(if ac(z) { z.watt } else { 0 })
    }),
    ("DCChargingPower", 35, |z| {
        kwh(if ac(z) { 0 } else { z.watt })
    }),
    ("FastChargerPresent", 39, |z| {
        Wert::JaNein(z.ladeart.is_some() && !ac(z))
    }),
    ("FastChargerType", 193, |z| {
        Wert::Schnelllader(match z.ladeart {
            Some(Ladeart::Supercharger) => 1,
            Some(Ladeart::Fremd) => 5,
            _ => 8,
        })
    }),
    ("ChargingCableType", 185, |z| {
        z.ladeart.map_or(Wert::Ungueltig(true), |_| Wert::Kabel(1))
    }),
    ("ChargeLimitSoc", 38, |z| {
        Wert::Ganz(i32::try_from(z.bord.ladelimit).unwrap_or(100))
    }),
    ("ChargePortDoorOpen", 183, |z| {
        Wert::JaNein(z.bord.ladeklappe)
    }),
    ("Locked", 59, |z| Wert::JaNein(z.bord.verriegelt)),
    // 1 = aus, 3 = scharf
    ("SentryMode", 65, |z| {
        Wert::Waechter(if z.bord.waechter { 3 } else { 1 })
    }),
    ("OutsideTemp", 86, |z| {
        Wert::Zahl(bruch(z.bord.aussen_e1, 10))
    }),
    ("LocatedAtHome", 229, |z| Wert::JaNein(z.zuhause)),
    ("LocatedAtWork", 230, |z| Wert::JaNein(z.firma)),
    ("SoftwareUpdateVersion", 220, |_| Wert::Text(" ".into())),
    ("Version", 68, |z| Wert::Text(z.version.to_string())),
    ("TpmsPressureFl", 69, |_| Wert::Zahl(bruch(29, 10))),
    ("TpmsPressureFr", 70, |_| Wert::Zahl(bruch(29, 10))),
    ("TpmsPressureRl", 71, |_| Wert::Zahl(bruch(30, 10))),
    ("TpmsPressureRr", 72, |_| Wert::Zahl(bruch(30, 10))),
];

fn meilen(meter: i64) -> f64 {
    bruch(meter * 1000, MM_JE_MEILE)
}

fn kwh(wh: i64) -> Wert {
    Wert::Zahl(bruch(wh, 1000))
}

fn ac(z: &Zustand) -> bool {
    z.ladeart == Some(Ladeart::Wallbox) && z.laden != Ladezustand::Getrennt
}

fn ort(o: Ort) -> Wert {
    Wert::Ort(LocationValue {
        latitude: bruch(o.lat_e6, 1_000_000),
        longitude: bruch(o.lon_e6, 1_000_000),
    })
}

/// Ist das ein Feld, das der Simulator kennt?
pub fn feld_bekannt(name: &str) -> bool {
    FELDER.iter().any(|(n, _, _)| *n == name)
}

/// Takt je Feld in Sekunden, wie in der Telemetrie-Konfiguration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Takte(BTreeMap<String, i64>);

impl Takte {
    /// Aus dem JSON von `fleet_telemetry_config`.
    pub fn aus_konfiguration(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Datei {
            config: Konfig,
        }
        #[derive(Deserialize)]
        struct Konfig {
            fields: BTreeMap<String, Feld>,
        }
        #[derive(Deserialize)]
        struct Feld {
            interval_seconds: i64,
        }
        let d: Datei = serde_json::from_str(text).map_err(|e| e.to_string())?;
        for (n, f) in &d.config.fields {
            if !feld_bekannt(n) {
                return Err(format!("Feld {n} kennt der Simulator nicht"));
            }
            if f.interval_seconds < 1 {
                return Err(format!("Feld {n}: interval_seconds beginnt bei 1"));
            }
        }
        Ok(Self(
            d.config
                .fields
                .into_iter()
                .map(|(n, f)| (n, f.interval_seconds))
                .collect(),
        ))
    }

    /// Die Konfiguration, die auch die echten Fahrzeuge bekommen.
    pub fn projekt() -> Result<Self, String> {
        Self::aus_konfiguration(include_str!(
            "../../../tesla/telemetrie-konfiguration.muster.json"
        ))
    }
}

/// Eine Nachricht des Fahrzeugs.
#[derive(Debug, Clone, PartialEq)]
pub struct Nachricht {
    /// Laufende Nummer je Fahrzeug, auch über verlorene Nachrichten hinweg.
    pub nr: u64,
    /// Zeitpunkt der Messung.
    pub zeit: Timestamp,
    pub werte: Vec<(&'static str, i32, Wert)>,
}

/// Eine Nachricht mit dem Zeitpunkt, zu dem sie beim Server ankommt.
#[derive(Debug, Clone, PartialEq)]
pub struct Zustellung {
    pub um: Timestamp,
    /// Wird ein zweites Mal gesendet.
    pub erneut: bool,
    /// Vorher war die Verbindung getrennt.
    pub neu_verbunden: bool,
    pub nachricht: Nachricht,
}

/// Alle Zustellungen eines Fahrzeugs, der Reihe nach.
pub fn zustellungen(s: &Szenario, f: &Fahrzeug, takte: &Takte) -> Vec<Zustellung> {
    let v = verlauf(f);
    let mut aus = Vec::new();
    let mut puffer: VecDeque<Nachricht> = VecDeque::new();
    let mut melder = Melder::neu(takte.clone());
    let mut war_offline = false;
    let letzte = i64::try_from(v.zustaende.len()).unwrap_or(i64::MAX) - 1;
    // Ein Funkloch kann das Szenario überdauern; der Puffer kommt trotzdem an.
    let ende = f
        .funkloecher
        .iter()
        .map(|l| l.ab_s + l.dauer_s)
        .fold(letzte, i64::max);
    for sek in 0..=ende {
        let zeit = s.start + SignedDuration::from_secs(sek);
        let loch = f
            .funkloecher
            .iter()
            .find(|l| (l.ab_s..l.ab_s + l.dauer_s).contains(&sek));
        let mut getrennt = false;
        if loch.is_none() && war_offline {
            getrennt = true;
            let neustart = f
                .funkloecher
                .iter()
                .any(|l| l.neustart && l.ab_s + l.dauer_s == sek);
            if neustart {
                puffer.clear();
                melder.neustart();
            }
        }
        war_offline = loch.is_some();

        if let Some(n) = melder.sekunde(&v, sek, zeit) {
            puffer.push_back(n);
            if puffer.len() > s.puffer_nachrichten {
                puffer.pop_front();
            }
        }
        if war_offline {
            continue;
        }
        for nachricht in puffer.drain(..) {
            let doppelt = f
                .doppelt_jede
                .is_some_and(|n| nachricht.nr.is_multiple_of(n as u64));
            let z = Zustellung {
                um: zeit,
                erneut: false,
                neu_verbunden: std::mem::take(&mut getrennt),
                nachricht,
            };
            let zweite = doppelt.then(|| Zustellung {
                erneut: true,
                neu_verbunden: false,
                ..z.clone()
            });
            aus.push(z);
            aus.extend(zweite);
        }
    }
    aus
}

/// Entscheidet je Sekunde, was ein Fahrzeug sendet.
#[derive(Debug)]
pub struct Melder {
    takte: Takte,
    gesendet: BTreeMap<i32, (i64, Wert)>,
    nr: u64,
}

impl Melder {
    pub fn neu(takte: Takte) -> Self {
        Self {
            takte,
            gesendet: BTreeMap::new(),
            nr: 0,
        }
    }

    /// Danach gelten alle Werte als neu.
    fn neustart(&mut self) {
        self.gesendet.clear();
    }

    /// Nachricht mit den Feldern, deren Takt abgelaufen ist und deren Wert
    /// sich geändert hat. Für jede Sekunde genau einmal und der Reihe nach aufrufen.
    pub fn sekunde(&mut self, v: &Verlauf, sek: i64, zeit: Timestamp) -> Option<Nachricht> {
        let z = v.bei(sek);
        let mut werte = Vec::new();
        for (name, nummer, lesen) in &FELDER {
            let Some(takt) = self.takte.0.get(*name) else {
                continue;
            };
            if let Some((zuletzt, _)) = self.gesendet.get(nummer)
                && sek - zuletzt < *takt
            {
                continue;
            }
            let wert = lesen(z);
            if self
                .gesendet
                .get(nummer)
                .is_some_and(|(_, alt)| *alt == wert)
            {
                continue;
            }
            self.gesendet.insert(*nummer, (sek, wert.clone()));
            werte.push((*name, *nummer, wert));
        }
        if werte.is_empty() {
            return None;
        }
        self.nr += 1;
        Some(Nachricht {
            nr: self.nr,
            zeit,
            werte,
        })
    }
}

impl Zustellung {
    /// Protobuf-Bytes dieser Zustellung.
    pub fn protobuf(&self, vin: &str) -> Vec<u8> {
        let n = &self.nachricht;
        Payload {
            data: n
                .werte
                .iter()
                .map(|(_, key, w)| Datum {
                    key: *key,
                    value: Some(Value {
                        value: Some(w.clone()),
                    }),
                })
                .collect(),
            created_at: Some(Zeitpunkt {
                seconds: n.zeit.as_second(),
                nanos: n.zeit.subsec_nanosecond(),
            }),
            vin: vin.into(),
            is_resend: self.erneut,
        }
        .encode_to_vec()
    }

    /// Lesbare Zeile für `tesla-sim signale`.
    pub fn als_json(&self, vin: &str) -> serde_json::Value {
        let werte: serde_json::Map<String, serde_json::Value> = self
            .nachricht
            .werte
            .iter()
            .map(|(name, _, w)| {
                let j = match w {
                    Wert::Text(t) => t.as_str().into(),
                    Wert::Ganz(i)
                    | Wert::Gang(i)
                    | Wert::Waechter(i)
                    | Wert::Ladezustand(i)
                    | Wert::Schnelllader(i)
                    | Wert::Kabel(i) => (*i).into(),
                    Wert::Zahl(z) => (*z).into(),
                    Wert::JaNein(b) => (*b).into(),
                    Wert::Ort(o) => serde_json::json!([o.latitude, o.longitude]),
                    Wert::Ungueltig(_) => serde_json::Value::Null,
                };
                ((*name).to_string(), j)
            })
            .collect();
        serde_json::json!({
            "vin": vin,
            "nr": self.nachricht.nr,
            "zeit": self.nachricht.zeit.to_string(),
            "zugestellt": self.um.to_string(),
            "erneut": self.erneut,
            "werte": werte,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lauf(name: &str) -> (Szenario, Vec<Zustellung>) {
        let s = Szenario::laden(name).unwrap();
        let z = zustellungen(&s, &s.fahrzeuge[0], &Takte::projekt().unwrap());
        (s, z)
    }

    /// Zeiten und Werte eines Felds in der Reihenfolge der Ankunft, ohne Doppel.
    fn folge(z: &[Zustellung], feld: &str) -> Vec<(Timestamp, Wert)> {
        z.iter()
            .filter(|z| !z.erneut)
            .flat_map(|z| {
                z.nachricht
                    .werte
                    .iter()
                    .filter(|(n, _, _)| *n == feld)
                    .map(|(_, _, w)| (z.nachricht.zeit, w.clone()))
            })
            .collect()
    }

    fn gaenge(z: &[Zustellung]) -> Vec<i32> {
        folge(z, "Gear")
            .into_iter()
            .map(|(_, w)| match w {
                Wert::Gang(g) => g,
                w => panic!("{w:?}"),
            })
            .collect()
    }

    #[test]
    fn takt_und_aenderung() {
        let (_, z) = lauf("T-FAHRT-01");
        assert_eq!(gaenge(&z), [2, 5, 2]);
        // Die erste Nachricht enthält alle 30 Felder, Unverändertes kommt nie wieder.
        assert_eq!(z[0].nachricht.werte.len(), 30);
        assert_eq!(folge(&z, "Version").len(), 1);
        for (feld, takt) in [("Odometer", 10), ("Location", 10), ("Soc", 60)] {
            let f = folge(&z, feld);
            assert!(f.len() > 10, "{feld}");
            for w in f.windows(2) {
                assert!(w[1].0.duration_since(w[0].0).as_secs() >= takt, "{feld}");
                assert_ne!(w[0].1, w[1].1, "{feld}");
            }
        }
        // Kein Ziel → Ungültig, dann Name, dann wieder Ungültig.
        let ziele: Vec<Wert> = folge(&z, "DestinationName")
            .into_iter()
            .map(|f| f.1)
            .collect();
        assert_eq!(
            ziele,
            [
                Wert::Ungueltig(true),
                Wert::Text("Büro".into()),
                Wert::Ungueltig(true)
            ]
        );
    }

    #[test]
    fn kilometerstand_kommt_in_meilen() {
        let (s, z) = lauf("T-FAHRT-01");
        let letzter = folge(&z, "Odometer").pop().unwrap().1;
        let km = (s.fahrzeuge[0].km_stand_m + 18_400) * 1000;
        assert_eq!(letzter, Wert::Zahl(bruch(km, 1_609_344)));
    }

    #[test]
    fn funkloch_wird_nachgeliefert() {
        let (s, z) = lauf("T-FAHRT-02");
        let (von, bis) = (
            s.start + SignedDuration::from_secs(600),
            s.start + SignedDuration::from_secs(2400),
        );
        assert!(z.iter().all(|z| z.um < von || z.um >= bis));
        let spaet = z.iter().filter(|z| z.nachricht.zeit < z.um).count();
        assert!(spaet > 100, "{spaet}");
        assert_eq!(z.iter().filter(|z| z.neu_verbunden).count(), 1);
        // Nichts fehlt, die Reihenfolge stimmt.
        assert!(
            z.windows(2)
                .all(|w| w[1].nachricht.nr == w[0].nachricht.nr + 1)
        );
        assert_eq!(gaenge(&z), [2, 5, 2]);
    }

    #[test]
    fn verlorener_puffer_ergibt_kilometersprung() {
        let (_, z) = lauf("T-FAHRT-03");
        // Der Gang springt nie: die Zwischenfahrt ist nur am km-Stand erkennbar.
        assert_eq!(gaenge(&z), [2, 5, 2, 2, 5, 2]);
        let neu = z.iter().position(|z| z.neu_verbunden).unwrap();
        assert_eq!(z[neu].nachricht.werte.len(), 30);
        assert!(z[neu].nachricht.nr > z[neu - 1].nachricht.nr + 1);
        let vorher = folge(&z[..neu], "Odometer").pop().unwrap().1;
        let nachher = folge(&z[neu..], "Odometer").remove(0).1;
        let (Wert::Zahl(a), Wert::Zahl(b)) = (vorher, nachher) else {
            panic!()
        };
        // 6,2 km sind 3,85 Meilen.
        assert!(b > a && format!("{:.2}", b - a) == "3.85", "{a} {b}");
    }

    #[test]
    fn ampel_und_doppelte() {
        assert_eq!(gaenge(&lauf("T-FAHRT-04").1), [2, 5, 2, 5, 2]);
        let (_, z) = lauf("T-FAHRT-05");
        let doppelt = z.iter().filter(|z| z.erneut).count();
        assert_eq!(doppelt, z.iter().filter(|z| !z.erneut).count() / 3);
        assert_eq!(gaenge(&z), [2, 5, 2]);
    }

    #[test]
    fn puffer_verwirft_die_aeltesten() {
        let mut s = Szenario::laden("T-FAHRT-02").unwrap();
        s.puffer_nachrichten = 10;
        let z = zustellungen(&s, &s.fahrzeuge[0], &Takte::projekt().unwrap());
        let neu = z.iter().position(|z| z.neu_verbunden).unwrap();
        let nachgeliefert = z.iter().filter(|x| x.um == z[neu].um).count();
        assert_eq!(nachgeliefert, 10);
        assert!(z[neu].nachricht.nr > z[neu - 1].nachricht.nr + 1);
    }

    #[test]
    fn ladevorgang_mit_wallbox() {
        let (_, z) = lauf("T-LADEN-03");
        let letzte = |f: &str| folge(&z, f).pop().unwrap().1;
        let max = |f: &str| {
            folge(&z, f)
                .into_iter()
                .filter_map(|(_, w)| match w {
                    Wert::Zahl(z) => Some(z),
                    _ => None,
                })
                .fold(0.0f64, f64::max)
        };
        let zustaende: Vec<Wert> = folge(&z, "DetailedChargeState")
            .into_iter()
            .map(|f| f.1)
            .collect();
        assert_eq!(zustaende, [1, 3, 4, 1].map(Wert::Ladezustand));
        assert_eq!(letzte("FastChargerPresent"), Wert::JaNein(false));
        assert_eq!(format!("{:.0}", max("ACChargingPower")), "11");
        assert_eq!(format!("{:.1}", max("DCChargingEnergyIn")), "29.7");
    }

    #[test]
    fn gleicher_lauf_gleiche_bytes() {
        let bytes = |z: Vec<Zustellung>| {
            z.iter()
                .map(|z| z.protobuf("XP7YGTEST00000001"))
                .collect::<Vec<_>>()
        };
        assert_eq!(bytes(lauf("T-LADEN-01").1), bytes(lauf("T-LADEN-01").1));
    }
}
