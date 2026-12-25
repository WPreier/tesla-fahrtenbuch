//! Was `fb-api` und `fb-fleet` voneinander wissen müssen (ADR-024). Steht hier,
//! damit `fb-api` ohne Netzwerkcode auskommt.

/// Schlüssel für den Anmeldecode, den `fb-api` ablegt.
pub const ZWECK_CODE: &str = "fleet-code";
/// Schlüssel für die Fahrzeugliste, die `fb-api` anzeigt.
pub const ZWECK_FAHRZEUGE: &str = "fleet-fahrzeuge";
/// Schlüssel für das Refresh-Token.
pub const ZWECK_TOKEN: &str = "fleet-token";

/// Nur was die aktuelle Stufe braucht (tesla/scopes.md).
pub const SCOPES: &str =
    "openid offline_access vehicle_device_data vehicle_location vehicle_charging_cmds";

/// `https://…` ohne Pfad am Ende; unverschlüsselt nur auf dem eigenen Rechner.
pub fn adresse_gueltig(a: &str) -> bool {
    let Some(rest) = a
        .strip_prefix("https://")
        .or_else(|| a.strip_prefix("http://127.0.0.1:"))
        .or_else(|| a.strip_prefix("http://localhost:"))
    else {
        return false;
    };
    !rest.is_empty()
        && !rest.ends_with('/')
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'/' | b'_'))
}

/// Wohin Tesla nach der Zustimmung zurückschickt; so steht es auch im Antrag.
pub fn ruecksprung(origin: &str) -> String {
    format!("{origin}/api/tesla/callback")
}

/// Wert für eine Abfrage oder ein Formular.
pub fn prozent(w: &str) -> String {
    w.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen() {
        for gut in ["https://auth.tesla.com", "http://127.0.0.1:8600"] {
            assert!(adresse_gueltig(gut), "{gut}");
        }
        for falsch in [
            "http://auth.tesla.com",
            "https://auth.tesla.com/",
            "https://",
            "http://127.0.0.1.boese.example",
            "https://a b",
            "",
        ] {
            assert!(!adresse_gueltig(falsch), "{falsch}");
        }
        assert_eq!(prozent("a b&c=ü"), "a%20b%26c%3D%C3%BC");
    }
}
