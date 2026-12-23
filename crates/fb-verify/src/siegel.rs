//! Prüfung der Siegel (ShopPlan Kap. 06 Ebene 3, JOU-03, JOU-05).
//!
//! Eigene Umsetzung: Ed25519 mit `ed25519-dalek`, ML-DSA-65 mit `ml-dsa`
//! (RustCrypto). Der Signierdienst nutzt AWS-LC; zwei unabhängige
//! Umsetzungen müssen sich also einig sein.
//!
//! Geprüft wird ohne Zugang zum Shop: aus den veröffentlichten Siegeldateien,
//! einem Journal-Export und den öffentlichen Schlüsseln.

use ed25519_dalek::{Signature as EdSignatur, Verifier, VerifyingKey as EdSchluessel};
use fb_texte::text;
use ml_dsa::{EncodedVerifyingKey, MlDsa65, Signature as MlSignatur, VerifyingKey as MlSchluessel};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{Befund, Zeile};

/// Öffentliche Schlüssel (Datei `<id>.oeffentlich.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct Schluessel {
    pub id: String,
    pub zweck: String,
    pub ed25519: String,
    pub ml_dsa_65: String,
}

/// Eine Siegeldatei, wie sie veröffentlicht wird.
#[derive(Debug, Clone, Deserialize)]
pub struct Siegeldatei {
    pub siegel: Value,
    pub ed25519: String,
    pub ml_dsa_65: String,
}

/// Ergebnis der Siegelprüfung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiegelBericht {
    pub anzahl: u64,
    pub gesiegelt_bis_seq: u64,
}

fn feld_u64(v: &Value, k: &str, nr: u64) -> Result<u64, Befund> {
    v.get(k).and_then(Value::as_u64).ok_or(Befund {
        seq: nr,
        text: text("verify.s.feld", &[("feld", &k)]),
    })
}

fn feld_text<'a>(v: &'a Value, k: &str, nr: u64) -> Result<&'a str, Befund> {
    v.get(k).and_then(Value::as_str).ok_or(Befund {
        seq: nr,
        text: text("verify.s.feld", &[("feld", &k)]),
    })
}

/// Signierte Bytes: "PPC-SIEGEL" 0x00 0x01 ‖ kanonisches JSON des Körpers.
pub fn signierbytes(koerper: &Value) -> Option<Vec<u8>> {
    let mut t = String::new();
    if !koerper.is_object() || !crate::ausgeben(koerper, &mut t) {
        return None;
    }
    let mut b = b"PPC-SIEGEL\x00\x01".to_vec();
    b.extend_from_slice(t.as_bytes());
    Some(b)
}

/// Prüft beide Signaturen eines Siegels. Beide müssen gültig sein.
pub fn signaturen_pruefen(s: &Siegeldatei, k: &Schluessel) -> Result<(), String> {
    let bytes = signierbytes(&s.siegel).ok_or_else(|| text("verify.s.koerper", &[]))?;
    let h = |t: &str| hex::decode(t).map_err(|e| e.to_string());

    let ed_pub: [u8; 32] = h(&k.ed25519)?
        .try_into()
        .map_err(|_| text("verify.s.ed_schl", &[]))?;
    let ed_sig: [u8; 64] = h(&s.ed25519)?
        .try_into()
        .map_err(|_| text("verify.s.ed_sig", &[]))?;
    EdSchluessel::from_bytes(&ed_pub)
        .map_err(|e| e.to_string())?
        .verify(&bytes, &EdSignatur::from_bytes(&ed_sig))
        .map_err(|_| text("sig.ed_ungueltig", &[]))?;

    let ml_pub = h(&k.ml_dsa_65)?;
    let enc = EncodedVerifyingKey::<MlDsa65>::try_from(ml_pub.as_slice())
        .map_err(|_| text("verify.s.ml_schl", &[]))?;
    let vk = MlSchluessel::<MlDsa65>::decode(&enc);
    let sig = MlSignatur::<MlDsa65>::try_from(h(&s.ml_dsa_65)?.as_slice())
        .map_err(|_| text("verify.s.ml_sig", &[]))?;
    if !vk.verify_with_context(&bytes, &[], &sig) {
        return Err(text("sig.ml_ungueltig", &[]));
    }
    Ok(())
}

