//! Vom Fahrzeug bis ins Journal, mit echter Datenbank und Teslas Server.
//!
//! Braucht `FB_TEST_DATABASE_URL` (Superuser eines Wegwerf-Clusters), der
//! durchgehende Test auch `FLEET_TELEMETRY_BIN`; siehe docs/20.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use fb_fahrt::flotte::Flotte;
use fb_ingest::dienst::Dienst;
use fb_ingest::speicher::{Hinweis, Speicher};
use fb_ledger::journal::{self, Antrag};
use fb_ledger::migration;
use fb_ledger::schluessel::{Hauptschluessel, zufall};
use jiff::{SignedDuration, Timestamp};
use postgres::{Client, Config, NoTls};
use serde_json::{Value, json};
use tesla_sim::sender::{Bilanz, Sender, Tempo, Ziel};
use tesla_sim::szenario::Szenario;
use tesla_sim::telemetrie::{Takte, Zustellung, zustellungen};
use uuid::Uuid;

struct Umgebung {
    cfg: Config,
    db: String,
    admin: Client,
    schluessel: [u8; 32],
}

impl Umgebung {
    fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("FB_TEST_DATABASE_URL") else {
            assert!(std::env::var("CI").is_err(), "Datenbank fehlt in der CI");
            eprintln!("übersprungen: FB_TEST_DATABASE_URL ist nicht gesetzt");
            return None;
        };
        let cfg: Config = url.parse().unwrap();
        let db = format!("fb_test_{}", Uuid::new_v4().simple());
        let mut c = cfg.connect(NoTls).unwrap();
        c.batch_execute(&format!("CREATE DATABASE {db}")).unwrap();
        let mut in_db = cfg.clone();
        in_db.dbname(&db);
        let mut admin = in_db.connect(NoTls).unwrap();
        migration::migrieren(&mut admin).unwrap();
        Some(Self {
            cfg,
            db,
            admin,
            schluessel: zufall().unwrap(),
        })
    }

    /// Adresse, mit der sich der Dienst unter seiner eigenen Rolle anmeldet.
    fn adresse(&self) -> String {
        let postgres::config::Host::Unix(p) = &self.cfg.get_hosts()[0] else {
            panic!("FB_TEST_DATABASE_URL muss auf einen Socket zeigen");
        };
        let port = self.cfg.get_ports().first().copied().unwrap_or(5432);
        format!(
            "host={} port={port} user=fb_ingest dbname={}",
            p.display(),
            self.db
        )
    }

    fn haupt(&self) -> Hauptschluessel {
        Hauptschluessel::neu(self.schluessel).unwrap()
    }

    fn speicher(&self, vins: &[&str]) -> Speicher {
        let vins: BTreeSet<String> = vins.iter().map(|v| v.to_string()).collect();
        Speicher::neu(self.adresse(), "ppc".into(), vins, self.haupt())
    }

    fn zahl(&mut self, abfrage: &str) -> i64 {
        self.admin.query_one(abfrage, &[]).unwrap().get(0)
    }

    /// Typ und Inhalt aller Ereignisse; die Kette wird dabei geprüft.
    fn journal(&mut self) -> Vec<(String, Value)> {
        let haupt = self.haupt();
        let mut aus = Vec::new();
        journal::export_jsonl(&mut self.admin, 1, &mut aus).unwrap();
        let zeilen = fb_verify::fb1::jsonl_lesen(&String::from_utf8(aus).unwrap()).unwrap();
        fb_verify::fb1::pruefen(&zeilen).unwrap();
        journal::lesen(&mut self.admin, 1, 1000)
            .unwrap()
            .iter()
            .map(|g| {
                let i = journal::inhalt(&mut self.admin, &haupt, g).unwrap();
                (g.kopf.typ.clone(), i)
            })
            .collect()
    }
}

impl Drop for Umgebung {
    fn drop(&mut self) {
        if let Ok(mut c) = self.cfg.connect(NoTls) {
            let _ = c.batch_execute(&format!("DROP DATABASE {} WITH (FORCE)", self.db));
        }
    }
}

