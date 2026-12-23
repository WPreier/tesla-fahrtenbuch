//! Zeigt die erkannten Fahrten eines Szenarios von `tesla-sim`:
//! `cargo run -p fb-fahrt --example fahrten -- T-FAHRT-03`

use fb_fahrt::flotte::{Ergebnis, Flotte};
use tesla_sim::szenario::Szenario;
use tesla_sim::telemetrie::{Takte, zustellungen};

fn main() -> Result<(), String> {
    let name = std::env::args().nth(1).unwrap_or("T-FAHRT-01".into());
    let s = Szenario::laden(&name)?;
    let takte = Takte::projekt()?;
    // Wie im Betrieb: Nur das erste Fahrzeug ist bekannt.
    let mut flotte = Flotte::neu([s.fahrzeuge[0].vin.as_str()]);
    println!("{}: {}", s.kennung, s.beschreibung);
    let mut aus = Vec::new();
    for f in &s.fahrzeuge {
        let mut fremd = 0;
        for z in zustellungen(&s, f, &takte) {
            if let Ergebnis::FremdeVin(_) = flotte.nachricht(z.um, &z.protobuf(&f.vin), &mut aus) {
                fremd += 1;
            }
        }
        if fremd > 0 {
            println!("{}: {fremd} Nachrichten abgelehnt, VIN unbekannt", f.vin);
        }
    }
    flotte.uhr(s.start + jiff::SignedDuration::from_hours(48), &mut aus);
    for b in aus {
        println!("{} {} {}", b.monat, b.typ, b.inhalt);
    }
    Ok(())
}
