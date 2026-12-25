//! HTTP auf 127.0.0.1. TLS, Ratenbegrenzung und die Sicherheitsköpfe der
//! Oberfläche macht sedat (deploy/sedat/tfb.toml).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fb_texte::text;
use jiff::Timestamp;
use tiny_http::{Header, Request, Response, Server};

use crate::dienst::{Anfrage, Antwort, COOKIE, Dienst};
use crate::zugang::SITZUNG_MAX;

const MAX_INHALT: u64 = 64 * 1024;
const FAEDEN: usize = 4;
const TAKT: Duration = Duration::from_secs(60);

/// Beantwortet Anfragen, bis der Server geschlossen wird.
pub fn bedienen(d: &Arc<Dienst>, server: &Server, site: Option<PathBuf>) {
    std::thread::scope(|s| {
        for _ in 0..FAEDEN {
            s.spawn(|| {
                while let Ok(r) = server.recv() {
                    eine(d, r, site.as_deref());
                }
            });
        }
    });
}

/// Startet den regelmäßigen Lauf.
pub fn takten(d: Arc<Dienst>) {
    std::thread::spawn(move || {
        loop {
            match d.takt(Timestamp::now()) {
                Ok(l) => {
                    for m in l {
                        println!("{}", text("api.abschluss", &[("monat", &m)]));
                    }
                }
                Err(e) => eprintln!(
                    "{}",
                    text("api.takt", &[("fehler", &e.intern.unwrap_or_default())])
                ),
            }
            std::thread::sleep(TAKT);
        }
    });
}

fn kopf(r: &Request, name: &'static str) -> Option<String> {
    r.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str().to_string())
}

fn eine(d: &Dienst, mut r: Request, site: Option<&Path>) {
    let url = r.url().to_string();
    let (pfad, abfrage) = url.split_once('?').unwrap_or((&url, ""));
    let Some(weg) = pfad.strip_prefix("/api/") else {
        let _ = match site.filter(|_| r.method().as_str() == "GET") {
            Some(s) => r.respond(datei(s, pfad)),
            None => r.respond(leer(404)),
        };
        return;
    };
    let mut inhalt = Vec::new();
    let gelesen = r.as_reader().take(MAX_INHALT + 1).read_to_end(&mut inhalt);
    if gelesen.is_err() || inhalt.len() as u64 > MAX_INHALT {
        let _ = r.respond(leer(413));
        return;
    }
    let cookie = kopf(&r, "Cookie").and_then(|c| {
        c.split(';')
            .find_map(|t| t.trim().strip_prefix(COOKIE)?.strip_prefix('='))
            .map(String::from)
    });
    let a = Anfrage {
        methode: r.method().as_str().into(),
        pfad: weg.into(),
        abfrage: abfrage.into(),
        origin: kopf(&r, "Origin"),
        zeichen: kopf(&r, "X-FB-Zeichen"),
        cookie,
        inhalt,
        jetzt: Timestamp::now(),
    };
    // Hat der Aufrufer schon aufgelegt, ist nichts mehr zu tun.
    let _ = r.respond(als_http(&d.behandeln(&a)));
}

type Http = Response<std::io::Cursor<Vec<u8>>>;

fn mit(mut h: Http, koepfe: &[(&str, &str)]) -> Http {
    for (n, w) in koepfe {
        if let Ok(k) = Header::from_bytes(*n, *w) {
            h.add_header(k);
        }
    }
    h
}

fn leer(status: u16) -> Http {
    Response::from_data(Vec::new()).with_status_code(status)
}

fn als_http(a: &Antwort) -> Http {
    let (typ, inhalt) = match &a.datei {
        Some(d) => (d.typ, d.inhalt.clone()),
        None => ("application/json", a.inhalt.to_string().into_bytes()),
    };
    let mut h = Response::from_data(inhalt).with_status_code(a.status);
    if let Some(d) = &a.datei {
        // Der Name besteht nur aus Kleinbuchstaben, Ziffern, Punkt und Bindestrich.
        let w = format!("attachment; filename=\"{}\"", d.name);
        h = mit(h, &[("Content-Disposition", &w)]);
    }
    if let Some(w) = &a.weiter {
        h = mit(h, &[("Location", w)]);
    }
    let h = mit(
        h,
        &[
            ("Referrer-Policy", "no-referrer"),
            ("Content-Type", typ),
            ("Cache-Control", "no-store"),
            ("X-Content-Type-Options", "nosniff"),
        ],
    );
    match &a.cookie {
        None => h,
        Some(c) => {
            let dauer = if c.is_empty() {
                0
            } else {
                SITZUNG_MAX.as_secs()
            };
            let c =
                format!("{COOKIE}={c}; Path=/; Max-Age={dauer}; Secure; HttpOnly; SameSite=Strict");
            mit(h, &[("Set-Cookie", &c)])
        }
    }
}

/// Liefert die Oberfläche aus, nur auf dem eigenen Rechner (`FB_API_SITE`).
/// Im Betrieb macht das seda.
fn datei(site: &Path, pfad: &str) -> Http {
    let teile: Vec<&str> = pfad.split('/').filter(|t| !t.is_empty()).collect();
    let gut = teile.iter().all(|t| {
        !t.starts_with('.')
            && t.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    });
    let mut p = site.to_path_buf();
    p.extend(&teile);
    if pfad.ends_with('/') {
        p.push("index.html");
    }
    let typ = match p.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("webmanifest") => "application/manifest+json",
        _ => "application/octet-stream",
    };
    match std::fs::read(&p) {
        Ok(b) if gut => mit(
            Response::from_data(b),
            &[
                ("Content-Type", typ),
                ("Cache-Control", "no-cache"),
                ("X-Frame-Options", "DENY"),
                ("X-Content-Type-Options", "nosniff"),
                ("Referrer-Policy", "no-referrer"),
            ],
        ),
        _ => leer(404),
    }
}
