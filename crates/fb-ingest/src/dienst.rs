//! Einstellungen und Ablauf des Dienstes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use fb_fahrt::erkennung::NACHLAUF_UHR;
use fb_ledger::schluessel::Hauptschluessel;
use fb_texte::text;
use jiff::Timestamp;

use crate::bus::Annahme;
use crate::speicher::{Hinweis, Sitzung, Speicher};

/// Abstand der regelmäßigen Läufe.
const TAKT: Duration = Duration::from_secs(30);
/// Partitionen und Löschfrist prüfen.
const WARTUNG: Duration = Duration::from_secs(6 * 3600);
/// Gleichartige Meldungen kommen höchstens so oft.
const RUHE: Duration = Duration::from_secs(600);
/// `fleet-telemetry` öffnet höchstens zehn Verbindungen je Prozessorkern.
const MAX_VERBINDUNGEN: usize = 256;

/// Einstellungen aus der Umgebung (docs/21).
#[derive(Debug)]
pub struct Einstellungen {
    pub sockel: PathBuf,
    pub speicher: Speicher,
}

impl Einstellungen {
    pub fn aus_umgebung() -> Result<Self, String> {
        let wert = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|w| !w.is_empty())
                .ok_or_else(|| text("ledger.umgebung", &[("name", &name)]))
        };
        let adresse = wert("FB_DATABASE_URL")?;
        let mandant = wert("FB_MANDANT")?;
        if !mandant_gueltig(&mandant) {
            return Err(text("ingest.mandant", &[]));
        }
        let sockel = PathBuf::from(wert("FB_INGEST_SOCKET")?);
        let vins = vins_lesen(&wert("FB_INGEST_VINS")?)?;
        let haupt = Hauptschluessel::aus_umgebung()?;
        Ok(Self {
            sockel,
            speicher: Speicher::neu(adresse, mandant, vins, haupt),
        })
    }
}

/// Wie `journal.jahresschluessel.mandant` in Migration 0001.
fn mandant_gueltig(m: &str) -> bool {
    (1..=32).contains(&m.len())
        && !m.starts_with('-')
        && m.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn vins_lesen(liste: &str) -> Result<BTreeSet<String>, String> {
    liste
        .split(',')
        .map(str::trim)
        .enumerate()
        .map(|(i, v)| {
            let gut = v.len() == 17
                && v.bytes().all(|b| {
                    b.is_ascii_digit()
                        || (b.is_ascii_uppercase() && !matches!(b, b'I' | b'O' | b'Q'))
                });
            gut.then(|| v.to_string())
                .ok_or_else(|| text("ingest.vin", &[("nr", &(i + 1))]))
        })
        .collect()
}

struct Innen {
    sitzung: Option<Sitzung>,
    /// Seit wann durchgehend verbunden.
    verbunden: Instant,
    gewartet: Instant,
    /// Je Art: letzte Ausgabe und Zahl der seither unterdrückten.
    meldungen: BTreeMap<&'static str, (Instant, u64)>,
}

/// Der laufende Dienst. Nachrichten werden nacheinander gespeichert.
pub struct Dienst {
    speicher: Speicher,
    innen: Mutex<Innen>,
}

impl std::fmt::Debug for Dienst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Dienst({:?})", self.speicher)
    }
}

impl Dienst {
    /// Öffnet die Datenbank; ohne sie startet der Dienst nicht.
    pub fn neu(speicher: Speicher) -> Result<Self, String> {
        let sitzung = speicher.oeffnen()?;
        let jetzt = Instant::now();
        Ok(Self {
            speicher,
            innen: Mutex::new(Innen {
                sitzung: Some(sitzung),
                verbunden: jetzt,
                gewartet: jetzt,
                meldungen: BTreeMap::new(),
            }),
        })
    }

