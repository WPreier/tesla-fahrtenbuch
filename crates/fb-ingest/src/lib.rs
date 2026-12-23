//! `fb-ingest`: vom Telemetrie-Server in Datenbank und Journal (docs/04, ADR-022).
//!
//! * [`bus`]: der kleine Teil des Redis-Protokolls, den `fleet-telemetry` spricht.
//! * [`speicher`]: eine Transaktion je Nachricht für Rohsignal, Zustand und Buchungen.
//! * [`dienst`]: Einstellungen, Ablauf, Meldungen.
//!
//! Bestätigt wird erst, was gespeichert ist. Bis dahin bleibt die Nachricht im
//! Fahrzeug und kommt erneut.

pub mod bus;
pub mod dienst;
pub mod speicher;
