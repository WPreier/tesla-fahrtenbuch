//! Hauptschlüssel und Jahresschlüssel (docs/05, ADR-007).
//!
//! Jede Nutzlast ist mit dem Datenschlüssel ihres Mandanten und Jahres
//! verschlüsselt (XChaCha20-Poly1305, zufällige Nonce von 24 Bytes davor).
//! Der Datenschlüssel liegt mit dem Hauptschlüssel verschlüsselt in der
//! Datenbank. Der Hauptschlüssel kommt als Datei vom Betriebssystem, im
//! Betrieb als systemd-Credential, das an das TPM gebunden ist (docs/21).

use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use fb_texte::text;
use hmac::{Hmac, Mac};
use postgres::GenericClient;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::Fehler;

const NONCE: usize = 24;

/// 32 Bytes, die beim Freigeben überschrieben werden.
pub type Schluessel = Zeroizing<[u8; 32]>;

/// Schützt die Jahresschlüssel. Gibt seinen Inhalt nie aus.
pub struct Hauptschluessel {
    schluessel: Schluessel,
    kennung: String,
}

impl std::fmt::Debug for Hauptschluessel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Hauptschluessel({})", self.kennung)
    }
}

impl Hauptschluessel {
    /// Aus 32 Bytes. Offensichtliche Beispielwerte werden abgelehnt (T-CRA-01).
    pub fn neu(bytes: [u8; 32]) -> Result<Self, String> {
        let schluessel = Zeroizing::new(bytes);
        let mut werte = *schluessel;
        werte.sort_unstable();
        let verschiedene = 1 + werte.windows(2).filter(|w| w[0] != w[1]).count();
        // Auf- und absteigende Zahlenfolgen und Text sind auch Beispielwerte.
        let folge = schluessel
            .windows(2)
            .all(|w| w[1].wrapping_sub(w[0]) == schluessel[1].wrapping_sub(schluessel[0]));
        let nur_text = schluessel.iter().all(|b| (0x20..0x7f).contains(b));
        werte.zeroize();
        if verschiedene < 16 || folge || nur_text {
            return Err(text("ledger.beispiel", &[]));
        }
        let mut h = Sha256::new();
        h.update(b"fb-hauptschluessel-kennung\0");
        h.update(*schluessel);
        let kennung = hex::encode(&h.finalize()[..8]);
        Ok(Self {
            schluessel,
            kennung,
        })
    }

    /// Liest eine Datei mit 64 Hex-Zeichen. Unter Unix darf sie nur für den
    /// Eigentümer lesbar sein.
    pub fn aus_datei(pfad: &Path) -> Result<Self, String> {
        Self::lesen(pfad, 0o077)
    }

    /// `verboten`: Rechte, die niemand haben darf.
    #[cfg_attr(not(unix), allow(unused_variables))]
    fn lesen(pfad: &Path, verboten: u32) -> Result<Self, String> {
        let zeige = pfad.display();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(pfad)
                .map_err(|e| format!("{zeige}: {e}"))?
                .permissions()
                .mode();
            if modus & verboten != 0 {
                return Err(text("ledger.rechte", &[("datei", &zeige)]));
            }
        }
        let inhalt =
            Zeroizing::new(std::fs::read_to_string(pfad).map_err(|e| format!("{zeige}: {e}"))?);
        let mut bytes = Zeroizing::new([0u8; 32]);
        hex::decode_to_slice(inhalt.trim(), &mut *bytes)
            .map_err(|_| text("ledger.hex", &[("datei", &zeige)]))?;
        Self::neu(*bytes)
    }

    /// Datei aus `FB_HAUPTSCHLUESSEL` oder das systemd-Credential
    /// `hauptschluessel` (docs/21).
    pub fn aus_umgebung() -> Result<Self, String> {
        let pfad = match std::env::var_os("FB_HAUPTSCHLUESSEL") {
            Some(p) => return Self::aus_datei(&PathBuf::from(p)),
            None => match std::env::var_os("CREDENTIALS_DIRECTORY") {
                // systemd gibt dem Dienst Zugriff über eine ACL; deren Maske
                // erscheint als Leserecht der Gruppe, ohne dass die Gruppe
                // lesen darf.
                Some(d) => Path::new(&d).join("hauptschluessel"),
                None => return Err(text("ledger.umgebung", &[("name", &"FB_HAUPTSCHLUESSEL")])),
            },
        };
        Self::lesen(&pfad, 0o037)
    }

    /// Eigener Schlüssel für einen Zweck außerhalb des Journals
    /// (HMAC-SHA-256). Verrät weder den Hauptschlüssel noch andere Zwecke.
    pub fn ableiten(&self, zweck: &str) -> Schluessel {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(&*self.schluessel)
            .unwrap_or_else(|_| unreachable!("HMAC nimmt jede Schlüssellänge"));
        m.update(b"fb-ableitung/1\0");
        m.update(zweck.as_bytes());
        Zeroizing::new(m.finalize().into_bytes().into())
    }

    /// Kennung zum Vergleichen, verrät nichts über den Schlüssel.
    pub fn kennung(&self) -> &str {
        &self.kennung
    }
}

