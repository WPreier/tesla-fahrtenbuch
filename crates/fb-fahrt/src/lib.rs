//! Fahrterkennung (docs/06): aus Telemetrie werden Fahrten und Lücken.
//!
//! * [`telemetrie`]: liest Teslas Protobuf und rechnet in Meter und Wh um.
//! * [`erkennung`]: Zustandsmaschine je Fahrzeug, ohne Uhr und ohne Netz.
//! * [`flotte`]: Positivliste der VINs, ein Zustand je Fahrzeug.
//! * [`buchung`]: Ereignisse für das Journal, mit festen Kennungen.
//!
//! Dieselben Nachrichten ergeben immer dieselben Ereignisse, auch nach einem
//! Neustart mit gespeichertem Zustand oder wenn Nachrichten doppelt kommen.

pub mod buchung;
pub mod erkennung;
pub mod flotte;
pub mod telemetrie;
