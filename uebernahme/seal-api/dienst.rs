//! HTTP-Schnittstelle und Zustand des Dienstes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Instant;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use seal_log::Hash;
use seal_log::baum::Baum;
use seal_log::checkpoint::Checkpoint;
use seal_log::kacheln::{BREITE, pfad_lesen};
use seal_log::merkle::blatt;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

use crate::anmeldung::{self, Kopf};
use crate::konfig::Konfig;
use crate::signatur::Signierer;
use crate::speicher::{Mandant, Speicher};

/// Größte Anzahl Hashes je `POST /v1/hashes`.
pub const MAX_HASHES: usize = 1000;
/// Größter Rumpf einer Anfrage (1 MiB, wie in den Eingängen).
pub const MAX_RUMPF: usize = 1024 * 1024;
/// Ratenbegrenzung je Mandant: Anfragen je Sekunde und Spitze.
const RATE: f64 = 10.0;
const SPITZE: f64 = 50.0;

/// Kurze Seite für `/`, wenn seal-api direkt angesprochen wird (z. B. `curl 127.0.0.1:8092/`).
/// Von außen liefert ab 0.3.0 das Portal (Seda, nginx oder Apache) die Startseite aus.
const STARTSEITE: &str = include_str!("startseite.html");

/// Ein Log (ein Kalenderjahr).
#[derive(Default)]
pub struct Log {
    baum: Baum,
    /// Blattdaten `mandant (16) ‖ hash (32)` je Index, für die Eintragskacheln.
    daten: Vec<[u8; 48]>,
    /// Letzter signierter Checkpoint: (Größe, Notiz).
    checkpoint: Option<(u64, String)>,
}

/// Zustand des laufenden Dienstes.
pub struct Zustand {
    konfig: Konfig,
    speicher: Speicher,
    signierer: Signierer,
    logs: RwLock<BTreeMap<i32, Log>>,
    schreiben: Mutex<()>,
    raten: std::sync::Mutex<HashMap<Uuid, (f64, Instant)>>,
    naechster_takt: AtomicI64,
}

/// Fehlerantwort als JSON `{"fehler": "…"}`.
#[derive(Debug)]
pub struct Fehler {
    status: StatusCode,
    text: String,
    wiederholen: Option<i64>,
}

impl Fehler {
    fn neu(status: StatusCode, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
            wiederholen: None,
        }
    }
    fn intern(text: String) -> Self {
        tracing::error!("{text}");
        Self::neu(
            StatusCode::SERVICE_UNAVAILABLE,
            "vorübergehend nicht verfügbar",
        )
    }
}

impl IntoResponse for Fehler {
    fn into_response(self) -> Response {
        let mut r = (self.status, axum::Json(json!({ "fehler": self.text }))).into_response();
        if let Some(s) = self.wiederholen
            && let Ok(v) = HeaderValue::from_str(&s.to_string())
        {
            r.headers_mut().insert(header::RETRY_AFTER, v);
        }
        r
    }
}

type Antwort = Result<Response, Fehler>;

/// Blattdaten aus Mandant und Hash.
pub fn blattdaten(mandant: &Uuid, hash: &Hash) -> [u8; 48] {
    let mut d = [0u8; 48];
    d[..16].copy_from_slice(mandant.as_bytes());
    d[16..].copy_from_slice(hash);
    d
}

fn jetzt() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

fn jahr_jetzt() -> i32 {
    time::OffsetDateTime::now_utc().year()
}

fn zeit_text(unix: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(unix)
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_default()
}

