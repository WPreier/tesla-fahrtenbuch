//! Fleet API und Anmeldung wie bei Tesla, aber mit simulierter Zeit.
//!
//! [`FleetApi::behandeln`] ist eine reine Funktion von Anfrage zu Antwort und
//! braucht kein Netz; [`bedienen`] stellt sie über HTTP bereit, nur lokal.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use fb_uhr::{TestUhr, Uhr};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::fahrzeug::{Bord, Gang, Ladevorgang, Ladezustand, Verlauf, Zustand, verlauf};
use crate::szenario::{Fahrzeug, Ladeart, MAX_SEKUNDEN, Schritt, Szenario};
use crate::telemetrie::{Melder, Zustellung, feld_bekannt};
use crate::{MM_JE_MEILE, bruch};

/// Zugangsdaten der App im Simulator. Kein Geheimnis: sie gelten nirgends sonst.
pub const CLIENT_ID: &str = "tesla-sim-client";
pub const CLIENT_GEHEIMNIS: &str = "tesla-sim-geheimnis";
/// Wert, den Tesla im Feld `audience` für Europa verlangt.
pub const AUDIENCE: &str = "https://fleet-api.prd.eu.vn.cloud.tesla.com";

const TAG: i64 = 86_400;
const CODE_GILT_S: i64 = 120;
const ZUGRIFF_GILT_S: i64 = 8 * 3600;
const ERNEUERN_GILT_S: i64 = 90 * TAG;
/// So lange gilt das zuletzt verwendete Refresh-Token noch, falls die Antwort verloren ging.
const NACHFRIST_S: i64 = TAG;
/// Nach so langer Standzeit schläft das Fahrzeug.
const SCHLAF_NACH_S: i64 = 900;
/// So lange rechnet ein Lauf mit Eingriffen von Hand: hält den Speicherbedarf klein.
const MAX_LAUFZEIT_S: i64 = 4 * TAG;
/// Größter angenommener Inhalt einer Anfrage.
const MAX_INHALT: u64 = 1024 * 1024;

const LADEBEFEHLE: [&str; 4] = [
    "charge_start",
    "charge_stop",
    "set_charge_limit",
    "set_charging_amps",
];
/// Befehle aus docs/08, die der Simulator annimmt.
const BEFEHLE: [&str; 21] = [
    "set_scheduled_charging",
    "set_scheduled_departure",
    "charge_port_door_open",
    "charge_port_door_close",
    "auto_conditioning_start",
    "auto_conditioning_stop",
    "set_temps",
    "set_preconditioning_max",
    "remote_seat_heater_request",
    "remote_steering_wheel_heater_request",
    "set_sentry_mode",
    "door_lock",
    "door_unlock",
    "navigation_request",
    "actuate_trunk",
    "window_control",
    "schedule_software_update",
    "honk_horn",
    "flash_lights",
    "set_cabin_overheat_protection",
    "set_climate_keeper_mode",
];

#[derive(Debug, Clone, Default)]
pub struct Anfrage {
    pub methode: String,
    pub pfad: String,
    pub abfrage: Vec<(String, String)>,
    /// Kopfzeile `Authorization`.
    pub anmeldung: Option<String>,
    pub inhalt: Vec<u8>,
}

impl Anfrage {
    /// `url` = Pfad mit Abfrage, z. B. `/api/1/vehicles?page=1`.
    pub fn neu(methode: &str, url: &str) -> Self {
        let (pfad, abfrage) = url.split_once('?').unwrap_or((url, ""));
        Self {
            methode: methode.into(),
            pfad: pfad.into(),
            abfrage: formular(abfrage),
            ..Self::default()
        }
    }

    pub fn mit_token(mut self, token: &str) -> Self {
        self.anmeldung = Some(format!("Bearer {token}"));
        self
    }

    pub fn mit_json(mut self, v: &Value) -> Self {
        self.inhalt = v.to_string().into_bytes();
        self
    }

    fn wert(&self, name: &str) -> Option<&str> {
        self.abfrage
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }

    fn json(&self) -> Result<Value, Antwort> {
        serde_json::from_slice(&self.inhalt).map_err(|_| fehler(400, "invalid JSON body"))
    }

    /// Felder des Token-Endpunkts, als Formular oder JSON.
    fn felder(&self) -> BTreeMap<String, String> {
        if let Ok(Value::Object(m)) = serde_json::from_slice(&self.inhalt) {
            return m
                .into_iter()
                .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
                .collect();
        }
        formular(&String::from_utf8_lossy(&self.inhalt))
            .into_iter()
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antwort {
    pub status: u16,
    pub typ: &'static str,
    pub kopf: Vec<(&'static str, String)>,
    pub inhalt: Vec<u8>,
}

impl Antwort {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.inhalt).unwrap_or(Value::Null)
    }

    pub fn kopfzeile(&self, name: &str) -> Option<&str> {
        self.kopf
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, w)| w.as_str())
    }
}

fn antwort(status: u16, v: &Value) -> Antwort {
    Antwort {
        status,
        typ: "application/json",
        kopf: Vec::new(),
        inhalt: v.to_string().into_bytes(),
    }
}

fn ok(v: Value) -> Antwort {
    antwort(200, &json!({ "response": v }))
}

/// Fehler in Teslas Hülle.
fn fehler(status: u16, text: &str) -> Antwort {
    antwort(
        status,
        &json!({"response": null, "error": text, "error_description": ""}),
    )
}

fn oauth_fehler(status: u16, art: &str, text: &str) -> Antwort {
    antwort(status, &json!({"error": art, "error_description": text}))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Zugang {
    scopes: Vec<String>,
    /// Partner-Token: gilt für die App, nicht für ein Konto.
    partner: bool,
    bis: Timestamp,
}

#[derive(Debug, Clone)]
struct Erneuern {
    scopes: Vec<String>,
    bis: Timestamp,
    verwendet: Option<Timestamp>,
}

#[derive(Debug)]
struct Stoerung {
    status: u16,
    anzahl: u32,
    pfad: String,
}

/// Ein angenommener Befehl, abrufbar unter `/sim/befehle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Befehl {
    pub zeit: Timestamp,
    pub vin: String,
    pub name: String,
    pub inhalt: String,
}

#[derive(Debug, Default)]
struct Innen {
    codes: BTreeMap<String, (Vec<String>, String, Timestamp)>,
    zugaenge: BTreeMap<String, Zugang>,
    erneuern: BTreeMap<String, Erneuern>,
    zuletzt_verwendet: Option<String>,
    /// (VIN, Art, Tag seit 1970) → Anzahl
    zaehler: BTreeMap<(String, &'static str, i64), u32>,
    geweckt: BTreeMap<String, Timestamp>,
    /// VIN → (Konfiguration, vom Fahrzeug übernommen)
    telemetrie: BTreeMap<String, (Value, bool)>,
    stoerungen: Vec<Stoerung>,
    befehle: Vec<Befehl>,
}

#[derive(Debug)]
struct Wagen {
    f: Fahrzeug,
    v: RwLock<Arc<Verlauf>>,
    id: u64,
}

impl Wagen {
    fn verlauf(&self) -> Arc<Verlauf> {
        self.v
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn aendern(&self, f: impl FnOnce(&mut Verlauf)) {
        let mut v = self.v.write().unwrap_or_else(PoisonError::into_inner);
        f(Arc::make_mut(&mut v));
    }
}

#[derive(Debug)]
pub struct FleetApi {
    start: Timestamp,
    wagen: Vec<Wagen>,
    uhr: TestUhr,
    /// Erlaubte Rücksprungadresse der Anmeldung.
    ruecksprung: String,
    /// Die Uhr lässt sich nicht vorstellen: Wer Telemetrie empfängt, lehnt
    /// Messwerte aus der Zukunft ab.
    nur_echtzeit: bool,
    innen: Mutex<Innen>,
}

type Ergebnis = Result<Antwort, Antwort>;

impl FleetApi {
    /// Für den Mock-Dienst mit Telemetrie: kein Vorstellen der Uhr.
    pub fn nur_echtzeit(mut self) -> Self {
        self.nur_echtzeit = true;
        self
    }

