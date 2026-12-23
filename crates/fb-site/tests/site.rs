//! Prüft die Texte aller Sprachen und die gebauten Seiten (T-SPR-01 bis T-SPR-04).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fb_site::{HAUPTSPRACHE, Quellen, RUECKFALL, SEITEN, schluessel};

fn wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `[[ziel` und `` `code` `` eines Textes, sortiert.
fn marken(t: &str) -> Vec<String> {
    let mut m: Vec<String> = t
        .split("[[")
        .skip(1)
        .map(|s| s.split(['|', ']']).next().unwrap_or_default().to_string())
        .chain(t.split('`').skip(1).step_by(2).map(String::from))
        .collect();
    m.sort();
    m
}

#[test]
fn seiten_sind_aktuell() {
    let q = Quellen::laden(&wurzel()).unwrap();
    let seiten = q.bauen().unwrap();
    assert_eq!(seiten.len(), SEITEN.len() * q.sprachen.len());
    for (p, inhalt) in seiten {
        let ist = std::fs::read_to_string(wurzel().join(&p)).unwrap_or_default();
        assert!(
            ist == inhalt,
            "{}: `cargo run -p fb-site -- bauen` ausführen",
            p.display()
        );
    }
}

#[test]
fn texte_sind_vollstaendig() {
    let q = Quellen::laden(&wurzel()).unwrap();
    let en = &q.texte[RUECKFALL];
    for s in &q.sprachen {
        let t = &q.texte[&s.code];
        for (k, v) in t {
            assert!(!v.trim().is_empty(), "{}: {k} ist leer", s.code);
            let vorbild = en.get(k).or_else(|| q.texte["fr"].get(k));
            let vorbild = vorbild.unwrap_or_else(|| panic!("{}: {k} unbekannt", s.code));
            assert_eq!(marken(v), marken(vorbild), "{}: {k}", s.code);
        }
        for seite in SEITEN {
            // Nur die Datenschutzerklärung darf auf Englisch zurückfallen.
            let pflicht =
                seite.name != "datenschutz" || [HAUPTSPRACHE, RUECKFALL].contains(&s.code.as_str());
            assert!(
                !pflicht || q.vollstaendig(seite, &s.code),
                "{}: {}",
                s.code,
                seite.name
            );
        }
    }
    // Kein Text ohne Verwendung in den Vorlagen, außer Rahmen und Hinweisen.
    let benutzt: BTreeSet<&str> = q.vorlagen.values().flat_map(|v| schluessel(v)).collect();
    for k in en.keys() {
        let rahmen = [
            "nav.",
            "hinweis.",
            "zusatz",
            "ca.zusatz",
            "start.beschreibung",
        ];
        assert!(
            benutzt.contains(k.as_str()) || rahmen.iter().any(|r| k.starts_with(r)),
            "{k}"
        );
    }
}

#[test]
fn interne_verweise_haben_ein_ziel() {
    let q = Quellen::laden(&wurzel()).unwrap();
    for (p, inhalt) in q.bauen().unwrap() {
        let auf_ca = p.starts_with("site/ca");
        for h in inhalt
            .split("href=\"")
            .skip(1)
            .map(|s| s.split('"').next().unwrap())
        {
            let (ordner, pfad) = if let Some(r) = h.strip_prefix("https://tfb.ppc.at") {
                ("site/fahrtenbuch", r)
            } else if let Some(r) = h.strip_prefix("https://ca.tfb.ppc.at") {
                ("site/ca", r)
            } else if h.starts_with('/') {
                (
                    if auf_ca {
                        "site/ca"
                    } else {
                        "site/fahrtenbuch"
                    },
                    h,
                )
            } else {
                assert!(h.starts_with("https://"), "{h}");
                continue;
            };
            // root.pem und root.crl schreibt erst fb-zert.
            if pfad.starts_with("/root.") {
                continue;
            }
            let mut ziel = wurzel().join(ordner).join(pfad.trim_start_matches('/'));
            if pfad.ends_with('/') {
                ziel.push("index.html");
            }
            assert!(ziel.is_file(), "{}: {h}", p.display());
        }
    }
}

#[test]
fn uebersetzung_kann_kein_html_einschleusen() {
    let mut q = Quellen::laden(&wurzel()).unwrap();
    let boese = "<script>x</script>\" onload=\"y".to_string();
    q.texte
        .get_mut("en")
        .unwrap()
        .insert("start.p1".into(), boese.clone());
    q.texte
        .get_mut("en")
        .unwrap()
        .insert("start.beschreibung".into(), boese);
    for (_, inhalt) in q.bauen().unwrap() {
        assert!(!inhalt.contains("<script") && !inhalt.contains("\" onload"));
    }
}
