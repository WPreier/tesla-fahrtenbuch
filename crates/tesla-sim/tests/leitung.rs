//! Sender und Fleet API über echte Verbindungen auf dem eigenen Rechner.
//!
//! Der Test gegen Teslas `fleet-telemetry` braucht dessen Programm:
//! `FLEET_TELEMETRY_BIN=/pfad/fleet-telemetry cargo test -p tesla-sim`.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prost::Message as _;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use serde_json::Value;
use tesla_sim::draht::{self, Payload};
use tesla_sim::fleet_api::{self, FleetApi};
use tesla_sim::sender::{Bilanz, Sender, Tempo, Ziel};
use tesla_sim::szenario::Szenario;
use tesla_sim::telemetrie::{Takte, Zustellung, zustellungen};
use tesla_sim::zertifikate::{Satz, erzeugen};
use tungstenite::Message;

const NAME: &str = "tm.sim.test";
const TEMPO: Tempo = Tempo {
    faktor: 0,
    versuche: 3,
};

fn satz(s: &Szenario) -> Satz {
    let vins: Vec<&str> = s.fahrzeuge.iter().map(|f| f.vin.as_str()).collect();
    erzeugen(NAME, &vins).unwrap()
}

fn senden(s: &Szenario, n: usize, satz: &Satz, adresse: &str, ca: &str) -> Result<Bilanz, String> {
    let f = &s.fahrzeuge[n];
    let ziel = Ziel {
        adresse: adresse.into(),
        servername: NAME.into(),
        ca: ca.into(),
    };
    Sender::neu(
        &f.vin,
        f.vin_im_inhalt.as_deref(),
        &satz.fahrzeuge[n].1,
        ziel,
        TEMPO,
    )?
    .senden(&alle(s, n))
}

fn alle(s: &Szenario, n: usize) -> Vec<Zustellung> {
    zustellungen(s, &s.fahrzeuge[n], &Takte::projekt().unwrap())
}

type Empfangen = Arc<Mutex<Vec<(String, Payload)>>>;

/// Empfänger, der Fahrzeugzertifikate verlangt. Nach `trennen_nach` Nachrichten
/// legt er einmal ohne Bestätigung auf.
fn empfaenger(satz: &Satz, trennen_nach: Option<usize>) -> (String, Empfangen) {
    let mut wurzeln = RootCertStore::empty();
    wurzeln
        .add(CertificateDer::from_pem_slice(satz.fahrzeug_ca.as_bytes()).unwrap())
        .unwrap();
    let anbieter = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let pruefer = WebPkiClientVerifier::builder_with_provider(Arc::new(wurzeln), anbieter.clone())
        .build()
        .unwrap();
    let konfig = ServerConfig::builder_with_provider(anbieter)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(pruefer)
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(satz.server.zertifikat.as_bytes()).unwrap()],
            PrivateKeyDer::from_pem_slice(satz.server.schluessel.as_bytes()).unwrap(),
        )
        .unwrap();
    let konfig = Arc::new(konfig);
    let horcher = TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = horcher.local_addr().unwrap().to_string();
    let empfangen = Empfangen::default();
    let liste = empfangen.clone();
    std::thread::spawn(move || {
        let mut trennen = trennen_nach;
        for tcp in horcher.incoming().map_while(Result::ok) {
            let _ = bedienen(tcp, &konfig, &liste, &mut trennen);
        }
    });
    (adresse, empfangen)
}

fn bedienen(
    tcp: TcpStream,
    konfig: &Arc<ServerConfig>,
    liste: &Empfangen,
    trennen: &mut Option<usize>,
) -> Result<(), Box<dyn std::error::Error>> {
    let tls = ServerConnection::new(konfig.clone())?;
    let mut ws = tungstenite::accept(StreamOwned::new(tls, tcp)).map_err(|e| e.to_string())?;
    loop {
        let Message::Binary(b) = ws.read()? else {
            continue;
        };
        let (thema, txid, inhalt) = draht::auspacken(&b).ok_or("Umschlag")?;
        assert_eq!(thema, "V");
        let mut l = liste.lock().unwrap();
        l.push((txid.clone(), Payload::decode(inhalt.as_slice())?));
        if trennen.is_some_and(|n| l.len() == n) {
            *trennen = None;
            return Ok(());
        }
        drop(l);
        ws.send(Message::binary(draht::bestaetigung(&txid, &thema)))?;
    }
}

#[test]
fn alles_kommt_an_auch_nach_abbruch() {
    let s = Szenario::laden("T-FAHRT-01").unwrap();
    let satz = satz(&s);
    let (adresse, empfangen) = empfaenger(&satz, Some(20));
    let b = senden(&s, 0, &satz, &adresse, &satz.server_ca).unwrap();
    let erwartet = alle(&s, 0).len();
    assert_eq!(b.bestaetigt, erwartet as u64);
    assert_eq!((b.verbindungen, b.abgelehnt), (2, 0));
    let l = empfangen.lock().unwrap();
    // Die unbestätigte Nachricht kommt mit derselben Kennung noch einmal.
    assert_eq!(l.len(), erwartet + 1);
    assert_eq!(l[19].0, l[20].0);
    assert!(!l[19].1.is_resend && l[20].1.is_resend);
}

