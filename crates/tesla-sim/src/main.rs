//! Befehlszeile des Simulators. Nur für Entwicklung und Tests, daher nur Deutsch.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use tesla_sim::fleet_api::{self, AUDIENCE, CLIENT_GEHEIMNIS, CLIENT_ID, FleetApi};
use tesla_sim::sender::{Sender, Tempo, Ziel};
use tesla_sim::szenario::{Szenario, eingebaute};
use tesla_sim::telemetrie::{Takte, zustellungen};
use tesla_sim::{mock, zertifikate};

const AUFRUF: &str = "Aufruf:
  tesla-sim szenarien
  tesla-sim signale <Szenario>
  tesla-sim zertifikate <Szenario> <Servername> <neues Verzeichnis>
  tesla-sim senden <Szenario> <Host:Port> <Servername> <Zertifikate> [Zeitfaktor]
  tesla-sim mock [Szenario [127.0.0.1:Port [Host:Port Servername Zertifikate]]]
  tesla-sim mock <Szenario> <127.0.0.1:Port> <Socket von fb-ingest>
  tesla-sim api <Szenario> <127.0.0.1:Port> <Rücksprungadresse>

<Szenario> = Kennung (z. B. T-FAHRT-01) oder JSON-Datei.
mock: Fahrzeug in echter Zeit mit Bedienseite, ohne Angabe HEDWIG auf 127.0.0.1:8600;
TESLA_SIM_RUECKSPRUNG = erlaubte Rücksprungadresse der Anmeldung;
TESLA_SIM_KM_DATEI = merkt sich dort den Kilometerstand über Neustarts hinweg;
mit Host, Servername und Zertifikaten sendet es auch laufend Telemetrie.
Zeitfaktor 60 = eine Stunde in einer Minute; ohne Angabe wird ohne Pausen gesendet.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ergebnis = match args.as_slice() {
        ["--version"] => {
            println!("tesla-sim {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["szenarien"] => szenarien(),
        ["signale", s] => signale(s),
        ["zertifikate", s, name, dir] => zertifikate_anlegen(s, name, Path::new(dir)),
        ["senden", s, adresse, name, dir] => senden(s, adresse, name, Path::new(dir), "0"),
        ["senden", s, adresse, name, dir, faktor] => {
            senden(s, adresse, name, Path::new(dir), faktor)
        }
        ["mock"] => mock("HEDWIG", "127.0.0.1:8600", Weg::Keiner),
        ["mock", s] => mock(s, "127.0.0.1:8600", Weg::Keiner),
        ["mock", s, adresse] => mock(s, adresse, Weg::Keiner),
        #[cfg(unix)]
        ["mock", s, adresse, sockel] => mock(s, adresse, Weg::Direkt(sockel)),
        ["mock", s, adresse, host, name, dir] => mock(s, adresse, Weg::Server(host, name, dir)),
        ["api", s, adresse, ruecksprung] => api(s, adresse, ruecksprung),
        _ => {
            eprintln!("{AUFRUF}");
            return ExitCode::from(2);
        }
    };
    match ergebnis {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn szenarien() -> Result<(), String> {
    for s in eingebaute()? {
        println!("{:<12} {}", s.kennung, s.beschreibung);
    }
    Ok(())
}

/// Eine JSON-Zeile je Zustellung.
fn signale(name: &str) -> Result<(), String> {
    let s = Szenario::laden(name)?;
    let takte = Takte::projekt()?;
    let mut aus = std::io::stdout().lock();
    for f in &s.fahrzeuge {
        for z in zustellungen(&s, f, &takte) {
            match writeln!(aus, "{}", z.als_json(&f.vin)) {
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => return Ok(()),
                r => r.map_err(|e| e.to_string())?,
            }
        }
    }
    Ok(())
}

fn zertifikate_anlegen(name: &str, server: &str, dir: &Path) -> Result<(), String> {
    let s = Szenario::laden(name)?;
    let vins: Vec<&str> = s.fahrzeuge.iter().map(|f| f.vin.as_str()).collect();
    zertifikate::erzeugen(server, &vins)?.speichern(dir)?;
    println!("{} Fahrzeugzertifikate in {}", vins.len(), dir.display());
    Ok(())
}

fn senden(name: &str, adresse: &str, server: &str, dir: &Path, faktor: &str) -> Result<(), String> {
    let s = Szenario::laden(name)?;
    let takte = Takte::projekt()?;
    let faktor = faktor
        .parse()
        .map_err(|_| format!("Zeitfaktor „{faktor}“ ist keine ganze Zahl"))?;
    let ziel = ziel(adresse, server, dir)?;
    let tempo = Tempo {
        faktor,
        versuche: 8,
    };
    // Alle Fahrzeuge gleichzeitig, wie in Wirklichkeit.
    let ergebnisse: Vec<Result<(), String>> = std::thread::scope(|t| {
        let laeufe: Vec<_> = s
            .fahrzeuge
            .iter()
            .map(|f| {
                let (s, takte, ziel) = (&s, &takte, ziel.clone());
                t.spawn(move || {
                    let paar = zertifikate::paar_lesen(dir, &f.vin)?;
                    let sender =
                        Sender::neu(&f.vin, f.vin_im_inhalt.as_deref(), &paar, ziel, tempo)?;
                    let b = sender.senden(&zustellungen(s, f, takte))?;
                    println!(
                        "{}: {} bestätigt, {} abgelehnt, {} Verbindungen",
                        f.vin, b.bestaetigt, b.abgelehnt, b.verbindungen
                    );
                    Ok(())
                })
            })
            .collect();
        laeufe
            .into_iter()
            .map(|l| l.join().unwrap_or_else(|_| Err("Sender abgestürzt".into())))
            .collect()
    });
    ergebnisse.into_iter().collect()
}

fn ziel(adresse: &str, server: &str, dir: &Path) -> Result<Ziel, String> {
    let ca = dir.join("server-ca.pem");
    Ok(Ziel {
        adresse: adresse.into(),
        servername: server.into(),
        ca: std::fs::read_to_string(&ca).map_err(|e| format!("{}: {e}", ca.display()))?,
    })
}

/// Wohin der Mock-Dienst seine Telemetrie sendet.
enum Weg<'a> {
    Keiner,
    /// Host und Port, Servername, Zertifikate.
    Server(&'a str, &'a str, &'a str),
    #[cfg(unix)]
    Direkt(&'a str),
}

fn mock(name: &str, adresse: &str, telemetrie: Weg<'_>) -> Result<(), String> {
    let mut s = Szenario::laden(name)?;
    mock::ab_jetzt(&mut s);
    let km_datei = std::env::var_os("TESLA_SIM_KM_DATEI").map(std::path::PathBuf::from);
    let km_mindestens = std::env::var("TESLA_SIM_KM_MINDESTENS")
        .ok()
        .and_then(|m| m.parse().ok())
        .unwrap_or(0);
    mock::km_fortsetzen(&mut s, km_datei.as_deref(), km_mindestens);
    let server = oeffnen(adresse)?;
    let ruecksprung = std::env::var("TESLA_SIM_RUECKSPRUNG")
        .unwrap_or_else(|_| "http://127.0.0.1:8080/anmeldung/tesla".into());
    let mut api = FleetApi::neu(&s, &ruecksprung);
    if !matches!(telemetrie, Weg::Keiner) {
        api = api.nur_echtzeit();
    }
    let api = Arc::new(api);
    #[cfg(unix)]
    if let Weg::Direkt(sockel) = telemetrie {
        for f in &s.fahrzeuge {
            mock::direkt_starten(api.clone(), f.vin.clone(), Takte::projekt()?, sockel.into());
        }
    }
    if let Weg::Server(host, server, dir) = telemetrie {
        let dir = Path::new(dir);
        let ziel = ziel(host, server, dir)?;
        let tempo = Tempo {
            faktor: 0,
            versuche: u32::MAX,
        };
        for f in &s.fahrzeuge {
            let paar = zertifikate::paar_lesen(dir, &f.vin)?;
            let sender = Sender::neu(&f.vin, None, &paar, ziel.clone(), tempo)?;
            mock::telemetrie_starten(api.clone(), f.vin.clone(), Takte::projekt()?, sender);
        }
    }
    mock::uhr_starten(api.clone(), 1);
    if let Some(datei) = km_datei {
        mock::km_merken(api.clone(), datei);
    }
    println!(
        "Bedienseite und Fleet API auf http://{}",
        server.server_addr()
    );
    println!("client_id {CLIENT_ID}, client_secret {CLIENT_GEHEIMNIS}, audience {AUDIENCE}");
    println!("Rücksprungadresse {ruecksprung}. Beenden mit Strg+C.");
    fleet_api::bedienen(&api, &server);
    Ok(())
}

fn oeffnen(adresse: &str) -> Result<tiny_http::Server, String> {
    let a = adresse
        .parse()
        .map_err(|_| format!("„{adresse}“ ist keine Adresse wie 127.0.0.1:8600"))?;
    fleet_api::oeffnen(a)
}

fn api(name: &str, adresse: &str, ruecksprung: &str) -> Result<(), String> {
    let s = Szenario::laden(name)?;
    let server = oeffnen(adresse)?;
    println!("Fleet API auf http://{}", server.server_addr());
    println!("client_id {CLIENT_ID}, client_secret {CLIENT_GEHEIMNIS}, audience {AUDIENCE}");
    fleet_api::bedienen(&Arc::new(FleetApi::neu(&s, ruecksprung)), &server);
    Ok(())
}