/// Zufällige Bytes vom Betriebssystem.
pub fn zufall<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| text("ledger.zufall", &[("fehler", &e)]))?;
    Ok(b)
}

/// Verschlüsselt; Ergebnis ist Nonce ‖ Chiffrat ‖ Tag.
pub fn verschluesseln(schluessel: &[u8; 32], aad: &[u8], klar: &[u8]) -> Result<Vec<u8>, String> {
    let nonce: [u8; NONCE] = zufall()?;
    let chiffrat = XChaCha20Poly1305::new(schluessel.into())
        .encrypt(&XNonce::from(nonce), Payload { msg: klar, aad })
        .map_err(|_| text("ledger.verschluesseln", &[]))?;
    Ok([nonce.as_slice(), &chiffrat].concat())
}

/// Entschlüsselt und prüft, dass Chiffrat und `aad` unverändert sind.
pub fn entschluesseln(
    schluessel: &[u8; 32],
    aad: &[u8],
    daten: &[u8],
) -> Result<Zeroizing<Vec<u8>>, String> {
    let falsch = || text("ledger.entschluesseln", &[]);
    let (nonce, chiffrat) = daten.split_first_chunk::<NONCE>().ok_or_else(falsch)?;
    XChaCha20Poly1305::new(schluessel.into())
        .decrypt(&XNonce::from(*nonce), Payload { msg: chiffrat, aad })
        .map(Zeroizing::new)
        .map_err(|_| falsch())
}

fn huelle_aad(mandant: &str, jahr: i32) -> Vec<u8> {
    format!("fb-jahresschluessel/1\0{mandant}\0{jahr}").into_bytes()
}

/// Datenschlüssel eines Jahres. Wird bei jedem Zugriff neu gelesen, damit ein
/// vernichteter Schlüssel nicht im Speicher eines Dienstes weiterlebt.
pub fn jahresschluessel<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    mandant: &str,
    jahr: i32,
) -> Result<Schluessel, Fehler> {
    let ort: [(&str, &dyn std::fmt::Display); 2] = [("mandant", &mandant), ("jahr", &jahr)];
    let zeile = c
        .query_opt(
            "SELECT umhuellt, hauptschluessel FROM journal.jahresschluessel
              WHERE mandant = $1 AND jahr = $2",
            &[&mandant, &jahr],
        )?
        .ok_or_else(|| Fehler::Schluessel(text("ledger.kein_schluessel", &ort)))?;
    let umhuellt: Option<Vec<u8>> = zeile.get(0);
    let kennung: String = zeile.get(1);
    let umhuellt = umhuellt.ok_or_else(|| Fehler::Schluessel(text("ledger.vernichtet", &ort)))?;
    if kennung != haupt.kennung {
        return Err(Fehler::Schluessel(text(
            "ledger.falscher_haupt",
            &[("soll", &kennung), ("ist", &haupt.kennung)],
        )));
    }
    let klar = entschluesseln(&haupt.schluessel, &huelle_aad(mandant, jahr), &umhuellt)
        .map_err(Fehler::Schluessel)?;
    let mut aus = Zeroizing::new([0u8; 32]);
    if klar.len() != aus.len() {
        return Err(Fehler::Schluessel(text("ledger.entschluesseln", &[])));
    }
    aus.copy_from_slice(&klar);
    Ok(aus)
}

