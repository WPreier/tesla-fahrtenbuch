//! Aufruf siehe `fleet.aufruf` in `texte/cli/`.
//!
//! Rückgabewert 1 = Fehler, 2 = falscher Aufruf.

use std::process::ExitCode;
use std::time::Duration;

use fb_fleet::dienst::{Dienst, Einstellungen, Hinweis};
use fb_texte::text;
use jiff::Timestamp;

/// Abstand, in dem nach Aufträgen gesehen wird.
const TAKT: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    fb_texte::aus_umgebung();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ergebnis = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => laufen(),
        ["--version"] => {
            println!("fb-fleet {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprintln!("{}", text("fleet.aufruf", &[]));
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

fn laufen() -> Result<(), String> {
    let mut d = Dienst::neu(Einstellungen::aus_umgebung()?)?;
    let version = env!("CARGO_PKG_VERSION");
    println!("{}", text("fleet.bereit", &[("version", &version)]));
    loop {
        for h in d.schritt(Timestamp::now())? {
            match h {
                Hinweis::Verbunden => println!("{}", text("fleet.verbunden", &[])),
                Hinweis::Getrennt => println!("{}", text("fleet.getrennt", &[])),
                Hinweis::Abgeglichen { fahrzeuge, neu } => println!(
                    "{}",
                    text(
                        "fleet.abgeglichen",
                        &[("fahrzeuge", &fahrzeuge), ("neu", &neu)]
                    )
                ),
                Hinweis::Abgelehnt(g) => eprintln!("{}", text("fleet.abgelehnt", &[("grund", &g)])),
                Hinweis::Fehler(w) => eprintln!("{}", text("fleet.fehler", &[("wort", &w)])),
            }
        }
        std::thread::sleep(TAKT);
    }
}
