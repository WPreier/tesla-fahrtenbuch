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
    assert_eq!(seiten.len(), SEITEN.len() * q.sprachen.len() + q.app.len());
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
    for (p, inhalt) in q.bauen().unwrap() {
        // Die Weboberfläche setzt ihre Texte erst im Browser ein, nie als HTML.
        if p.starts_with("site/fahrtenbuch/app") {
            assert!(!inhalt.contains("innerHTML"));
            continue;
        }
        assert!(!inhalt.contains("<script") && !inhalt.contains("\" onload"));
    }
}

/// T-SPR-05: Weboberfläche mit gleichen Schlüsseln und Platzhaltern in allen
/// Sprachen, und jeder feste Schlüssel im Programm hat einen Text.
#[test]
fn oberflaeche_ist_uebersetzt() {
    use std::collections::BTreeMap;
    let q = Quellen::laden(&wurzel()).unwrap();
    let datei = |n: &str| &q.app.iter().find(|(x, _)| x == n).unwrap().1;
    let texte = |c: &str| -> BTreeMap<String, String> {
        serde_json::from_str(datei(&format!("texte/{c}.json"))).unwrap()
    };
    let werte = |t: &str| -> BTreeSet<String> {
        t.split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}').map(|(n, _)| n.to_string()))
            .collect()
    };
    let (de, en) = (texte("de"), texte("en"));
    // Die Auswahl in der App bietet jede Sprache an, und jede ist vollständig.
    let auswahl: serde_json::Value = serde_json::from_str(datei("texte/index.json")).unwrap();
    let auswahl = auswahl["sprachen"].as_array().unwrap();
    assert_eq!(auswahl.len(), q.sprachen.len());
    for (a, s) in auswahl.iter().zip(&q.sprachen) {
        assert_eq!(
            (&a["code"], &a["name"]),
            (&s.code.as_str().into(), &s.name.as_str().into())
        );
        let texte = texte(&s.code);
        assert!(texte.keys().eq(en.keys()), "{}", s.code);
        for (k, t) in &texte {
            assert_eq!(werte(t), werte(&en[k]), "{}: {k}", s.code);
            assert!(!t.trim().is_empty(), "{}: {k}", s.code);
        }
    }
    let js = datei("app.js");
    for teil in js.split("(t(\"").chain(js.split(" t(\"").skip(1)).skip(1) {
        let k = teil.split('"').next().unwrap();
        assert!(de.contains_key(k), "app.js: {k} fehlt");
    }
    // Jede Ablehnung von fb-api hat einen verständlichen Text.
    for quelle in ["dienst", "zugang", "lib"] {
        let p = wurzel().join(format!("crates/fb-api/src/{quelle}.rs"));
        let rs = std::fs::read_to_string(p).unwrap();
        for teil in rs.split("Nein::neu(").skip(1) {
            let k = teil.split('"').nth(1).unwrap();
            assert!(de.contains_key(&format!("f.{k}")), "{quelle}: {k} fehlt");
        }
    }
}