    /// Die Uhr steht zu Beginn auf dem Start des Szenarios.
    pub fn neu(s: &Szenario, ruecksprung: &str) -> Self {
        Self {
            start: s.start,
            wagen: s
                .fahrzeuge
                .iter()
                .zip(1u64..)
                .map(|(f, n)| Wagen {
                    f: f.clone(),
                    v: RwLock::new(Arc::new(verlauf(f))),
                    id: 100_000 + n,
                })
                .collect(),
            uhr: TestUhr::neu(s.start),
            ruecksprung: ruecksprung.into(),
            nur_echtzeit: false,
            innen: Mutex::default(),
        }
    }

    pub fn uhr(&self) -> &TestUhr {
        &self.uhr
    }

    fn innen(&self) -> MutexGuard<'_, Innen> {
        self.innen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sekunde(&self) -> i64 {
        self.uhr.jetzt().duration_since(self.start).as_secs()
    }

    pub fn behandeln(&self, a: &Anfrage) -> Antwort {
        self.verteilen(a).unwrap_or_else(|e| e)
    }

    fn verteilen(&self, a: &Anfrage) -> Ergebnis {
        let teile: Vec<&str> = a.pfad.trim_matches('/').split('/').collect();
        if (a.methode.as_str(), a.pfad.as_str()) == ("GET", "/") {
            return Ok(Antwort {
                status: 200,
                typ: "text/html; charset=utf-8",
                kopf: Vec::new(),
                inhalt: include_bytes!("bedienseite.html").to_vec(),
            });
        }
        if teile.first() == Some(&"sim") {
            return self.steuern(a, &teile[1..]);
        }
        if let Some(s) = self.stoerung(&a.pfad) {
            return Err(s);
        }
        match (a.methode.as_str(), teile.as_slice()) {
            ("GET", ["oauth2", "v3", "authorize"]) => self.anmelden(a),
            ("POST", ["oauth2", "v3", "token"]) => self.token(a),
            ("GET", ["api", "1", "vehicles"]) => self.liste(a),
            ("POST", ["api", "1", "vehicles", "fleet_telemetry_config"]) => {
                self.telemetrie_setzen(a)
            }
            ("GET", ["api", "1", "vehicles", vin]) => {
                self.zugang(a, "vehicle_device_data")?;
                Ok(ok(self.kurz(self.wagen(vin)?)))
            }
            ("GET", ["api", "1", "vehicles", vin, "vehicle_data"]) => self.daten(a, vin),
            ("POST", ["api", "1", "vehicles", vin, "wake_up"]) => self.wecken(a, vin),
            ("GET", ["api", "1", "vehicles", vin, "fleet_telemetry_config"]) => {
                self.telemetrie_lesen(a, vin)
            }
            ("DELETE", ["api", "1", "vehicles", vin, "fleet_telemetry_config"]) => {
                self.zugang(a, "vehicle_device_data")?;
                let vin = &self.wagen(vin)?.f.vin;
                let weg = self.innen().telemetrie.remove(vin).is_some();
                Ok(ok(json!({"updated_vehicles": u8::from(weg)})))
            }
            ("POST", ["api", "1", "vehicles", vin, "command", name]) => self.befehl(a, vin, name),
            ("GET", ["api", "1", "dx", "charging", "history"]) => self.ladehistorie(a),
            ("GET", ["api", "1", "dx", "charging", "invoice", id]) => self.rechnung(a, id),
            ("GET", ["api", "1", "products"]) => self.produkte(a),
            ("GET", ["api", "1", "energy_sites", id, "telemetry_history"]) => self.wallbox(a, id),
            ("GET", ["api", "1", "partner_accounts", "fleet_telemetry_errors"]) => {
                if !self.angemeldet(a)?.partner {
                    return Err(fehler(403, "partner token required"));
                }
                Ok(ok(json!({"fleet_telemetry_errors": []})))
            }
            _ => Err(fehler(404, "not_found")),
        }
    }

    // --- Steuerung des Simulators ---

    fn steuern(&self, a: &Anfrage, teile: &[&str]) -> Ergebnis {
        match (a.methode.as_str(), teile) {
            ("GET", ["uhr"]) => {}
            ("POST", ["uhr"]) if self.nur_echtzeit => {
                return Err(fehler(409, "mit Telemetrie läuft die Uhr nur in Echtzeit"));
            }
            ("POST", ["uhr"]) => {
                let s = a.json()?["vor_sekunden"]
                    .as_i64()
                    .ok_or_else(|| fehler(400, "vor_sekunden fehlt"))?;
                self.uhr
                    .vorstellen(SignedDuration::from_secs(s))
                    .map_err(|e| fehler(400, &e.to_string()))?;
            }
            ("POST", ["stoerung"]) => {
                let j = a.json()?;
                let zahl = |n: &str, sonst: u64| j[n].as_u64().unwrap_or(sonst);
                let status = u16::try_from(zahl("status", 503)).unwrap_or(0);
                if !(400..=599).contains(&status) {
                    return Err(fehler(400, "status muss zwischen 400 und 599 liegen"));
                }
                self.innen().stoerungen.push(Stoerung {
                    status,
                    anzahl: u32::try_from(zahl("anzahl", 1)).unwrap_or(u32::MAX),
                    pfad: j["pfad"].as_str().unwrap_or("/").into(),
                });
            }
            ("GET", ["zustand"]) => return Ok(antwort(200, &self.zustand())),
            ("POST", ["schritt"]) => return self.schritt(a),
            ("POST", ["befehl"]) => return self.von_hand(a),
            ("GET", ["befehle"]) => {
                let b: Vec<Value> = self
                    .innen()
                    .befehle
                    .iter()
                    .map(|b| {
                        json!({"zeit": b.zeit.to_string(), "vin": b.vin, "name": b.name,
                               "inhalt": b.inhalt})
                    })
                    .collect();
                return Ok(antwort(200, &json!(b)));
            }
            _ => return Err(fehler(404, "not_found")),
        }
        Ok(antwort(
            200,
            &json!({"jetzt": self.uhr.jetzt().to_string()}),
        ))
    }

    fn stoerung(&self, pfad: &str) -> Option<Antwort> {
        let mut i = self.innen();
        let s = i
            .stoerungen
            .iter_mut()
            .find(|s| s.anzahl > 0 && pfad.starts_with(&s.pfad))?;
        s.anzahl -= 1;
        Some(fehler(s.status, "simulated failure"))
    }

    // --- Anmeldung ---

    /// Zustimmung im Browser. Der Simulator stimmt immer zu.
    fn anmelden(&self, a: &Anfrage) -> Ergebnis {
        let schlecht = |t: &str| oauth_fehler(400, "invalid_request", t);
        let adresse = a.wert("redirect_uri").unwrap_or_default();
        if a.wert("client_id") != Some(CLIENT_ID) || adresse != self.ruecksprung {
            return Err(schlecht("client_id or redirect_uri not registered"));
        }
        let status = a.wert("state").unwrap_or_default();
        if a.wert("response_type") != Some("code") || status.is_empty() {
            return Err(schlecht("response_type=code and state are required"));
        }
        let scopes: Vec<String> = a
            .wert("scope")
            .unwrap_or_default()
            .split_whitespace()
            .map(Into::into)
            .collect();
        if !scopes.iter().any(|s| s == "openid") {
            return Err(schlecht("scope openid is required"));
        }
        let code = geheim();
        let bis = self.in_sekunden(CODE_GILT_S);
        self.innen()
            .codes
            .insert(code.clone(), (scopes, adresse.into(), bis));
        let trenner = if adresse.contains('?') { '&' } else { '?' };
        let ziel = format!("{adresse}{trenner}code={code}&state={}", prozent(status));
        Ok(Antwort {
            status: 302,
            typ: "text/plain",
            kopf: vec![("Location", ziel)],
            inhalt: Vec::new(),
        })
    }

    fn in_sekunden(&self, s: i64) -> Timestamp {
        self.uhr.jetzt() + SignedDuration::from_secs(s)
    }

