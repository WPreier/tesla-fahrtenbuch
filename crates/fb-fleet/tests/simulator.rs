//! Der ganze Weg gegen den Simulator: verbinden, Token erneuern, Ladungen
//! buchen, Störungen, Widerruf, trennen.
//!
//! Braucht `FB_TEST_DATABASE_URL` (Superuser eines Wegwerf-Clusters), docs/20.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use fb_fleet::dienst::{Dienst, Einstellungen, Hinweis};
use fb_fleet::tesla::Tesla;
use fb_ledger::fleet::{SCOPES, ZWECK_CODE, ZWECK_FAHRZEUGE, prozent, ruecksprung};
use fb_ledger::schluessel::{Hauptschluessel, entschluesseln, verschluesseln, zufall};
use fb_ledger::{journal, migration};
use fb_uhr::Uhr;
use jiff::{SignedDuration, Timestamp};
use postgres::{Client, Config, NoTls};
use serde_json::{Value, json};
use tesla_sim::fleet_api::{self, AUDIENCE, Anfrage, CLIENT_GEHEIMNIS, CLIENT_ID, FleetApi};
use tesla_sim::szenario::Szenario;
use uuid::Uuid;

const ORIGIN: &str = "https://tfb.ppc.at";

struct Umgebung {
    cfg: Config,
    db: String,
    admin: Client,
    schluessel: [u8; 32],
    api: Arc<FleetApi>,
    server: Arc<tiny_http::Server>,
    vins: BTreeSet<String>,
}

impl Drop for Umgebung {
    fn drop(&mut self) {
        self.server.unblock();
        if let Ok(mut c) = self.cfg.connect(NoTls) {
            let _ = c.batch_execute(&format!("DROP DATABASE {} WITH (FORCE)", self.db));
        }
    }
}

impl Umgebung {
    fn neu(szenario: &str) -> Option<Self> {
        let Ok(url) = std::env::var("FB_TEST_DATABASE_URL") else {
            assert!(std::env::var("CI").is_err(), "Datenbank fehlt in der CI");
            eprintln!("übersprungen: FB_TEST_DATABASE_URL ist nicht gesetzt");
            return None;
        };
        let cfg: Config = url.parse().unwrap();
        let db = format!("fb_test_{}", Uuid::new_v4().simple());
        cfg.connect(NoTls)
            .unwrap()
            .batch_execute(&format!("CREATE DATABASE {db}"))
            .unwrap();
        let mut in_db = cfg.clone();
        in_db.dbname(&db);
        let mut admin = in_db.connect(NoTls).unwrap();
        migration::migrieren(&mut admin).unwrap();
        let s = Szenario::laden(szenario).unwrap();
        let api = Arc::new(FleetApi::neu(&s, &ruecksprung(ORIGIN)));
        let server = Arc::new(fleet_api::oeffnen("127.0.0.1:0".parse().unwrap()).unwrap());
        let (a, sv) = (api.clone(), server.clone());
        std::thread::spawn(move || fleet_api::bedienen(&a, &sv));
        Some(Self {
            cfg,
            db,
            admin,
            schluessel: zufall().unwrap(),
            api,
            server,
            vins: s.fahrzeuge.iter().map(|f| f.vin.clone()).collect(),
        })
    }

    fn haupt(&self) -> Hauptschluessel {
        Hauptschluessel::neu(self.schluessel).unwrap()
    }

    fn einstellungen(&self) -> Einstellungen {
        let postgres::config::Host::Unix(p) = &self.cfg.get_hosts()[0] else {
            panic!("FB_TEST_DATABASE_URL muss auf einen Socket zeigen");
        };
        let port = self.cfg.get_ports().first().copied().unwrap_or(5432);
        let sim = format!("http://{}", self.server.server_addr());
        Einstellungen {
            // Unter der eigenen Rolle, mit nur deren Rechten.
            adresse: format!(
                "host={} port={port} user=fb_fleet dbname={}",
                p.display(),
                self.db
            ),
            mandant: "ppc".into(),
            haupt: self.haupt(),
            vins: self.vins.clone(),
            tesla: Tesla {
                agent: fb_netz::client(&fb_netz::Einstellung::default()).unwrap(),
                anmeldung: sim.clone(),
                api: sim,
                audience: AUDIENCE.into(),
                client_id: CLIENT_ID.into(),
                geheimnis: CLIENT_GEHEIMNIS.to_string().into(),
                ruecksprung: ruecksprung(ORIGIN),
            },
        }
    }

    fn jetzt(&self) -> Timestamp {
        self.api.uhr().jetzt()
    }

    fn vor(&self, stunden: i64) {
        self.api
            .uhr()
            .vorstellen(SignedDuration::from_hours(stunden))
            .unwrap();
    }

