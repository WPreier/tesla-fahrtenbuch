//! `tesla-sim`: Ersatz für Tesla in Tests (docs/20).
//!
//! * [`szenario`]: Beschreibung eines Ablaufs, mitgelieferte Pflichtszenarien.
//! * [`fahrzeug`]: Fahrzeugzustand je Sekunde, nur ganze Zahlen, wiederholbar.
//! * [`telemetrie`]: Signale nach Takt und Änderung, Puffer im Funkloch.
//! * [`draht`]: Umschlag und Protobuf wie beim echten Fahrzeug.
//! * [`sender`]: Verbindung mit mTLS zu Teslas `fleet-telemetry`.
//! * [`mock`]: Fahrzeug in echter Zeit mit Bedienseite im Browser.
//! * [`zertifikate`]: Test-CAs und Fahrzeugzertifikate.
//! * [`fleet_api`]: Fleet API mit OAuth, Ladehistorie, Befehlen, Limits, Fehlern.
//!
//! Was am Verhalten belegt und was angenommen ist, steht im `README.md`.

pub mod draht;
pub mod fahrzeug;
pub mod fleet_api;
pub mod mock;
pub mod sender;
pub mod szenario;
pub mod telemetrie;
pub mod zertifikate;

/// `zaehler / nenner` als Gleitkommazahl. Gerechnet wird überall mit ganzen
/// Zahlen; nur an der Schnittstelle verlangt Tesla Gleitkomma.
#[allow(clippy::float_arithmetic, clippy::cast_precision_loss)]
pub(crate) fn bruch(zaehler: i64, nenner: i64) -> f64 {
    zaehler as f64 / nenner as f64
}

/// Millimeter je Meile. Tesla liefert Kilometerstand, Reichweite und
/// Geschwindigkeit in Meilen, auch bei Fahrzeugen in Europa.
pub const MM_JE_MEILE: i64 = 1_609_344;