/// Merkle-Wurzel nach RFC 9162 (eigene Umsetzung).
pub fn merkle_wurzel(blaetter: &[Vec<u8>]) -> [u8; 32] {
    match blaetter.len() {
        0 => Sha256::digest([]).into(),
        1 => {
            let mut h = Sha256::new();
            h.update([0u8]);
            h.update(&blaetter[0]);
            h.finalize().into()
        }
        n => {
            let mut k = 1;
            while k * 2 < n {
                k *= 2;
            }
            let mut h = Sha256::new();
            h.update([1u8]);
            h.update(merkle_wurzel(&blaetter[..k]));
            h.update(merkle_wurzel(&blaetter[k..]));
            h.finalize().into()
        }
    }
}

/// Prüft eine Folge von Siegeln gegen einen Journal-Export (ab seq 1).
///
/// Erwartet die Siegel nach `nr` sortiert. Prüft Signaturen, lückenlose Folge,
/// Vorgänger-Hash, `letzter_hash` und Merkle-Wurzel über die Beleg-Hashes.
pub fn pruefen(
    siegel: &[Siegeldatei],
    export: &[Zeile],
    schluessel: &[Schluessel],
) -> Result<SiegelBericht, Befund> {
    let mut vorher_nr = 0u64;
    let mut vorher_bis = 0u64;
    let mut vorher_hash = "0".repeat(64);
    for s in siegel {
        let k = &s.siegel;
        let nr = feld_u64(k, "nr", vorher_nr + 1)?;
        let f = |t: String| Befund {
            seq: nr,
            text: text("verify.s.befund", &[("nr", &nr), ("text", &t)]),
        };
        if feld_text(k, "art", nr)? != "PPC-SIEGEL" || feld_u64(k, "version", nr)? != 1 {
            return Err(f(text("verify.s.art", &[])));
        }
        if nr != vorher_nr + 1 {
            return Err(f(text("verify.s.folge", &[("vorher", &vorher_nr)])));
        }
        let von = feld_u64(k, "von_seq", nr)?;
        let bis = feld_u64(k, "bis_seq", nr)?;
        if von != vorher_bis + 1 || bis < von {
            return Err(f(text(
                "verify.s.bereich",
                &[("von", &von), ("bis", &bis), ("vorher", &vorher_bis)],
            )));
        }
        if feld_text(k, "vorgaenger", nr)? != vorher_hash {
            return Err(f(text("verify.s.vorgaenger", &[])));
        }
        let id = feld_text(k, "schluessel", nr)?;
        let schl = schluessel
            .iter()
            .find(|x| x.id == id && x.zweck == "journal")
            .ok_or_else(|| f(text("verify.s.schluessel", &[("id", &id)])))?;
        signaturen_pruefen(s, schl).map_err(f)?;

        let bereich: Vec<&Zeile> = export
            .iter()
            .filter(|z| z.seq >= von && z.seq <= bis)
            .collect();
        if bereich.len() as u64 != bis - von + 1 {
            return Err(f(text("verify.s.export", &[])));
        }
        let letzter = bereich
            .last()
            .map(|z| z.hash.to_ascii_lowercase())
            .unwrap_or_default();
        if feld_text(k, "letzter_hash", nr)? != letzter {
            return Err(f(text("verify.s.letzter", &[("seq", &bis)])));
        }
        let mut blaetter = Vec::new();
        for z in &bereich {
            for d in &z.doc_sha256 {
                blaetter.push(hex::decode(d).map_err(|e| f(e.to_string()))?);
            }
        }
        if feld_u64(k, "anzahl_belege", nr)? != blaetter.len() as u64
            || feld_text(k, "merkle_wurzel", nr)? != hex::encode(merkle_wurzel(&blaetter))
        {
            return Err(f(text("verify.s.merkle", &[])));
        }
        let bytes = signierbytes(k).ok_or_else(|| f(text("verify.s.kanon", &[])))?;
        vorher_hash = hex::encode(Sha256::digest(&bytes));
        vorher_nr = nr;
        vorher_bis = bis;
    }
    Ok(SiegelBericht {
        anzahl: vorher_nr,
        gesiegelt_bis_seq: vorher_bis,
    })
}
