//! Fahrzeug → Erkennung → verschlüsseltes Journal → unabhängige Prüfung.
//! Braucht `FB_TEST_DATABASE_URL` wie die Tests von `fb-ledger`.

#![allow(clippy::unwrap_used)]

use fb_fahrt::buchung::Buchung;
use fb_fahrt::flotte::Flotte;
use fb_ledger::journal::{self, Antrag};
use fb_ledger::migration;
use fb_ledger::schluessel::{Hauptschluessel, zufall};
use jiff::SignedDuration;
use postgres::{Client, Config, NoTls};
use tesla_sim::szenario::Szenario;
use tesla_sim::telemetrie::{Takte, zustellungen};
use uuid::Uuid;

struct Wegwerf {
    cfg: Config,
    db: String,
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        if let Ok(mut c) = self.cfg.connect(NoTls) {
            let _ = c.batch_execute(&format!("DROP DATABASE {} WITH (FORCE)", self.db));
        }
    }
}

fn antrag(b: &Buchung) -> Antrag {
    Antrag {
        event_id: b.event_id,
        mandant: "ppc".into(),
        monat: b.monat.clone(),
        typ: b.typ.into(),
        schema: 1,
        inhalt: b.inhalt.clone(),
        bezug: b.bezug,
        belege: Vec::new(),
    }
}

#[test]
fn fahrten_im_journal() {
    let Ok(url) = std::env::var("FB_TEST_DATABASE_URL") else {
        assert!(std::env::var("CI").is_err(), "Datenbank fehlt in der CI");
        eprintln!("übersprungen: FB_TEST_DATABASE_URL ist nicht gesetzt");
        return;
    };
    let cfg: Config = url.parse().unwrap();
    let db = format!("fb_test_{}", Uuid::new_v4().simple());
    cfg.connect(NoTls)
        .unwrap()
        .batch_execute(&format!("CREATE DATABASE {db}"))
        .unwrap();
    let _aufraeumen = Wegwerf {
        cfg: cfg.clone(),
        db: db.clone(),
    };
    let mut c: Client = {
        let mut cfg = cfg;
        cfg.dbname(&db);
        cfg.connect(NoTls).unwrap()
    };
    migration::migrieren(&mut c).unwrap();
    c.batch_execute("SET SESSION AUTHORIZATION fb_ledger")
        .unwrap();
    let haupt = Hauptschluessel::neu(zufall().unwrap()).unwrap();

    let s = Szenario::laden("T-FAHRT-03").unwrap();
    let f = &s.fahrzeuge[0];
    let mut flotte = Flotte::neu([f.vin.as_str()]);
    let mut buchungen = Vec::new();
    for z in zustellungen(&s, f, &Takte::projekt().unwrap()) {
        flotte.nachricht(z.um, &z.protobuf(&f.vin), &mut buchungen);
    }
    flotte.uhr(s.start + SignedDuration::from_hours(48), &mut buchungen);
    assert_eq!(buchungen.len(), 5);
    // Zweiter Durchgang wie nach einem Absturz vor dem Speichern des Zustands.
    for neu in [true, false] {
        for b in &buchungen {
            assert_eq!(
                journal::buchen(&mut c, &haupt, &antrag(b)).unwrap().neu,
                neu
            );
        }
    }

    let g = journal::lesen(&mut c, 1, 100).unwrap();
    let inhalt = journal::inhalt(&mut c, &haupt, &g[2]).unwrap();
    assert_eq!(inhalt["vin"], f.vin.as_str());
    let mut aus = Vec::new();
    journal::export_jsonl(&mut c, 1, &mut aus).unwrap();
    let text = String::from_utf8(aus).unwrap();
    assert!(
        !text.contains(&f.vin),
        "VIN steht nur verschlüsselt im Journal"
    );
    let zeilen = fb_verify::fb1::jsonl_lesen(&text).unwrap();
    assert_eq!(fb_verify::fb1::pruefen(&zeilen).unwrap().anzahl, 5);
}