impl Zustand {
    /// Lädt alle Einträge und Checkpoints aus der Datenbank und prüft sie.
    pub async fn laden(
        konfig: Konfig,
        speicher: Speicher,
        signierer: Signierer,
    ) -> Result<Arc<Self>, String> {
        let mut logs: BTreeMap<i32, Log> = BTreeMap::new();
        for e in speicher.alle_eintraege().await? {
            let log = logs.entry(e.jahr).or_default();
            if e.index != log.baum.groesse() {
                return Err(format!(
                    "Log {}: Lücke vor Index {} (erwartet {})",
                    e.jahr,
                    e.index,
                    log.baum.groesse()
                ));
            }
            let d = blattdaten(&e.mandant, &e.hash);
            log.baum.anhaengen(blatt(&d));
            log.daten.push(d);
        }
        for (jahr, groesse, notiz) in speicher.letzte_checkpoints().await? {
            let log = logs.entry(jahr).or_default();
            let text = notiz.split_once("\n\n").map(|(t, _)| format!("{t}\n"));
            let cp = text
                .as_deref()
                .and_then(|t| Checkpoint::lesen(t).ok())
                .ok_or_else(|| format!("Checkpoint {jahr}/{groesse} nicht lesbar"))?;
            if cp.groesse != groesse || log.baum.wurzel(groesse) != Some(cp.wurzel) {
                return Err(format!(
                    "Checkpoint {jahr}/{groesse} passt nicht zu den Einträgen. Nicht starten, Fehlersuche!"
                ));
            }
            log.checkpoint = Some((groesse, notiz));
        }
        for (jahr, log) in &logs {
            tracing::info!(
                "Log {}/{jahr}: {} Einträge, letzter Checkpoint {}",
                konfig.log_name,
                log.baum.groesse(),
                log.checkpoint
                    .as_ref()
                    .map_or("keiner".to_string(), |c| c.0.to_string())
            );
        }
        Ok(Arc::new(Self {
            naechster_takt: AtomicI64::new(jetzt() + konfig.takt.as_secs() as i64),
            konfig,
            speicher,
            signierer,
            logs: RwLock::new(logs),
            schreiben: Mutex::new(()),
            raten: std::sync::Mutex::new(HashMap::new()),
        }))
    }

    fn herkunft(&self, jahr: i32) -> String {
        format!("{}/{jahr}", self.konfig.log_name)
    }

    /// Signiert für jedes gewachsene Log einen neuen Checkpoint (und für das laufende Jahr
    /// einen ersten, auch wenn es leer ist). Räumt alte Nonces auf.
    pub async fn takt(&self) -> Result<(), String> {
        self.naechster_takt.store(
            jetzt() + self.konfig.takt.as_secs() as i64,
            Ordering::Relaxed,
        );
        let aktuell = jahr_jetzt();
        let mut neu = Vec::new();
        {
            let logs = self.logs.read().await;
            let mut jahre: Vec<i32> = logs.keys().copied().collect();
            if !logs.contains_key(&aktuell) {
                jahre.push(aktuell);
            }
            for jahr in jahre {
                let (groesse, letzte, wurzel) = match logs.get(&jahr) {
                    Some(l) => (
                        l.baum.groesse(),
                        l.checkpoint.as_ref().map(|c| c.0),
                        l.baum.wurzel(l.baum.groesse()),
                    ),
                    None => (0, None, Baum::neu().wurzel(0)),
                };
                if letzte.is_some_and(|g| g >= groesse) {
                    continue;
                }
                let Some(wurzel) = wurzel else { continue };
                let cp = Checkpoint {
                    herkunft: self.herkunft(jahr),
                    groesse,
                    wurzel,
                    erweiterungen: Vec::new(),
                };
                neu.push((jahr, groesse, self.signierer.notiz(&cp.text())));
            }
        }
        for (jahr, groesse, notiz) in neu {
            self.speicher
                .checkpoint_speichern(jahr, groesse, &notiz)
                .await?;
            let mut logs = self.logs.write().await;
            logs.entry(jahr).or_default().checkpoint = Some((groesse, notiz));
            tracing::info!("Checkpoint {}: Größe {groesse}", self.herkunft(jahr));
        }
        self.speicher.nonces_aufraeumen().await?;
        Ok(())
    }

