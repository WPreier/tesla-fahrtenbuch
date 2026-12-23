//! Prüfung des Fahrtenbuch-Journals im Vertrag `fb/1` (docs/05).
//!
//! Eigener Code, getrennt von `fb-journal`. Geprüft wird ohne Schlüssel: die
//! Kette deckt das Chiffrat ab, nicht den Klartext. Geprüfte Regeln:
//!
//! * `seq` lückenlos, `prev_hash` und `hash` richtig, `event_id` einmalig,
//! * `bezug` zeigt auf ein früheres Ereignis desselben Mandanten,
//! * kein Ereignis zu einem abgeschlossenen Monat (ADR-019); auf dessen
//!   Ereignisse darf nur noch ein `VERMERK` verweisen.

use std::collections::{HashMap, HashSet};

use fb_texte::text;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{Befund, Bericht};

/// Eine Zeile aus `fb-ledger export`.
#[derive(Debug, Clone, Deserialize)]
pub struct Zeile {
    pub v: String,
    pub seq: u64,
    pub event_id: String,
    pub mandant: String,
    pub monat: String,
    pub typ: String,
    pub schema: u16,
    pub zeit_us: i64,
    pub bezug: Option<String>,
    pub belege: Vec<String>,
    pub chiffrat: String,
    pub prev_hash: String,
    pub hash: String,
}

/// Ist die erste Zeile des Exports im Vertrag `fb/1`?
pub fn erkannt(inhalt: &str) -> bool {
    #[derive(Deserialize)]
    struct Kennung {
        v: Option<String>,
    }
    inhalt
        .lines()
        .find(|l| !l.trim().is_empty())
        .and_then(|l| serde_json::from_str::<Kennung>(l).ok())
        .is_some_and(|k| k.v.as_deref() == Some("fb/1"))
}

/// Liest JSON Lines.
pub fn jsonl_lesen(inhalt: &str) -> Result<Vec<Zeile>, String> {
    inhalt
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            serde_json::from_str(l)
                .map_err(|e| text("verify.zeile", &[("nr", &(i + 1)), ("fehler", &e)]))
        })
        .collect()
}

/// Kleine Hex-Zeichen, wahlweise mit fester Länge in Bytes.
fn hex_feld(feld: &str, wert: &str, bytes: Option<usize>) -> Result<Vec<u8>, String> {
    let falsch = || text("verify.f.hex", &[("feld", &feld)]);
    let klein = wert
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !klein || bytes.is_some_and(|n| wert.len() != 2 * n) {
        return Err(falsch());
    }
    hex::decode(wert).map_err(|_| falsch())
}

/// Lässt nur Zeichen zu, die in JSON nicht maskiert werden, damit der Kopf
/// unten als Text zusammengesetzt werden kann.
fn form(feld: &str, wert: &str, gut: bool) -> Result<(), String> {
    let zeichen = wert
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if gut && zeichen && !wert.is_empty() {
        Ok(())
    } else {
        Err(text("verify.f.form", &[("feld", &feld)]))
    }
}

fn ist_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

