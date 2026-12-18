//! Einstellungen aus der Umgebung (`/etc/seal/seal.env`, über systemd `EnvironmentFile`).
//! Jede Einstellung hat einen Standardwert, damit die Verwaltungsbefehle
//! (`seal-api mandant …`) auch ohne geladene `seal.env` laufen.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

/// Standardadresse: nur lokal, Port 8092 (Vorgabe 10.12.2026).
pub const STANDARD_ADRESSE: &str = "127.0.0.1:8092";
/// Standard-Datenbank: PostgreSQL über den lokalen Socket, Benutzer und Datenbank `seal`.
pub const STANDARD_DATENBANK: &str = "postgresql://seal@/seal?host=/run/postgresql";
/// Standard-Name des Logs; die Herkunft im Checkpoint ist `<name>/<jahr>`.
pub const STANDARD_LOG_NAME: &str = "seals.ppc.at/log";

/// Alle Einstellungen von `seal-api`.
#[derive(Debug, Clone)]
pub struct Konfig {
    /// `SEAL_ADRESSE`: Adresse und Port, auf denen der Dienst lauscht.
    pub adresse: SocketAddr,
    /// `SEAL_DATENBANK`: Verbindung zu PostgreSQL.
    pub datenbank: String,
    /// `SEAL_LOG_NAME`: Name des Logs (ohne Jahr) und der Signaturschlüssel.
    pub log_name: String,
    /// `SEAL_TAKT`: Sekunden zwischen zwei Checkpoints (Standard 60).
    pub takt: Duration,
    /// Datei mit den Signaturschlüsseln: `SEAL_SCHLUESSEL`, sonst systemd-Credential
    /// `signatur` (`$CREDENTIALS_DIRECTORY/signatur`), sonst `/etc/seal/signatur.key`.
    pub schluessel: PathBuf,
}

impl Konfig {
    /// Liest die Einstellungen aus der Umgebung.
    pub fn aus_umgebung() -> Result<Self, String> {
        let wert = |name: &str, standard: &str| {
            std::env::var(name)
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| standard.to_string())
        };
        let adresse = wert("SEAL_ADRESSE", STANDARD_ADRESSE);
        let adresse = adresse.trim().parse().map_err(|_| {
            format!("SEAL_ADRESSE ungültig: {adresse} (Beispiel {STANDARD_ADRESSE})")
        })?;
        let takt_text = wert("SEAL_TAKT", "60");
        let takt: u64 = takt_text
            .trim()
            .parse()
            .ok()
            .filter(|t| (5..=86_400).contains(t))
            .ok_or_else(|| format!("SEAL_TAKT ungültig: {takt_text} (5 bis 86400 Sekunden)"))?;
        let log_name = wert("SEAL_LOG_NAME", STANDARD_LOG_NAME).trim().to_string();
        if log_name.contains(char::is_whitespace) || log_name.contains('+') {
            return Err(format!(
                "SEAL_LOG_NAME ungültig: {log_name} (keine Leerzeichen, kein +)"
            ));
        }
        let schluessel = match std::env::var_os("SEAL_SCHLUESSEL").filter(|v| !v.is_empty()) {
            Some(p) => PathBuf::from(p),
            None => match std::env::var_os("CREDENTIALS_DIRECTORY") {
                Some(d) => PathBuf::from(d).join("signatur"),
                None => PathBuf::from("/etc/seal/signatur.key"),
            },
        };
        Ok(Self {
            adresse,
            datenbank: wert("SEAL_DATENBANK", STANDARD_DATENBANK)
                .trim()
                .to_string(),
            log_name,
            takt: Duration::from_secs(takt),
            schluessel,
        })
    }
}
