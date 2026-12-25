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
    let aus = zustellungen_starten(api, vin, takte);
    std::thread::spawn(move || {
        if let Err(e) = sender.laufend(aus) {
            eprintln!("Telemetrie beendet: {e}");
        }
    });
}

/// Wie [`telemetrie_starten`], aber ohne Teslas Server direkt an den Socket von
/// `fb-ingest`, in derselben Form, in der `fleet-telemetry` dorthin schreibt.
/// Zum Ausprobieren ohne Zertifikate.
#[cfg(unix)]
pub fn direkt_starten(api: Arc<FleetApi>, vin: String, takte: Takte, sockel: std::path::PathBuf) {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    let kennung = vin.clone();
    let aus = zustellungen_starten(api, vin.clone(), takte);
    let eine = move |leitung: &mut Option<BufReader<UnixStream>>, daten: &[u8]| {
        if leitung.is_none() {
            *leitung = Some(BufReader::new(UnixStream::connect(&sockel)?));
        }
        let Some(l) = leitung.as_mut() else {
            return Ok(false);
        };
        let kanal = format!("tfb_V_{{{vin}}}");
        let mut b = b"*3\r\n".to_vec();
        for teil in [&b"PUBLISH"[..], kanal.as_bytes(), daten] {
            b.extend(format!("${}\r\n", teil.len()).bytes());
            b.extend(teil);
            b.extend(b"\r\n");
        }
        l.get_mut().write_all(&b)?;
        let mut antwort = String::new();
        l.read_line(&mut antwort)?;
        Ok::<_, std::io::Error>(antwort == ":1\r\n")
    };
    std::thread::spawn(move || {
        let mut leitung = None;
        let vin_im_inhalt = kennung;
        for z in aus {
            let daten = z.protobuf(&vin_im_inhalt);
            // Ohne Bestätigung sendet auch das echte Fahrzeug erneut.
            while !eine(&mut leitung, &daten).unwrap_or(false) {
                leitung = None;
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    });
}

fn zustellungen_starten(
    api: Arc<FleetApi>,
    vin: String,
    takte: Takte,
) -> mpsc::Receiver<crate::telemetrie::Zustellung> {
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
    aus
}
