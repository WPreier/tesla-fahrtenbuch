//! Test-Zertifikate: eine CA für Fahrzeuge, eine für den Server.
//!
//! `fleet-telemetry` erkennt Fahrzeuge am Aussteller `TeslaMotors` und nimmt
//! die VIN aus dem Subject. Beides wird hier nachgebaut. Die privaten Schlüssel
//! der CAs werden nicht gespeichert; für neue Zertifikate gibt es eine neue CA.

use std::path::Path;

use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, date_time_ymd,
};

/// Zertifikat und Schlüssel als PEM.
#[derive(Clone)]
pub struct Paar {
    pub zertifikat: String,
    pub schluessel: String,
}

impl std::fmt::Debug for Paar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Paar(…)")
    }
}

#[derive(Debug, Clone)]
pub struct Satz {
    /// Prüft Fahrzeuge (`tls.ca_file` in der Konfiguration von `fleet-telemetry`).
    pub fahrzeug_ca: String,
    /// Prüft den Server (Feld `ca` der Telemetrie-Konfiguration).
    pub server_ca: String,
    pub server: Paar,
    /// Je VIN ein Zertifikat.
    pub fahrzeuge: Vec<(String, Paar)>,
}

fn ca(name: &str) -> Result<(String, Issuer<'static, KeyPair>), rcgen::Error> {
    let mut p = grund(name, Vec::new())?;
    p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    p.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let schluessel = KeyPair::generate()?;
    let pem = p.self_signed(&schluessel)?.pem();
    Ok((pem, Issuer::new(p, schluessel)))
}

fn grund(name: &str, namen: Vec<String>) -> Result<CertificateParams, rcgen::Error> {
    let mut p = CertificateParams::new(namen)?;
    p.distinguished_name = rcgen::DistinguishedName::new();
    p.distinguished_name.push(DnType::CommonName, name);
    p.not_before = date_time_ymd(2025, 1, 1);
    p.not_after = date_time_ymd(2035, 1, 1);
    Ok(p)
}

fn ausstellen(
    ca: &Issuer<'static, KeyPair>,
    name: &str,
    namen: Vec<String>,
    zweck: ExtendedKeyUsagePurpose,
) -> Result<Paar, rcgen::Error> {
    let mut p = grund(name, namen)?;
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![zweck];
    let schluessel = KeyPair::generate()?;
    Ok(Paar {
        zertifikat: p.signed_by(&schluessel, ca)?.pem(),
        schluessel: schluessel.serialize_pem(),
    })
}

/// Neuer Satz für einen Server unter `servername` und die angegebenen VINs.
pub fn erzeugen(servername: &str, vins: &[&str]) -> Result<Satz, String> {
    let bauen = || -> Result<Satz, rcgen::Error> {
        let (fahrzeug_ca, aussteller) = ca("TeslaMotors")?;
        let (server_ca, server_aussteller) = ca("tesla-sim Server-CA")?;
        Ok(Satz {
            fahrzeug_ca,
            server_ca,
            server: ausstellen(
                &server_aussteller,
                servername,
                vec![servername.into()],
                ExtendedKeyUsagePurpose::ServerAuth,
            )?,
            fahrzeuge: vins
                .iter()
                .map(|vin| {
                    let p = ausstellen(
                        &aussteller,
                        vin,
                        Vec::new(),
                        ExtendedKeyUsagePurpose::ClientAuth,
                    )?;
                    Ok(((*vin).to_string(), p))
                })
                .collect::<Result<_, rcgen::Error>>()?,
        })
    };
    bauen().map_err(|e| format!("Zertifikate: {e}"))
}

impl Satz {
    /// Legt den Satz in einem neuen Verzeichnis ab; Vorhandenes bleibt unberührt.
    pub fn speichern(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        neu(&dir.join("fahrzeug-ca.pem"), &self.fahrzeug_ca, false)?;
        neu(&dir.join("server-ca.pem"), &self.server_ca, false)?;
        let paare = self
            .fahrzeuge
            .iter()
            .map(|(vin, p)| (vin.as_str(), p))
            .chain([("server", &self.server)]);
        for (name, p) in paare {
            neu(&dir.join(format!("{name}.pem")), &p.zertifikat, false)?;
            neu(&dir.join(format!("{name}.key")), &p.schluessel, true)?;
        }
        Ok(())
    }
}

fn neu(pfad: &Path, text: &str, geheim: bool) -> Result<(), String> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(if geheim { 0o600 } else { 0o644 });
    }
    #[cfg(not(unix))]
    let _ = geheim;
    o.open(pfad)
        .and_then(|mut d| d.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Liest das Paar eines Fahrzeugs aus einem Verzeichnis von [`Satz::speichern`].
pub fn paar_lesen(dir: &Path, name: &str) -> Result<Paar, String> {
    let lesen = |endung: &str| {
        let p = dir.join(format!("{name}.{endung}"));
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    Ok(Paar {
        zertifikat: lesen("pem")?,
        schluessel: lesen("key")?,
    })
}
