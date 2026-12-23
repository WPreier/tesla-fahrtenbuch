//! Verbindung zur Datenbank.
//!
//! Dienste und Datenbank laufen auf demselben Rechner und sprechen nur über
//! Unix-Sockets (docs/04); eine Netzadresse wird abgelehnt.

use fb_texte::text;
use postgres::{Client, Config, NoTls};

/// Verbindet nach einer Adresse wie `host=/run/postgresql user=fb_ledger dbname=fahrtenbuch`.
pub fn verbinden(adresse: &str) -> Result<Client, String> {
    let mut cfg: Config = adresse
        .parse()
        .map_err(|e| text("ledger.adresse", &[("fehler", &e)]))?;
    let nur_socket = !cfg.get_hosts().is_empty()
        && cfg.get_hosts().iter().all(ist_socket)
        && cfg.get_hostaddrs().is_empty();
    if !nur_socket {
        return Err(text("ledger.socket", &[]));
    }
    cfg.connect_timeout(std::time::Duration::from_secs(5));
    let optionen = format!(
        "{} -c lock_timeout=3000 -c statement_timeout=15000 -c idle_in_transaction_session_timeout=10000",
        cfg.get_options().unwrap_or_default()
    );
    cfg.options(&optionen);
    cfg.connect(NoTls)
        .map_err(|e| text("ledger.db", &[("fehler", &e)]))
}

#[cfg(unix)]
fn ist_socket(h: &postgres::config::Host) -> bool {
    matches!(h, postgres::config::Host::Unix(_))
}

#[cfg(not(unix))]
fn ist_socket(_h: &postgres::config::Host) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netzadresse_wird_abgelehnt() {
        for a in [
            "host=db.example user=x",
            "host=127.0.0.1 user=x",
            "host=/run/postgresql hostaddr=10.0.0.1 user=x",
            "user=x",
        ] {
            let e = verbinden(a).err().unwrap();
            assert!(e.contains("Unix-Socket"), "{a}: {e}");
        }
    }
}