    /// Was Browser und `fb-api` tun: zustimmen und den Code ablegen.
    fn zustimmen(&mut self) {
        let a = self.api.behandeln(&Anfrage::neu(
            "GET",
            &format!(
                "/oauth2/v3/authorize?response_type=code&client_id={CLIENT_ID}&redirect_uri={}&scope={}&state=x",
                prozent(&ruecksprung(ORIGIN)),
                prozent(SCOPES)
            ),
        ));
        let ziel = a.kopfzeile("Location").unwrap();
        let code = ziel
            .split_once("code=")
            .unwrap()
            .1
            .split('&')
            .next()
            .unwrap();
        self.code(code);
    }

    fn code(&mut self, code: &str) {
        let c = verschluesseln(
            &self.haupt().ableiten(ZWECK_CODE),
            ZWECK_CODE.as_bytes(),
            code.as_bytes(),
        )
        .unwrap();
        self.admin
            .execute(
                "INSERT INTO fleet.auftrag (art, code) VALUES ('verbinden', $1)",
                &[&c],
            )
            .unwrap();
    }

    fn stand(&mut self) -> (String, Option<String>) {
        let z = self
            .admin
            .query_one("SELECT zustand, fehler FROM fleet.stand", &[])
            .unwrap();
        (z.get(0), z.get(1))
    }

    fn ladungen(&mut self) -> Vec<(String, Value)> {
        let haupt = self.haupt();
        journal::lesen(&mut self.admin, 1, 100)
            .unwrap()
            .iter()
            .filter(|g| g.kopf.typ == "SUPERCHARGER_SITZUNG")
            .map(|g| {
                let v = journal::inhalt(&mut self.admin, &haupt, g).unwrap();
                (g.kopf.monat.clone(), v)
            })
            .collect()
    }
}

#[test]
fn verbinden_abgleichen_erneuern_trennen() {
    let Some(mut u) = Umgebung::neu("T-LADEN-01") else {
        return;
    };
    let mut d = Dienst::neu(u.einstellungen()).unwrap();
    assert!(
        Dienst::neu(u.einstellungen()).is_err(),
        "nur einer je Datenbank"
    );
    assert_eq!(d.schritt(u.jetzt()).unwrap(), []);

    u.vor(24);
    u.zustimmen();
    let l = d.schritt(u.jetzt()).unwrap();
    assert_eq!(
        l,
        [
            Hinweis::Verbunden,
            Hinweis::Abgeglichen {
                fahrzeuge: 1,
                neu: 1
            }
        ]
    );
    assert_eq!(u.stand(), ("verbunden".into(), None));
    let gebucht = u.ladungen();
    assert_eq!(gebucht.len(), 1);
    let v = &gebucht[0].1;
    assert!(v["wh"].as_i64().unwrap() > 0 && v["cent"].as_i64().unwrap() > 0);
    assert_eq!(v["belege"].as_array().unwrap().len(), 1);

    // Die Oberfläche bekommt die Fahrzeuge, die Datenbank sieht sie nicht im Klartext.
    let c: Vec<u8> = u
        .admin
        .query_one("SELECT fahrzeuge FROM fleet.stand", &[])
        .unwrap()
        .get(0);
    let klar = entschluesseln(
        &u.haupt().ableiten(ZWECK_FAHRZEUGE),
        ZWECK_FAHRZEUGE.as_bytes(),
        &c,
    )
    .unwrap();
    let f: Value = serde_json::from_slice(&klar).unwrap();
    assert_eq!(f[0]["vin"], json!(u.vins.first().unwrap()));

    // Bis morgen ist Ruhe; dann mit neuem Token und ohne doppelte Buchung.
    assert_eq!(d.schritt(u.jetzt()).unwrap(), []);
    for _ in 0..3 {
        u.vor(25);
        assert_eq!(
            d.schritt(u.jetzt()).unwrap(),
            [Hinweis::Abgeglichen {
                fahrzeuge: 1,
                neu: 0
            }]
        );
    }
    // Neustart: Das gespeicherte Token gilt weiter.
    drop(d);
    let mut d = Dienst::neu(u.einstellungen()).unwrap();
    assert_eq!(
        d.schritt(u.jetzt()).unwrap(),
        [Hinweis::Abgeglichen {
            fahrzeuge: 1,
            neu: 0
        }]
    );
    assert_eq!(u.ladungen().len(), 1);

    u.admin
        .execute("INSERT INTO fleet.auftrag (art) VALUES ('trennen')", &[])
        .unwrap();
    assert_eq!(d.schritt(u.jetzt()).unwrap(), [Hinweis::Getrennt]);
    assert_eq!(u.stand().0, "getrennt");
    let n: i64 = u
        .admin
        .query_one("SELECT count(*) FROM fleet.zugang", &[])
        .unwrap()
        .get(0);
    assert_eq!(n, 0);
    // Das Fahrtenbuch bleibt.
    assert_eq!(u.ladungen().len(), 1);
}

