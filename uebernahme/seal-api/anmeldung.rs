//! Anmeldung je Mandant mit HMAC-SHA256 (docs/api.md, „Anmeldung“).
//!
//! Köpfe: `PPC-Client` (Mandanten-ID), `PPC-Zeit` (Unix-Sekunden, ±120 s),
//! `PPC-Nonce` (16 bis 64 Zeichen `A–Z a–z 0–9 - _`, je Mandant einmalig),
//! `PPC-Signatur` (64 hex) = HMAC-SHA256(schlüssel, Signiertext) mit dem Signiertext
//! `METHODE \n PFAD \n ZEIT \n NONCE \n hex(SHA-256(Rumpf))`.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// Zulässige Abweichung der Uhrzeit in Sekunden.
pub const ZEITFENSTER: i64 = 120;

/// Angaben aus den Köpfen einer Anfrage.
#[derive(Debug, Clone)]
pub struct Kopf<'a> {
    /// `PPC-Client`.
    pub client: &'a str,
    /// `PPC-Zeit`.
    pub zeit: &'a str,
    /// `PPC-Nonce`.
    pub nonce: &'a str,
    /// `PPC-Signatur`.
    pub signatur: &'a str,
}

/// Der Text, über den die Signatur gebildet wird.
pub fn signiertext(methode: &str, pfad: &str, zeit: &str, nonce: &str, rumpf: &[u8]) -> String {
    format!(
        "{methode}\n{pfad}\n{zeit}\n{nonce}\n{}",
        hex::encode(Sha256::digest(rumpf))
    )
}

/// Signatur als Hex (für Kunden-Programme und Tests).
pub fn signieren(schluessel: &[u8], text: &str) -> String {
    match Hmac::<Sha256>::new_from_slice(schluessel) {
        Ok(mut m) => {
            m.update(text.as_bytes());
            hex::encode(m.finalize().into_bytes())
        }
        Err(_) => String::new(),
    }
}

/// Prüft Form und Zeit der Köpfe (vor dem Datenbankzugriff).
pub fn form_pruefen(k: &Kopf<'_>, jetzt: i64) -> Result<(), &'static str> {
    let zeit: i64 = k
        .zeit
        .parse()
        .map_err(|_| "PPC-Zeit ist keine Zahl (Unix-Sekunden)")?;
    if (zeit - jetzt).abs() > ZEITFENSTER {
        return Err("PPC-Zeit außerhalb des Zeitfensters (±120 s), Uhr prüfen");
    }
    let n = k.nonce;
    if !(16..=64).contains(&n.len())
        || !n
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("PPC-Nonce ungültig (16 bis 64 Zeichen A-Z a-z 0-9 - _)");
    }
    if k.signatur.len() != 64 {
        return Err("PPC-Signatur ungültig (64 hex)");
    }
    Ok(())
}

/// Prüft die Signatur in konstanter Zeit.
pub fn signatur_pruefen(schluessel: &[u8], text: &str, signatur_hex: &str) -> bool {
    let Ok(sig) = hex::decode(signatur_hex) else {
        return false;
    };
    let Ok(mut m) = Hmac::<Sha256>::new_from_slice(schluessel) else {
        return false;
    };
    m.update(text.as_bytes());
    m.verify_slice(&sig).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatur() {
        let s = [7u8; 32];
        let t = signiertext(
            "POST",
            "/v1/hashes",
            "1700000000",
            "abcdefghijklmnop",
            b"{}",
        );
        assert!(t.ends_with("44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"));
        let sig = signieren(&s, &t);
        assert!(signatur_pruefen(&s, &t, &sig));
        assert!(!signatur_pruefen(&[8u8; 32], &t, &sig));
        assert!(!signatur_pruefen(&s, &t, "zz"));
    }

    #[test]
    fn form() {
        let k = Kopf {
            client: "x",
            zeit: "1000",
            nonce: "abcdefghijklmnop",
            signatur: &"0".repeat(64),
        };
        assert!(form_pruefen(&k, 1100).is_ok());
        assert!(form_pruefen(&k, 1121).is_err());
        assert!(
            form_pruefen(
                &Kopf {
                    nonce: "kurz",
                    ..k.clone()
                },
                1000
            )
            .is_err()
        );
        assert!(
            form_pruefen(
                &Kopf {
                    zeit: "x",
                    ..k.clone()
                },
                1000
            )
            .is_err()
        );
    }
}