    fn token(&self, a: &Anfrage) -> Ergebnis {
        let f = a.felder();
        let wert = |n: &str| f.get(n).map(String::as_str).unwrap_or_default();
        if wert("client_id") != CLIENT_ID {
            return Err(oauth_fehler(401, "invalid_client", "unknown client_id"));
        }
        let art = wert("grant_type");
        // Beim Erneuern verlangt Tesla kein Geheimnis, sonst schon.
        if art != "refresh_token" && wert("client_secret") != CLIENT_GEHEIMNIS {
            return Err(oauth_fehler(401, "invalid_client", "wrong client_secret"));
        }
        if art != "refresh_token" && wert("audience") != AUDIENCE {
            return Err(oauth_fehler(400, "invalid_request", "audience is required"));
        }
        let jetzt = self.uhr.jetzt();
        let mut i = self.innen();
        match art {
            "authorization_code" => {
                let ungueltig = || oauth_fehler(400, "invalid_grant", "code is not valid");
                let (scopes, adresse, bis) = i.codes.remove(wert("code")).ok_or_else(ungueltig)?;
                if bis < jetzt || adresse != wert("redirect_uri") {
                    return Err(ungueltig());
                }
                Ok(self.ausgeben(&mut i, scopes, false))
            }
            "client_credentials" => {
                let scopes = wert("scope").split_whitespace().map(Into::into).collect();
                Ok(self.ausgeben(&mut i, scopes, true))
            }
            "refresh_token" => {
                let alt = wert("refresh_token").to_string();
                let neu_anmelden = || oauth_fehler(401, "login_required", "refresh token invalid");
                let zuletzt = i.zuletzt_verwendet.as_deref() == Some(alt.as_str());
                let t = i.erneuern.get_mut(&alt).ok_or_else(neu_anmelden)?;
                let gilt = match t.verwendet {
                    None => jetzt <= t.bis,
                    Some(am) => zuletzt && jetzt.duration_since(am).as_secs() <= NACHFRIST_S,
                };
                if !gilt {
                    return Err(neu_anmelden());
                }
                t.verwendet.get_or_insert(jetzt);
                let scopes = t.scopes.clone();
                i.zuletzt_verwendet = Some(alt);
                Ok(self.ausgeben(&mut i, scopes, false))
            }
            _ => Err(oauth_fehler(400, "unsupported_grant_type", art)),
        }
    }

    fn ausgeben(&self, i: &mut Innen, scopes: Vec<String>, partner: bool) -> Antwort {
        let zugriff = geheim();
        let mut j = json!({
            "access_token": zugriff, "token_type": "Bearer", "expires_in": ZUGRIFF_GILT_S,
        });
        if !partner && scopes.iter().any(|s| s == "offline_access") {
            let t = geheim();
            j["refresh_token"] = json!(t);
            i.erneuern.insert(
                t,
                Erneuern {
                    scopes: scopes.clone(),
                    bis: self.in_sekunden(ERNEUERN_GILT_S),
                    verwendet: None,
                },
            );
        }
        i.zugaenge.insert(
            zugriff,
            Zugang {
                scopes,
                partner,
                bis: self.in_sekunden(ZUGRIFF_GILT_S),
            },
        );
        antwort(200, &j)
    }

    fn angemeldet(&self, a: &Anfrage) -> Result<Zugang, Antwort> {
        let ohne = || fehler(401, "token expired (401)");
        let token = a
            .anmeldung
            .as_deref()
            .and_then(|k| k.strip_prefix("Bearer "))
            .ok_or_else(ohne)?;
        let z = self.innen().zugaenge.get(token).cloned().ok_or_else(ohne)?;
        if z.bis < self.uhr.jetzt() {
            return Err(ohne());
        }
        Ok(z)
    }

    /// Prüft Token und Scope für Daten des Kontos.
    fn zugang(&self, a: &Anfrage, scope: &str) -> Result<Zugang, Antwort> {
        let z = self.angemeldet(a)?;
        if z.partner || !z.scopes.iter().any(|s| s == scope) {
            return Err(fehler(403, "Unauthorized missing scopes"));
        }
        Ok(z)
    }

    // --- Fahrzeuge ---

    fn wagen(&self, vin: &str) -> Result<&Wagen, Antwort> {
        self.wagen
            .iter()
            .find(|w| w.f.vin == vin || w.id.to_string() == vin)
            .ok_or_else(|| fehler(404, "not_found"))
    }

    /// `online`, `asleep` oder `offline`.
    fn erreichbar(&self, w: &Wagen) -> &'static str {
        let s = self.sekunde();
        if w.f
            .funkloecher
            .iter()
            .any(|l| (l.ab_s..l.ab_s + l.dauer_s).contains(&s))
        {
            return "offline";
        }
        let geweckt = self
            .innen()
            .geweckt
            .get(&w.f.vin)
            .is_some_and(|t| self.uhr.jetzt().duration_since(*t).as_secs() < SCHLAF_NACH_S);
        let ruhig = |z: &Zustand| z.gang == Gang::P && z.watt == 0 && !z.bord.klima;
        let v = w.verlauf();
        let schlaeft =
            s >= SCHLAF_NACH_S && !geweckt && (s - SCHLAF_NACH_S..=s).all(|s| ruhig(v.bei(s)));
        if schlaeft { "asleep" } else { "online" }
    }

    fn kurz(&self, w: &Wagen) -> Value {
        json!({
            "id": w.id, "vehicle_id": w.id, "vin": w.f.vin, "display_name": w.f.name,
            "access_type": "OWNER", "state": self.erreichbar(w), "in_service": false,
            "api_version": 100,
        })
    }

    fn liste(&self, a: &Anfrage) -> Ergebnis {
        self.zugang(a, "vehicle_device_data")?;
        let (seite, groesse) = (zahl(a, "page", 1)?, zahl(a, "page_size", 100)?);
        let alle: Vec<Value> = self
            .wagen
            .iter()
            .skip((seite - 1).saturating_mul(groesse))
            .take(groesse)
            .map(|w| self.kurz(w))
            .collect();
        let gesamt = self.wagen.len();
        let weiter = (seite.saturating_mul(groesse) < gesamt).then_some(seite + 1);
        Ok(antwort(
            200,
            &json!({
                "count": gesamt, "response": alle,
                "pagination": {
                    "previous": (seite > 1).then_some(seite - 1), "next": weiter,
                    "current": seite, "per_page": groesse, "count": gesamt,
                    "pages": gesamt.div_ceil(groesse),
                },
            }),
        ))
    }

    /// Zählt eine Anfrage; über dem Tageslimit Fehler 429.
    fn zaehlen(&self, vin: &str, art: &'static str, limit: u32) -> Result<(), Antwort> {
        let jetzt = self.uhr.jetzt().as_second();
        let mut i = self.innen();
        let n = i
            .zaehler
            .entry((vin.into(), art, jetzt.div_euclid(TAG)))
            .or_default();
        if *n < limit {
            *n += 1;
            return Ok(());
        }
        let rest = (TAG - jetzt.rem_euclid(TAG)).to_string();
        let mut e = fehler(429, "vehicle rate limit exceeded");
        e.kopf = vec![
            ("RateLimit-Limit", limit.to_string()),
            ("RateLimit-Remaining", "0".into()),
            ("RateLimit-Reset", rest.clone()),
            ("Retry-After", rest),
        ];
        Err(e)
    }

    fn wach(&self, w: &Wagen) -> Result<(), Antwort> {
        if self.erreichbar(w) == "online" {
            Ok(())
        } else {
            Err(fehler(
                408,
                "vehicle unavailable: vehicle is offline or asleep",
            ))
        }
    }

