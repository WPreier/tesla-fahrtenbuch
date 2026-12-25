//! Mock-Dienst: ein Fahrzeug in echter Zeit, das man von Hand bedienen kann.
//!
//! Die Fleet API läuft wie sonst, ihre Uhr geht aber mit. Auf Wunsch sendet
//! jedes Fahrzeug seine Telemetrie laufend an `fleet-telemetry`.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};

use crate::fleet_api::FleetApi;
use crate::sender::Sender;
use crate::szenario::Szenario;
use crate::telemetrie::{Melder, Takte};

/// Abstand zwischen zwei Blicken auf die Uhr.
const TAKT: Duration = Duration::from_millis(200);

/// Lässt das Szenario mit der vollen Sekunde von jetzt beginnen.
pub fn ab_jetzt(s: &mut Szenario) {
    s.start = Timestamp::from_second(Timestamp::now().as_second()).unwrap_or(s.start);
}

/// Stellt die Uhr der Fleet API laufend vor, `faktor`-mal so schnell wie echt.
pub fn uhr_starten(api: Arc<FleetApi>, faktor: u32) {
    std::thread::spawn(move || {
        let mut zuletzt = Instant::now();
        loop {
            std::thread::sleep(TAKT);
            let vergangen = zuletzt.elapsed();
            let schritt = SignedDuration::try_from(vergangen * faktor).unwrap_or_default();
            // Stellt gerade jemand die Uhr von Hand, holt der nächste Lauf es nach.
            if api.uhr().vorstellen(schritt).is_ok() {
                zuletzt += vergangen;
            }
        }
    });
}

/// Sendet die Telemetrie eines Fahrzeugs, solange das Programm läuft.
pub fn telemetrie_starten(api: Arc<FleetApi>, vin: String, takte: Takte, sender: Sender) {
    let (ein, aus) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut ab, mut melder) = (0, Melder::neu(takte));
        let mut offen = true;
        while offen {
            api.melden(&vin, &mut ab, &mut melder, |z| {
                offen &= ein.send(z).is_ok();
            });
            std::thread::sleep(TAKT);
        }
    });
    std::thread::spawn(move || {
        if let Err(e) = sender.laufend(aus) {
            eprintln!("Telemetrie beendet: {e}");
        }
    });
}
