//! Anfragen an Tesla.

use std::time::Duration;

use fb_ledger::fleet::prozent;
use fb_netz::ureq::{self, Agent};
use jiff::Timestamp;
use serde_json::Value;
use zeroize::Zeroizing;

/// Mehr schickt Tesla für eine Seite nicht.
const MAX_ANTWORT: u64 = 4 * 1024 * 1024;

/// Zugang zur Tesla-App des Betreibers.
pub struct Tesla {
    pub agent: Agent,
    /// Token-Endpunkt ohne `/oauth2/v3/token`.
    pub anmeldung: String,
    /// Fleet API der Region, zugleich `audience`.
    pub api: String,
    pub audience: String,
    pub client_id: String,
    pub geheimnis: Zeroizing<String>,
    pub ruecksprung: String,
}

impl std::fmt::Debug for Tesla {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tesla({})", self.api)
    }
}

/// Was Tesla nach einer Anmeldung ausgibt.
pub struct Token {
    pub zugriff: Zeroizing<String>,
    pub erneuern: Zeroizing<String>,
    pub gilt: Duration,
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Token({:?})", self.gilt)
    }
}

/// Warum es nicht ging. Texte von Tesla kommen nie in Meldungen: Sie könnten
/// Zugangsdaten oder Fahrgestellnummern enthalten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Absage {
    /// Anmeldung abgelaufen oder widerrufen; ein Mensch muss sich neu anmelden.
    Anmeldung,
    /// Störung oder zu viele Anfragen: später noch einmal.
    Spaeter {
        wort: &'static str,
        warten: Option<Duration>,
    },
    /// Tesla lehnt diese Anfrage ab, Wiederholen hilft nicht.
    Abgelehnt(u16),
}

impl Absage {
    /// Kennwort für `fleet.stand.fehler`; die Oberfläche hat Texte dazu.
    pub fn wort(&self) -> &'static str {
        match self {
            Self::Anmeldung => "anmeldung",
            Self::Spaeter { wort, .. } => wort,
            Self::Abgelehnt(403) => "zustimmung",
            Self::Abgelehnt(_) => "abgelehnt",
        }
    }
}

fn stoerung() -> Absage {
    Absage::Spaeter {
        wort: "stoerung",
        warten: None,
    }
}

type Http = ureq::http::Response<ureq::Body>;

impl Tesla {
    fn antwort(r: Result<Http, ureq::Error>) -> Result<(u16, Value), Absage> {
        let mut r = r.map_err(|_| Absage::Spaeter {
            wort: "nicht_erreichbar",
            warten: None,
        })?;
        let status = r.status().as_u16();
        if status == 429 {
            let warten = r
                .headers()
                .get("retry-after")
                .and_then(|w| w.to_str().ok()?.parse().ok())
                .map(Duration::from_secs);
            return Err(Absage::Spaeter {
                wort: "zu_viele",
                warten,
            });
        }
        if status >= 500 {
            return Err(stoerung());
        }
        let v = r
            .body_mut()
            .with_config()
            .limit(MAX_ANTWORT)
            .read_to_vec()
            .map_err(|_| stoerung())?;
        Ok((status, serde_json::from_slice(&v).unwrap_or(Value::Null)))
    }

    fn token(&self, felder: &[(&str, &str)]) -> Result<Token, Absage> {
        let koerper = Zeroizing::new(
            felder
                .iter()
                .map(|(n, w)| format!("{n}={}", prozent(w)))
                .collect::<Vec<_>>()
                .join("&"),
        );
        let r = self
            .agent
            .post(format!("{}/oauth2/v3/token", self.anmeldung))
            .content_type("application/x-www-form-urlencoded")
            .send(koerper.as_bytes());
        let (status, v) = Self::antwort(r)?;
        if status != 200 {
            return Err(match v["error"].as_str() {
                Some("login_required" | "invalid_grant" | "invalid_auth_code") => Absage::Anmeldung,
                // Falsche client_id oder falsches Geheimnis: Einstellungen prüfen.
                _ => Absage::Abgelehnt(status),
            });
        }
        let wort = |n: &str| Some(Zeroizing::new(v[n].as_str()?.to_string()));
        Ok(Token {
            zugriff: wort("access_token").ok_or_else(stoerung)?,
            // Ohne offline_access gibt es keines; dann ist die Zustimmung unvollständig.
            erneuern: wort("refresh_token").ok_or(Absage::Abgelehnt(403))?,
            gilt: Duration::from_secs(v["expires_in"].as_u64().unwrap_or(0)),
        })
    }

    /// Tauscht den Code aus dem Browser gegen die ersten Token.
    pub fn einloesen(&self, code: &str) -> Result<Token, Absage> {
        self.token(&[
            ("grant_type", "authorization_code"),
            ("client_id", &self.client_id),
            ("client_secret", &self.geheimnis),
            ("code", code),
            ("audience", &self.audience),
            ("redirect_uri", &self.ruecksprung),
        ])
    }

    /// Jedes Refresh-Token gilt nur einmal; das neue muss gespeichert sein,
    /// bevor es weitergeht.
    pub fn erneuern(&self, token: &str) -> Result<Token, Absage> {
        self.token(&[
            ("grant_type", "refresh_token"),
            ("client_id", &self.client_id),
            ("refresh_token", token),
        ])
    }

    fn holen(&self, zugriff: &str, weg: &str) -> Result<Value, Absage> {
        let r = self
            .agent
            .get(format!("{}{weg}", self.api))
            .header("Authorization", format!("Bearer {zugriff}"))
            .call();
        match Self::antwort(r)? {
            (200, v) => Ok(v),
            (401, _) => Err(Absage::Anmeldung),
            (s, _) => Err(Absage::Abgelehnt(s)),
        }
    }

    /// Fahrgestellnummer und Name aller Fahrzeuge des Kontos.
    pub fn fahrzeuge(&self, zugriff: &str) -> Result<Vec<(String, String)>, Absage> {
        let mut alle = Vec::new();
        for seite in 1..=20 {
            let v = self.holen(
                zugriff,
                &format!("/api/1/vehicles?page={seite}&page_size=100"),
            )?;
            for f in v["response"].as_array().ok_or_else(stoerung)? {
                let Some(vin) = f["vin"].as_str() else {
                    continue;
                };
                let name = f["display_name"].as_str().unwrap_or_default();
                alle.push((vin.to_string(), name.chars().take(40).collect()));
            }
            if v["pagination"]["next"].is_null() {
                break;
            }
        }
        Ok(alle)
    }

    /// Supercharger-Sitzungen, älteste zuerst.
    pub fn ladungen(&self, zugriff: &str, von: Timestamp) -> Result<Vec<Value>, Absage> {
        let mut alle = Vec::new();
        for seite in 1..=100 {
            let mut v = self.holen(
                zugriff,
                &format!(
                    "/api/1/dx/charging/history?startTime={}&pageNo={seite}&pageSize=50&sortOrder=ASC",
                    prozent(&von.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
                ),
            )?;
            // Teslas Beispiele zeigen die Liste mit und ohne Hülle.
            let v = if v["response"].is_object() {
                v["response"].take()
            } else {
                v
            };
            let Value::Array(l) = &v["data"] else {
                return Err(stoerung());
            };
            alle.extend(l.iter().cloned());
            if l.is_empty() || v["hasMoreData"] != true {
                break;
            }
        }
        Ok(alle)
    }
}
