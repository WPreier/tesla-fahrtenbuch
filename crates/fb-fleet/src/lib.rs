//! `fb-fleet`: der einzige Dienst, der Teslas Zugangsdaten hat und mit der
//! Fleet API spricht (docs/03, ADR-024).
//!
//! * [`tesla`]: Anfragen an Tesla und was die Antworten bedeuten.
//! * [`ladung`]: Supercharger-Sitzungen in Buchungen übersetzen.
//! * [`dienst`]: Aufträge, Token, täglicher Abgleich.

pub mod dienst;
pub mod ladung;
pub mod tesla;
