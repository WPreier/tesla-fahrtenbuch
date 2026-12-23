//! Aufruf siehe `ledger.aufruf` in `texte/cli/`.
//!
//! Rückgabewert 0 = in Ordnung, 1 = Fehler, 2 = falscher Aufruf.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fb_ledger::journal::{self, Antrag};
use fb_ledger::schluessel::{Hauptschluessel, zufall};
use fb_ledger::{migration, verbindung};
use fb_texte::text;
use zeroize::Zeroizing;

fn main() -> ExitCode {
    fb_texte::aus_umgebung();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ergebnis = match args.as_slice() {
        ["--version"] => {
            println!("fb-ledger {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["migrieren"] => migrieren(),
        ["zuruecknehmen"] => zuruecknehmen(),
        ["hauptschluessel", datei] => hauptschluessel_anlegen(Path::new(datei)),
        ["buchen"] => buchen(),
        ["export"] => export("1"),
        ["export", ab] => export(ab),
        ["schluessel-vernichten", mandant, jahr, monat, grund] => {
            vernichten(mandant, jahr, monat, grund)
        }
        _ => {
            eprintln!("{}", text("ledger.aufruf", &[]));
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

fn umgebung(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| text("ledger.umgebung", &[("name", &name)]))
}

fn datenbank() -> Result<postgres::Client, String> {
    verbindung::verbinden(&umgebung("FB_DATABASE_URL")?)
}

fn hauptschluessel() -> Result<Hauptschluessel, String> {
    let pfad = match std::env::var("FB_HAUPTSCHLUESSEL") {
        Ok(p) => PathBuf::from(p),
        // systemd: LoadCredentialEncrypted=hauptschluessel:… (docs/21)
        Err(_) => match std::env::var("CREDENTIALS_DIRECTORY") {
            Ok(d) => Path::new(&d).join("hauptschluessel"),
            Err(_) => return Err(text("ledger.umgebung", &[("name", &"FB_HAUPTSCHLUESSEL")])),
        },
    };
    Hauptschluessel::aus_datei(&pfad)
}

fn migrieren() -> Result<(), String> {
    let l = migration::migrieren(&mut datenbank()?).map_err(|e| e.to_string())?;
    println!(
        "{}",
        text(
            "ledger.m_ok",
            &[
                ("neu", &l.angewendet.len()),
                ("da", &l.schon_da.len()),
                ("neuere", &l.neuere.len()),
            ],
        )
    );
    Ok(())
}

fn zuruecknehmen() -> Result<(), String> {
    let n = migration::zuruecknehmen(&mut datenbank()?).map_err(|e| e.to_string())?;
    println!("{}", text("ledger.m_zurueck", &[("nummer", &n)]));
    Ok(())
}

fn hauptschluessel_anlegen(pfad: &Path) -> Result<(), String> {
    let bytes = Zeroizing::new(zufall::<32>()?);
    let haupt = Hauptschluessel::neu(*bytes)?;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true); // nie einen vorhandenen Schlüssel überschreiben
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o400);
    }
    let zeige = pfad.display();
    let hex = Zeroizing::new(hex::encode(*bytes));
    let mut datei = o.open(pfad).map_err(|e| format!("{zeige}: {e}"))?;
    datei
        .write_all(hex.as_bytes())
        .and_then(|()| datei.sync_all())
        .map_err(|e| format!("{zeige}: {e}"))?;
    println!(
        "{}",
        text(
            "ledger.haupt_ok",
            &[("kennung", &haupt.kennung()), ("datei", &zeige)]
        )
    );
    Ok(())
}

/// Bucht alle Anträge der Standardeingabe in einer Transaktion: alle oder keiner.
fn buchen() -> Result<(), String> {
    let haupt = hauptschluessel()?;
    let mut c = datenbank()?;
    let mut tx = c.transaction().map_err(|e| e.to_string())?;
    let (mut neu, mut alt) = (0u64, 0u64);
    for (i, zeile) in std::io::stdin().lock().lines().enumerate() {
        let zeile = zeile.map_err(|e| e.to_string())?;
        if zeile.trim().is_empty() {
            continue;
        }
        let an_zeile =
            |e: &dyn std::fmt::Display| text("ledger.zeile", &[("nr", &(i + 1)), ("fehler", e)]);
        let antrag: Antrag = serde_json::from_str(&zeile).map_err(|e| an_zeile(&e))?;
        if journal::buchen(&mut tx, &haupt, &antrag)
            .map_err(|e| an_zeile(&e))?
            .neu
        {
            neu += 1;
        } else {
            alt += 1;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    println!(
        "{}",
        text("ledger.gebucht", &[("neu", &neu), ("alt", &alt)])
    );
    Ok(())
}

fn export(ab: &str) -> Result<(), String> {
    let ab: i64 = ab
        .parse()
        .map_err(|_| text("ledger.form", &[("feld", &"ab_seq")]))?;
    let mut aus = std::io::BufWriter::new(std::io::stdout().lock());
    journal::export_jsonl(&mut datenbank()?, ab, &mut aus).map_err(|e| e.to_string())?;
    aus.flush().map_err(|e| e.to_string())
}

fn vernichten(mandant: &str, jahr: &str, monat: &str, grund: &str) -> Result<(), String> {
    let jahr: i32 = jahr
        .parse()
        .map_err(|_| text("ledger.form", &[("feld", &"jahr")]))?;
    let g = journal::schluessel_vernichten(
        &mut datenbank()?,
        &hauptschluessel()?,
        mandant,
        jahr,
        monat,
        grund,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{}",
        text(
            "ledger.vernichtet_ok",
            &[("mandant", &mandant), ("jahr", &jahr), ("seq", &g.seq)]
        )
    );
    Ok(())
}
