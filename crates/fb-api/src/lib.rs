//! `fb-api`: Schnittstelle der Weboberfläche (docs/04, docs/09, docs/14).
//!
//! * [`netz`]: HTTP auf 127.0.0.1, hinter sedat.
//! * [`dienst`]: Wege, Rechte, Regeln.
//! * [`zugang`]: Sitzungen, Passkeys, PIN, Einladungen.
//! * [`einstellungen`]: Umgebung des Dienstes.
//!
//! Alles, was eine Person einträgt, wird als Ereignis gebucht. Gelesen wird
//! immer die Sicht aus dem Journal (`fb-sicht`).

pub mod b64;
pub mod cbor;
pub mod dienst;
pub mod einstellungen;
pub mod netz;
pub mod webauthn;
pub mod zugang;

use serde_json::{Value, json};

/// Ablehnung einer Anfrage. Das Kennwort übersetzt die Oberfläche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nein {
    pub status: u16,
    pub grund: &'static str,
    /// Nur für das Protokoll des Dienstes, nie für den Aufrufer.
    pub intern: Option<String>,
}

impl Nein {
    pub fn neu(status: u16, grund: &'static str) -> Self {
        Self {
            status,
            grund,
            intern: None,
        }
    }

    pub fn intern(e: impl std::fmt::Display) -> Self {
        Self {
            status: 503,
            grund: "stoerung",
            intern: Some(e.to_string()),
        }
    }

    pub fn inhalt(&self) -> Value {
        json!({"fehler": self.grund})
    }
}

impl From<postgres::Error> for Nein {
    fn from(e: postgres::Error) -> Self {
        fb_ledger::Fehler::from(e).into()
    }
}

impl From<fb_ledger::Fehler> for Nein {
    fn from(e: fb_ledger::Fehler) -> Self {
        // Das Journal lehnt fachlich ab, etwa zu einem abgeschlossenen Monat.
        let fachlich = match &e {
            fb_ledger::Fehler::Datenbank(d) => d.code().is_some_and(|c| c.code().starts_with("23")),
            fb_ledger::Fehler::AndererInhalt(_) => true,
            _ => false,
        };
        let mut n = Self::intern(e);
        if fachlich {
            (n.status, n.grund) = (409, "abgelehnt");
        }
        n
    }
}
