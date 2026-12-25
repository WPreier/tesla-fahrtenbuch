//! Kalender nach österreichischer Zeit.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime, Weekday};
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

/// Letzter Tag, an dem sich im Monat noch etwas ändern lässt: der 15. des Folgemonats.
pub fn frist(monat: &str) -> Option<Date> {
    erster(monat)?
        .checked_add(jiff::Span::new().months(1).days(14))
        .ok()
}

/// Samstag, Sonntag oder gesetzlicher Feiertag in Österreich.
pub fn frei(d: Date) -> bool {
    matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday)
        || matches!(
            (d.month(), d.day()),
            (1, 1 | 6) | (5, 1) | (8, 15) | (10, 26) | (11, 1) | (12, 8 | 25 | 26)
        )
        // Ostermontag, Christi Himmelfahrt, Pfingstmontag, Fronleichnam.
        || ostersonntag(d.year())
            .and_then(|o| o.until(d).ok())
            .is_some_and(|x| matches!(x.get_days(), 1 | 39 | 50 | 60))
}

/// Ostersonntag nach dem gregorianischen Kalender (Formel von Meeus, Jones und Butcher).
fn ostersonntag(jahr: i16) -> Option<Date> {
    let j = i32::from(jahr);
    let (a, b, c) = (j % 19, j / 100, j % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    let monat = i8::try_from(n / 31).ok()?;
    let tag = i8::try_from(n % 31 + 1).ok()?;
    Date::new(jahr, monat, tag).ok()
}

/// Ist der Monat zu Ende?
pub fn vorbei(monat: &str, jetzt: Timestamp) -> bool {
    monat_gueltig(monat) && *monat < *self::monat(jetzt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freie_tage() {
        let d = |s: &str| s.parse::<Date>().unwrap();
        for (jahr, ostern) in [
            (2024, "2024-03-31"),
            (2026, "2026-04-05"),
            (2027, "2027-03-28"),
        ] {
            assert_eq!(ostersonntag(jahr), Some(d(ostern)));
        }
        // 2026: Ostermontag, Himmelfahrt, Pfingstmontag, Fronleichnam, Stefanitag, ein Samstag.
        for f in [
            "2026-04-06",
            "2026-05-14",
            "2026-05-25",
            "2026-06-04",
            "2026-12-26",
            "2026-12-12",
        ] {
            assert!(frei(d(f)), "{f}");
        }
        for f in ["2026-04-03", "2026-12-24", "2026-06-05", "2026-12-31"] {
            assert!(!frei(d(f)), "{f}");
        }
        assert_eq!(frist("2026-12"), Some(d("2027-01-15")));
    }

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
