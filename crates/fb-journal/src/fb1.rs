//! Hash-Vertrag `fb/1` des Fahrtenbuchs (docs/05, ADR-007).
//!
//! ```text
//! hash = SHA-256( prev_hash ‖ kanon(kopf) ‖ SHA-256(chiffrat) )
//! ```
//!
//! * `prev_hash`: 32 Bytes, beim ersten Ereignis Nullen.
//! * `kopf`: kanonisches JSON (RFC 8785) mit genau den Feldern von [`Kopf`] und
//!   `"v":"fb/1"`.
//! * `chiffrat`: verschlüsselte Nutzlast. Der Hash deckt nie den Klartext ab,
//!   deshalb bleibt die Kette prüfbar, wenn der Jahresschlüssel vernichtet ist.
//!
//! Der Kopf bleibt für immer lesbar. Er enthält daher **keine** Angaben zu
//! Personen, Fahrzeugen oder Orten; die stehen nur in der Nutzlast.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::kanon::{KanonFehler, kanonisch};

/// Kennung des Vertrags im Kopf und im Export.
pub const VERTRAG: &str = "fb/1";

/// Unverschlüsselter, gehashter Kopf eines Ereignisses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kopf {
    pub seq: u64,
    pub event_id: Uuid,
    pub mandant: String,
    /// Fachlicher Monat `JJJJ-MM`; sein Jahr bestimmt den Datenschlüssel.
    pub monat: String,
    pub typ: String,
    pub schema: u16,
    /// Zeitpunkt der Buchung in Mikrosekunden seit 1970-01-01 UTC.
    pub zeit_us: i64,
    /// Ereignis, auf das sich dieses bezieht.
    pub bezug: Option<Uuid>,
    /// SHA-256 der zugehörigen Belege, in der gebuchten Reihenfolge.
    pub belege: Vec<[u8; 32]>,
}

impl Kopf {
    /// Kanonische Bytes des Kopfs.
    pub fn kanon(&self) -> Result<Vec<u8>, KanonFehler> {
        kanonisch(&json!({
            "v": VERTRAG,
            "seq": self.seq,
            "event_id": self.event_id.to_string(),
            "mandant": self.mandant,
            "monat": self.monat,
            "typ": self.typ,
            "schema": self.schema,
            "zeit_us": self.zeit_us,
            "bezug": uuid_wert(self.bezug),
            "belege": self.belege.iter().map(hex::encode).collect::<Vec<_>>(),
        }))
    }

    /// Hash des Ereignisses nach `fb/1`.
    pub fn hash(&self, prev_hash: &[u8; 32], chiffrat: &[u8]) -> Result<[u8; 32], KanonFehler> {
        let mut h = Sha256::new();
        h.update(prev_hash);
        h.update(self.kanon()?);
        h.update(Sha256::digest(chiffrat));
        Ok(h.finalize().into())
    }
}

/// Zusatzdaten der Verschlüsselung (AAD): bindet das Chiffrat an sein Ereignis.
///
/// `seq` und `zeit_us` fehlen, weil die Datenbank sie erst beim Buchen vergibt.
pub fn zusatzdaten(
    event_id: Uuid,
    mandant: &str,
    monat: &str,
    typ: &str,
    schema: u16,
    bezug: Option<Uuid>,
) -> Result<Vec<u8>, KanonFehler> {
    kanonisch(&json!({
        "v": VERTRAG,
        "event_id": event_id.to_string(),
        "mandant": mandant,
        "monat": monat,
        "typ": typ,
        "schema": schema,
        "bezug": uuid_wert(bezug),
    }))
}

fn uuid_wert(u: Option<Uuid>) -> Value {
    u.map_or(Value::Null, |u| Value::String(u.to_string()))
}

/// Jahr aus `JJJJ-MM`; `None`, wenn die Form nicht stimmt.
pub fn jahr(monat: &str) -> Option<i32> {
    let (j, m) = monat.split_once('-')?;
    let ziffern = |t: &str, n: usize| t.len() == n && t.bytes().all(|b| b.is_ascii_digit());
    if !ziffern(j, 4) || !ziffern(m, 2) || !(1..=12).contains(&m.parse::<u8>().ok()?) {
        return None;
    }
    j.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kopf() -> Kopf {
        Kopf {
            seq: 1,
            event_id: Uuid::from_u128(1),
            mandant: "ppc".into(),
            monat: "2026-11".into(),
            typ: "FAHRT_BEGONNEN".into(),
            schema: 1,
            zeit_us: 1_793_520_000_000_000,
            bezug: None,
            belege: vec![[0xab; 32]],
        }
    }

    #[test]
    fn kopf_ist_genau_diese_zeichenkette() {
        let erwartet = format!(
            "{{\"belege\":[\"{}\"],\"bezug\":null,\"event_id\":\"00000000-0000-0000-0000-000000000001\",\"mandant\":\"ppc\",\"monat\":\"2026-11\",\"schema\":1,\"seq\":1,\"typ\":\"FAHRT_BEGONNEN\",\"v\":\"fb/1\",\"zeit_us\":1793520000000000}}",
            "ab".repeat(32)
        );
        assert_eq!(
            String::from_utf8(kopf().kanon().unwrap()).unwrap(),
            erwartet
        );
    }

    #[test]
    fn jedes_feld_aendert_den_hash() {
        let basis = kopf().hash(&[0; 32], b"x").unwrap();
        let aendern: [fn(&mut Kopf); 9] = [
            |k| k.seq = 2,
            |k| k.event_id = Uuid::from_u128(2),
            |k| k.mandant = "b".into(),
            |k| k.monat = "2026-12".into(),
            |k| k.typ = "FAHRT_BEENDET".into(),
            |k| k.schema = 2,
            |k| k.zeit_us += 1,
            |k| k.bezug = Some(Uuid::from_u128(9)),
            |k| k.belege.clear(),
        ];
        for f in aendern {
            let mut k = kopf();
            f(&mut k);
            assert_ne!(k.hash(&[0; 32], b"x").unwrap(), basis);
        }
        assert_ne!(kopf().hash(&[1; 32], b"x").unwrap(), basis);
        assert_ne!(kopf().hash(&[0; 32], b"y").unwrap(), basis);
    }

    #[test]
    fn monatsform() {
        assert_eq!(jahr("2026-11"), Some(2026));
        for falsch in ["2026-13", "2026-00", "2026-1", "26-11", "2026", "+026-11"] {
            assert_eq!(jahr(falsch), None, "{falsch}");
        }
    }
}
