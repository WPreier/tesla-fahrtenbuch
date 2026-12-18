//! Signaturen der Checkpoints: hybrid mit Ed25519 und ML-DSA-65 als Notiz nach C2SP signed-note.
//!
//! * Ed25519: Signaturtyp `0x01` nach C2SP signed-note, Schlüsselname = Log-Name.
//! * ML-DSA-65 (FIPS 204, ohne Kontext): PPC-Erweiterung mit Typ `0xff` gefolgt von der
//!   Kennung `ppc-ml-dsa-65`, Schlüsselname `<log-name>/ml-dsa-65`.
//!
//! Schlüssel-ID je Zeile: die ersten 4 Bytes von `SHA-256(name ‖ 0x0A ‖ typ ‖ öffentlicher Schlüssel)`.
//! Beide Signaturen müssen gültig sein.
//!
//! Übergangslösung bis zur Signier-VM (siehe docs/architektur.md): Die Schlüssel liegen
//! als Datei auf dem Server (nur root lesbar, an den Dienst als systemd-Credential übergeben).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::Signer as _;
use ml_dsa::{KeyExport, Keypair, MlDsa65};
use sha2::{Digest, Sha256};

/// Typbytes der ML-DSA-65-Zeile (PPC-Erweiterung).
pub const ML_DSA_TYP: &[u8] = b"\xffppc-ml-dsa-65";
/// Typbyte der Ed25519-Zeile (C2SP signed-note).
pub const ED25519_TYP: &[u8] = &[0x01];

/// Signaturschlüssel des Logs.
pub struct Signierer {
    name: String,
    ed: ed25519_dalek::SigningKey,
    ml: ml_dsa::SigningKey<MlDsa65>,
}

/// Ein öffentlicher Schlüssel zum Veröffentlichen unter `/schluessel/`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Oeffentlich {
    /// Schlüsselname in der Signaturzeile.
    pub name: String,
    /// Verfahren.
    pub verfahren: &'static str,
    /// Schlüssel-ID (4 Bytes, hex).
    pub id: String,
    /// Prüfschlüssel nach C2SP signed-note: `<name>+<id hex>+<base64(typ ‖ schlüssel)>`.
    pub vkey: String,
    /// Öffentlicher Schlüssel roh, Base64.
    pub schluessel: String,
}

fn schluessel_id(name: &str, typ: &[u8], oeffentlich: &[u8]) -> [u8; 4] {
    let mut h = Sha256::new();
    h.update(name.as_bytes());
    h.update([0x0a]);
    h.update(typ);
    h.update(oeffentlich);
    let d = h.finalize();
    [d[0], d[1], d[2], d[3]]
}

fn zufall() -> Result<[u8; 32], String> {
    let mut s = [0u8; 32];
    getrandom::fill(&mut s).map_err(|e| format!("Zufallszahlen nicht verfügbar: {e}"))?;
    Ok(s)
}

fn seed_lesen(wert: &str, was: &str) -> Result<[u8; 32], String> {
    let b = hex::decode(wert.trim()).map_err(|_| format!("{was}: kein Hex"))?;
    b.try_into().map_err(|_| format!("{was}: nicht 32 Bytes"))
}

impl Signierer {
    /// Neue Schlüsseldatei als Text (zufällige Seeds).
    pub fn neue_datei() -> Result<String, String> {
        Ok(format!(
            "# PPC-Seal Signaturschlüssel (GEHEIM, nur für root lesbar)\n\
             # Erzeugt mit: seal-api schluessel erzeugen\n\
             ed25519 {}\n\
             ml-dsa-65 {}\n",
            hex::encode(zufall()?),
            hex::encode(zufall()?)
        ))
    }

    /// Liest die Schlüsseldatei.
    pub fn lesen(text: &str, name: &str) -> Result<Self, String> {
        let mut ed = None;
        let mut ml = None;
        for zeile in text.lines() {
            let zeile = zeile.trim();
            if zeile.is_empty() || zeile.starts_with('#') {
                continue;
            }
            match zeile.split_once(' ') {
                Some(("ed25519", w)) => ed = Some(seed_lesen(w, "ed25519")?),
                Some(("ml-dsa-65", w)) => ml = Some(seed_lesen(w, "ml-dsa-65")?),
                _ => return Err(format!("unbekannte Zeile in der Schlüsseldatei: {zeile}")),
            }
        }
        let ed = ed.ok_or("Zeile ed25519 fehlt")?;
        let ml = ml.ok_or("Zeile ml-dsa-65 fehlt")?;
        Ok(Self {
            name: name.to_string(),
            ed: ed25519_dalek::SigningKey::from_bytes(&ed),
            ml: ml_dsa::SigningKey::<MlDsa65>::from_seed(&ml.into()),
        })
    }

