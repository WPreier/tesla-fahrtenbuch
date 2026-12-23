//! Pflichtszenarien aus docs/20 und Eigenschaften, mit `tesla-sim` als Fahrzeug.

#![allow(clippy::unwrap_used)]

use fb_fahrt::buchung::Buchung;
use fb_fahrt::erkennung::Aufnahme;
use fb_fahrt::flotte::{Ergebnis, Flotte};
use jiff::{SignedDuration, Timestamp};
use proptest::prelude::*;
use serde_json::Value;
use tesla_sim::szenario::{Fahrzeug, Funkloch, Ort, Schritt, Szenario};
use tesla_sim::telemetrie::{Takte, Zustellung, zustellungen};

const VIN: &str = "XP7YGTEST00000001";

/// Die VIN setzt `fleet-telemetry` aus dem Zertifikat ein, wie hier `f.vin`.
fn nachrichten(s: &Szenario, f: &Fahrzeug) -> Vec<(Timestamp, Vec<u8>)> {
    zustellungen(s, f, &Takte::projekt().unwrap())
        .iter()
        .map(|z: &Zustellung| (z.um, z.protobuf(&f.vin)))
        .collect()
}

fn erkennen(s: &Szenario) -> Vec<Buchung> {
    let mut flotte = Flotte::neu([VIN]);
    let mut aus = Vec::new();
    let mut ende = s.start;
    for (um, b) in nachrichten(s, &s.fahrzeuge[0]) {
        flotte.nachricht(um, &b, &mut aus);
        ende = um;
    }
    flotte.uhr(ende + SignedDuration::from_mins(10), &mut aus);
    aus
}

fn szenario(name: &str) -> Vec<Buchung> {
    erkennen(&Szenario::laden(name).unwrap())
}

fn typen(b: &[Buchung]) -> Vec<&str> {
    b.iter().map(|b| b.typ).collect()
}

fn strecke(b: &Buchung) -> i64 {
    b.inhalt["strecke_m"].as_i64().unwrap()
}

/// Der Kilometerstand kommt in Meilen; je Umrechnung ist 1 m Rundung möglich.
fn etwa(ist: i64, soll: i64) {
    assert!((ist - soll).abs() <= 1, "{ist} statt {soll}");
}

const FAHRT: [&str; 2] = ["FAHRT_BEGONNEN", "FAHRT_BEENDET"];

#[test]
fn t_fahrt_01_normale_fahrt() {
    let b = szenario("T-FAHRT-01");
    assert_eq!(typen(&b), FAHRT);
    etwa(strecke(&b[1]), 18_400);
    assert_eq!(b[1].bezug, Some(b[0].event_id));
    assert_eq!(b[0].inhalt["zeit"], "2026-11-16T06:02:00Z");
    // 18,4 km mit 60 km/h sind 1104 s.
    assert_eq!(b[1].inhalt["zeit"], "2026-11-16T06:20:24Z");
    assert_eq!(b[1].inhalt["ziel"]["name"], "Büro");
    assert_eq!(b[1].inhalt["energie_wh"], 3312);
    assert_eq!(b[1].inhalt["stand"]["ort"]["lat_e6"], 47_284_500);
    assert_eq!(b[1].inhalt["ohne_parken"], false);
    assert!(b.iter().all(|b| b.monat == "2026-11"));
}

#[test]
fn t_fahrt_02_funkloch_ohne_luecke() {
    let b = szenario("T-FAHRT-02");
    assert_eq!(typen(&b), FAHRT);
    etwa(strecke(&b[1]), 110_000);
}

#[test]
fn t_fahrt_03_tiefgarage_ergibt_lueckenfahrt() {
    let b = szenario("T-FAHRT-03");
    assert_eq!(
        typen(&b),
        [
            "FAHRT_BEGONNEN",
            "FAHRT_BEENDET",
            "LUECKE_ERKANNT",
            "FAHRT_BEGONNEN",
            "FAHRT_BEENDET"
        ]
    );
    etwa(strecke(&b[2]), 6_200);
    // km-Stände schließen nahtlos an.
    let (l, s) = (&b[2].inhalt, "km_stand_m");
    assert_eq!(b[1].inhalt["stand"][s], l["stand_von"][s]);
    assert_eq!(l["stand_bis"][s], b[3].inhalt["stand"][s]);
}