    fn rate_pruefen(&self, mandant: Uuid) -> Result<(), Fehler> {
        let mut raten = self
            .raten
            .lock()
            .map_err(|_| Fehler::intern("Ratenbegrenzung gesperrt".into()))?;
        let jetzt = Instant::now();
        let (vorrat, zuletzt) = raten.entry(mandant).or_insert((SPITZE, jetzt));
        *vorrat = (*vorrat + jetzt.duration_since(*zuletzt).as_secs_f64() * RATE).min(SPITZE);
        *zuletzt = jetzt;
        if *vorrat < 1.0 {
            let mut f = Fehler::neu(StatusCode::TOO_MANY_REQUESTS, "zu viele Anfragen");
            f.wiederholen = Some(1);
            return Err(f);
        }
        *vorrat -= 1.0;
        Ok(())
    }

    async fn anmelden(
        &self,
        methode: &Method,
        uri: &Uri,
        koepfe: &HeaderMap,
        rumpf: &[u8],
    ) -> Result<Mandant, Fehler> {
        let abgelehnt = |t: &str| Fehler::neu(StatusCode::UNAUTHORIZED, t);
        let kopf = |n: &str| {
            koepfe
                .get(n)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| abgelehnt(&format!("Kopf {n} fehlt")))
        };
        let k = Kopf {
            client: kopf("ppc-client")?,
            zeit: kopf("ppc-zeit")?,
            nonce: kopf("ppc-nonce")?,
            signatur: kopf("ppc-signatur")?,
        };
        anmeldung::form_pruefen(&k, jetzt()).map_err(abgelehnt)?;
        let id = Uuid::parse_str(k.client).map_err(|_| abgelehnt("PPC-Client ungültig"))?;
        let mandant = self
            .speicher
            .mandant(id)
            .await
            .map_err(Fehler::intern)?
            .filter(|m| m.aktiv)
            .ok_or_else(|| abgelehnt("Anmeldung abgelehnt"))?;
        let pfad = uri.path_and_query().map_or(uri.path(), |p| p.as_str());
        let text = anmeldung::signiertext(methode.as_str(), pfad, k.zeit, k.nonce, rumpf);
        if !anmeldung::signatur_pruefen(&mandant.schluessel, &text, k.signatur) {
            return Err(abgelehnt("Anmeldung abgelehnt"));
        }
        if !self
            .speicher
            .nonce_merken(mandant.id, k.nonce)
            .await
            .map_err(Fehler::intern)?
        {
            return Err(abgelehnt("PPC-Nonce schon verwendet"));
        }
        self.rate_pruefen(mandant.id)?;
        Ok(mandant)
    }
}

/// Alle Pfade des Dienstes.
pub fn router(z: Arc<Zustand>) -> Router {
    Router::new()
        .route("/", get(startseite))
        .route("/v1/gesund", get(gesund))
        .route("/v1/hashes", post(hashes))
        .route("/v1/nachweis/{hash}", get(nachweis))
        .route("/log/", get(log_liste))
        .route("/log/checkpoint", get(checkpoint_aktuell))
        .route("/log/{jahr}/checkpoint", get(checkpoint_jahr))
        .route("/log/{jahr}/tile/{*rest}", get(kachel))
        .route("/siegel/", get(siegel))
        .route("/schluessel/", get(schluessel))
        .fallback(unbekannt)
        .layer(DefaultBodyLimit::max(MAX_RUMPF))
        .with_state(z)
}

async fn unbekannt() -> Fehler {
    Fehler::neu(StatusCode::NOT_FOUND, "unbekannter Pfad")
}

async fn startseite() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'",
            ),
        ],
        STARTSEITE,
    )
        .into_response()
}