#[test]
fn funkloch_trennt_die_verbindung() {
    let s = Szenario::laden("T-FAHRT-02").unwrap();
    let satz = satz(&s);
    let (adresse, empfangen) = empfaenger(&satz, None);
    let b = senden(&s, 0, &satz, &adresse, &satz.server_ca).unwrap();
    assert_eq!(b.verbindungen, 2);
    let l = empfangen.lock().unwrap();
    let zeiten: Vec<i64> = l
        .iter()
        .map(|(_, p)| p.created_at.unwrap().seconds)
        .collect();
    assert!(zeiten.is_sorted());
}

/// Mock-Dienst: Eine Fahrt von Hand kommt laufend beim Server an.
#[test]
fn mock_sendet_laufend() {
    let mut s = Szenario::laden("HEDWIG").unwrap();
    tesla_sim::mock::ab_jetzt(&mut s);
    let satz = satz(&s);
    let (adresse, empfangen) = empfaenger(&satz, Some(3));
    let vin = s.fahrzeuge[0].vin.clone();
    let api = Arc::new(FleetApi::neu(&s, "https://tfb.example/anmeldung/tesla"));
    let ziel = Ziel {
        adresse,
        servername: NAME.into(),
        ca: satz.server_ca.clone(),
    };
    let sender = Sender::neu(&vin, None, &satz.fahrzeuge[0].1, ziel, TEMPO).unwrap();
    tesla_sim::mock::telemetrie_starten(
        api.clone(),
        vin.clone(),
        Takte::projekt().unwrap(),
        sender,
    );
    tesla_sim::mock::uhr_starten(api.clone(), 300);
    let schritt = serde_json::json!({"vin": vin, "schritt": {
        "tun": "fahren", "nach": {"lat_e6": 47_500_000, "lon_e6": 16_516_700},
        "meter": 5_000, "kmh": 50,
    }});
    let a = fleet_api::Anfrage::neu("POST", "/sim/schritt").mit_json(&schritt);
    assert_eq!(api.behandeln(&a).status, 200);
    let gaenge = || -> Vec<i32> {
        let l = empfangen.lock().unwrap();
        let mut g: Vec<i32> = l
            .iter()
            .flat_map(|(_, p)| &p.data)
            .filter_map(|d| match d.value.as_ref()?.value.as_ref()? {
                draht::Wert::Gang(g) => Some(*g),
                _ => None,
            })
            .collect();
        g.dedup();
        g
    };
    let frist = Instant::now() + Duration::from_secs(20);
    while !gaenge().ends_with(&[5, 2]) {
        assert!(Instant::now() < frist, "{:?}", gaenge());
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn fremde_ca_wird_auf_beiden_seiten_abgelehnt() {
    let s = Szenario::laden("T-FAHRT-04").unwrap();
    let (eigener, fremder) = (satz(&s), satz(&s));
    let (adresse, empfangen) = empfaenger(&eigener, None);
    // Das Fahrzeug vertraut dem Server nicht (T-CA-04).
    assert!(senden(&s, 0, &eigener, &adresse, &fremder.server_ca).is_err());
    // Der Server vertraut dem Fahrzeug nicht.
    assert!(senden(&s, 0, &fremder, &adresse, &eigener.server_ca).is_err());
    assert!(empfangen.lock().unwrap().is_empty());
}

#[test]
fn zertifikate_speichern_und_lesen() {
    let s = Szenario::laden("T-FAHRT-06").unwrap();
    let satz = satz(&s);
    let dir = std::env::temp_dir().join(format!("tesla-sim-{}", uuid::Uuid::new_v4()));
    satz.speichern(&dir).unwrap();
    assert!(satz.speichern(&dir).is_err(), "überschreibt nichts");
    let (vin, paar) = &satz.fahrzeuge[1];
    let gelesen = tesla_sim::zertifikate::paar_lesen(&dir, vin).unwrap();
    assert_eq!(gelesen.schluessel, paar.schluessel);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fleet_api_ueber_http() {
    let s = Szenario::laden("T-FAHRT-01").unwrap();
    let server = fleet_api::oeffnen("127.0.0.1:0".parse().unwrap()).unwrap();
    let basis = format!("http://{}", server.server_addr());
    let api = Arc::new(FleetApi::neu(&s, "https://tfb.example/anmeldung/tesla"));
    std::thread::spawn(move || fleet_api::bedienen(&api, &server));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let mut a = agent
        .post(format!("{basis}/sim/uhr"))
        .send(r#"{"vor_sekunden": 60}"#)
        .unwrap();
    let j: Value = serde_json::from_str(&a.body_mut().read_to_string().unwrap()).unwrap();
    assert_eq!(j["jetzt"], "2026-11-16T06:01:00Z");
    let a = agent
        .get(format!("{basis}/api/1/vehicles"))
        .header("Authorization", "Bearer falsch")
        .call()
        .unwrap();
    assert_eq!(a.status(), 401);
}

struct Beenden(Child);

impl Drop for Beenden {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Teslas Server nimmt die Nachrichten an und liest die richtigen Werte heraus.
#[test]
fn echter_fleet_telemetry_server() {
    let Some(programm) = std::env::var_os("FLEET_TELEMETRY_BIN") else {
        eprintln!("übersprungen: FLEET_TELEMETRY_BIN fehlt");
        return;
    };
    let s = Szenario::laden("T-FAHRT-06").unwrap();
    let satz = satz(&s);
    let dir = std::env::temp_dir().join(format!("tesla-sim-{}", uuid::Uuid::new_v4()));
    satz.speichern(&dir).unwrap();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let konfig = serde_json::json!({
        "host": "127.0.0.1", "port": port, "log_level": "info", "json_log_enable": true,
        "namespace": "sim", "records": {"V": ["logger"]},
        "tls": {
            "server_cert": dir.join("server.pem"), "server_key": dir.join("server.key"),
            "ca_file": dir.join("fahrzeug-ca.pem"),
        },
    });
    let datei = dir.join("config.json");
    std::fs::write(&datei, konfig.to_string()).unwrap();
    let mut kind = Beenden(
        Command::new(programm)
            .arg("-config")
            .arg(&datei)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let zeilen = Arc::new(Mutex::new(Vec::<String>::new()));
    let quellen: [Box<dyn std::io::Read + Send>; 2] = [
        Box::new(kind.0.stdout.take().unwrap()),
        Box::new(kind.0.stderr.take().unwrap()),
    ];
    for q in quellen {
        let zeilen = zeilen.clone();
        std::thread::spawn(move || {
            for z in BufReader::new(q).lines().map_while(Result::ok) {
                zeilen.lock().unwrap().push(z);
            }
        });
    }
    let adresse = format!("127.0.0.1:{port}");
    let frist = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(&adresse).is_err() {
        assert!(Instant::now() < frist, "{:?}", zeilen.lock().unwrap());
        std::thread::sleep(Duration::from_millis(50));
    }

    let mut erwartet = 0;
    for n in 0..2 {
        let b = senden(&s, n, &satz, &adresse, &satz.server_ca).unwrap();
        assert_eq!((b.bestaetigt as usize, b.abgelehnt), (alle(&s, n).len(), 0));
        erwartet += alle(&s, n).len();
    }

    let daten = loop {
        let d: Vec<Value> = zeilen
            .lock()
            .unwrap()
            .iter()
            .filter_map(|z| serde_json::from_str::<Value>(z).ok())
            .filter(|z| z["msg"] == "record_payload")
            .map(|z| z["data"].clone())
            .collect();
        if d.len() >= erwartet || Instant::now() > frist + Duration::from_secs(20) {
            break d;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(daten.len(), erwartet, "{:?}", zeilen.lock().unwrap().last());
    let mut letzte: BTreeMap<String, Value> = BTreeMap::new();
    for d in &daten {
        for (n, w) in d.as_object().unwrap() {
            if d["Vin"] == s.fahrzeuge[0].vin.as_str() {
                letzte.insert(n.clone(), w.clone());
            }
        }
    }
    // Teslas eigener Leser kennt alle 30 Felder und nennt sie gleich.
    assert_eq!(letzte.len(), 30 + 3, "{letzte:?}");
    assert!(
        letzte["Gear"].as_str().unwrap().ends_with('P'),
        "{}",
        letzte["Gear"]
    );
    let km = s.fahrzeuge[0].km_stand_m + 18_400;
    let meilen = format!("{:.6}", letzte["Odometer"].as_f64().unwrap());
    let soll = km * 1_000_000_000 / 1_609_344;
    assert_eq!(
        meilen,
        format!("{}.{:06}", soll / 1_000_000, soll % 1_000_000)
    );
    // T-FAHRT-06: Die gefälschte VIN im Inhalt ersetzt der Server durch die aus dem Zertifikat.
    let vins: std::collections::BTreeSet<&str> =
        daten.iter().map(|d| d["Vin"].as_str().unwrap()).collect();
    assert_eq!(
        vins.into_iter().collect::<Vec<_>>(),
        ["XP7YGTEST00000001", "XP7YGTEST00000009"]
    );
    drop(kind);
    std::fs::remove_dir_all(&dir).unwrap();
}