fn alle(s: &Szenario, n: usize) -> Vec<Zustellung> {
    zustellungen(s, &s.fahrzeuge[n], &Takte::projekt().unwrap())
}

/// Was im Journal stehen muss, ohne Datenbank und Netz berechnet.
fn erwartet(s: &Szenario) -> Vec<(String, Value)> {
    let f = &s.fahrzeuge[0];
    let mut flotte = Flotte::neu([f.vin.as_str()]);
    let mut b = Vec::new();
    for z in alle(s, 0) {
        flotte.nachricht(z.um, &z.protobuf(&f.vin), &mut b);
    }
    b.into_iter().map(|b| (b.typ.into(), b.inhalt)).collect()
}

#[test]
fn stoerungen_verlieren_und_verdoppeln_nichts() {
    let Some(mut u) = Umgebung::neu() else { return };
    let s = Szenario::laden("T-FAHRT-03").unwrap();
    let vin = s.fahrzeuge[0].vin.clone();
    let nachrichten = alle(&s, 0);
    let mut dienst = Dienst::neu(u.speicher(&[&vin])).unwrap();
    for (i, z) in nachrichten.iter().enumerate() {
        let n = z.protobuf(&vin);
        if i % 50 == 20 {
            // Datenbank weg: keine Bestätigung. Danach geht es ohne Neustart weiter.
            let db = u.db.clone();
            let mut c = u.cfg.connect(NoTls).unwrap();
            c.batch_execute(&format!("ALTER DATABASE {db} ALLOW_CONNECTIONS false"))
                .unwrap();
            c.execute(
                "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
                  WHERE datname = $1 AND usename = 'fb_ingest'",
                &[&db],
            )
            .unwrap();
            assert!(!dienst.aufnehmen(z.um, &vin, &n), "ungespeichert bestätigt");
            c.batch_execute(&format!("ALTER DATABASE {db} ALLOW_CONNECTIONS true"))
                .unwrap();
        }
        if i % 50 == 40 {
            // Neustart des Dienstes.
            drop(dienst);
            dienst = neu_versuchen(&u, &vin);
        }
        assert!(dienst.aufnehmen(z.um, &vin, &n));
        if i % 7 == 0 {
            // Bestätigung ging verloren, das Fahrzeug sendet erneut.
            let mut z = z.clone();
            z.erneut = true;
            assert!(dienst.aufnehmen(z.um, &vin, &z.protobuf(&vin)));
        }
    }
    assert_eq!(u.journal(), erwartet(&s));
    assert_eq!(
        u.zahl("SELECT count(*) FROM roh.signal"),
        nachrichten.len() as i64
    );

    // Weder VIN noch Ziel stehen lesbar in der Datenbank.
    let klar = u.zahl(&format!(
        "SELECT (SELECT count(*) FROM roh.signal WHERE position('{vin}'::bytea IN chiffrat) > 0)
              + (SELECT count(*) FROM roh.zustand WHERE position('{vin}'::bytea IN chiffrat) > 0)"
    ));
    assert_eq!(klar, 0);
}

