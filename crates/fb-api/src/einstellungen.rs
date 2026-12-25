//! Einstellungen aus der Umgebung (docs/21).

use std::net::SocketAddr;
use std::path::PathBuf;

use fb_ledger::fleet::adresse_gueltig;
use fb_ledger::schluessel::Hauptschluessel;
use fb_texte::text;

use crate::dienst::TeslaApp;
use crate::webauthn::Partei;

#[derive(Debug)]
pub struct Einstellungen {
    pub adresse: String,
    pub mandant: String,
    pub haupt: Hauptschluessel,
    pub lauschen: SocketAddr,
    pub partei: Partei,
    /// Weboberfläche gleich mit ausliefern, nur zum Ausprobieren.
    pub site: Option<PathBuf>,
    pub tesla: Option<TeslaApp>,
}

fn wert(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|w| !w.is_empty())
}

fn pflicht(name: &str) -> Result<String, String> {
    wert(name).ok_or_else(|| text("ledger.umgebung", &[("name", &name)]))
}

impl Einstellungen {
    pub fn aus_umgebung() -> Result<Self, String> {
        let origin = pflicht("FB_API_ORIGIN")?;
        let partei = partei(&origin).ok_or_else(|| text("api.origin", &[("wert", &origin)]))?;
        let lauschen = wert("FB_API_LISTEN").unwrap_or_else(|| "127.0.0.1:8040".into());
        let lauschen: SocketAddr = lauschen
            .parse()
            .ok()
            .filter(|a: &SocketAddr| a.ip().is_loopback())
            .ok_or_else(|| text("api.lauschen", &[("wert", &lauschen)]))?;
        let site = wert("FB_API_SITE").map(PathBuf::from);
        if site.is_some() && partei.rp_id != "localhost" {
            return Err(text("api.site", &[]));
        }
        let anmeldung =
            wert("FB_TESLA_ANMELDUNG").unwrap_or_else(|| "https://auth.tesla.com".into());
        if !adresse_gueltig(&anmeldung) {
            return Err(text(
                "fleet.adresse",
                &[("name", &"FB_TESLA_ANMELDUNG"), ("wert", &anmeldung)],
            ));
        }
        let tesla = wert("FB_TESLA_CLIENT_ID").map(|client_id| TeslaApp {
            client_id,
            anmeldung,
        });
        Ok(Self {
            tesla,
            adresse: pflicht("FB_DATABASE_URL")?,
            mandant: pflicht("FB_MANDANT")?,
            haupt: Hauptschluessel::aus_umgebung()?,
            lauschen,
            partei,
            site,
        })
    }
}

/// Aus der Adresse der Oberfläche. Ohne TLS nur auf dem eigenen Rechner.
pub fn partei(origin: &str) -> Option<Partei> {
    let host = match origin.strip_prefix("https://") {
        Some(h) if !h.contains(':') => h,
        Some(_) => return None,
        None => {
            let (h, port) = origin.strip_prefix("http://")?.split_once(':')?;
            port.parse::<u16>().ok()?;
            (h == "localhost").then_some(h)?
        }
    };
    let gut = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    gut.then(|| Partei {
        rp_id: host.into(),
        origins: vec![origin.into()],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen() {
        assert_eq!(partei("https://tfb.ppc.at").unwrap().rp_id, "tfb.ppc.at");
        assert_eq!(partei("http://localhost:8080").unwrap().rp_id, "localhost");
        for falsch in [
            "http://tfb.ppc.at:80",
            "http://127.0.0.1:8080",
            "https://tfb.ppc.at/",
            "https://TFB.ppc.at",
            "http://localhost",
            "tfb.ppc.at",
            "https://",
        ] {
            assert!(partei(falsch).is_none(), "{falsch}");
        }
    }
}
