//! Eine Supercharger-Sitzung aus Teslas Ladehistorie als Buchung.

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use uuid::Uuid;

/// So lange wartet eine unbezahlte Sitzung, danach wird sie gebucht, wie sie ist.
const WARTEN: SignedDuration = SignedDuration::from_hours(72);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buchung {
    pub event_id: Uuid,
    pub vin: String,
    pub monat: String,
    pub inhalt: Value,
}

/// Dezimalzahl als ganze Zahl mit `stellen` Nachkommastellen, kaufmännisch
/// gerundet. Ohne Gleitkomma, denn hier geht es um Geld.
pub fn dezimal(v: &Value, stellen: usize) -> Option<i64> {
    let t = v.as_number()?.to_string();
    let (minus, t) = t.strip_prefix('-').map_or((false, &*t), |r| (true, r));
    let (ganz, bruch) = t.split_once('.').unwrap_or((t, ""));
    if !bruch.bytes().all(|b| b.is_ascii_digit()) {
        return None; // Exponent: so große oder kleine Werte gibt es hier nicht.
    }
    let mut ziffern: String = bruch.chars().take(stellen).collect();
    while ziffern.len() < stellen {
        ziffern.push('0');
    }
    let auf = bruch.as_bytes().get(stellen).is_some_and(|b| *b >= b'5');
    let wert = format!("{ganz}{ziffern}").parse::<i64>().ok()? + i64::from(auf);
    Some(if minus { -wert } else { wert })
}

fn zeit(v: &Value) -> Option<Timestamp> {
    v.as_str()?.parse().ok()
}

/// Monat nach österreichischer Zeit.
pub fn monat(t: Timestamp) -> String {
    TimeZone::get("Europe/Vienna")
        .unwrap_or(TimeZone::UTC)
        .to_datetime(t)
        .strftime("%Y-%m")
        .to_string()
}

/// `None`: noch nicht abgerechnet oder nicht zu lesen.
pub fn buchung(s: &Value, jetzt: Timestamp) -> Option<Buchung> {
    let vin = s["vin"].as_str()?;
    let (beginn, ende) = (
        zeit(&s["chargeStartDateTime"])?,
        zeit(&s["chargeStopDateTime"])?,
    );
    let sitzung = s["sessionId"]
        .as_number()
        .map(ToString::to_string)
        .or_else(|| s["sessionId"].as_str().map(String::from))?;
    let leer = Vec::new();
    let fees = s["fees"].as_array().unwrap_or(&leer);
    let bezahlt = fees
        .iter()
        .all(|f| f["isPaid"] == true || f["pricingType"] == "NO_CHARGE");
    if !bezahlt && jetzt.duration_since(ende) < WARTEN {
        return None;
    }
    let mut wh = 0;
    let mut betrag = 0;
    let mut waehrung = None;
    let mut posten = Vec::new();
    for f in fees {
        let cent = dezimal(&f["totalDue"], 2)?;
        let w = f["currencyCode"].as_str().unwrap_or("EUR");
        // Zwei Währungen in einer Sitzung lassen sich nicht addieren.
        if *waehrung.get_or_insert(w) != w {
            return None;
        }
        let art = f["feeType"].as_str().unwrap_or("CHARGING");
        if art == "CHARGING"
            && f["uom"]
                .as_str()
                .is_none_or(|u| u.eq_ignore_ascii_case("kwh"))
        {
            // Bei gestaffelten Preisen stehen weitere Mengen daneben.
            for n in [
                "usageBase",
                "usageTier1",
                "usageTier2",
                "usageTier3",
                "usageTier4",
            ] {
                wh += dezimal(&f[n], 3).unwrap_or(0);
            }
        }
        betrag += cent;
        posten.push(json!({"art": art.to_ascii_lowercase(), "cent": cent}));
    }
    let belege: Vec<&str> = s["invoices"]
        .as_array()
        .unwrap_or(&leer)
        .iter()
        .filter_map(|i| i["contentId"].as_str())
        .collect();
    Some(Buchung {
        event_id: Uuid::new_v5(
            &Uuid::NAMESPACE_OID,
            format!("fb-supercharger/1\0{vin}\0{sitzung}").as_bytes(),
        ),
        vin: vin.into(),
        monat: monat(beginn),
        inhalt: json!({
            "vin": vin, "sitzung": sitzung, "beginn": beginn.to_string(), "ende": ende.to_string(),
            "ort": s["siteLocationName"].as_str().unwrap_or_default(),
            "land": s["countryCode"].as_str().unwrap_or_default(),
            "wh": wh, "cent": betrag, "waehrung": waehrung.unwrap_or("EUR"),
            "posten": posten, "bezahlt": bezahlt, "belege": belege,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dezimalzahlen() {
        for (t, s, w) in [
            ("12.34", 2, 1234),
            ("12.345", 2, 1235),
            ("12.344", 2, 1234),
            ("7", 2, 700),
            ("0.5", 3, 500),
            ("-1.10", 2, -110),
            ("0", 2, 0),
        ] {
            let v: Value = serde_json::from_str(t).unwrap();
            assert_eq!(dezimal(&v, s), Some(w), "{t}");
        }
        assert_eq!(dezimal(&json!("12.34"), 2), None);
        assert_eq!(dezimal(&serde_json::from_str("1e30").unwrap(), 2), None);
    }

    fn sitzung() -> Value {
        json!({
            "sessionId": 12_345_678_901_u64, "vin": "XP7YGTEST00107107",
            "siteLocationName": "Pilgersdorf", "countryCode": "AT",
            // 31. Dezember in UTC, aber schon Jänner in Wien
            "chargeStartDateTime": "2026-12-31T23:30:00Z",
            "chargeStopDateTime": "2027-01-01T01:00:00+01:00",
            "fees": [
                {"feeType": "CHARGING", "currencyCode": "EUR", "usageBase": 40, "usageTier2": 1.5,
                 "totalDue": 18.45, "uom": "kwh", "isPaid": true},
                {"feeType": "CONGESTION", "currencyCode": "EUR", "usageBase": 3,
                 "totalDue": 1.5, "uom": "min", "isPaid": true},
            ],
            "invoices": [{"contentId": "abc"}],
        })
    }

    #[test]
    fn summen_und_monat() {
        let jetzt = "2027-01-01T02:00:00Z".parse().unwrap();
        let b = buchung(&sitzung(), jetzt).unwrap();
        assert_eq!(b.monat, "2027-01");
        assert_eq!(b.inhalt["wh"], 41_500);
        assert_eq!(b.inhalt["cent"], 1995);
        assert_eq!(b.inhalt["belege"], json!(["abc"]));
        assert_eq!(b, buchung(&sitzung(), jetzt).unwrap(), "immer gleich");
    }

    #[test]
    fn unbezahlt_wartet_drei_tage() {
        let mut s = sitzung();
        s["fees"][0]["isPaid"] = json!(false);
        assert!(buchung(&s, "2027-01-02T00:00:00Z".parse().unwrap()).is_none());
        let b = buchung(&s, "2027-01-05T00:00:00Z".parse().unwrap()).unwrap();
        assert_eq!(b.inhalt["bezahlt"], false);
    }

    #[test]
    fn zwei_waehrungen_nie_addieren() {
        let mut s = sitzung();
        s["fees"][1]["currencyCode"] = json!("CHF");
        assert!(buchung(&s, "2027-02-01T00:00:00Z".parse().unwrap()).is_none());
    }
}
