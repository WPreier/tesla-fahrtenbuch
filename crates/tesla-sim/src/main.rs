//! Befehlszeile des Simulators. Nur für Entwicklung und Tests, daher nur Deutsch.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use tesla_sim::fleet_api::{self, AUDIENCE, CLIENT_GEHEIMNIS, CLIENT_ID, FleetApi};
use tesla_sim::sender::{Sender, Tempo, Ziel};
use tesla_sim::szenario::{Szenario, eingebaute};
use tesla_sim::telemetrie::{Takte, zustellungen};
use tesla_sim::zertifikate;

const AUFRUF: &str = "Aufruf:
  tesla-sim szenarien
  tesla-sim signale <Szenario>
  tesla-sim zertifikate <Szenario> <Servername> <neues Verzeichnis>
  tesla-sim senden <Szenario> <Host:Port> <Servername> <Zertifikate> [Zeitfaktor]
  tesla-sim api <Szenario> <127.0.0.1:Port> <Rücksprungadresse>

<Szenario> = Kennung (z. B. T-FAHRT-01) oder JSON-Datei.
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
    let ca = dir.join("server-ca.pem");
    let ziel = Ziel {
        adresse: adresse.into(),
        servername: server.into(),
        ca: std::fs::read_to_string(&ca).map_err(|e| format!("{}: {e}", ca.display()))?,
    };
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

fn api(name: &str, adresse: &str, ruecksprung: &str) -> Result<(), String> {
    let s = Szenario::laden(name)?;
    let adresse = adresse
        .parse()
        .map_err(|_| format!("„{adresse}“ ist keine Adresse wie 127.0.0.1:8600"))?;
    let server = fleet_api::oeffnen(adresse)?;
    println!("Fleet API auf http://{}", server.server_addr());
    println!("client_id {CLIENT_ID}, client_secret {CLIENT_GEHEIMNIS}, audience {AUDIENCE}");
    fleet_api::bedienen(&Arc::new(FleetApi::neu(&s, ruecksprung)), &server);
    Ok(())
}