    fn daten(&self, a: &Anfrage, vin: &str) -> Ergebnis {
        let z = self.zugang(a, "vehicle_device_data")?;
        let w = self.wagen(vin)?;
        self.zaehlen(&w.f.vin, "daten", 200)?;
        self.wach(w)?;
        let z_ort = z.scopes.iter().any(|s| s == "vehicle_location");
        let gewuenscht: Vec<&str> = a
            .wert("endpoints")
            .unwrap_or("charge_state;climate_state;drive_state;vehicle_state")
            .split(';')
            .collect();
        let (v, sekunde) = (w.verlauf(), self.sekunde());
        let s = v.bei(sekunde);
        let zeit = self.uhr.jetzt().as_millisecond();
        let meilen = |m: i64| bruch(m * 1000, MM_JE_MEILE);
        let mut j = self.kurz(w);
        for e in gewuenscht {
            let (teil, wert) = match e {
                "charge_state" => (
                    "charge_state",
                    json!({
                        "battery_level": s.ladestand_e2() / 100,
                        "battery_range": meilen(s.reichweite_m()),
                        "charging_state": match s.laden {
                            Ladezustand::Getrennt => "Disconnected",
                            Ladezustand::Beginnt => "Starting",
                            Ladezustand::Laedt => "Charging",
                            Ladezustand::Fertig => "Complete",
                        },
                        "charge_energy_added": bruch(s.geladen_batterie_wh, 1000),
                        "charger_power": s.watt / 1000,
                        "charge_limit_soc": s.bord.ladelimit,
                        "charge_port_door_open": s.bord.ladeklappe,
                        "timestamp": zeit,
                    }),
                ),
                "drive_state" | "location_data" => {
                    let mut d = json!({
                        "shift_state": match s.gang { Gang::P => "P", Gang::D => "D" },
                        "speed": (s.kmh > 0).then(|| s.kmh * 1_000_000 / MM_JE_MEILE),
                        "timestamp": zeit,
                    });
                    if e == "location_data" {
                        if !z_ort {
                            return Err(fehler(403, "Unauthorized missing scopes"));
                        }
                        d["latitude"] = json!(bruch(s.ort.lat_e6, 1_000_000));
                        d["longitude"] = json!(bruch(s.ort.lon_e6, 1_000_000));
                    } else if j.get("drive_state").is_some() {
                        continue;
                    }
                    ("drive_state", d)
                }
                "vehicle_state" => (
                    "vehicle_state",
                    json!({
                        "odometer": meilen(s.km_stand_m), "car_version": w.f.version,
                        "locked": s.bord.verriegelt, "sentry_mode": s.bord.waechter,
                        "vehicle_name": w.f.name, "timestamp": zeit,
                    }),
                ),
                "climate_state" => (
                    "climate_state",
                    json!({
                        "inside_temp": bruch(s.bord.innen_bei(sekunde), 10),
                        "outside_temp": bruch(s.bord.aussen_e1, 10),
                        "is_climate_on": s.bord.klima,
                        "driver_temp_setting": bruch(s.bord.soll_e1, 10),
                        "timestamp": zeit,
                    }),
                ),
                _ => continue,
            };
            j[teil] = wert;
        }
        Ok(ok(j))
    }

    fn wecken(&self, a: &Anfrage, vin: &str) -> Ergebnis {
        self.zugang(a, "vehicle_device_data")?;
        let w = self.wagen(vin)?;
        self.zaehlen(&w.f.vin, "wecken", 15)?;
        if self.erreichbar(w) != "offline" {
            let jetzt = self.uhr.jetzt();
            self.innen().geweckt.insert(w.f.vin.clone(), jetzt);
        }
        Ok(ok(self.kurz(w)))
    }

    fn befehl(&self, a: &Anfrage, vin: &str, name: &str) -> Ergebnis {
        let laden = LADEBEFEHLE.contains(&name);
        if !laden && !BEFEHLE.contains(&name) {
            return Err(fehler(404, "not_found"));
        }
        let z = self.angemeldet(a)?;
        let darf = |s: &str| !z.partner && z.scopes.iter().any(|x| x == s);
        if !darf("vehicle_cmds") && !(laden && darf("vehicle_charging_cmds")) {
            return Err(fehler(403, "Unauthorized missing scopes"));
        }
        let w = self.wagen(vin)?;
        self.zaehlen(&w.f.vin, "befehle", 50)?;
        if laden {
            self.zaehlen(&w.f.vin, "ladebefehle", 5)?;
        }
        self.wach(w)?;
        if w.f.ohne_schluessel {
            return Err(fehler(
                422,
                "vehicle rejected request: your public key has not been paired with the vehicle",
            ));
        }
        let inhalt = if a.inhalt.is_empty() {
            Value::Null
        } else {
            a.json()?
        };
        self.ausfuehren(w, name, &inhalt)?;
        self.innen().befehle.push(Befehl {
            zeit: self.uhr.jetzt(),
            vin: w.f.vin.clone(),
            name: name.into(),
            inhalt: String::from_utf8_lossy(&a.inhalt).into_owned(),
        });
        Ok(ok(json!({"result": true, "reason": ""})))
    }

    /// Wirkung eines Befehls am Fahrzeug. Die übrigen werden nur vermerkt.
    fn ausfuehren(&self, w: &Wagen, name: &str, j: &Value) -> Result<(), Antwort> {
        let s = self.sekunde();
        laufzeit_pruefen(s)?;
        let bord = |f: &dyn Fn(&mut Bord)| w.aendern(|v| v.bord_aendern(s, f));
        let falsch = |feld: &str| fehler(400, &format!("invalid {feld}"));
        match name {
            "door_lock" => bord(&|b| b.verriegelt = true),
            "door_unlock" => bord(&|b| b.verriegelt = false),
            "charge_port_door_open" => bord(&|b| b.ladeklappe = true),
            "charge_port_door_close" => bord(&|b| b.ladeklappe = false),
            "auto_conditioning_start" => bord(&|b| b.klima_schalten(s, true, b.soll_e1)),
            "auto_conditioning_stop" => bord(&|b| b.klima_schalten(s, false, b.soll_e1)),
            "set_sentry_mode" => {
                let an = j["on"].as_bool().ok_or_else(|| falsch("on"))?;
                bord(&|b| b.waechter = an);
            }
            "set_charge_limit" => {
                let p = j["percent"]
                    .as_i64()
                    .filter(|p| (50..=100).contains(p))
                    .ok_or_else(|| falsch("percent"))?;
                bord(&|b| b.ladelimit = p);
            }
            "set_temps" => {
                let t = zehntel(&j["driver_temp"])
                    .filter(|t| (150..=280).contains(t))
                    .ok_or_else(|| falsch("driver_temp"))?;
                bord(&|b| b.klima_schalten(s, b.klima, t));
            }
            "charge_stop" if w.verlauf().bei(s).watt > 0 => {
                w.aendern(|v| v.eingreifen(&w.f, s, &Schritt::Parken { sekunden: 1 }));
            }
            _ => {}
        }
        Ok(())
    }

    // --- Mock-Dienst: Eingriffe von der Bedienseite ---

    /// Kilometerstand jedes Fahrzeugs in Metern, damit er Neustarts übersteht.
    pub fn km_staende(&self) -> BTreeMap<String, i64> {
        let s = self.sekunde();
        self.wagen
            .iter()
            .map(|w| (w.f.vin.clone(), w.verlauf().bei(s).km_stand_m))
            .collect()
    }

    /// Zustand aller Fahrzeuge für die Bedienseite, in metrischen Einheiten.
    fn zustand(&self) -> Value {
        let s = self.sekunde();
        let wagen: Vec<Value> = self
            .wagen
            .iter()
            .map(|w| {
                let v = w.verlauf();
                let z = v.bei(s);
                json!({
                    "vin": w.f.vin, "name": w.f.name, "modell": w.f.modell,
                    "version": w.f.version, "erreichbar": self.erreichbar(w),
                    // Die Adresse gilt nur, solange das Fahrzeug dort steht.
                    "adresse": w.f.adresse.as_ref().filter(|_| z.ort == w.f.ort),
                    "ort_e6": [z.ort.lat_e6, z.ort.lon_e6],
                    "start_e6": [w.f.ort.lat_e6, w.f.ort.lon_e6],
                    "faehrt": z.gang == Gang::D, "kmh": z.kmh,
                    "ziel": z.ziel.as_ref().map(|z| &z.0),
                    "km_stand_m": z.km_stand_m, "ladestand_e2": z.ladestand_e2(),
                    "reichweite_m": z.reichweite_m(), "watt": z.watt,
                    "geladen_wh": z.geladen_wh, "ladelimit": z.bord.ladelimit,
                    "verriegelt": z.bord.verriegelt, "waechter": z.bord.waechter,
                    "klima": z.bord.klima, "soll_e1": z.bord.soll_e1,
                    "innen_e1": z.bord.innen_bei(s), "aussen_e1": z.bord.aussen_e1,
                })
            })
            .collect();
        json!({
            "jetzt": self.uhr.jetzt().to_string(), "nur_echtzeit": self.nur_echtzeit,
            "fahrzeuge": wagen,
        })
    }

    /// `{"vin": …, "schritt": {"tun": "fahren", …}}`: ab jetzt fahren, laden, parken.
    fn schritt(&self, a: &Anfrage) -> Ergebnis {
        let j = a.json()?;
        let w = self.wagen(j["vin"].as_str().unwrap_or_default())?;
        let schritt: Schritt = serde_json::from_value(j["schritt"].clone())
            .map_err(|e| fehler(400, &e.to_string()))?;
        if !schritt.gueltig() || schritt.sekunden() > MAX_SEKUNDEN {
            return Err(fehler(400, "Schritt mit ungültigem Wert"));
        }
        let s = self.sekunde();
        laufzeit_pruefen(s)?;
        w.aendern(|v| v.eingreifen(&w.f, s, &schritt));
        Ok(antwort(200, &self.zustand()))
    }