/// Wie [`jahresschluessel`], legt den Schlüssel beim ersten Mal an.
pub fn jahresschluessel_oder_neu<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    mandant: &str,
    jahr: i32,
) -> Result<Schluessel, Fehler> {
    let da = c.query_opt(
        "SELECT 1 FROM journal.jahresschluessel WHERE mandant = $1 AND jahr = $2",
        &[&mandant, &jahr],
    )?;
    if da.is_none() {
        let neu = Zeroizing::new(zufall::<32>().map_err(Fehler::Schluessel)?);
        let umhuellt = verschluesseln(&haupt.schluessel, &huelle_aad(mandant, jahr), &*neu)
            .map_err(Fehler::Schluessel)?;
        c.execute(
            "SELECT journal.jahresschluessel_anlegen($1, $2, $3, $4)",
            &[&mandant, &jahr, &umhuellt, &haupt.kennung],
        )?;
    }
    // Immer aus der Datenbank: ein anderer Schreiber kann schneller gewesen sein.
    jahresschluessel(c, haupt, mandant, jahr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispielwerte_werden_abgelehnt() {
        let folge: [u8; 32] = std::array::from_fn(|i| i as u8);
        for b in [
            [0u8; 32],
            [0x42; 32],
            folge,
            *b"changeme-changeme-changeme-12345",
        ] {
            assert!(Hauptschluessel::neu(b).is_err());
        }
        assert!(Hauptschluessel::neu(zufall().unwrap()).is_ok());
    }

    #[test]
    fn aad_und_chiffrat_sind_geschuetzt() {
        let s: [u8; 32] = zufall().unwrap();
        let c = verschluesseln(&s, b"a", b"{}").unwrap();
        assert_eq!(c.len(), 42);
        assert_eq!(&**entschluesseln(&s, b"a", &c).unwrap(), b"{}");
        assert!(entschluesseln(&s, b"b", &c).is_err());
        let mut kaputt = c.clone();
        kaputt[30] ^= 1;
        assert!(entschluesseln(&s, b"a", &kaputt).is_err());
        assert!(entschluesseln(&s, b"a", &c[..10]).is_err());
    }

    #[test]
    fn debug_zeigt_keinen_schluessel() {
        let b: [u8; 32] = zufall().unwrap();
        let t = format!("{:?}", Hauptschluessel::neu(b).unwrap());
        assert!(!t.contains(&hex::encode(b)[..8]));
    }

    #[cfg(unix)]
    #[test]
    fn datei_nur_fuer_eigentuemer() {
        use std::os::unix::fs::PermissionsExt;
        let pfad = std::env::temp_dir().join(format!("fb-haupt-{}", uuid::Uuid::new_v4()));
        std::fs::write(&pfad, hex::encode(zufall::<32>().unwrap())).unwrap();
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o640)).unwrap();
        assert!(Hauptschluessel::aus_datei(&pfad).is_err());
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o400)).unwrap();
        assert!(Hauptschluessel::aus_datei(&pfad).is_ok());
        // So sieht ein Credential von systemd mit ACL aus.
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o440)).unwrap();
        assert!(Hauptschluessel::aus_datei(&pfad).is_err());
        assert!(Hauptschluessel::lesen(&pfad, 0o037).is_ok());
        std::fs::remove_file(&pfad).unwrap();
    }
}