    fn sperren(&self) -> MutexGuard<'_, Innen> {
        self.innen.lock().unwrap_or_else(|e| {
            // Ein Faden ist mitten in der Arbeit abgestürzt: Zustand neu lesen.
            let mut g = e.into_inner();
            g.sitzung = None;
            self.innen.clear_poison();
            g
        })
    }

    /// Führt `f` mit einer offenen Verbindung aus. War sie abgerissen, folgt
    /// ein zweiter Versuch mit einer neuen; doppelt gespeichert wird dabei nichts.
    fn mit_sitzung<T>(
        &self,
        innen: &mut Innen,
        f: impl Fn(&Speicher, &mut Sitzung) -> Result<T, String>,
    ) -> Result<T, String> {
        if let Some(s) = innen.sitzung.as_mut() {
            if let Ok(t) = f(&self.speicher, s) {
                return Ok(t);
            }
            innen.sitzung = None;
        }
        let mut s = self.speicher.oeffnen()?;
        innen.verbunden = Instant::now();
        let t = f(&self.speicher, &mut s)?;
        innen.sitzung = Some(s);
        Ok(t)
    }

    /// `true`, wenn die Nachricht erledigt ist und bestätigt werden darf.
    pub fn aufnehmen(&self, jetzt: Timestamp, vin: &str, protobuf: &[u8]) -> bool {
        let mut innen = self.sperren();
        match self.mit_sitzung(&mut innen, |sp, s| sp.nachricht(s, jetzt, vin, protobuf)) {
            Ok(h) => {
                hinweise(&mut innen, vin, h);
                true
            }
            Err(e) => {
                melden(
                    &mut innen,
                    "fehler",
                    &text("ingest.fehler", &[("fehler", &e)]),
                );
                false
            }
        }
    }

    /// Regelmäßiger Lauf.
    pub fn takt(&self, jetzt: Timestamp) {
        let mut innen = self.sperren();
        let fehler = |innen: &mut Innen, e: String| {
            melden(innen, "uhr", &text("ingest.uhr", &[("fehler", &e)]));
        };
        // Nach einem Stillstand liefern die Fahrzeuge zuerst nach. Bis dahin
        // sagt die Uhr nichts darüber, ob eine Fahrt wirklich zu Ende ist.
        let ruhig = innen.verbunden.elapsed() >= NACHLAUF_UHR.unsigned_abs();
        let ergebnis = match innen.sitzung.as_mut() {
            Some(s) if ruhig => self.speicher.uhr(s, jetzt),
            Some(_) => Ok(Vec::new()),
            None => Err(String::new()),
        };
        match ergebnis {
            Ok(h) => hinweise(&mut innen, "", h),
            Err(_) => {
                innen.sitzung = None;
                if let Err(e) = self.mit_sitzung(&mut innen, |_, _| Ok(())) {
                    return fehler(&mut innen, e);
                }
            }
        }
        if innen.gewartet.elapsed() >= WARTUNG {
            match self.mit_sitzung(&mut innen, |sp, s| sp.wartung(s)) {
                Ok(n) => {
                    innen.gewartet = Instant::now();
                    if n > 0 {
                        eprintln!("{}", text("ingest.geloescht", &[("anzahl", &n)]));
                    }
                }
                Err(e) => fehler(&mut innen, e),
            }
        }
    }

    fn bereit(&self, sockel: &std::path::Path) -> Result<String, String> {
        let mut innen = self.sperren();
        let offen = self.mit_sitzung(&mut innen, |sp, s| sp.offen(s))?;
        Ok(text(
            "ingest.bereit",
            &[
                ("version", &env!("CARGO_PKG_VERSION")),
                ("pfad", &sockel.display()),
                ("anzahl", &self.speicher.fahrzeuge()),
                ("offen", &offen),
            ],
        ))
    }
}

impl Annahme for Dienst {
    fn nachricht(&self, vin: &str, protobuf: &[u8]) -> bool {
        self.aufnehmen(Timestamp::now(), vin, protobuf)
    }

    fn fremder_kanal(&self) {
        let t = text("ingest.kanal", &[("muster", &"{VIN}")]);
        melden(&mut self.sperren(), "kanal", &t);
    }
}

/// Protokolle enthalten nie die ganze VIN und nie einen Ort.
fn hinweise(innen: &mut Innen, vin: &str, liste: Vec<Hinweis>) {
    let ende: String = vin
        .chars()
        .rev()
        .filter(char::is_ascii_alphanumeric)
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    for h in liste {
        let mit_ende = |s: &str| text(s, &[("ende", &ende)]);
        match h {
            Hinweis::Fremd => melden(innen, "fremd", &mit_ende("ingest.fremd")),
            Hinweis::Unlesbar => melden(innen, "unlesbar", &mit_ende("ingest.unlesbar")),
            Hinweis::Zukunft => melden(innen, "zukunft", &mit_ende("ingest.zukunft")),
            Hinweis::KmStand => melden(innen, "km", &mit_ende("ingest.km")),
            // Jede einzelne: hier fehlt eine Fahrt im Journal.
            Hinweis::Zurueckgestellt { id, grund } => eprintln!(
                "{}",
                text("ingest.zurueck", &[("id", &id), ("grund", &grund)])
            ),
        }
    }
}

