//! ```text
//! fb-site bauen     schreibt site/ neu aus texte/
//! fb-site pruefen   meldet Seiten, die nicht zu texte/ passen (ändert nichts)
//! fb-site stand     zeigt je Sprache, welche Seiten übersetzt sind
//! ```
//! Aufruf im Wurzelordner des Repositorys. Rückgabewert 0 = in Ordnung,
//! 1 = Abweichung, 2 = Fehler.

use std::path::Path;
use std::process::ExitCode;

use fb_site::{Quellen, SEITEN};

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match lauf(&a) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn lauf(a: &[String]) -> Result<bool, String> {
    let wurzel = Path::new(".");
    let befehl = match a {
        [b] => b.as_str(),
        _ => "",
    };
    if !matches!(befehl, "bauen" | "pruefen" | "stand") {
        return Err("Aufruf: fb-site bauen | pruefen | stand".into());
    }
    let q = Quellen::laden(wurzel)?;
    if befehl == "stand" {
        for s in &q.sprachen {
            let fehlt: Vec<&str> = SEITEN
                .iter()
                .filter(|z| !q.vollstaendig(**z, &s.code))
                .map(|z| z.name)
                .collect();
            let stand = if fehlt.is_empty() {
                "vollständig".to_string()
            } else {
                format!("englischer Ersatz: {}", fehlt.join(", "))
            };
            println!("{} {}: {stand}", s.code, s.name);
        }
        return Ok(true);
    }
    let mut gleich = true;
    let seiten = q.bauen()?;
    for (pfad, inhalt) in &seiten {
        let ziel = wurzel.join(pfad);
        if std::fs::read_to_string(&ziel).is_ok_and(|alt| alt == *inhalt) {
            continue;
        }
        gleich = false;
        println!("{}", pfad.display());
        if befehl == "bauen" {
            if let Some(o) = ziel.parent() {
                std::fs::create_dir_all(o).map_err(|e| format!("{}: {e}", o.display()))?;
            }
            std::fs::write(&ziel, inhalt).map_err(|e| format!("{}: {e}", ziel.display()))?;
        }
    }
    println!("{} Seiten, {} Sprachen", seiten.len(), q.sprachen.len());
    Ok(gleich || befehl == "bauen")
}