#[test]
fn t_fahrt_04_ampel_ergibt_zwei_fahrten_mit_vorschlag() {
    let b = szenario("T-FAHRT-04");
    assert_eq!(typen(&b), [FAHRT, FAHRT].concat());
    assert_eq!(b[0].inhalt["kurzer_halt_nach"], Value::Null);
    assert_eq!(
        b[2].inhalt["kurzer_halt_nach"],
        b[0].event_id.to_string().as_str()
    );
    etwa(strecke(&b[1]), 9_000);
    etwa(strecke(&b[3]), 9_400);
}

#[test]
fn t_fahrt_05_doppelte_nachrichten() {
    let mut s = Szenario::laden("T-FAHRT-05").unwrap();
    let mit = erkennen(&s);
    s.fahrzeuge[0].doppelt_jede = None;
    assert_eq!(typen(&mit), FAHRT);
    assert_eq!(mit, erkennen(&s));
}

#[test]
fn t_fahrt_06_fremde_vin_wird_abgelehnt() {
    let s = Szenario::laden("T-FAHRT-06").unwrap();
    let mut flotte = Flotte::neu([VIN]);
    let mut aus = Vec::new();
    for (um, b) in nachrichten(&s, &s.fahrzeuge[1]) {
        assert_eq!(
            flotte.nachricht(um, &b, &mut aus),
            Ergebnis::FremdeVin("XP7YGTEST00000009".into())
        );
    }
    assert!(aus.is_empty());
}

#[test]
fn laden_ist_keine_fahrt() {
    assert_eq!(typen(&szenario("T-LADEN-01")), [FAHRT, FAHRT].concat());
    assert_eq!(typen(&szenario("T-LADEN-03")), FAHRT);
}

#[test]
fn zukunft_und_unlesbares() {
    let s = Szenario::laden("T-FAHRT-01").unwrap();
    let mut flotte = Flotte::neu([VIN]);
    let mut aus = Vec::new();
    let (um, b) = nachrichten(&s, &s.fahrzeuge[0]).remove(0);
    let frueher = um - SignedDuration::from_hours(1);
    assert_eq!(flotte.nachricht(frueher, &b, &mut aus), Ergebnis::Zukunft);
    assert_eq!(flotte.nachricht(um, b"\xff", &mut aus), Ergebnis::Unlesbar);
    let neu = Ergebnis::Aufgenommen(Aufnahme::Verarbeitet);
    assert_eq!(flotte.nachricht(um, &b, &mut aus), neu);
    let doppelt = Ergebnis::Aufgenommen(Aufnahme::Doppelt);
    assert_eq!(flotte.nachricht(um, &b, &mut aus), doppelt);
}

/// Fahrzeug verliert mitten in der Fahrt die Daten und meldet sich geparkt zurück.
fn verlust(rest_m: i64) -> Vec<Buchung> {
    let mut s = Szenario::laden("T-FAHRT-01").unwrap();
    let nach = s.fahrzeuge[0].ort;
    s.fahrzeuge[0].ablauf = vec![
        Schritt::Parken { sekunden: 60 },
        Schritt::Fahren {
            nach,
            meter: 20_000 + rest_m,
            kmh: 72,
            ziel: None,
        },
        Schritt::Parken { sekunden: 5000 },
    ];
    // 20 m/s: nach 20 km beginnt das Funkloch.
    s.fahrzeuge[0].funkloecher = vec![Funkloch {
        ab_s: 1060,
        dauer_s: 3600,
        neustart: true,
    }];
    erkennen(&s)
}

#[test]
fn parken_im_funkloch() {
    // Kaum weitergefahren: Ende beim letzten Lebenszeichen, volle Strecke.
    let b = verlust(300);
    assert_eq!(typen(&b), FAHRT);
    assert_eq!(b[1].inhalt["ohne_parken"], true);
    etwa(strecke(&b[1]), 20_300);
    assert!(b[1].inhalt["zeit"].as_str().unwrap() < "2026-11-16T06:17:41Z");
    // Weit gefahren: Der unbekannte Teil wird zur Lückenfahrt.
    let b = verlust(9_000);
    assert_eq!(
        typen(&b),
        ["FAHRT_BEGONNEN", "FAHRT_BEENDET", "LUECKE_ERKANNT"]
    );
    assert_eq!(b[1].inhalt["ohne_parken"], true);
    etwa(strecke(&b[1]) + strecke(&b[2]), 29_000);
}

