//! Aufruf siehe `ingest.aufruf` in `texte/cli/`.
//!
//! Rückgabewert 1 = Fehler beim Start, 2 = falscher Aufruf.

use std::process::ExitCode;

use fb_ingest::dienst::{Einstellungen, laufen};
use fb_texte::text;

fn main() -> ExitCode {
    fb_texte::aus_umgebung();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => match Einstellungen::aus_umgebung().and_then(laufen) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        ["--version"] => {
            println!("fb-ingest {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{}", text("ingest.aufruf", &[]));
            ExitCode::from(2)
        }
    }
}