fn melden(innen: &mut Innen, art: &'static str, meldung: &str) {
    if let Some((zuletzt, unterdrueckt)) = innen.meldungen.get_mut(art)
        && zuletzt.elapsed() < RUHE
    {
        *unterdrueckt += 1;
        return;
    }
    match innen.meldungen.insert(art, (Instant::now(), 0)) {
        Some((_, n)) if n > 0 => eprintln!(
            "{}",
            text(
                "ingest.unterdrueckt",
                &[("meldung", &meldung), ("anzahl", &n)]
            )
        ),
        _ => eprintln!("{meldung}"),
    }
}

/// Läuft, bis der Prozess beendet wird. Das darf jederzeit geschehen: Was
/// nicht gespeichert ist, ist auch nicht bestätigt.
#[cfg(unix)]
pub fn laufen(e: Einstellungen) -> Result<(), String> {
    use std::io::BufReader;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let horcher = unix::lauschen(&e.sockel)?;
    let dienst = Arc::new(Dienst::neu(e.speicher)?);
    println!("{}", dienst.bereit(&e.sockel)?);
    {
        let dienst = dienst.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(TAKT);
                dienst.takt(Timestamp::now());
            }
        });
    }
    let offen = Arc::new(AtomicUsize::new(0));
    for leitung in horcher.incoming() {
        let Ok(leitung) = leitung else {
            // Etwa zu viele offene Dateien: kurz warten statt im Kreis laufen.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if offen.load(Ordering::Relaxed) >= MAX_VERBINDUNGEN {
            continue;
        }
        let zaehler = unix::Zaehler::neu(offen.clone());
        let dienst = dienst.clone();
        std::thread::spawn(move || {
            let _zaehler = zaehler;
            let mut w = &leitung;
            // Endet mit Fehler, wenn die Gegenseite abbricht; sie verbindet sich neu.
            let _ = crate::bus::bedienen(&mut BufReader::new(&leitung), &mut w, &*dienst);
        });
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn laufen(_e: Einstellungen) -> Result<(), String> {
    let _ = (TAKT, MAX_VERBINDUNGEN, Dienst::bereit);
    Err(text("ingest.nur_unix", &[]))
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use fb_texte::text;

    /// Lauscht auf einem Unix-Socket, erreichbar für Besitzer und Gruppe.
    /// Räumt den Rest eines abgestürzten Vorgängers weg, sonst nichts.
    pub fn lauschen(pfad: &Path) -> Result<UnixListener, String> {
        let fehler = |e: std::io::Error| format!("{}: {e}", pfad.display());
        if let Ok(m) = std::fs::symlink_metadata(pfad) {
            if !m.file_type().is_socket() || UnixStream::connect(pfad).is_ok() {
                return Err(text("ingest.belegt", &[("pfad", &pfad.display())]));
            }
            std::fs::remove_file(pfad).map_err(fehler)?;
        }
        let h = UnixListener::bind(pfad).map_err(fehler)?;
        std::fs::set_permissions(pfad, std::fs::Permissions::from_mode(0o660)).map_err(fehler)?;
        Ok(h)
    }

    /// Zählt offene Verbindungen, auch wenn ein Faden abstürzt.
    pub struct Zaehler(Arc<AtomicUsize>);

    impl Zaehler {
        pub fn neu(a: Arc<AtomicUsize>) -> Self {
            a.fetch_add(1, Ordering::Relaxed);
            Self(a)
        }
    }

    impl Drop for Zaehler {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn einstellungen_werden_geprueft() {
        let l = vins_lesen("XP7YGTEST00000001, XP7YGTEST00000002").unwrap();
        assert_eq!(l.len(), 2);
        for falsch in [
            "",
            "XP7YGTEST0000001",
            "xp7ygtest00000001",
            "XP7YGTEST0000000O",
        ] {
            assert!(vins_lesen(falsch).is_err(), "{falsch}");
        }
        assert!(vins_lesen("XP7YGTEST00000001,").unwrap_err().contains('2'));
        assert!(mandant_gueltig("ppc") && !mandant_gueltig("PPC") && !mandant_gueltig(""));
    }
}