fn beliebig() -> impl Strategy<Value = Szenario> {
    let ort = (47_000_000i64..48_300_000, 16_000_000i64..16_900_000)
        .prop_map(|(lat_e6, lon_e6)| Ort { lat_e6, lon_e6 });
    let schritt = prop_oneof![
        (1i64..4000).prop_map(|sekunden| Schritt::Parken { sekunden }),
        (ort, 1i64..40_000, 5i64..200).prop_map(|(nach, meter, kmh)| Schritt::Fahren {
            nach,
            meter,
            kmh,
            ziel: None
        }),
    ];
    let loch = (1i64..4000, 1i64..5000, any::<bool>());
    (
        prop::collection::vec(schritt, 1..8),
        prop::collection::vec(loch, 0..4),
        prop::option::of(1usize..5),
    )
        .prop_map(|(ablauf, loecher, doppelt)| {
            let mut s = Szenario::laden("T-FAHRT-01").unwrap();
            let f = &mut s.fahrzeuge[0];
            f.ablauf = ablauf;
            // Am Schluss steht das Fahrzeug und hat Verbindung.
            f.ablauf.push(Schritt::Parken { sekunden: 60 });
            let gesamt: i64 = f.ablauf.iter().map(Schritt::sekunden).sum();
            let mut ab = 0;
            f.funkloecher = loecher
                .into_iter()
                .map(|(abstand, dauer_s, neustart)| {
                    let l = Funkloch {
                        ab_s: ab + abstand,
                        dauer_s,
                        neustart,
                    };
                    ab = l.ab_s + dauer_s;
                    l
                })
                .take_while(|l| l.ab_s + l.dauer_s < gesamt)
                .collect();
            f.doppelt_jede = doppelt;
            s
        })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, failure_persistence: None, ..ProptestConfig::default() })]

    /// Jeder Kilometer steht in einer Fahrt oder Lücke, jede Fahrt hat ein Ende.
    #[test]
    fn kein_kilometer_geht_verloren(s in beliebig()) {
        let b = erkennen(&s);
        let f = &s.fahrzeuge[0];
        let gefahren: i64 = f.ablauf.iter().map(|s| match s {
            Schritt::Fahren { meter, .. } => *meter,
            _ => 0,
        }).sum();
        let mut offen = None;
        let mut km = f.km_stand_m;
        let mut summe = 0;
        // Unter der Toleranz bleibt ein Rest je Beginn und am Schluss möglich.
        for x in &b {
            let stand = |n: &str| x.inhalt[n]["km_stand_m"].as_i64().unwrap();
            match x.typ {
                "FAHRT_BEGONNEN" => {
                    prop_assert!(offen.replace(x.event_id).is_none());
                    prop_assert!((0..=501).contains(&(stand("stand") - km)), "{km} {b:#?}");
                    km = stand("stand");
                }
                "FAHRT_BEENDET" => {
                    prop_assert_eq!(offen.take(), x.bezug);
                    prop_assert_eq!(stand("stand") - km, strecke(x));
                    prop_assert!(strecke(x) >= 0);
                    km = stand("stand");
                    summe += strecke(x);
                }
                _ => {
                    prop_assert!(offen.is_none());
                    prop_assert!(strecke(x) > 500);
                    km = stand("stand_bis");
                    summe += strecke(x);
                }
            }
        }
        prop_assert_eq!(offen, None);
        let rest = gefahren - summe;
        let grenze = 501 * (b.len() as i64 + 1);
        prop_assert!((-1..=grenze).contains(&rest), "{gefahren} {summe}");
        if f.funkloecher.iter().all(|l| !l.neustart) {
            prop_assert!(rest <= 1, "ohne Datenverlust fehlt nichts: {rest} {b:#?}");
            prop_assert!(b.iter().all(|x| x.typ != "LUECKE_ERKANNT"));
        }
    }

    /// Zustand speichern und laden, alles doppelt, alles verspätet: gleiches Ergebnis.
    #[test]
    fn neustart_und_wiederholung_aendern_nichts(s in beliebig(), schnitt in 0usize..500) {
        let n = nachrichten(&s, &s.fahrzeuge[0]);
        let ende = n.last().unwrap().0;
        let schluss = ende + SignedDuration::from_mins(10);
        let mut flotte = Flotte::neu([VIN]);
        let mut aus = Vec::new();
        for (i, (_, b)) in n.iter().enumerate() {
            if i == schnitt {
                flotte = serde_json::from_str(&serde_json::to_string(&flotte).unwrap()).unwrap();
            }
            flotte.nachricht(ende, b, &mut aus);
            let zweites = flotte.nachricht(ende, b, &mut aus);
            prop_assert_eq!(zweites, Ergebnis::Aufgenommen(Aufnahme::Doppelt));
        }
        flotte.uhr(schluss, &mut aus);
        prop_assert_eq!(aus, erkennen(&s));
    }
}
