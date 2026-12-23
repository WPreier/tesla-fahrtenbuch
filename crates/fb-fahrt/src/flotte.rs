//! Alle Fahrzeuge zusammen: Positivliste und ein Zustand je VIN.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::buchung::{Buchung, buchung};
use crate::erkennung::{Aufnahme, Erkennung};
use crate::telemetrie;

/// Eine Messzeit weiter in der Zukunft ist falsch und würde alles Spätere sperren.
const ZUKUNFT: SignedDuration = SignedDuration::from_mins(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ergebnis {
    Aufgenommen(Aufnahme),
    /// Nicht lesbar oder ohne Zeit.
    Unlesbar,
    /// VIN steht nicht auf der Positivliste: Alarm (T-FAHRT-06).
    FremdeVin(String),
    /// Messzeit liegt in der Zukunft.
    Zukunft,
}

/// Zustand der Erkennung; wird mit den Buchungen gemeinsam gespeichert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flotte {
    fahrzeuge: BTreeMap<String, Erkennung>,
}

impl Flotte {
    pub fn neu<'a>(vins: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            fahrzeuge: vins
                .into_iter()
                .map(|v| (v.to_string(), Erkennung::default()))
                .collect(),
        }
    }

    pub fn aufnehmen(&mut self, vin: &str) {
        self.fahrzeuge.entry(vin.into()).or_default();
    }

    /// Verarbeitet eine Nachricht von `fleet-telemetry`.
    ///
    /// Der Server hat die VIN aus dem Fahrzeugzertifikat eingesetzt; nur
    /// Nachrichten von dort dürfen hier ankommen.
    pub fn nachricht(
        &mut self,
        jetzt: Timestamp,
        protobuf: &[u8],
        aus: &mut Vec<Buchung>,
    ) -> Ergebnis {
        let Some(m) = telemetrie::lesen(protobuf) else {
            return Ergebnis::Unlesbar;
        };
        let Some(e) = self.fahrzeuge.get_mut(&m.vin) else {
            return Ergebnis::FremdeVin(m.vin);
        };
        if m.zeit > jetzt + ZUKUNFT {
            return Ergebnis::Zukunft;
        }
        let mut ereignisse = Vec::new();
        let a = e.melden(m.zeit, &m.werte, &mut ereignisse);
        aus.extend(ereignisse.iter().map(|x| buchung(&m.vin, x)));
        Ergebnis::Aufgenommen(a)
    }

    /// Regelmäßig aufrufen, etwa jede Minute.
    pub fn uhr(&mut self, jetzt: Timestamp, aus: &mut Vec<Buchung>) {
        for (vin, e) in &mut self.fahrzeuge {
            let mut ereignisse = Vec::new();
            e.uhr(jetzt, &mut ereignisse);
            aus.extend(ereignisse.iter().map(|x| buchung(vin, x)));
        }
    }
}
