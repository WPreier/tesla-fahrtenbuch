//! ```text
//! fb-signer schluessel-erzeugen <id> <zweck> <ordner>
//!     legt <id>.geheim.json (0600) und <id>.oeffentlich.json an
//! fb-signer siegeln <geheim.json> <zustandsordner> < siegelkoerper.json > siegel.json
//! fb-signer dienst <adresse> <clients.json> <zustandsordner> <geheim.json>...
//!     Netzdienst der Signier-VM (Protokoll v1, docs/schnittstellen/signierdienst.md)
//! fb-signer geheimnis
//!     neues Client-Geheimnis (32 Bytes, hex) für clients.json und die App-VM
//! ```
//! Sprache der Meldungen: `FB_LANG=en` oder nach `LANG` (Kapitel 26).
//! Zwecke: journal, seitenmanifest, buerf, release.

use std::io::Read;
use std::process::ExitCode;

use fb_siegel::{Schluesselpaar, Siegelkoerper, Zweck};
use fb_signer::Signierer;
use fb_texte::text;

fn main() -> ExitCode {
    fb_texte::aus_umgebung();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let ergebnis = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] => {
            println!("fb-signer {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["schluessel-erzeugen", id, zweck, ordner] => erzeugen(id, zweck, ordner),
        ["siegeln", geheim, ordner] => siegeln(geheim, ordner),
        ["dienst", adresse, clients, ordner, geheim @ ..] if !geheim.is_empty() => {
            dienst(adresse, clients, ordner, geheim)
        }
        ["geheimnis"] => geheimnis(),
        _ => Err(text("signer.aufruf", &[])),
    };
    match ergebnis {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn erzeugen(id: &str, zweck: &str, ordner: &str) -> Result<(), String> {
    let zweck: Zweck = serde_json::from_value(serde_json::Value::String(zweck.into()))
        .map_err(|_| text("signer.zweck", &[("zweck", &zweck)]))?;
    let paar = Schluesselpaar::erzeugen(id, zweck)?;
    let dir = std::path::Path::new(ordner);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let geheim = dir.join(format!("{id}.geheim.json"));
    if geheim.exists() {
        return Err(text("signer.gibt_es", &[("datei", &geheim.display())]));
    }
    schreiben_0600(&geheim, paar.als_json_geheim().as_bytes())?;
    let oeff = serde_json::to_string_pretty(&paar.oeffentlich()?).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{id}.oeffentlich.json")), oeff).map_err(|e| e.to_string())?;
    eprintln!(
        "{}",
        text("signer.angelegt", &[("id", &id), ("ordner", &ordner)])
    );
    Ok(())
}

#[cfg(unix)]
fn schreiben_0600(p: &std::path::Path, b: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(b).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn schreiben_0600(p: &std::path::Path, b: &[u8]) -> Result<(), String> {
    std::fs::write(p, b).map_err(|e| e.to_string())
}

fn siegeln(geheim: &str, ordner: &str) -> Result<(), String> {
    let inhalt = std::fs::read_to_string(geheim).map_err(|e| format!("{geheim}: {e}"))?;
    let paar = Schluesselpaar::aus_json(&inhalt)?;
    let mut ein = String::new();
    std::io::stdin()
        .read_to_string(&mut ein)
        .map_err(|e| e.to_string())?;
    let k: Siegelkoerper = serde_json::from_str(&ein).map_err(|e| e.to_string())?;
    let s = Signierer::neu(paar, ordner)
        .and_then(|s| s.siegel_signieren(&k))
        .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn dienst(adresse: &str, clients: &str, ordner: &str, geheim: &[&str]) -> Result<(), String> {
    let clients: fb_signer::dienst::Clients = serde_json::from_str(
        &std::fs::read_to_string(clients).map_err(|e| format!("{clients}: {e}"))?,
    )
    .map_err(|e| format!("{clients}: {e}"))?;
    let mut signierer = Vec::new();
    for g in geheim {
        let paar = Schluesselpaar::aus_json(
            &std::fs::read_to_string(g).map_err(|e| format!("{g}: {e}"))?,
        )?;
        // Je Zweck ein eigener Zustandsordner.
        let unter = std::path::Path::new(ordner).join(format!("{:?}", paar.zweck).to_lowercase());
        signierer.push(Signierer::neu(paar, unter).map_err(|e| e.to_string())?);
    }
    let d = fb_signer::dienst::Dienst::neu(signierer, clients)?;
    eprintln!(
        "{}",
        text(
            "signer.lauscht",
            &[
                ("version", &env!("CARGO_PKG_VERSION")),
                ("adresse", &adresse)
            ]
        )
    );
    d.laufen(adresse)
}

fn geheimnis() -> Result<(), String> {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|e| e.to_string())?;
    println!("{}", hex::encode(b));
    Ok(())
}