async fn gesund(State(z): State<Arc<Zustand>>) -> Response {
    let db = z.speicher.gesund().await;
    let logs = z.logs.read().await;
    let jahr = jahr_jetzt();
    let (groesse, cp) = logs.get(&jahr).map_or((0, None), |l| {
        (l.baum.groesse(), l.checkpoint.as_ref().map(|c| c.0))
    });
    let status = if db.is_ok() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    if let Err(e) = &db {
        tracing::warn!("Gesundheitsprüfung: {e}");
    }
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(json!({
            "status": if db.is_ok() { "gesund" } else { "gestört" },
            "version": env!("CARGO_PKG_VERSION"),
            "datenbank": if db.is_ok() { "ok" } else { "nicht erreichbar" },
            "log": z.herkunft(jahr),
            "eintraege": groesse,
            "checkpoint": cp,
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Einreichung {
    hashes: Vec<String>,
    #[serde(default)]
    bezug: Option<String>,
}

fn hash_lesen(t: &str) -> Option<Hash> {
    if t.len() != 64 {
        return None;
    }
    hex::decode(t).ok()?.try_into().ok()
}

async fn hashes(
    State(z): State<Arc<Zustand>>,
    methode: Method,
    uri: Uri,
    koepfe: HeaderMap,
    rumpf: Bytes,
) -> Antwort {
    let mandant = z.anmelden(&methode, &uri, &koepfe, &rumpf).await?;
    let e: Einreichung = serde_json::from_slice(&rumpf)
        .map_err(|e| Fehler::neu(StatusCode::BAD_REQUEST, format!("JSON ungültig: {e}")))?;
    if e.hashes.is_empty() {
        return Err(Fehler::neu(StatusCode::BAD_REQUEST, "keine Hashes"));
    }
    if e.hashes.len() > MAX_HASHES {
        return Err(Fehler::neu(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("höchstens {MAX_HASHES} Hashes je Anfrage"),
        ));
    }
    if let Some(b) = &e.bezug
        && (b.chars().count() > 64 || b.chars().any(char::is_control))
    {
        return Err(Fehler::neu(
            StatusCode::BAD_REQUEST,
            "bezug: höchstens 64 Zeichen, keine Steuerzeichen",
        ));
    }
    let mut liste: Vec<Hash> = Vec::with_capacity(e.hashes.len());
    for t in &e.hashes {
        let h = hash_lesen(t).ok_or_else(|| {
            Fehler::neu(
                StatusCode::BAD_REQUEST,
                format!("kein SHA-256-Hash (64 hex): {t}"),
            )
        })?;
        liste.push(h);
    }

    // Ab hier nur ein Schreiber zugleich: Indizes werden lückenlos vergeben.
    let _sperre = z.schreiben.lock().await;
    let alle: Vec<Vec<u8>> = liste.iter().map(|h| h.to_vec()).collect();
    let mut bekannt: HashMap<Hash, (i32, u64)> = z
        .speicher
        .vorhandene(mandant.id, &alle)
        .await
        .map_err(Fehler::intern)?
        .into_iter()
        .map(|(h, j, i)| (h, (j, i)))
        .collect();
    let jahr = jahr_jetzt();
    let mut gesehen = HashSet::new();
    let neue: Vec<Hash> = liste
        .iter()
        .filter(|h| !bekannt.contains_key(*h) && gesehen.insert(**h))
        .copied()
        .collect();
    if !neue.is_empty() {
        let erster = z
            .logs
            .read()
            .await
            .get(&jahr)
            .map_or(0, |l| l.baum.groesse());
        let roh: Vec<Vec<u8>> = neue.iter().map(|h| h.to_vec()).collect();
        z.speicher
            .eintragen(jahr, erster, mandant.id, &roh, e.bezug.as_deref())
            .await
            .map_err(Fehler::intern)?;
        let mut logs = z.logs.write().await;
        let log = logs.entry(jahr).or_default();
        for (i, h) in neue.iter().enumerate() {
            let d = blattdaten(&mandant.id, h);
            log.baum.anhaengen(blatt(&d));
            log.daten.push(d);
            bekannt.insert(*h, (jahr, erster + i as u64));
        }
        tracing::info!(
            "{} neue Hashes von {} ({}), Log {jahr} jetzt {}",
            neue.len(),
            mandant.name,
            mandant.id,
            log.baum.groesse()
        );
    }
    let angenommen: Vec<_> = liste
        .iter()
        .filter_map(|h| {
            bekannt
                .get(h)
                .map(|(j, i)| json!({ "hash": hex::encode(h), "log": z.herkunft(*j), "index": i }))
        })
        .collect();
    let naechster = z.naechster_takt.load(Ordering::Relaxed);
    Ok((
        StatusCode::ACCEPTED,
        axum::Json(json!({
            "angenommen": angenommen,
            "naechster_checkpoint": zeit_text(naechster),
        })),
    )
        .into_response())
}

async fn nachweis(
    State(z): State<Arc<Zustand>>,
    Path(hash_text): Path<String>,
    methode: Method,
    uri: Uri,
    koepfe: HeaderMap,
) -> Antwort {
    let mandant = z.anmelden(&methode, &uri, &koepfe, b"").await?;
    let hash = hash_lesen(&hash_text.to_ascii_lowercase())
        .ok_or_else(|| Fehler::neu(StatusCode::BAD_REQUEST, "kein SHA-256-Hash (64 hex)"))?;
    let (jahr, index) = z
        .speicher
        .eintrag(mandant.id, &hash)
        .await
        .map_err(Fehler::intern)?
        .ok_or_else(|| Fehler::neu(StatusCode::NOT_FOUND, "Hash unbekannt"))?;
    let logs = z.logs.read().await;
    let log = logs
        .get(&jahr)
        .ok_or_else(|| Fehler::intern(format!("Log {jahr} fehlt im Speicher")))?;
    let Some((groesse, notiz)) = log.checkpoint.as_ref().filter(|c| c.0 > index) else {
        let warten = (z.naechster_takt.load(Ordering::Relaxed) - jetzt()).max(1);
        let mut f = Fehler::neu(
            StatusCode::from_u16(425).unwrap_or(StatusCode::CONFLICT),
            "noch in keinem Checkpoint",
        );
        f.wiederholen = Some(warten);
        return Err(f);
    };
    let pfad = log
        .baum
        .einschluss(index, *groesse)
        .ok_or_else(|| Fehler::intern(format!("Beweis {jahr}/{index} nicht berechenbar")))?;
    let blatt_hash = log
        .baum
        .blatt(index)
        .ok_or_else(|| Fehler::intern(format!("Blatt {jahr}/{index} fehlt")))?;
    Ok(axum::Json(json!({
        "format": "ppc-nachweis/1",
        "log": z.herkunft(jahr),
        "hash": hex::encode(hash),
        "mandant": mandant.id.to_string(),
        "index": index,
        "groesse": groesse,
        "blatt": hex::encode(blatt_hash),
        "einschluss": pfad.iter().map(hex::encode).collect::<Vec<_>>(),
        "checkpoint": notiz,
        "siegel": null,
        "zeitstempel": null,
        "anker": null,
    }))
    .into_response())
}

async fn log_liste(State(z): State<Arc<Zustand>>) -> Response {
    let logs = z.logs.read().await;
    let liste: Vec<_> = logs
        .iter()
        .map(|(jahr, l)| {
            json!({
                "herkunft": z.herkunft(*jahr),
                "jahr": jahr,
                "groesse": l.checkpoint.as_ref().map_or(0, |c| c.0),
                "checkpoint": format!("/log/{jahr}/checkpoint"),
                "kacheln": format!("/log/{jahr}/tile/"),
            })
        })
        .collect();
    (
        [(header::CACHE_CONTROL, "no-cache")],
        axum::Json(json!({ "logs": liste, "aktuell": z.herkunft(jahr_jetzt()) })),
    )
        .into_response()
}

async fn checkpoint_von(z: &Zustand, jahr: i32) -> Antwort {
    let logs = z.logs.read().await;
    let notiz = logs
        .get(&jahr)
        .and_then(|l| l.checkpoint.as_ref())
        .map(|c| c.1.clone())
        .ok_or_else(|| Fehler::neu(StatusCode::NOT_FOUND, "kein Checkpoint"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        notiz,
    )
        .into_response())
}

async fn checkpoint_aktuell(State(z): State<Arc<Zustand>>) -> Antwort {
    checkpoint_von(&z, jahr_jetzt()).await
}

async fn checkpoint_jahr(State(z): State<Arc<Zustand>>, Path(jahr): Path<String>) -> Antwort {
    let jahr: i32 = jahr
        .parse()
        .map_err(|_| Fehler::neu(StatusCode::NOT_FOUND, "unbekanntes Log"))?;
    checkpoint_von(&z, jahr).await
}

async fn kachel(
    State(z): State<Arc<Zustand>>,
    Path((jahr, rest)): Path<(String, String)>,
) -> Antwort {
    let fehlt = || Fehler::neu(StatusCode::NOT_FOUND, "Kachel gibt es nicht");
    let jahr: i32 = jahr.parse().map_err(|_| fehlt())?;
    let p = pfad_lesen(&format!("tile/{rest}")).ok_or_else(fehlt)?;
    let logs = z.logs.read().await;
    let log = logs.get(&jahr).ok_or_else(fehlt)?;
    // Nur bis zur Größe des letzten signierten Checkpoints.
    let n = log.checkpoint.as_ref().map_or(0, |c| c.0);
    let inhalt = match p.ebene {
        Some(e) => log.baum.kachel(e, p.index, p.breite, n),
        None => {
            let anfang = p.index.checked_mul(BREITE).ok_or_else(fehlt)?;
            let ende = anfang.checked_add(p.breite).ok_or_else(fehlt)?;
            if ende > n {
                None
            } else {
                let von = usize::try_from(anfang).map_err(|_| fehlt())?;
                let bis = usize::try_from(ende).map_err(|_| fehlt())?;
                log.daten.get(von..bis).map(|teil| {
                    let mut b = Vec::with_capacity(teil.len() * 50);
                    for d in teil {
                        b.extend_from_slice(&(d.len() as u16).to_be_bytes());
                        b.extend_from_slice(d);
                    }
                    b
                })
            }
        }
    }
    .ok_or_else(fehlt)?;
    let cache = if p.breite == BREITE {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=60"
    };
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CACHE_CONTROL, cache),
        ],
        inhalt,
    )
        .into_response())
}