    /// `{"vin": …, "name": "door_lock", "inhalt": {…}}`: wie aus der Tesla-App,
    /// ohne Anmeldung und Tageslimit.
    fn von_hand(&self, a: &Anfrage) -> Ergebnis {
        let j = a.json()?;
        let w = self.wagen(j["vin"].as_str().unwrap_or_default())?;
        self.ausfuehren(w, j["name"].as_str().unwrap_or_default(), &j["inhalt"])?;
        Ok(antwort(200, &self.zustand()))
    }

    /// Meldet je Fahrzeug alles, was seit `ab` neu ist, der Reihe nach.
    /// `ab` ist die erste noch nicht gemeldete Sekunde und wird weitergestellt.
    pub fn melden(
        &self,
        vin: &str,
        ab: &mut i64,
        melder: &mut Melder,
        mut aus: impl FnMut(Zustellung),
    ) {
        let Ok(w) = self.wagen(vin) else { return };
        // Die laufende Sekunde kann sich noch ändern.
        let bis = self.sekunde();
        let v = w.verlauf();
        while *ab < bis {
            if let Some(nachricht) = melder.sekunde(&v, *ab, self.zeit(*ab)) {
                aus(Zustellung {
                    um: self.uhr.jetzt(),
                    erneut: false,
                    neu_verbunden: false,
                    nachricht,
                });
            }
            *ab += 1;
        }
    }

    // --- Telemetrie-Konfiguration ---

    fn telemetrie_setzen(&self, a: &Anfrage) -> Ergebnis {
        let z = self.zugang(a, "vehicle_device_data")?;
        let j = a.json()?;
        let vins = j["vins"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| fehler(400, "vins is required"))?;
        let k = &j["config"];
        for n in ["hostname", "ca"] {
            if k[n].as_str().is_none_or(str::is_empty) {
                return Err(fehler(400, &format!("config.{n} is required")));
            }
        }
        let felder = k["fields"]
            .as_object()
            .ok_or_else(|| fehler(400, "config.fields is required"))?;
        for (n, f) in felder {
            if !feld_bekannt(n) || f["interval_seconds"].as_i64().is_none_or(|i| i < 1) {
                return Err(fehler(400, &format!("invalid field {n}")));
            }
            let ort = ["Location", "DestinationLocation", "DestinationName"].contains(&n.as_str());
            if ort && !z.scopes.iter().any(|s| s == "vehicle_location") {
                return Err(fehler(403, "Unauthorized missing scopes"));
            }
        }
        if k["exp"]
            .as_i64()
            .is_some_and(|e| e <= self.uhr.jetzt().as_second())
        {
            return Err(fehler(400, "config.exp is in the past"));
        }
        let wagen = vins
            .iter()
            .map(|v| self.wagen(v.as_str().unwrap_or_default()))
            .collect::<Result<Vec<_>, _>>()?;
        let (ohne, mit): (Vec<&Wagen>, Vec<&Wagen>) =
            wagen.into_iter().partition(|w| w.f.ohne_schluessel);
        for w in &mit {
            self.innen()
                .telemetrie
                .insert(w.f.vin.clone(), (k.clone(), false));
        }
        let ohne: Vec<&str> = ohne.iter().map(|w| w.f.vin.as_str()).collect();
        Ok(ok(json!({
            "updated_vehicles": mit.len(),
            "skipped_vehicles": {
                "missing_key": ohne, "unsupported_hardware": [],
                "unsupported_firmware": [], "max_configs": [],
            },
        })))
    }

    fn telemetrie_lesen(&self, a: &Anfrage, vin: &str) -> Ergebnis {
        self.zugang(a, "vehicle_device_data")?;
        let w = self.wagen(vin)?;
        let online = self.erreichbar(w) == "online";
        let mut i = self.innen();
        // Das Fahrzeug übernimmt die Konfiguration, sobald es online ist.
        let (konfig, synced) = match i.telemetrie.get_mut(&w.f.vin) {
            Some((k, s)) => {
                *s |= online;
                (k.clone(), *s)
            }
            None => (Value::Null, false),
        };
        Ok(ok(json!({
            "synced": synced, "config": konfig, "limit_reached": false,
            "key_paired": !w.f.ohne_schluessel,
        })))
    }

    // --- Laden ---

    /// Beendete Sitzungen an Tesla-Superchargern, neueste zuerst.
    fn sitzungen(&self) -> Vec<(&Wagen, Ladevorgang, Uuid)> {
        let s = self.sekunde();
        let mut alle: Vec<_> = self
            .wagen
            .iter()
            .flat_map(|w| {
                let l = w.verlauf().ladevorgaenge.clone();
                l.into_iter().map(move |l| (w, l))
            })
            .filter(|(_, l)| l.ladeart == Ladeart::Supercharger && l.bis_s <= s)
            .map(|(w, l)| {
                let id = self.kennung(w, &l);
                (w, l, id)
            })
            .collect();
        alle.sort_by_key(|(_, l, _)| std::cmp::Reverse(l.ab_s));
        alle
    }

    fn kennung(&self, w: &Wagen, l: &Ladevorgang) -> Uuid {
        let name = format!("{}:{}", w.f.vin, self.zeit(l.ab_s));
        Uuid::new_v5(&Uuid::NAMESPACE_OID, name.as_bytes())
    }

    fn zeit(&self, sekunde: i64) -> Timestamp {
        self.start + SignedDuration::from_secs(sekunde)
    }

    fn ladehistorie(&self, a: &Anfrage) -> Ergebnis {
        self.zugang(a, "vehicle_charging_cmds")?;
        let (seite, groesse) = (zahl(a, "pageNo", 1)?, zahl(a, "pageSize", 25)?);
        let grenze = |n: &str| {
            a.wert(n)
                .map(|t| {
                    t.parse::<Timestamp>()
                        .map_err(|_| fehler(400, &format!("invalid {n}")))
                })
                .transpose()
        };
        let (von, bis) = (grenze("startTime")?, grenze("endTime")?);
        let mut alle = self.sitzungen();
        alle.retain(|(w, l, _)| {
            let t = self.zeit(l.ab_s);
            a.wert("vin").is_none_or(|v| v == w.f.vin)
                && von.is_none_or(|v| t >= v)
                && bis.is_none_or(|b| t <= b)
        });
        if a.wert("sortOrder")
            .is_some_and(|o| o.eq_ignore_ascii_case("asc"))
        {
            alle.reverse();
        }
        let gesamt = alle.len();
        let daten: Vec<Value> = alle
            .into_iter()
            .skip((seite - 1).saturating_mul(groesse))
            .take(groesse)
            .map(|(w, l, id)| self.sitzung(w, &l, id))
            .collect();
        Ok(ok(json!({
            "data": daten, "totalResults": gesamt,
            "hasMoreData": seite.saturating_mul(groesse) < gesamt,
        })))
    }

    fn sitzung(&self, w: &Wagen, l: &Ladevorgang, id: Uuid) -> Value {
        let ortszeit = |s: i64| {
            let zone = TimeZone::get("Europe/Vienna").unwrap_or(TimeZone::UTC);
            self.zeit(s)
                .to_zoned_datetime(zone)
                .strftime("%Y-%m-%dT%H:%M:%S%:z")
                .to_string()
        };
        let betrag = bruch(cent(l), 100);
        let gratis = l.cent_je_kwh == 0;
        json!({
            "sessionId": id.as_u128() as u32, "vin": w.f.vin,
            "siteLocationName": l.ort_name, "countryCode": "AT",
            "chargeStartDateTime": ortszeit(l.ab_s), "chargeStopDateTime": ortszeit(l.bis_s),
            "unlatchDateTime": ortszeit(l.bis_s),
            "fees": [{
                "sessionFeeId": (id.as_u128() >> 32) as u32, "feeType": "CHARGING",
                "currencyCode": "EUR",
                "pricingType": if gratis { "NO_CHARGE" } else { "PAYMENT" },
                "rateBase": bruch(l.cent_je_kwh, 100), "usageBase": bruch(l.wh, 1000),
                "totalBase": betrag, "totalDue": betrag, "netDue": 0, "uom": "kwh",
                "isPaid": true, "status": "PAID",
            }],
            "billingType": "IMMEDIATE",
            "invoices": if gratis { json!([]) } else { json!([{
                "fileName": format!("{id}.pdf"), "contentId": id.to_string(),
                "invoiceType": "IMMEDIATE",
            }]) },
            "vehicleMakeType": "TSLA",
        })
    }

