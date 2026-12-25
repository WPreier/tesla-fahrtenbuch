//! Aufruf siehe `api.aufruf` in `texte/cli/`.
//!
//! Rückgabewert 1 = Fehler, 2 = falscher Aufruf.

use std::process::ExitCode;
use std::sync::Arc;

use fb_api::dienst::{Angaben, Dienst};
use fb_api::einstellungen::Einstellungen;
use fb_api::netz;
use fb_api::zugang::Rolle;
use fb_texte::text;

fn main() -> ExitCode {
    fb_texte::aus_umgebung();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ergebnis = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => laufen(),
        ["einladen", name] => einladen(name, Rolle::Verwaltung),
        ["einladen", name, "fahrer"] => einladen(name, Rolle::Fahrer),
        ["--version"] => {
            println!("fb-api {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprintln!("{}", text("api.aufruf", &[]));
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

fn dienst(e: Einstellungen) -> Result<Dienst, String> {
    Dienst::neu(Angaben {
        adresse: e.adresse,
        mandant: e.mandant,
        haupt: e.haupt,
        partei: e.partei,
        tesla: e.tesla,
    })
}

/// Der erste Zugang entsteht am Server, alle weiteren in der Oberfläche.
fn einladen(name: &str, rolle: Rolle) -> Result<(), String> {
    let link = dienst(Einstellungen::aus_umgebung()?)?
        .person_anlegen(name, rolle)
        .map_err(|n| n.intern.unwrap_or_else(|| n.grund.into()))?;
    println!("{}", text("api.eingeladen", &[("link", &link)]));
    Ok(())
}

fn laufen() -> Result<(), String> {
    let e = Einstellungen::aus_umgebung()?;
    let (lauschen, site) = (e.lauschen, e.site.clone());
    let oberflaeche = e.partei.origins[0].clone();
    let d = Arc::new(dienst(e)?);
    let server = tiny_http::Server::http(lauschen).map_err(|e| format!("{lauschen}: {e}"))?;
    println!(
        "{}",
        text(
            "api.bereit",
            &[
                ("version", &env!("CARGO_PKG_VERSION")),
                ("adresse", &lauschen),
                ("oberflaeche", &format!("{oberflaeche}/app/")),
            ]
        )
    );
    netz::takten(d.clone());
    netz::bedienen(&d, &server, site);
    Ok(())
}