fn ist_monat(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b[..4].iter().chain(&b[5..]).all(u8::is_ascii_digit)
        && matches!(
            &s[5..],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
}

/// Hash nach `fb/1`, eigene Umsetzung.
pub fn ereignis_hash(z: &Zeile) -> Result<[u8; 32], String> {
    form("event_id", &z.event_id, ist_uuid(&z.event_id))?;
    form("mandant", &z.mandant, true)?;
    form("monat", &z.monat, ist_monat(&z.monat))?;
    form("typ", &z.typ, true)?;
    let bezug = match &z.bezug {
        Some(b) => {
            form("bezug", b, ist_uuid(b))?;
            format!("\"{b}\"")
        }
        None => "null".into(),
    };
    let mut belege = Vec::new();
    for b in &z.belege {
        hex_feld("belege", b, Some(32))?;
        belege.push(format!("\"{b}\""));
    }
    let kopf = format!(
        "{{\"belege\":[{}],\"bezug\":{bezug},\"event_id\":\"{}\",\"mandant\":\"{}\",\"monat\":\"{}\",\"schema\":{},\"seq\":{},\"typ\":\"{}\",\"v\":\"fb/1\",\"zeit_us\":{}}}",
        belege.join(","),
        z.event_id,
        z.mandant,
        z.monat,
        z.schema,
        z.seq,
        z.typ,
        z.zeit_us,
    );
    let mut h = Sha256::new();
    h.update(hex_feld("prev_hash", &z.prev_hash, Some(32))?);
    h.update(kopf.as_bytes());
    h.update(Sha256::digest(hex_feld("chiffrat", &z.chiffrat, None)?));
    Ok(h.finalize().into())
}

/// Prüft das ganze Journal ab seq 1.
pub fn pruefen(zeilen: &[Zeile]) -> Result<Bericht, Befund> {
    let mut vorher_seq = 0u64;
    let mut vorher_hash = "0".repeat(64);
    let mut monat_von: HashMap<&str, (&str, &str)> = HashMap::new();
    let mut abgeschlossen: HashSet<(&str, &str)> = HashSet::new();
    for z in zeilen {
        let fehler = |text: String| Befund { seq: z.seq, text };
        if z.v != "fb/1" {
            return Err(fehler(text("verify.f.version", &[])));
        }
        if z.seq != vorher_seq + 1 {
            return Err(fehler(text(
                "verify.seq",
                &[("seq", &z.seq), ("vorher", &vorher_seq)],
            )));
        }
        if z.prev_hash != vorher_hash {
            return Err(fehler(text("verify.prev", &[])));
        }
        let h = hex::encode(ereignis_hash(z).map_err(fehler)?);
        if h != z.hash {
            return Err(fehler(text(
                "verify.hash",
                &[("ist", &z.hash), ("soll", &h)],
            )));
        }
        if abgeschlossen.contains(&(z.mandant.as_str(), z.monat.as_str())) {
            return Err(fehler(text("verify.f.monat", &[("monat", &z.monat)])));
        }
        if let Some(b) = &z.bezug {
            match monat_von.get(b.as_str()) {
                Some((mandant, monat)) if *mandant == z.mandant => {
                    if z.typ != "VERMERK" && abgeschlossen.contains(&(*mandant, *monat)) {
                        return Err(fehler(text("verify.f.bezug_monat", &[("monat", monat)])));
                    }
                }
                _ => return Err(fehler(text("verify.f.bezug", &[("id", b)]))),
            }
        }
        if monat_von
            .insert(&z.event_id, (&z.mandant, &z.monat))
            .is_some()
        {
            return Err(fehler(text("verify.f.doppelt", &[("id", &z.event_id)])));
        }
        if z.typ == "MONAT_ABGESCHLOSSEN" {
            abgeschlossen.insert((&z.mandant, &z.monat));
        }
        vorher_seq = z.seq;
        vorher_hash = h;
    }
    Ok(Bericht {
        anzahl: zeilen.len() as u64,
        letzte_seq: vorher_seq,
        letzter_hash: vorher_hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vektoren() -> Vec<Zeile> {
        #[derive(Deserialize)]
        struct Datei {
            ereignisse: Vec<Zeile>,
        }
        serde_json::from_str::<Datei>(include_str!("../../../testdaten/journal-vektoren-fb1.json"))
            .unwrap()
            .ereignisse
    }

    /// Rechnet die Kette ab `ab` neu, wie es ein Fälscher täte.
    fn neu_verketten(z: &mut [Zeile], ab: usize) {
        for i in ab..z.len() {
            z[i].seq = i as u64 + 1;
            z[i].prev_hash = match i {
                0 => "0".repeat(64),
                _ => z[i - 1].hash.clone(),
            };
            z[i].hash = hex::encode(ereignis_hash(&z[i]).unwrap());
        }
    }

    #[test]
    fn vektoren_mit_eigenem_code() {
        let z = vektoren();
        assert_eq!(pruefen(&z).unwrap().anzahl, z.len() as u64);
    }

    #[test]
    fn jede_aenderung_faellt_auf() {
        let aendern: [fn(&mut Zeile); 7] = [
            |z| z.chiffrat.replace_range(0..2, "01"),
            |z| z.monat = "2026-09".into(),
            |z| z.typ = "FAHRT_IGNORIERT".into(),
            |z| z.zeit_us += 1,
            |z| z.mandant = "andere".into(),
            |z| z.belege.push("00".repeat(32)),
            |z| z.schema = 2,
        ];
        for f in aendern {
            let mut z = vektoren();
            f(&mut z[1]);
            assert_eq!(pruefen(&z).unwrap_err().seq, 2);
        }
        let mut z = vektoren();
        z.remove(1);
        assert_eq!(pruefen(&z).unwrap_err().seq, 3);
    }

    /// T-ABSCHLUSS-01: eingeschleust, Kette danach neu gerechnet.
    #[test]
    fn eingeschleustes_ereignis_nach_abschluss() {
        let mut z = vektoren();
        let abschluss = z
            .iter()
            .position(|e| e.typ == "MONAT_ABGESCHLOSSEN")
            .unwrap();
        let mut falsch = z[0].clone();
        falsch.event_id = "00000000-0000-4000-8000-0000000000ff".into();
        z.insert(abschluss + 1, falsch.clone());
        neu_verketten(&mut z, abschluss + 1);
        assert!(pruefen(&z).unwrap_err().text.contains("abgeschlossen"));

        // Auch über den Bezug aus einem offenen Monat.
        let mut z = vektoren();
        falsch.monat = "2026-11".into();
        falsch.typ = "ZWECK_GESETZT".into();
        falsch.bezug = Some(z[0].event_id.clone());
        z.insert(abschluss + 1, falsch);
        neu_verketten(&mut z, abschluss + 1);
        assert!(pruefen(&z).unwrap_err().text.contains("abgeschlossenen"));
    }

    #[test]
    fn steuerzeichen_im_kopf_werden_abgelehnt() {
        let mut z = vektoren()[0].clone();
        z.mandant = "a\",\"x\":\"b".into();
        assert!(ereignis_hash(&z).is_err());
    }
}