    fn rechnung(&self, a: &Anfrage, id: &str) -> Ergebnis {
        self.zugang(a, "vehicle_charging_cmds")?;
        let (w, l, id) = self
            .sitzungen()
            .into_iter()
            .find(|(_, l, k)| k.to_string() == id && l.cent_je_kwh > 0)
            .ok_or_else(|| fehler(404, "not_found"))?;
        let c = cent(&l);
        // Der Betrag ist brutto; 20 % österreichische Umsatzsteuer herausgerechnet.
        let ust = (c * 2 + 6) / 12;
        let euro = |c: i64| format!("{}.{:02}", c / 100, c % 100);
        Ok(Antwort {
            status: 200,
            typ: "application/pdf",
            kopf: Vec::new(),
            inhalt: pdf(&[
                "SIMULATION - KEINE RECHNUNG".into(),
                format!("Beleg {id}"),
                format!("VIN {}", w.f.vin),
                format!("Beginn {}", self.zeit(l.ab_s)),
                format!("Energie {}.{:03} kWh", l.wh / 1000, l.wh % 1000),
                format!("Netto EUR {}", euro(c - ust)),
                format!("USt 20% EUR {}", euro(ust)),
                format!("Brutto EUR {}", euro(c)),
            ]),
        })
    }

    /// Je Fahrzeug mit Zuhause eine Anlage mit Wallbox.
    fn produkte(&self, a: &Anfrage) -> Ergebnis {
        self.zugang(a, "energy_device_data")?;
        let p: Vec<Value> = self
            .wagen
            .iter()
            .filter(|w| w.f.zuhause.is_some())
            .map(|w| {
                json!({"energy_site_id": w.id, "resource_type": "wall_connector",
                       "site_name": format!("Zuhause {}", w.f.name)})
            })
            .collect();
        Ok(antwort(200, &json!({"count": p.len(), "response": p})))
    }