    fn ml_name(&self) -> String {
        format!("{}/ml-dsa-65", self.name)
    }

    fn ed_oeffentlich(&self) -> Vec<u8> {
        self.ed.verifying_key().to_bytes().to_vec()
    }

    fn ml_oeffentlich(&self) -> Vec<u8> {
        self.ml.verifying_key().to_bytes().to_vec()
    }

    /// Signiert einen Notiztext (endet mit `\n`) und liefert die ganze Notiz mit Signaturzeilen.
    pub fn notiz(&self, text: &str) -> String {
        let ed_sig = self.ed.sign(text.as_bytes()).to_bytes();
        let ed_id = schluessel_id(&self.name, ED25519_TYP, &self.ed_oeffentlich());
        let ml_sig = self.ml.sign(text.as_bytes()).encode();
        let ml_name = self.ml_name();
        let ml_id = schluessel_id(&ml_name, ML_DSA_TYP, &self.ml_oeffentlich());
        let zeile = |name: &str, id: [u8; 4], sig: &[u8]| {
            let mut b = id.to_vec();
            b.extend_from_slice(sig);
            format!("\u{2014} {name} {}\n", STANDARD.encode(b))
        };
        format!(
            "{text}\n{}{}",
            zeile(&self.name, ed_id, &ed_sig),
            zeile(&ml_name, ml_id, ml_sig.as_slice())
        )
    }

    /// Öffentliche Schlüssel (Ed25519, ML-DSA-65).
    pub fn oeffentlich(&self) -> Vec<Oeffentlich> {
        let eintrag = |name: String, verfahren, typ: &[u8], k: Vec<u8>| {
            let id = schluessel_id(&name, typ, &k);
            let mut tk = typ.to_vec();
            tk.extend_from_slice(&k);
            Oeffentlich {
                vkey: format!("{name}+{}+{}", hex::encode(id), STANDARD.encode(tk)),
                name,
                verfahren,
                id: hex::encode(id),
                schluessel: STANDARD.encode(k),
            }
        };
        vec![
            eintrag(
                self.name.clone(),
                "Ed25519",
                ED25519_TYP,
                self.ed_oeffentlich(),
            ),
            eintrag(
                self.ml_name(),
                "ML-DSA-65",
                ML_DSA_TYP,
                self.ml_oeffentlich(),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier as _;
    use ml_dsa::EncodedSignature;

    #[test]
    fn notiz_ist_pruefbar() {
        let datei = Signierer::neue_datei().unwrap();
        let s = Signierer::lesen(&datei, "seals.ppc.at/log").unwrap();
        let text = "seals.ppc.at/log/2026\n3\nAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n";
        let notiz = s.notiz(text);
        let (t, sigs) = notiz.split_once("\n\n").unwrap();
        assert_eq!(format!("{t}\n"), text);
        let zeilen: Vec<&str> = sigs.lines().collect();
        assert_eq!(zeilen.len(), 2);
        let k = s.oeffentlich();

        let ed = zeilen[0]
            .strip_prefix("\u{2014} seals.ppc.at/log ")
            .unwrap();
        let ed = STANDARD.decode(ed).unwrap();
        assert_eq!(hex::encode(&ed[..4]), k[0].id);
        let vk = ed25519_dalek::VerifyingKey::from_bytes(
            &STANDARD
                .decode(&k[0].schluessel)
                .unwrap()
                .try_into()
                .unwrap(),
        )
        .unwrap();
        let sig = ed25519_dalek::Signature::from_slice(&ed[4..]).unwrap();
        vk.verify(text.as_bytes(), &sig).unwrap();

        let ml = zeilen[1]
            .strip_prefix("\u{2014} seals.ppc.at/log/ml-dsa-65 ")
            .unwrap();
        let ml = STANDARD.decode(ml).unwrap();
        assert_eq!(hex::encode(&ml[..4]), k[1].id);
        let enc = EncodedSignature::<MlDsa65>::try_from(&ml[4..]).unwrap();
        let sig = ml_dsa::Signature::<MlDsa65>::decode(&enc).unwrap();
        s.ml.verifying_key().verify(text.as_bytes(), &sig).unwrap();

        // gleiche Datei, gleiche Schlüssel
        let s2 = Signierer::lesen(&datei, "seals.ppc.at/log").unwrap();
        assert_eq!(s2.oeffentlich()[1].vkey, k[1].vkey);
        assert!(k[0].vkey.starts_with("seals.ppc.at/log+"));
    }

    #[test]
    fn falsche_datei() {
        assert!(Signierer::lesen("ed25519 00", "x").is_err());
        assert!(Signierer::lesen("", "x").is_err());
        assert!(Signierer::lesen("rsa 00", "x").is_err());
    }
}
