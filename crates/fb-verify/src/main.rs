//! Aufruf:
//!
//! ```text
//! fb-verify vektoren testdaten/journal-vektoren-v1.json
//! fb-verify kette export.jsonl        (Fahrtenbuch fb/1 oder Vertrag v1, wird erkannt)
//! fb-verify siegel <siegelordner> export.jsonl <schluessel.oeffentlich.json>...
//! ```
//!
//! Sprache der Meldungen: `FB_LANG=en` oder nach `LANG` (Kapitel 26).
//! Rückgabewert 0 = in Ordnung, 1 = Bruch gefunden, 2 = Aufruf- oder Lesefehler.

use std::process::ExitCode;

use fb_texte::text;

fn main() -> ExitCode {
    fb_texte::aus_umgebung();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("siegel") && args.len() >= 4 {
        return siegel(&args[1], &args[2], &args[3..]);
    }
    let (art, pfad) = match args.as_slice() {
        [a, p] if a == "vektoren" || a == "kette" => (a.as_str(), p.as_str()),
        [a] if a == "--version" => {
            println!("fb-verify {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{}", text("verify.aufruf", &[]));
            return ExitCode::from(2);
        }
    };
    let inhalt = match std::fs::read_to_string(pfad) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{pfad}: {e}");
            return ExitCode::from(2);
        }
    };
    if art == "kette" && fb_verify::fb1::erkannt(&inhalt) {
        return match fb_verify::fb1::jsonl_lesen(&inhalt) {
            Ok(z) => ausgeben(fb_verify::fb1::pruefen(&z)),
            Err(e) => {
                eprintln!("{pfad}: {e}");
                ExitCode::from(2)
            }
        };
    }
    let zeilen = match art {
        "vektoren" => fb_verify::vektoren_lesen(&inhalt),
        _ => fb_verify::jsonl_lesen(&inhalt),
    };
    let zeilen = match zeilen {
        Ok(z) => z,
        Err(e) => {
            eprintln!("{pfad}: {e}");
            return ExitCode::from(2);
        }
    };
    ausgeben(fb_verify::kette_pruefen(&zeilen))
}

fn ausgeben(ergebnis: Result<fb_verify::Bericht, fb_verify::Befund>) -> ExitCode {
    match ergebnis {
        Ok(b) => {
            println!(
                "{}",
                text(
                    "verify.kette_ok",
                    &[
                        ("anzahl", &b.anzahl),
                        ("seq", &b.letzte_seq),
                        ("hash", &b.letzter_hash)
                    ]
                )
            );
            ExitCode::SUCCESS
        }
        Err(f) => {
            println!("{f}");
            ExitCode::from(1)
        }
    }
}

fn siegel(ordner: &str, export: &str, schluessel: &[String]) -> ExitCode {
    let lesen = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    let ergebnis = (|| -> Result<Result<String, String>, String> {
        let zeilen = fb_verify::jsonl_lesen(&lesen(export)?)?;
        let mut schl = Vec::new();
        for p in schluessel {
            schl.push(serde_json::from_str(&lesen(p)?).map_err(|e| format!("{p}: {e}"))?);
        }
        let mut dateien: Vec<_> = std::fs::read_dir(ordner)
            .map_err(|e| format!("{ordner}: {e}"))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("siegel-") && n.ends_with(".json"))
            })
            .collect();
        dateien.sort();
        let mut siegel = Vec::new();
        for p in &dateien {
            let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            siegel.push(serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))?);
        }
        if let Err(b) = fb_verify::kette_pruefen(&zeilen) {
            return Ok(Err(b.to_string()));
        }
        Ok(match fb_verify::siegel::pruefen(&siegel, &zeilen, &schl) {
            Ok(b) => Ok(text(
                "verify.siegel_ok",
                &[("anzahl", &b.anzahl), ("seq", &b.gesiegelt_bis_seq)],
            )),
            Err(f) => Err(f.to_string()),
        })
    })();
    match ergebnis {
        Ok(Ok(t)) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Ok(Err(t)) => {
            println!("{t}");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
