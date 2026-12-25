//! `fb-export`: das Monats-Fahrtenbuch als PDF/A-3b mit eingebetteter CSV
//! (docs/06, docs/12).
//!
//! * [`buch`]: wählt aus der Sicht aus und rechnet die Summen.
//! * [`csv`]: dieselben Zeilen für Tabellenprogramme.
//! * [`kosten`]: Ladekosten und Kilometergeld eines Monats.
//! * [`pdf`]: dieselben Zeilen als Dokument, gesetzt mit [`satz`].
//!
//! Gleicher Journal-Stand ergibt bytegleiche Dateien. Ein abgeschlossener
//! Monat lässt sich daher jederzeit neu erzeugen und mit dem Hash im Journal
//! vergleichen.

pub mod buch;
pub mod csv;
pub mod kosten;
pub mod pdf;
pub mod satz;

use sha2::{Digest, Sha256};

pub use buch::{Auswahl, Buch};

/// Formatversion des Exports.
pub const FORMAT: &str = "fahrtenbuch/1";

/// Die fertigen Dateien.
#[derive(Debug, Clone)]
pub struct Export {
    /// Dateiname ohne Endung.
    pub name: String,
    pub pdf: Vec<u8>,
    pub csv: Vec<u8>,
}

pub fn erzeugen(b: &Buch) -> Result<Export, String> {
    let csv = csv::schreiben(b);
    let pdf = pdf::setzen(b, &csv)?;
    Ok(Export {
        name: b.dateiname(),
        pdf,
        csv,
    })
}

pub fn sha256(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}