/// Die alte Verbindung gibt ihre Sperre erst frei, wenn PostgreSQL ihr Ende merkt.
fn neu_versuchen(u: &Umgebung, vin: &str) -> Dienst {
    let frist = Instant::now() + Duration::from_secs(5);
    loop {
        match Dienst::neu(u.speicher(&[vin])) {
            Ok(d) => return d,
            Err(e) => assert!(Instant::now() < frist, "{e}"),
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn uhr_schliesst_die_letzte_fahrt() {
    let Some(mut u) = Umgebung::neu() else { return };
    let s = Szenario::laden("T-FAHRT-01").unwrap();
    let vin = &s.fahrzeuge[0].vin;
    let sp = u.speicher(&[vin]);
    let mut sitzung = sp.oeffnen().unwrap();
    let nachrichten = alle(&s, 0);
    for z in &nachrichten {
        let h = sp.nachricht(&mut sitzung, z.um, vin, &z.protobuf(vin));
        assert_eq!(h, Ok(vec![]));
    }
    assert_eq!(u.journal().len(), 1);
    let letzte = nachrichten.last().unwrap().um;
    sp.uhr(&mut sitzung, letzte + SignedDuration::from_mins(5))
        .unwrap();
    assert_eq!(u.journal().len(), 2);
    assert_eq!(u.journal()[1].0, "FAHRT_BEENDET");
}

#[test]
fn abgeschlossener_monat_haelt_nichts_auf() {
    let Some(mut u) = Umgebung::neu() else { return };
    let s = Szenario::laden("T-FAHRT-04").unwrap();
    let vin = &s.fahrzeuge[0].vin;
    let monat = s.start.to_string()[..7].to_string();
    let haupt = u.haupt();
    let abschluss = Antrag {
        event_id: Uuid::new_v4(),
        mandant: "ppc".into(),
        monat,
        typ: "MONAT_ABGESCHLOSSEN".into(),
        schema: 1,
        inhalt: json!({}),
        bezug: None,
        belege: Vec::new(),
    };
    journal::buchen(&mut u.admin, &haupt, &abschluss).unwrap();

    let sp = u.speicher(&[vin]);
    let mut sitzung = sp.oeffnen().unwrap();
    let mut zurueck = 0;
    for z in alle(&s, 0) {
        for h in sp
            .nachricht(&mut sitzung, z.um, vin, &z.protobuf(vin))
            .unwrap()
        {
            assert!(matches!(h, Hinweis::Zurueckgestellt { .. }), "{h:?}");
            zurueck += 1;
        }
    }
    assert_eq!(zurueck, erwartet(&s).len());
    assert_eq!(sp.offen(&mut sitzung).unwrap(), zurueck as i64);
    assert_eq!(u.journal().len(), 1, "nur der Abschluss");
}

#[test]
fn fremdes_und_kaputtes() {
    let Some(mut u) = Umgebung::neu() else { return };
    let vin = "XP7YGTEST00000001";
    let sp = u.speicher(&[vin]);
    let mut s = sp.oeffnen().unwrap();
    let jetzt: Timestamp = "2026-11-16T06:00:00Z".parse().unwrap();
    let szenario = Szenario::laden("T-FAHRT-01").unwrap();
    let z = &alle(&szenario, 0)[0];
    let mut n =
        |jetzt, kanal: &str, daten: &[u8]| sp.nachricht(&mut s, jetzt, kanal, daten).unwrap();
    assert_eq!(n(jetzt, "XP7YGTEST00000009", b"x"), [Hinweis::Fremd]);
    // Kanal und Inhalt widersprechen sich.
    assert_eq!(
        n(z.um, vin, &z.protobuf("XP7YGTEST00000009")),
        [Hinweis::Fremd]
    );
    assert_eq!(n(jetzt, vin, b"\xff\xff"), [Hinweis::Unlesbar]);
    let frueher = z.um - SignedDuration::from_hours(1);
    assert_eq!(n(frueher, vin, &z.protobuf(vin)), [Hinweis::Zukunft]);
    assert_eq!(u.zahl("SELECT count(*) FROM roh.signal"), 2);
}

#[test]
fn rechte_schluessel_und_loeschfrist() {
    let Some(mut u) = Umgebung::neu() else { return };
    let vin = "XP7YGTEST00000001";
    let haupt = u.haupt();
    let mut c: Client = u
        .adresse()
        .parse::<Config>()
        .unwrap()
        .connect(NoTls)
        .unwrap();
    for verboten in [
        "SELECT * FROM journal.ereignis",
        "DELETE FROM roh.signal",
        "UPDATE roh.signal SET ergebnis = 'anders'",
        "DELETE FROM roh.zurueckgestellt",
        "DROP TABLE roh.zustand",
    ] {
        assert!(c.batch_execute(verboten).is_err(), "{verboten}");
    }
    let mut antrag = Antrag {
        event_id: Uuid::new_v4(),
        mandant: "ppc".into(),
        monat: "2026-11".into(),
        typ: "STAMMFAHRER_GESETZT".into(),
        schema: 1,
        inhalt: json!({}),
        bezug: None,
        belege: Vec::new(),
    };
    let f = journal::buchen(&mut c, &haupt, &antrag).unwrap_err();
    assert!(
        f.to_string().contains("darf STAMMFAHRER_GESETZT nicht"),
        "{f}"
    );
    antrag.typ = "FAHRT_BEGONNEN".into();
    journal::buchen(&mut c, &haupt, &antrag).unwrap();

    // Rohsignale: Nach 90 Tagen fällt alles weg, auch im angebrochenen Monat.
    u.admin
        .batch_execute(
            "CREATE TABLE roh.signal_202001 PARTITION OF roh.signal
               FOR VALUES FROM ('2020-01-01 00:00+00') TO ('2020-02-01 00:00+00')",
        )
        .unwrap();
    let sp = u.speicher(&[vin]);
    let mut s = sp.oeffnen().unwrap();
    u.admin
        .batch_execute(
            "CREATE TABLE roh.signal_alt PARTITION OF roh.signal
               FOR VALUES FROM ('2021-01-01 00:00+00') TO (date_trunc('month', now(), 'UTC'));
             INSERT INTO roh.signal (empfangen, abdruck, ergebnis, chiffrat)
               SELECT least(now() - tage * interval '1 day', date_trunc('month', now(), 'UTC') - interval '1 s'),
                      sha256('x'), 'verarbeitet', decode(repeat('00', 40), 'hex')
                 FROM unnest(ARRAY[89, 91]) AS t(tage)",
        )
        .unwrap();
    assert_eq!(sp.wartung(&mut s).unwrap(), 0);
    assert_eq!(u.zahl("SELECT count(*) FROM roh.signal"), 1);
    let partitionen = "SELECT count(*) FROM pg_inherits WHERE inhparent = 'roh.signal'::regclass";
    assert_eq!(u.zahl(partitionen), 3);

    let f = u.speicher(&[vin]).oeffnen().unwrap_err();
    assert!(f.contains("läuft schon"), "{f}");
    let fremder = Hauptschluessel::neu(zufall().unwrap()).unwrap();
    drop(s);
    let sp = Speicher::neu(u.adresse(), "ppc".into(), BTreeSet::new(), fremder);
    let frist = Instant::now() + Duration::from_secs(5);
    let f = loop {
        let f = sp.oeffnen().unwrap_err();
        if !f.contains("läuft schon") || Instant::now() > frist {
            break f;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(f.contains("falscher Hauptschlüssel"), "{f}");
}

struct Beenden(Child);

impl Drop for Beenden {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Ordner(PathBuf);

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn warten(was: &str, mut bis: impl FnMut() -> bool) {
    let frist = Instant::now() + Duration::from_secs(20);
    while !bis() {
        assert!(Instant::now() < frist, "{was}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn ingest_starten(u: &Umgebung, dir: &Path, vin: &str) -> Beenden {
    let k = Beenden(
        Command::new(env!("CARGO_BIN_EXE_fb-ingest"))
            .env_clear()
            .env("FB_DATABASE_URL", u.adresse())
            .env("FB_MANDANT", "ppc")
            .env("FB_INGEST_SOCKET", dir.join("bus.sock"))
            .env("FB_INGEST_VINS", vin)
            .env("CREDENTIALS_DIRECTORY", dir)
            .stderr(
                std::fs::File::options()
                    .create(true)
                    .append(true)
                    .open(dir.join("log"))
                    .unwrap(),
            )
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    warten("fb-ingest startet nicht", || {
        std::os::unix::net::UnixStream::connect(dir.join("bus.sock")).is_ok()
    });
    k
}

/// Simuliertes Fahrzeug → Teslas `fleet-telemetry` → `fb-ingest` → Journal.
/// Mittendrin wird `fb-ingest` hart beendet und neu gestartet.
#[test]
fn durchgehend_mit_echtem_server() {
    let Some(programm) = std::env::var_os("FLEET_TELEMETRY_BIN") else {
        eprintln!("übersprungen: FLEET_TELEMETRY_BIN fehlt");
        return;
    };
    let Some(mut u) = Umgebung::neu() else { return };
    let s = Szenario::laden("T-FAHRT-06").unwrap();
    let vins: Vec<&str> = s.fahrzeuge.iter().map(|f| f.vin.as_str()).collect();
    let dir = std::env::temp_dir().join(format!("fb-ingest-{}", Uuid::new_v4().simple()));
    let satz = tesla_sim::zertifikate::erzeugen("tm.sim.test", &vins).unwrap();
    satz.speichern(&dir).unwrap();
    let ordner = Ordner(dir.clone());
    let geheim = dir.join("hauptschluessel");
    let hex: String = u.schluessel.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(&geheim, hex).unwrap();
    std::fs::set_permissions(&geheim, std::fs::Permissions::from_mode(0o400)).unwrap();

    let mut ingest = ingest_starten(&u, &dir, vins[0]);
    let rechte = std::fs::metadata(dir.join("bus.sock"))
        .unwrap()
        .permissions();
    assert_eq!(rechte.mode() & 0o777, 0o660);

    // Die ausgelieferte Konfiguration, nur mit anderen Pfaden.
    let mut konfig: Value =
        serde_json::from_str(include_str!("../../../deploy/fleet-telemetry/config.json")).unwrap();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    konfig["port"] = port.into();
    konfig["redis"]["addrs"] = json!([dir.join("bus.sock")]);
    konfig["tls"] = json!({
        "server_cert": dir.join("server.pem"), "server_key": dir.join("server.key"),
        "ca_file": dir.join("fahrzeug-ca.pem"),
    });
    std::fs::write(dir.join("config.json"), konfig.to_string()).unwrap();
    let server_log = std::fs::File::create(dir.join("server.log")).unwrap();
    let _server = Beenden(
        Command::new(programm)
            .arg("-config")
            .arg(dir.join("config.json"))
            .stdout(server_log.try_clone().unwrap())
            .stderr(server_log)
            .spawn()
            .unwrap(),
    );
    let adresse = format!("127.0.0.1:{port}");
    warten("fleet-telemetry startet nicht", || {
        TcpStream::connect(&adresse).is_ok()
    });

    let senden = |n: usize| -> Result<Bilanz, String> {
        let f = &s.fahrzeuge[n];
        Sender::neu(
            &f.vin,
            f.vin_im_inhalt.as_deref(),
            &satz.fahrzeuge[n].1,
            Ziel {
                adresse: adresse.clone(),
                servername: "tm.sim.test".into(),
                ca: satz.server_ca.clone(),
            },
            Tempo {
                faktor: 0,
                versuche: 6,
            },
        )?
        .senden(&alle(&s, n))
    };
    let menge = alle(&s, 0).len();
    std::thread::scope(|t| {
        let fahrzeug = t.spawn(|| senden(0));
        warten("keine Rohsignale", || {
            u.zahl("SELECT count(*) FROM roh.signal") >= menge as i64 / 4
        });
        ingest.0.kill().unwrap();
        ingest.0.wait().unwrap();
        assert!(
            u.zahl("SELECT count(*) FROM roh.signal") < menge as i64,
            "zu spät beendet"
        );
        std::thread::sleep(Duration::from_secs(1));
        ingest = ingest_starten(&u, &dir, vins[0]);
        let b = fahrzeug.join().unwrap().unwrap();
        assert_eq!((b.bestaetigt, b.abgelehnt), (menge as u64, 0));
    });
    assert_eq!(u.zahl("SELECT count(*) FROM roh.signal"), menge as i64);
    assert_eq!(u.journal(), erwartet(&s));

    // T-FAHRT-06: Das zweite Fahrzeug steht nicht auf der Liste.
    let b = senden(1).unwrap();
    assert_eq!(b.abgelehnt, 0, "wird nicht endlos wiederholt");
    assert_eq!(u.zahl("SELECT count(*) FROM roh.signal"), menge as i64);
    let log = std::fs::read_to_string(dir.join("log")).unwrap();
    assert!(
        log.contains("ALARM") && log.contains(&vins[1][13..]),
        "{log}"
    );
    assert!(!log.contains(vins[1]) && !log.contains(vins[0]), "{log}");
    drop(ordner);
}
