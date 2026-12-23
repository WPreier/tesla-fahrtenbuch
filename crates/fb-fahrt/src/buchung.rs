//! Ereignisse der Erkennung in der Form des Journals (docs/05).

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::erkennung::{Ereignis, Stand};
use crate::telemetrie::Ort;

/// Ein Eintrag für `fb-ledger`; der Mandant kommt dort dazu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buchung {
    /// Aus VIN und Messzeit berechnet: dieselbe Fahrt wird nie zweimal gebucht.
    pub event_id: Uuid,
    /// Eine Fahrt gehört mit Beginn und Ende zum Monat ihres Beginns.
    pub monat: String,
    pub typ: &'static str,
    pub bezug: Option<Uuid>,
    /// Personenbezogen; `fb-ledger` verschlüsselt ihn.
    pub inhalt: Value,
}

fn kennung(typ: &str, vin: &str, zeit: Timestamp) -> Uuid {
    let name = format!("ppc-fahrtenbuch:{typ}:{vin}:{}", zeit.as_microsecond());
    Uuid::new_v5(&Uuid::NAMESPACE_OID, name.as_bytes())
}

/// Monat nach österreichischer Zeit.
fn monat(zeit: Timestamp) -> String {
    // Die Zeitzonendaten sind eingebaut oder kommen vom System; UTC ist nur der Notnagel.
    let zone = TimeZone::get("Europe/Vienna").unwrap_or(TimeZone::UTC);
    zone.to_datetime(zeit).strftime("%Y-%m").to_string()
}

fn ort(o: Option<Ort>) -> Value {
    json!(o.map(|o| json!({"lat_e6": o.lat_e6, "lon_e6": o.lon_e6})))
}

fn stand(s: &Stand) -> Value {
    json!({
        "km_stand_m": s.km_stand_m, "ort": ort(s.ort), "ladestand_e2": s.ladestand_e2,
    })
}

pub fn buchung(vin: &str, e: &Ereignis) -> Buchung {
    const BEGONNEN: &str = "FAHRT_BEGONNEN";
    match e {
        Ereignis::FahrtBegonnen(b) => Buchung {
            event_id: kennung(BEGONNEN, vin, b.zeit),
            monat: monat(b.zeit),
            typ: BEGONNEN,
            bezug: None,
            inhalt: json!({
                "vin": vin, "zeit": b.zeit.to_string(), "stand": stand(&b.stand),
                "mitten_in_fahrt": b.mitten_in_fahrt,
                "kurzer_halt_nach": b.kurzer_halt_nach
                    .map(|z| kennung(BEGONNEN, vin, z).to_string()),
            }),
        },
        Ereignis::FahrtBeendet(x) => Buchung {
            event_id: kennung("FAHRT_BEENDET", vin, x.beginn),
            monat: monat(x.beginn),
            typ: "FAHRT_BEENDET",
            bezug: Some(kennung(BEGONNEN, vin, x.beginn)),
            inhalt: json!({
                "vin": vin, "zeit": x.zeit.to_string(), "stand": stand(&x.stand),
                "strecke_m": x.strecke_m, "energie_wh": x.energie_wh,
                "ziel": {"name": x.ziel_name, "ort": ort(x.ziel_ort)},
                "ohne_parken": x.ohne_parken,
            }),
        },
        Ereignis::LueckeErkannt(l) => Buchung {
            event_id: kennung("LUECKE_ERKANNT", vin, l.bis),
            monat: monat(l.bis),
            typ: "LUECKE_ERKANNT",
            bezug: None,
            inhalt: json!({
                "vin": vin, "von": l.von.to_string(), "bis": l.bis.to_string(),
                "stand_von": stand(&l.stand_von), "stand_bis": stand(&l.stand_bis),
                "strecke_m": l.strecke_m,
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monat_nach_ortszeit() {
        // 1. Dezember, 00:30 in Wien.
        assert_eq!(monat("2026-11-30T23:30:00Z".parse().unwrap()), "2026-12");
    }
}
