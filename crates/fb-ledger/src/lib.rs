//! `fb-ledger`: einziger Schreiber des Fahrtenbuch-Journals (docs/05).
//!
//! * [`migration`]: Migrationslauf mit Prüfsummen und Rückwärtsskripten.
//! * [`schluessel`]: Hauptschlüssel, Jahresschlüssel, Ver- und Entschlüsseln.
//! * [`fleet`]: Vereinbarung zwischen `fb-api` und `fb-fleet`.
//! * [`journal`]: Buchen, Lesen, Export im Format `fb/1`.
//! * [`verbindung`]: Datenbankzugang, nur über Unix-Sockets.

pub mod fleet;
pub mod journal;
pub mod migration;
pub mod schluessel;
pub mod verbindung;

use fb_texte::text;

/// Fehler von `fb-ledger`.
#[derive(Debug)]
pub enum Fehler {
    Datenbank(postgres::Error),
    /// Inhalt ist nicht kanonisierbar (Gleitkommazahl, kein Objekt …).
    Inhalt(fb_journal::kanon::KanonFehler),
    /// Schlüssel fehlt, ist vernichtet oder passt nicht.
    Schluessel(String),
    /// Dieselbe `event_id` ist schon mit anderem Inhalt gebucht.
    AndererInhalt(uuid::Uuid),
    Ausgabe(std::io::Error),
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Datenbank(e) => match e.as_db_error() {
                Some(d) => f.write_str(&text("ledger.db", &[("fehler", &d.message())])),
                None => f.write_str(&text("ledger.db", &[("fehler", &e)])),
            },
            Self::Inhalt(e) => f.write_str(&text("ledger.inhalt", &[("fehler", &e)])),
            Self::Schluessel(e) => f.write_str(e),
            Self::AndererInhalt(id) => f.write_str(&text("ledger.anderer", &[("id", &id)])),
            Self::Ausgabe(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Fehler {}

impl From<postgres::Error> for Fehler {
    fn from(e: postgres::Error) -> Self {
        Self::Datenbank(e)
    }
}

impl From<fb_journal::kanon::KanonFehler> for Fehler {
    fn from(e: fb_journal::kanon::KanonFehler) -> Self {
        Self::Inhalt(e)
    }
}