#[test]
fn stoerung_und_widerruf() {
    let Some(mut u) = Umgebung::neu("T-LADEN-01") else {
        return;
    };
    let mut d = Dienst::neu(u.einstellungen()).unwrap();
    u.vor(24);

    u.code("falsch");
    assert_eq!(
        d.schritt(u.jetzt()).unwrap(),
        [Hinweis::Fehler("anmeldung")]
    );
    assert_eq!(
        u.stand(),
        ("getrennt".into(), Some("anmeldung".into())),
        "ein falscher Code ändert sonst nichts"
    );

    u.zustimmen();
    let stoeren = |status: u16| {
        let mut a = Anfrage::neu("POST", "/sim/stoerung");
        a = a.mit_json(&json!({"status": status, "anzahl": 1, "pfad": "/api/1/vehicles"}));
        assert_eq!(u.api.behandeln(&a).status, 200);
    };
    stoeren(503);
    assert_eq!(
        d.schritt(u.jetzt()).unwrap(),
        [Hinweis::Verbunden, Hinweis::Fehler("stoerung")]
    );
    // Nicht sofort wieder, aber bald.
    assert_eq!(d.schritt(u.jetzt()).unwrap(), []);
    let bald = u.jetzt() + SignedDuration::from_mins(6);
    stoeren(429);
    assert_eq!(d.schritt(bald).unwrap(), [Hinweis::Fehler("zu_viele")]);
    assert_eq!(
        u.stand(),
        ("verbunden".into(), Some("zu_viele".into())),
        "eine Störung trennt nicht"
    );
    u.vor(1);
    assert!(matches!(
        d.schritt(u.jetzt()).unwrap()[..],
        [Hinweis::Abgeglichen { neu: 1, .. }]
    ));
    assert_eq!(u.stand().1, None);

    // Nach mehr als drei Monaten ohne Verbindung gilt das Token nicht mehr.
    u.vor(24 * 100);
    assert_eq!(
        d.schritt(u.jetzt()).unwrap(),
        [Hinweis::Fehler("anmeldung")]
    );
    assert_eq!(u.stand().0, "neu_anmelden");
    assert_eq!(d.schritt(u.jetzt()).unwrap(), []);
}

#[test]
fn fremde_fahrzeuge_und_abgeschlossener_monat() {
    let Some(mut u) = Umgebung::neu("T-LADEN-01") else {
        return;
    };
    u.vor(24);
    let mut e = u.einstellungen();
    e.vins.clear();
    let mut d = Dienst::neu(e).unwrap();
    u.zustimmen();
    d.schritt(u.jetzt()).unwrap();
    assert_eq!(u.ladungen(), [], "nur Fahrzeuge auf der Liste");
    drop(d);

    // Der Monat der Ladung ist schon zu: Sie steht dann im laufenden.
    let start = u.jetzt() - SignedDuration::from_hours(24);
    let monat = start.to_string()[..7].to_string();
    let haupt = u.haupt();
    let a = journal::Antrag {
        event_id: Uuid::new_v4(),
        mandant: "ppc".into(),
        monat: monat.clone(),
        typ: "MONAT_ABGESCHLOSSEN".into(),
        schema: 1,
        inhalt: json!({"durch": "dienst"}),
        bezug: None,
        belege: Vec::new(),
    };
    journal::buchen(&mut u.admin, &haupt, &a).unwrap();
    u.vor(24 * 40);
    let mut d = Dienst::neu(u.einstellungen()).unwrap();
    let l = d.schritt(u.jetzt()).unwrap();
    assert!(
        matches!(l[..], [Hinweis::Abgeglichen { neu: 1, .. }]),
        "{l:?}"
    );
    let g = u.ladungen();
    assert!(g[0].0 > monat);
    assert_eq!(g[0].1["beginn"].as_str().unwrap()[..7], monat);
}

#[test]
fn rechte_der_rolle() {
    let Some(mut u) = Umgebung::neu("T-LADEN-01") else {
        return;
    };
    for (rolle, sql) in [
        ("fb_fleet", "SELECT * FROM journal.ereignis"),
        ("fb_fleet", "SELECT * FROM zugang.person"),
        ("fb_api", "SELECT * FROM fleet.zugang"),
        ("fb_api", "SELECT code FROM fleet.auftrag"),
        ("fb_ingest", "SELECT * FROM fleet.stand"),
    ] {
        let mut tx = u.admin.transaction().unwrap();
        tx.execute(&format!("SET LOCAL ROLE {rolle}"), &[]).unwrap();
        assert!(tx.query(sql, &[]).is_err(), "{rolle}: {sql}");
    }
}