async fn siegel() -> Response {
    axum::Json(json!({
        "siegel": [],
        "hinweis": "Tagessiegel mit qualifiziertem Zeitstempel folgen in einer späteren Version (D1, zweiter Teil).",
    }))
    .into_response()
}

async fn schluessel(State(z): State<Arc<Zustand>>) -> Response {
    (
        [(header::CACHE_CONTROL, "public, max-age=3600")],
        axum::Json(json!({
            "log": z.konfig.log_name,
            "schluessel": z.signierer.oeffentlich(),
            "hinweis": "Ein Checkpoint ist gültig, wenn beide Signaturen (Ed25519 und ML-DSA-65) gültig sind.",
        })),
    )
        .into_response()
}

/// Ablauf gegen eine echte PostgreSQL-Datenbank. Läuft nur, wenn `SEAL_TEST_DATENBANK`
/// gesetzt ist (in der CI immer); die Datenbank wird dabei geleert.
#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use seal_log::merkle::einschluss_pruefen;
    use tower::ServiceExt;

    struct Kunde {
        id: Uuid,
        schluessel: Vec<u8>,
        zaehler: u32,
    }

    impl Kunde {
        fn anfrage(&mut self, methode: &str, pfad: &str, rumpf: &str) -> Request<Body> {
            self.zaehler += 1;
            let zeit = jetzt().to_string();
            let nonce = format!("testnonce{:08}{}", self.zaehler, jetzt());
            let text = anmeldung::signiertext(methode, pfad, &zeit, &nonce, rumpf.as_bytes());
            Request::builder()
                .method(methode)
                .uri(pfad)
                .header("PPC-Client", self.id.to_string())
                .header("PPC-Zeit", zeit)
                .header("PPC-Nonce", nonce)
                .header(
                    "PPC-Signatur",
                    anmeldung::signieren(&self.schluessel, &text),
                )
                .body(Body::from(rumpf.to_string()))
                .unwrap()
        }
    }

    async fn senden(r: &Router, a: Request<Body>) -> (StatusCode, Vec<u8>) {
        let antwort = r.clone().oneshot(a).await.unwrap();
        let status = antwort.status();
        let b = antwort.into_body().collect().await.unwrap().to_bytes();
        (status, b.to_vec())
    }

    async fn holen(r: &Router, pfad: &str) -> (StatusCode, Vec<u8>) {
        senden(r, Request::get(pfad).body(Body::empty()).unwrap()).await
    }

    fn konfig() -> Konfig {
        Konfig {
            adresse: "127.0.0.1:0".parse().unwrap(),
            datenbank: String::new(),
            log_name: "test.ppc.at/log".into(),
            takt: std::time::Duration::from_secs(60),
            schluessel: "/nicht/da".into(),
        }
    }

    #[tokio::test]
    async fn ablauf_mit_datenbank() {
        let Ok(url) = std::env::var("SEAL_TEST_DATENBANK") else {
            eprintln!("SEAL_TEST_DATENBANK nicht gesetzt, Test übersprungen");
            return;
        };
        let speicher = Speicher::neu(&url).unwrap();
        speicher.einrichten().await.unwrap();
        speicher.leeren().await.unwrap();
        let datei = Signierer::neue_datei().unwrap();
        let schluessel = vec![42u8; 32];
        let id = speicher.mandant_anlegen("Test", &schluessel).await.unwrap();
        let mut kunde = Kunde {
            id,
            schluessel,
            zaehler: 0,
        };
        let z = Zustand::laden(
            konfig(),
            speicher.clone(),
            Signierer::lesen(&datei, "test.ppc.at/log").unwrap(),
        )
        .await
        .unwrap();
        let r = router(z.clone());

        assert_eq!(holen(&r, "/v1/gesund").await.0, StatusCode::OK);
        assert_eq!(holen(&r, "/").await.0, StatusCode::OK);
        assert_eq!(holen(&r, "/gibt/es/nicht").await.0, StatusCode::NOT_FOUND);

        // 300 Hashes, einer doppelt
        let hashes: Vec<String> = (0..300u32)
            .map(|i| hex::encode(seal_log::merkle::blatt(&i.to_be_bytes())))
            .collect();
        let mut liste = hashes.clone();
        liste.push(hashes[5].clone());
        let rumpf = json!({ "hashes": liste, "bezug": "Test" }).to_string();
        let a = kunde.anfrage("POST", "/v1/hashes", &rumpf);
        let (s, b) = senden(&r, a).await;
        assert_eq!(s, StatusCode::ACCEPTED, "{}", String::from_utf8_lossy(&b));
        let v: serde_json::Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(v["angenommen"].as_array().unwrap().len(), 301);
        assert_eq!(v["angenommen"][7]["index"], 7);
        assert_eq!(v["angenommen"][300]["index"], 5);

        // idempotent: gleicher Hash, gleicher Index
        let rumpf2 = json!({ "hashes": [hashes[9]] }).to_string();
        let (s, b) = senden(&r, kunde.anfrage("POST", "/v1/hashes", &rumpf2)).await;
        assert_eq!(s, StatusCode::ACCEPTED);
        let v: serde_json::Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(v["angenommen"][0]["index"], 9);

        // Anmeldung: falscher Schlüssel, Wiederholung, fehlende Köpfe
        let mut fremd = Kunde {
            id,
            schluessel: vec![1u8; 32],
            zaehler: 1000,
        };
        let (s, _) = senden(&r, fremd.anfrage("POST", "/v1/hashes", &rumpf2)).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let a = kunde.anfrage("POST", "/v1/hashes", &rumpf2);
        let kopie = Request::builder()
            .method("POST")
            .uri("/v1/hashes")
            .header("PPC-Client", a.headers()["PPC-Client"].clone())
            .header("PPC-Zeit", a.headers()["PPC-Zeit"].clone())
            .header("PPC-Nonce", a.headers()["PPC-Nonce"].clone())
            .header("PPC-Signatur", a.headers()["PPC-Signatur"].clone())
            .body(Body::from(rumpf2.clone()))
            .unwrap();
        assert_eq!(senden(&r, a).await.0, StatusCode::ACCEPTED);
        assert_eq!(senden(&r, kopie).await.0, StatusCode::UNAUTHORIZED);
        let (s, _) = senden(
            &r,
            Request::post("/v1/hashes")
                .body(Body::from(rumpf2.clone()))
                .unwrap(),
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        // Form
        let (s, _) = senden(
            &r,
            kunde.anfrage("POST", "/v1/hashes", r#"{"hashes":["ab"]}"#),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let viele = json!({ "hashes": vec![hashes[0].clone(); 1001] }).to_string();
        let (s, _) = senden(&r, kunde.anfrage("POST", "/v1/hashes", &viele)).await;
        assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE);

        // Nachweis erst nach dem Checkpoint
        let pfad = format!("/v1/nachweis/{}", hashes[7]);
        let (s, _) = senden(&r, kunde.anfrage("GET", &pfad, "")).await;
        assert_eq!(s.as_u16(), 425);
        z.takt().await.unwrap();
        let (s, b) = senden(&r, kunde.anfrage("GET", &pfad, "")).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let n: serde_json::Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(n["format"], "ppc-nachweis/1");
        assert_eq!(n["groesse"], 300);
        let cp_text = n["checkpoint"].as_str().unwrap();
        let (rumpf_cp, _) = cp_text.split_once("\n\n").unwrap();
        let cp = Checkpoint::lesen(&format!("{rumpf_cp}\n")).unwrap();
        assert_eq!(cp.herkunft, format!("test.ppc.at/log/{}", jahr_jetzt()));
        let pfad_hashes: Vec<Hash> = n["einschluss"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| {
                hex::decode(h.as_str().unwrap())
                    .unwrap()
                    .try_into()
                    .unwrap()
            })
            .collect();
        let h7: Hash = hex::decode(&hashes[7]).unwrap().try_into().unwrap();
        let b7 = blatt(&blattdaten(&id, &h7));
        assert_eq!(n["blatt"], hex::encode(b7));
        assert!(einschluss_pruefen(7, 300, &b7, &pfad_hashes, &cp.wurzel));
        let (s, _) = senden(
            &r,
            kunde.anfrage("GET", &format!("/v1/nachweis/{}", "0".repeat(64)), ""),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        // Öffentliches Log
        let jahr = jahr_jetzt();
        let (s, b) = holen(&r, "/log/checkpoint").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(String::from_utf8(b).unwrap(), cp_text);
        let (s, b) = holen(&r, &format!("/log/{jahr}/tile/0/000")).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(b.len(), 256 * 32);
        let (s, b) = holen(&r, &format!("/log/{jahr}/tile/0/001.p/44")).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(b.len(), 44 * 32);
        assert_eq!(
            holen(&r, &format!("/log/{jahr}/tile/0/001.p/45")).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            holen(&r, &format!("/log/{jahr}/tile/1/000.p/1")).await.0,
            StatusCode::OK
        );
        let (s, b) = holen(&r, &format!("/log/{jahr}/tile/entries/000.p/2")).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(b.len(), 2 * 50);
        assert_eq!(&b[..2], &[0, 48]);
        assert_eq!(holen(&r, "/log/").await.0, StatusCode::OK);
        let (s, b) = holen(&r, "/schluessel/").await;
        assert_eq!(s, StatusCode::OK);
        assert!(String::from_utf8(b).unwrap().contains("ML-DSA-65"));
        assert_eq!(holen(&r, "/siegel/").await.0, StatusCode::OK);

        // Neustart: alles wird geladen und gegen den Checkpoint geprüft
        let z2 = Zustand::laden(
            konfig(),
            speicher.clone(),
            Signierer::lesen(&datei, "test.ppc.at/log").unwrap(),
        )
        .await
        .unwrap();
        let logs = z2.logs.read().await;
        let l = logs.get(&jahr).unwrap();
        assert_eq!(l.baum.groesse(), 300);
        assert_eq!(l.checkpoint.as_ref().unwrap().0, 300);
    }
}