    fn wallbox(&self, a: &Anfrage, id: &str) -> Ergebnis {
        self.zugang(a, "energy_device_data")?;
        if a.wert("kind") != Some("charge") {
            return Err(fehler(400, "only kind=charge is supported"));
        }
        let w = self.wagen(id)?;
        let s = self.sekunde();
        let daten: Vec<Value> = w
            .verlauf()
            .ladevorgaenge
            .iter()
            .filter(|l| l.ladeart == Ladeart::Wallbox && l.bis_s <= s)
            .map(|l| {
                json!({
                    "charge_start_time": {"seconds": self.zeit(l.ab_s).as_second()},
                    "charge_duration": {"seconds": l.bis_s - l.ab_s},
                    "energy_added_wh": l.wh,
                })
            })
            .collect();
        Ok(ok(json!({"charge_history": daten})))
    }
}

/// Betrag in Cent, kaufmännisch gerundet.
fn cent(l: &Ladevorgang) -> i64 {
    (l.wh * l.cent_je_kwh + 500) / 1000
}

fn geheim() -> String {
    format!("sim-{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Positive Zahl aus der Abfrage.
fn zahl(a: &Anfrage, name: &str, sonst: usize) -> Result<usize, Antwort> {
    match a.wert(name) {
        None => Ok(sonst),
        Some(t) => t
            .parse()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| fehler(400, &format!("invalid {name}"))),
    }
}

fn laufzeit_pruefen(sekunde: i64) -> Result<(), Antwort> {
    if sekunde > MAX_LAUFZEIT_S {
        return Err(fehler(409, "Simulator läuft zu lange, bitte neu starten"));
    }
    Ok(())
}

/// Temperatur in Zehntelgrad.
#[allow(clippy::float_arithmetic, clippy::cast_possible_truncation)]
fn zehntel(v: &Value) -> Option<i64> {
    v.as_f64().map(|t| (t * 10.0).round() as i64)
}

/// Kleinste gültige PDF-Datei mit einer Seite Text (nur ASCII ohne Klammern).
fn pdf(zeilen: &[String]) -> Vec<u8> {
    let text: String = zeilen.iter().map(|z| format!("({z}) Tj T*\n")).collect();
    let strom = format!("BT /F1 11 Tf 16 TL 50 780 Td\n{text}ET");
    let teile = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 5 0 R \
         /Resources << /Font << /F1 4 0 R >> >> >>"
            .into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{strom}\nendstream", strom.len()),
    ];
    let mut aus = String::from("%PDF-1.4\n");
    let mut stellen = Vec::new();
    for (n, t) in (1..).zip(&teile) {
        stellen.push(aus.len());
        aus.push_str(&format!("{n} 0 obj\n{t}\nendobj\n"));
    }
    let xref = aus.len();
    aus.push_str("xref\n0 6\n0000000000 65535 f \n");
    for s in stellen {
        aus.push_str(&format!("{s:010} 00000 n \n"));
    }
    aus.push_str(&format!(
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    aus.into_bytes()
}

/// Zerlegt `a=1&b=2` und löst `%XX` und `+` auf.
fn formular(text: &str) -> Vec<(String, String)> {
    let klar = |t: &str| {
        let b = t.as_bytes();
        let mut aus = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            let hex = b
                .get(i + 1..i + 3)
                .filter(|h| b[i] == b'%' && h.iter().all(u8::is_ascii_hexdigit))
                .and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
            match (hex, b[i]) {
                (Some(h), _) => {
                    aus.push(h);
                    i += 2;
                }
                (None, b'+') => aus.push(b' '),
                (None, c) => aus.push(c),
            }
            i += 1;
        }
        String::from_utf8_lossy(&aus).into_owned()
    };
    text.split('&')
        .filter(|t| !t.is_empty())
        .map(|t| {
            let (n, w) = t.split_once('=').unwrap_or((t, ""));
            (klar(n), klar(w))
        })
        .collect()
}

fn prozent(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Öffnet den Anschluss. Nur Adressen des eigenen Rechners sind erlaubt.
pub fn oeffnen(adresse: SocketAddr) -> Result<tiny_http::Server, String> {
    if !adresse.ip().is_loopback() {
        return Err(format!(
            "{adresse}: der Simulator läuft nur auf 127.0.0.1 oder ::1"
        ));
    }
    tiny_http::Server::http(adresse).map_err(|e| format!("{adresse}: {e}"))
}

/// Beantwortet Anfragen, bis der Server geschlossen wird.
pub fn bedienen(api: &Arc<FleetApi>, server: &tiny_http::Server) {
    use std::io::Read;
    for mut r in server.incoming_requests() {
        let mut a = Anfrage::neu(r.method().as_str(), r.url());
        a.anmeldung = r
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .map(|h| h.value.as_str().into());
        let gelesen = r
            .as_reader()
            .take(MAX_INHALT + 1)
            .read_to_end(&mut a.inhalt);
        let antwort = if gelesen.is_err() || a.inhalt.len() as u64 > MAX_INHALT {
            fehler(413, "body too large")
        } else {
            api.behandeln(&a)
        };
        let mut http =
            tiny_http::Response::from_data(antwort.inhalt).with_status_code(antwort.status);
        for (n, w) in antwort
            .kopf
            .iter()
            .map(|(n, w)| (*n, w.as_str()))
            .chain([("Content-Type", antwort.typ)])
        {
            if let Ok(h) = tiny_http::Header::from_bytes(n, w) {
                http.add_header(h);
            }
        }
        // Hat der Aufrufer schon aufgelegt, ist nichts mehr zu tun.
        let _ = r.respond(http);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZURUECK: &str = "https://tfb.example/anmeldung/tesla";
    const VIN: &str = "XP7YGTEST00000001";
    const ALLE: &str = "openid offline_access vehicle_device_data vehicle_location \
                        vehicle_charging_cmds vehicle_cmds energy_device_data";

    fn api(name: &str) -> FleetApi {
        FleetApi::neu(&Szenario::laden(name).unwrap(), ZURUECK)
    }

    fn token_anfrage(felder: &[(&str, &str)]) -> Anfrage {
        let mut a = Anfrage::neu("POST", "/oauth2/v3/token");
        a.inhalt = [
            ("client_id", CLIENT_ID),
            ("client_secret", CLIENT_GEHEIMNIS),
        ]
        .iter()
        .chain(felder)
        .map(|(n, w)| format!("{n}={}", prozent(w)))
        .collect::<Vec<_>>()
        .join("&")
        .into_bytes();
        a
    }

    fn code(api: &FleetApi, scopes: &str) -> String {
        let url = format!(
            "/oauth2/v3/authorize?response_type=code&client_id={CLIENT_ID}&redirect_uri={}&scope={}&state=a%26b",
            prozent(ZURUECK),
            prozent(scopes)
        );
        let a = api.behandeln(&Anfrage::neu("GET", &url));
        assert_eq!(a.status, 302);
        let ziel = a.kopfzeile("Location").unwrap().to_string();
        assert!(ziel.starts_with(ZURUECK) && ziel.ends_with("&state=a%26b"));
        ziel.split_once("code=")
            .unwrap()
            .1
            .split_once('&')
            .unwrap()
            .0
            .into()
    }

    fn einloesen(api: &FleetApi, code: &str) -> Antwort {
        api.behandeln(&token_anfrage(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("audience", AUDIENCE),
            ("redirect_uri", ZURUECK),
        ]))
    }

    fn anmelden(api: &FleetApi, scopes: &str) -> (String, String) {
        let j = einloesen(api, &code(api, scopes)).json();
        let t = |n: &str| j[n].as_str().unwrap_or_default().to_string();
        (t("access_token"), t("refresh_token"))
    }

    fn holen(api: &FleetApi, token: &str, url: &str) -> Antwort {
        api.behandeln(&Anfrage::neu("GET", url).mit_token(token))
    }

    fn vor(api: &FleetApi, s: i64) {
        api.uhr().vorstellen(SignedDuration::from_secs(s)).unwrap();
    }

    #[test]
    fn anmeldung_und_code_nur_einmal() {
        let api = api("T-FAHRT-01");
        let c = code(&api, ALLE);
        assert_eq!(einloesen(&api, &c).status, 200);
        assert_eq!(einloesen(&api, &c).json()["error"], "invalid_grant");
        let c = code(&api, ALLE);
        vor(&api, CODE_GILT_S + 1);
        assert_eq!(einloesen(&api, &c).status, 400);
        // Fremde Rücksprungadresse: kein Code nach außen.
        let a = api.behandeln(&Anfrage::neu(
            "GET",
            "/oauth2/v3/authorize?response_type=code&client_id=tesla-sim-client&redirect_uri=https://boese.example&scope=openid&state=x",
        ));
        assert_eq!((a.status, a.kopf.len()), (400, 0));
    }

    #[test]
    fn refresh_token_einmal_mit_nachfrist() {
        let api = api("T-FAHRT-01");
        let (_, r1) = anmelden(&api, ALLE);
        let neu = |t: &str| {
            api.behandeln(&token_anfrage(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", t),
            ]))
        };
        let r2 = neu(&r1).json()["refresh_token"]
            .as_str()
            .unwrap()
            .to_string();
        // Antwort verloren: das zuletzt verwendete gilt noch einen Tag …
        vor(&api, NACHFRIST_S);
        assert_eq!(neu(&r1).status, 200);
        vor(&api, 1);
        assert_eq!(neu(&r1).json()["error"], "login_required");
        // … aber nicht mehr, sobald ein neueres verwendet wurde.
        let r3 = neu(&r2).json()["refresh_token"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(neu(&r1).status, 401);
        vor(&api, ERNEUERN_GILT_S + 1);
        assert_eq!(neu(&r3).status, 401);
    }

    #[test]
    fn token_laeuft_ab_und_scope_fehlt() {
        let api = api("T-FAHRT-01");
        assert_eq!(holen(&api, "falsch", "/api/1/vehicles").status, 401);
        let (t, r) = anmelden(&api, "openid vehicle_device_data");
        assert_eq!(r, "", "ohne offline_access kein Refresh-Token");
        assert_eq!(holen(&api, &t, "/api/1/vehicles").status, 200);
        assert_eq!(holen(&api, &t, "/api/1/dx/charging/history").status, 403);
        let ort = format!("/api/1/vehicles/{VIN}/vehicle_data?endpoints=location_data");
        assert_eq!(holen(&api, &t, &ort).status, 403);
        vor(&api, ZUGRIFF_GILT_S + 1);
        assert_eq!(holen(&api, &t, "/api/1/vehicles").status, 401);
    }

    #[test]
    fn partner_token_sieht_keine_fahrzeuge() {
        let api = api("T-FAHRT-01");
        let a = api.behandeln(&token_anfrage(&[
            ("grant_type", "client_credentials"),
            ("audience", AUDIENCE),
            ("scope", "openid vehicle_device_data"),
        ]));
        let t = a.json()["access_token"].as_str().unwrap().to_string();
        assert_eq!(holen(&api, &t, "/api/1/vehicles").status, 403);
        let url = "/api/1/partner_accounts/fleet_telemetry_errors";
        assert_eq!(holen(&api, &t, url).status, 200);
    }

    #[test]
    fn fahrzeugdaten_schlaf_und_wecken() {
        let api = api("T-FAHRT-01");
        let (t, _) = anmelden(&api, ALLE);
        let url = format!(
            "/api/1/vehicles/{VIN}/vehicle_data?endpoints=location_data%3Bdrive_state%3Bvehicle_state%3Bcharge_state"
        );
        vor(&api, 600);
        let j = holen(&api, &t, &url).json()["response"].clone();
        assert_eq!(j["drive_state"]["shift_state"], "D");
        assert!(j["drive_state"]["latitude"].is_f64());
        // 60 km/h sind 37 mph.
        assert_eq!(j["drive_state"]["speed"], 37);
        vor(&api, 6000);
        assert_eq!(holen(&api, &t, &url).status, 408);
        let w = format!("/api/1/vehicles/{VIN}/wake_up");
        let a = api.behandeln(&Anfrage::neu("POST", &w).mit_token(&t));
        assert_eq!(a.json()["response"]["state"], "online");
        assert_eq!(holen(&api, &t, &url).status, 200);
    }

    #[test]
    fn rechnung_zur_sitzung() {
        let api = api("T-LADEN-01");
        let (t, _) = anmelden(&api, ALLE);
        let url = "/api/1/dx/charging/history";
        assert_eq!(holen(&api, &t, url).json()["response"]["totalResults"], 0);
        vor(&api, 7000);
        let j = holen(&api, &t, url).json()["response"].clone();
        let s = &j["data"][0];
        assert_eq!(j["totalResults"], 1);
        assert_eq!(s["fees"][0]["totalDue"].to_string(), "20.8");
        let id = s["invoices"][0]["contentId"].as_str().unwrap();
        let pdf = holen(&api, &t, &format!("/api/1/dx/charging/invoice/{id}"));
        assert_eq!((pdf.status, pdf.typ), (200, "application/pdf"));
        let text = String::from_utf8(pdf.inhalt).unwrap();
        assert!(text.starts_with("%PDF-1.4") && text.contains("Brutto EUR 20.80"));
        assert!(text.contains("USt 20% EUR 3.47"));
        // Zeitfilter
        let spaet = format!("{url}?startTime=2026-12-01T00:00:00Z");
        assert_eq!(
            holen(&api, &t, &spaet).json()["response"]["totalResults"],
            0
        );
        assert_eq!(holen(&api, &t, &format!("{url}?startTime=x")).status, 400);
    }

    #[test]
    fn gratis_sitzung_ohne_rechnung_und_wallbox() {
        let gratis = api("T-LADEN-02");
        let (t, _) = anmelden(&gratis, ALLE);
        vor(&gratis, 7000);
        let j = holen(&gratis, &t, "/api/1/dx/charging/history").json();
        let s = &j["response"]["data"][0];
        assert_eq!(s["fees"][0]["pricingType"], "NO_CHARGE");
        assert_eq!(s["invoices"], json!([]));

        let heim = api("T-LADEN-03");
        let (t, _) = anmelden(&heim, ALLE);
        vor(&heim, 20_000);
        let p = holen(&heim, &t, "/api/1/products").json();
        let id = p["response"][0]["energy_site_id"].as_u64().unwrap();
        let url = format!("/api/1/energy_sites/{id}/telemetry_history?kind=charge");
        let j = holen(&heim, &t, &url).json();
        assert_eq!(
            j["response"]["charge_history"][0]["energy_added_wh"],
            33_000
        );
        let h = holen(&heim, &t, "/api/1/dx/charging/history").json();
        assert_eq!(h["response"]["totalResults"], 0);
    }

    #[test]
    fn tageslimits_und_stoerung() {
        let api = api("T-FAHRT-01");
        let (t, _) = anmelden(&api, ALLE);
        let befehl = |n: &str| {
            let url = format!("/api/1/vehicles/{VIN}/command/{n}");
            api.behandeln(&Anfrage::neu("POST", &url).mit_token(&t))
        };
        for _ in 0..5 {
            assert_eq!(befehl("charge_start").json()["response"]["result"], true);
        }
        let a = befehl("charge_stop");
        assert_eq!(a.status, 429);
        // 7:00 Ortszeit = 6:00 UTC, also 18 Stunden bis Mitternacht UTC.
        assert_eq!(a.kopfzeile("Retry-After"), Some("64800"));
        assert_eq!(befehl("flash_lights").status, 200);
        assert_eq!(befehl("remote_start_drive").status, 404);
        let b = api.behandeln(&Anfrage::neu("GET", "/sim/befehle"));
        assert_eq!(b.json().as_array().unwrap().len(), 6);

        let s = Anfrage::neu("POST", "/sim/stoerung")
            .mit_json(&json!({"status": 503, "anzahl": 2, "pfad": "/api/1/vehicles"}));
        assert_eq!(api.behandeln(&s).status, 200);
        let status: Vec<u16> = (0..3)
            .map(|_| holen(&api, &t, "/api/1/vehicles").status)
            .collect();
        assert_eq!(status, [503, 503, 200]);
    }

    #[test]
    fn telemetrie_konfiguration() {
        let mut s = Szenario::laden("T-FAHRT-06").unwrap();
        s.fahrzeuge[1].ohne_schluessel = true;
        let zweite = s.fahrzeuge[1].vin.clone();
        let api = FleetApi::neu(&s, ZURUECK);
        let (t, _) = anmelden(&api, ALLE);
        let mut k: Value = serde_json::from_str(include_str!(
            "../../../tesla/telemetrie-konfiguration.muster.json"
        ))
        .unwrap();
        k["vins"] = json!([VIN, zweite]);
        let setzen = |k: &Value, t: &str| {
            api.behandeln(
                &Anfrage::neu("POST", "/api/1/vehicles/fleet_telemetry_config")
                    .mit_token(t)
                    .mit_json(k),
            )
        };
        let j = setzen(&k, &t).json()["response"].clone();
        assert_eq!(j["updated_vehicles"], 1);
        assert_eq!(j["skipped_vehicles"]["missing_key"], json!([zweite]));
        let url = format!("/api/1/vehicles/{VIN}/fleet_telemetry_config");
        assert_eq!(holen(&api, &t, &url).json()["response"]["synced"], true);
        // Ohne Standort-Scope keine Standortfelder.
        let (ohne, _) = anmelden(&api, "openid vehicle_device_data");
        assert_eq!(setzen(&k, &ohne).status, 403);
        k["config"]["fields"]["Unfug"] = json!({"interval_seconds": 1});
        assert_eq!(setzen(&k, &t).status, 400);
    }

    #[test]
    fn nur_lokal() {
        assert!(oeffnen("0.0.0.0:0".parse().unwrap()).is_err());
    }

    /// Alle Angaben, die am echten Fahrzeug abgelesen wurden (25.12.2026).
    #[test]
    fn hedwig_wie_in_der_tesla_app() {
        let api = api("HEDWIG");
        let (t, _) = anmelden(&api, ALLE);
        let liste = holen(&api, &t, "/api/1/vehicles").json();
        assert_eq!(liste["response"][0]["display_name"], "Hedwig");
        let vin = liste["response"][0]["vin"].as_str().unwrap().to_string();
        let url = format!(
            "/api/1/vehicles/{vin}/vehicle_data?endpoints=location_data%3Bdrive_state%3Bvehicle_state%3Bcharge_state%3Bclimate_state"
        );
        let j = holen(&api, &t, &url).json()["response"].clone();
        assert_eq!(j["charge_state"]["battery_level"], 88);
        assert_eq!(j["drive_state"]["shift_state"], "P");
        assert_eq!(j["climate_state"]["inside_temp"], json!(2.0));
        assert_eq!(j["climate_state"]["outside_temp"], json!(2.0));
        assert_eq!(j["vehicle_state"]["car_version"], "2026.44.25.2");
        assert_eq!(
            j["vehicle_state"]["odometer"],
            json!(meilen_von_km(107_107))
        );
        let z = api.behandeln(&Anfrage::neu("GET", "/sim/zustand")).json();
        let f = &z["fahrzeuge"][0];
        assert_eq!(f["modell"], "Model Y Long Range");
        assert_eq!(f["adresse"], "Sportplatzgasse 3, 7441 Pilgersdorf");
    }

    fn meilen_von_km(km: i64) -> f64 {
        bruch(km * 1_000_000, MM_JE_MEILE)
    }

    #[test]
    fn befehle_wirken_und_fahren_von_hand() {
        let api = api("HEDWIG");
        let (t, _) = anmelden(&api, ALLE);
        let vin = "XP7YGTEST00107107";
        let zustand =
            || api.behandeln(&Anfrage::neu("GET", "/sim/zustand")).json()["fahrzeuge"][0].clone();
        let befehl = |n: &str, j: Value| {
            let url = format!("/api/1/vehicles/{vin}/command/{n}");
            api.behandeln(&Anfrage::neu("POST", &url).mit_token(&t).mit_json(&j))
                .status
        };
        vor(&api, 60);
        assert_eq!(befehl("set_temps", json!({"driver_temp": 20.5})), 200);
        assert_eq!(befehl("auto_conditioning_start", json!({})), 200);
        assert_eq!(befehl("set_charge_limit", json!({"percent": 80})), 200);
        assert_eq!(befehl("set_charge_limit", json!({"percent": 5})), 400);
        assert_eq!(befehl("door_unlock", json!({})), 200);
        vor(&api, 3600);
        let z = zustand();
        assert_eq!((&z["innen_e1"], &z["ladelimit"]), (&json!(205), &json!(80)));
        assert_eq!(z["verriegelt"], false);
        assert_eq!(z["erreichbar"], "online", "Klima hält wach");

        let schritt = |j: Value| {
            api.behandeln(
                &Anfrage::neu("POST", "/sim/schritt").mit_json(&json!({"vin": vin, "schritt": j})),
            )
        };
        let ort = json!({"lat_e6": 47_500_000, "lon_e6": 16_516_700});
        let fahrt = json!({"tun": "fahren", "nach": ort, "meter": 20_000, "kmh": 60});
        assert_eq!(schritt(fahrt).status, 200);
        vor(&api, 600);
        let z = zustand();
        assert_eq!((&z["faehrt"], &z["adresse"]), (&json!(true), &Value::Null));
        vor(&api, 600);
        assert_eq!(zustand()["km_stand_m"], 107_127_000);
        assert_eq!(schritt(json!({"tun": "fliegen"})).status, 400);
        assert_eq!(schritt(json!({"tun": "parken", "sekunden": 0})).status, 400);

        // Ladevorgang von Hand abbrechen: Er steht verkürzt in der Historie.
        let laden = json!({"tun": "laden", "ladeart": "supercharger", "watt": 120_000,
                           "wh": 20_000, "ort_name": "Test", "cent_je_kwh": 50});
        assert_eq!(schritt(laden).status, 200);
        vor(&api, 300);
        assert_eq!(befehl("charge_stop", json!({})), 200);
        let h = holen(&api, &t, "/api/1/dx/charging/history").json()["response"].clone();
        assert_eq!(h["totalResults"], 1);
        assert_eq!(h["data"][0]["fees"][0]["usageBase"], json!(10.0));
        let seite = api.behandeln(&Anfrage::neu("GET", "/"));
        assert_eq!((seite.status, seite.typ), (200, "text/html; charset=utf-8"));
    }
}
