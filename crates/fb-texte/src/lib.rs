//! `fb-texte`: Meldungen der Kommandozeilenprogramme in mehreren Sprachen.
//!
//! Die Texte stehen in `texte/cli/<code>.json` und sind fest einkompiliert.
//! Ein Programm ruft beim Start [`aus_umgebung`] auf; ohne diesen Aufruf (also
//! auch in Tests und Bibliotheken) bleiben die Meldungen deutsch.
//!
//! Nicht übersetzt wird, was andere Programme lesen: JSON-Felder, Protokoll-
//! dateien und die Anmeldefehler des Signierdienstes.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::sync::{LazyLock, OnceLock};

type Texte = BTreeMap<String, String>;

/// Einkompilierte Sprachen. Neue Sprache: Datei anlegen und hier eintragen.
const QUELLEN: [(&str, &str); 2] = [
    ("de", include_str!("../../../texte/cli/de.json")),
    ("en", include_str!("../../../texte/cli/en.json")),
];

static KATALOGE: LazyLock<BTreeMap<&str, Texte>> = LazyLock::new(|| {
    QUELLEN
        .iter()
        .map(|(c, t)| (*c, serde_json::from_str(t).unwrap_or_default()))
        .collect()
});

static SPRACHE: OnceLock<&'static str> = OnceLock::new();

/// Wählt die Sprache nach `FB_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANG`.
///
/// Der erste gesetzte Wert zählt. Ohne Angabe oder mit `C`/`POSIX` bleibt es
/// bei Deutsch, eine Sprache ohne eigene Texte bekommt Englisch.
pub fn aus_umgebung() {
    let wert = ["FB_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|n| std::env::var(n).ok().filter(|w| !w.is_empty()));
    let _ = SPRACHE.set(waehlen(wert.as_deref().unwrap_or("")));
}

fn waehlen(wert: &str) -> &'static str {
    let code = wert
        .split(['_', '-', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match code.as_str() {
        "" | "c" | "posix" => "de",
        c => QUELLEN
            .iter()
            .find(|(q, _)| *q == c)
            .map_or("en", |(q, _)| q),
    }
}

/// Meldung in der gewählten Sprache; `{name}` wird durch den Wert ersetzt.
pub fn text(schluessel: &str, werte: &[(&str, &dyn Display)]) -> String {
    text_in(SPRACHE.get().copied().unwrap_or("de"), schluessel, werte)
}

fn text_in(sprache: &str, schluessel: &str, werte: &[(&str, &dyn Display)]) -> String {
    let muster = KATALOGE
        .get(sprache)
        .and_then(|k| k.get(schluessel))
        .map_or(schluessel, String::as_str);
    // In einem Durchgang, damit ein eingesetzter Wert nicht selbst ersetzt wird.
    let mut aus = String::new();
    let mut rest = muster;
    while let Some((vor, nach)) = rest.split_once('{') {
        aus += vor;
        match nach.split_once('}') {
            Some((name, danach)) => {
                match werte.iter().find(|(n, _)| *n == name) {
                    Some((_, w)) => aus += &w.to_string(),
                    None => aus += &format!("{{{name}}}"),
                }
                rest = danach;
            }
            None => {
                aus.push('{');
                rest = nach;
            }
        }
    }
    aus + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn platzhalter(t: &str) -> Vec<&str> {
        let mut p: Vec<&str> = t
            .split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}').map(|(n, _)| n))
            .collect();
        p.sort_unstable();
        p
    }

    #[test]
    fn kataloge_passen_zusammen() {
        let de = &KATALOGE["de"];
        assert!(!de.is_empty());
        for (code, k) in KATALOGE.iter() {
            assert!(de.keys().eq(k.keys()), "{code}: andere Schlüssel als de");
            for (s, t) in k {
                assert_eq!(platzhalter(t), platzhalter(&de[s]), "{code}: {s}");
            }
        }
    }

    #[test]
    fn sprachwahl() {
        for (wert, soll) in [
            ("", "de"),
            ("C.UTF-8", "de"),
            ("POSIX", "de"),
            ("de_AT.UTF-8", "de"),
            ("en", "en"),
            ("en-GB", "en"),
            ("fr_FR.UTF-8", "en"),
        ] {
            assert_eq!(waehlen(wert), soll, "{wert}");
        }
    }

    #[test]
    fn werte_werden_nur_einmal_ersetzt() {
        let t = text_in("en", "verify.seq", &[("seq", &"{vorher}"), ("vorher", &3)]);
        assert_eq!(t, "seq {vorher} follows 3");
    }
}
