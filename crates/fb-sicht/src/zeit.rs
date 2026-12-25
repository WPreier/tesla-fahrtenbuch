//! Kalender nach österreichischer Zeit.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;

pub fn wien(t: Timestamp) -> DateTime {
    // Die Zeitzonendaten sind eingebaut oder kommen vom System; UTC ist nur der Notnagel.
    TimeZone::get("Europe/Vienna")
        .unwrap_or(TimeZone::UTC)
        .to_datetime(t)
}

/// Monat `JJJJ-MM`.
pub fn monat(t: Timestamp) -> String {
    wien(t).strftime("%Y-%m").to_string()
}

fn erster(monat: &str) -> Option<Date> {
    (monat.len() == 7).then(|| format!("{monat}-01").parse().ok())?
}

pub fn monat_gueltig(monat: &str) -> bool {
    erster(monat).is_some()
}

/// Ist die Frist für den Abschluss vorbei? Sie endet am 15. des Folgemonats
/// um 24 Uhr (ADR-019).
pub fn abschluss_faellig(monat: &str, jetzt: Timestamp) -> bool {
    erster(monat)
        .and_then(|d| d.checked_add(jiff::Span::new().months(1).days(15)).ok())
        .is_some_and(|frist| wien(jetzt).date() >= frist)
}

/// Ist der Monat zu Ende?
pub fn vorbei(monat: &str, jetzt: Timestamp) -> bool {
    monat_gueltig(monat) && *monat < *self::monat(jetzt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fristen() {
        let t = |s: &str| s.parse::<Timestamp>().unwrap();
        assert_eq!(monat(t("2026-11-30T23:30:00Z")), "2026-12");
        // 15. Dezember 23:59 und 16. Dezember 00:00 in Wien.
        assert!(!abschluss_faellig("2026-11", t("2026-12-15T22:59:59Z")));
        assert!(abschluss_faellig("2026-11", t("2026-12-15T23:00:00Z")));
        assert!(abschluss_faellig("2026-12", t("2027-01-15T23:00:00Z")));
        assert!(!vorbei("2026-12", t("2026-12-31T22:59:59Z")));
        assert!(vorbei("2026-12", t("2026-12-31T23:00:00Z")));
        for falsch in ["", "2026", "2026-13", "2026-1", "2026-011"] {
            assert!(!monat_gueltig(falsch), "{falsch}");
        }
    }
}
