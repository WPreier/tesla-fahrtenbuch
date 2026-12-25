//! `fb-site`: baut die statischen Seiten unter `site/` in allen Sprachen.
//!
//! Quellen (Kapitel 26 der Projektdokumentation):
//!
//! * `texte/sprachen.json`: Sprachen in der Reihenfolge der Sprachauswahl
//! * `texte/site/<code>.json`: Texte je Sprache, flache Schlüssel
//! * `texte/vorlagen/<seite>.html`: Inhalt von `<main>` mit `{{schluessel}}`
//! * `client/` und `texte/app/<code>.json`: Weboberfläche, wird nach
//!   `site/fahrtenbuch/app/` übernommen
//! * `texte/angaben.json`: Betreiberangaben, in allen Sprachen gleich (`{{!NAME}}`)
//!
//! Texte sind reiner Text; erlaubt sind nur `` `code` ``, `[[ziel]]` und
//! `[[ziel|Text]]`. Alles andere wird maskiert, eine Übersetzung kann also
//! kein HTML einschleusen.
//!
//! Fehlt einer Sprache ein Text einer Seite, erscheint der ganze Inhalt der
//! Seite auf Englisch mit einem Hinweis in der gewählten Sprache.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Maßgebliche Sprache; ihre Seiten liegen ohne Sprachkürzel in der Wurzel.
pub const HAUPTSPRACHE: &str = "de";
/// Ersatz, wenn eine Seite in einer Sprache noch nicht übersetzt ist.
pub const RUECKFALL: &str = "en";

const REPO: &str = "https://github.com/WPreier/tesla-fahrtenbuch";
const TFB: &str = "https://tfb.ppc.at";
const CA: &str = "https://ca.tfb.ppc.at";

pub type Texte = BTreeMap<String, String>;

#[derive(Debug, Clone, Deserialize)]
pub struct Sprache {
    pub code: String,
    /// Name der Sprache in der Sprache selbst.
    pub name: String,
}

/// Alle Quellen, eingelesen.
#[derive(Debug)]
pub struct Quellen {
    pub sprachen: Vec<Sprache>,
    pub texte: BTreeMap<String, Texte>,
    pub angaben: Texte,
    pub vorlagen: BTreeMap<String, String>,
    /// Dateien der Weboberfläche unter `site/fahrtenbuch/app/`.
    pub app: Vec<(String, String)>,
}

/// Eine Seite des Webauftritts.
#[derive(Debug, Clone, Copy)]
pub struct Seite {
    /// Name der Vorlage.
    pub name: &'static str,
    ordner: &'static str,
    basis: &'static str,
    /// Pfad unterhalb der Sprache, leer oder mit `/` am Ende.
    pfad: &'static str,
    titel: &'static str,
    /// Rechtstext: Übersetzungen verweisen auf die maßgebliche deutsche Fassung.
    recht: bool,
}

pub const SEITEN: [Seite; 4] = [
    Seite {
        name: "start",
        ordner: "site/fahrtenbuch",
        basis: TFB,
        pfad: "",
        titel: "zusatz",
        recht: false,
    },
    Seite {
        name: "impressum",
        ordner: "site/fahrtenbuch",
        basis: TFB,
        pfad: "impressum/",
        titel: "nav.impressum",
        recht: true,
    },
    Seite {
        name: "datenschutz",
        ordner: "site/fahrtenbuch",
        basis: TFB,
        pfad: "datenschutz/",
        titel: "nav.datenschutz",
        recht: true,
    },
    Seite {
        name: "ca",
        ordner: "site/ca",
        basis: CA,
        pfad: "",
        titel: "ca.zusatz",
        recht: false,
    },
];

/// Texte, die der Rahmen jeder Seite braucht.
const RAHMEN: [&str; 6] = [
    "zusatz",
    "ca.zusatz",
    "nav.start",
    "nav.impressum",
    "nav.datenschutz",
    "nav.sprache",
];

fn lesen(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn json<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T, String> {
    serde_json::from_str(&lesen(p)?).map_err(|e| format!("{}: {e}", p.display()))
}

/// Alle Dateien eines Ordners mit ihrem Inhalt, nach Namen.
fn ordner(p: &Path) -> Result<Vec<(String, String)>, String> {
    let fehler = |e: std::io::Error| format!("{}: {e}", p.display());
    let mut l = Vec::new();
    for e in std::fs::read_dir(p).map_err(fehler)? {
        let e = e.map_err(fehler)?;
        l.push((
            e.file_name().to_string_lossy().into_owned(),
            lesen(&e.path())?,
        ));
    }
    l.sort();
    Ok(l)
}

fn app_laden(wurzel: &Path, sprachen: &[Sprache]) -> Result<Vec<(String, String)>, String> {
    let mut app = ordner(&wurzel.join("client"))?;
    let texte = ordner(&wurzel.join("texte/app"))?;
    // Reihenfolge und Namen wie in der Sprachauswahl der Website.
    let auswahl: Vec<_> = sprachen
        .iter()
        .filter(|s| texte.iter().any(|(n, _)| *n == format!("{}.json", s.code)))
        .map(|s| serde_json::json!({"code": s.code, "name": s.name}))
        .collect();
    let liste = serde_json::json!({ "sprachen": auswahl });
    app.push(("texte/index.json".into(), format!("{liste}\n")));
    app.extend(texte.into_iter().map(|(n, t)| (format!("texte/{n}"), t)));
    Ok(app)
}

impl Quellen {
    pub fn laden(wurzel: &Path) -> Result<Self, String> {
        let t = wurzel.join("texte");
        let sprachen: Vec<Sprache> = json(&t.join("sprachen.json"))?;
        let mut texte = BTreeMap::new();
        for s in &sprachen {
            let datei = t.join("site").join(format!("{}.json", s.code));
            texte.insert(s.code.clone(), json(&datei)?);
        }
        let mut vorlagen = BTreeMap::new();
        for s in SEITEN {
            let datei = t.join("vorlagen").join(format!("{}.html", s.name));
            vorlagen.insert(s.name.to_string(), lesen(&datei)?);
        }
        Ok(Self {
            app: app_laden(wurzel, &sprachen)?,
            sprachen,
            texte,
            angaben: json(&t.join("angaben.json"))?,
            vorlagen,
        })
    }

    fn text<'a>(&'a self, sprache: &str, schluessel: &str) -> Result<&'a str, String> {
        self.texte
            .get(sprache)
            .and_then(|t| t.get(schluessel))
            .map(String::as_str)
            .ok_or_else(|| format!("texte/site/{sprache}.json: {schluessel} fehlt"))
    }

    /// Ist die Seite in dieser Sprache vollständig übersetzt?
    pub fn vollstaendig(&self, seite: Seite, sprache: &str) -> bool {
        schluessel(&self.vorlagen[seite.name])
            .iter()
            .filter(|k| !k.starts_with('!'))
            .all(|k| self.text(sprache, k).is_ok())
    }

    /// Alle Seiten als (Pfad relativ zur Wurzel, Inhalt).
    pub fn bauen(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let mut aus = Vec::new();
        for seite in SEITEN {
            for s in &self.sprachen {
                let pfad = Path::new(seite.ordner)
                    .join(adresse(seite, &s.code).trim_start_matches('/'))
                    .join("index.html");
                aus.push((pfad, self.seite_bauen(seite, s)?));
            }
        }
        for (name, inhalt) in &self.app {
            aus.push((Path::new("site/fahrtenbuch/app").join(name), inhalt.clone()));
        }
        Ok(aus)
    }

    fn seite_bauen(&self, seite: Seite, s: &Sprache) -> Result<String, String> {
        let code = s.code.as_str();
        for k in RAHMEN {
            self.text(code, k)?;
        }
        let uebersetzt = self.vollstaendig(seite, code);
        let inhalt_code = if uebersetzt { code } else { RUECKFALL };
        let inhalt = self.fuellen(seite, inhalt_code)?;
        let hinweis = if !uebersetzt {
            Some("hinweis.rueckfall")
        } else if seite.recht && code != HAUPTSPRACHE {
            Some("hinweis.uebersetzung")
        } else {
            None
        };
        let hinweis = match hinweis {
            Some(k) => format!(
                "  <p class=\"hinweis\" lang=\"{code}\">{}</p>\n",
                auszeichnen(self.text(code, k)?, seite)?
            ),
            None => String::new(),
        };
        let main_lang = if uebersetzt {
            String::new()
        } else {
            format!(" lang=\"{RUECKFALL}\"")
        };

        let ist_ca = seite.basis == CA;
        let (marke, zusatz) = if ist_ca {
            ("ca.tfb.ppc.at", self.text(code, "ca.zusatz")?)
        } else {
            ("PPC Fahrtenbuch", self.text(code, "zusatz")?)
        };
        let titel = maskieren(self.text(code, seite.titel)?);
        let titel = match seite.name {
            "start" => format!("PPC Fahrtenbuch – {titel}"),
            "ca" => format!("ca.tfb.ppc.at – {titel}"),
            _ => format!("{titel} – PPC Fahrtenbuch"),
        };
        let beschreibung = if seite.name == "start" {
            format!(
                "<meta name=\"description\" content=\"{}\">\n",
                maskieren(self.text(inhalt_code, "start.beschreibung")?)
            )
        } else {
            String::new()
        };

        let mut verweise = format!(
            "<link rel=\"canonical\" href=\"{}{}\">\n",
            seite.basis,
            adresse(seite, code)
        );
        let mut auswahl = String::new();
        for a in &self.sprachen {
            let ziel = adresse(seite, &a.code);
            verweise += &format!(
                "<link rel=\"alternate\" hreflang=\"{}\" href=\"{}{ziel}\">\n",
                a.code, seite.basis
            );
            let aktuell = if a.code == code {
                " aria-current=\"page\""
            } else {
                ""
            };
            auswahl += &format!(
                "        <li><a href=\"{ziel}\" lang=\"{0}\" hreflang=\"{0}\"{aktuell}>{1}</a></li>\n",
                a.code,
                maskieren(&a.name)
            );
        }
        verweise += &format!(
            "<link rel=\"alternate\" hreflang=\"x-default\" href=\"{}{}\">\n",
            seite.basis,
            adresse(seite, HAUPTSPRACHE)
        );

        let mut fuss = String::new();
        for z in SEITEN.iter().filter(|z| z.basis == TFB) {
            // Auf der Startseite kein Verweis auf sich selbst; die CA verweist
            // nur auf Impressum und Datenschutz der Hauptseite.
            if z.name == seite.name || (ist_ca && z.name == "start") {
                continue;
            }
            let k = match z.name {
                "start" => "nav.start",
                n => {
                    if n == "impressum" {
                        "nav.impressum"
                    } else {
                        "nav.datenschutz"
                    }
                }
            };
            fuss += &format!(
                "<a href=\"{}{}\">{}</a>",
                if ist_ca { TFB } else { "" },
                adresse(*z, code),
                maskieren(self.text(code, k)?)
            );
        }

        Ok(format!(
            r#"<!DOCTYPE html>
<!-- Erzeugt von fb-site aus texte/ – nicht von Hand ändern (docs/26-sprachen.md). -->
<html lang="{code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{titel}</title>
{beschreibung}{verweise}<link rel="stylesheet" href="/stil.css">
</head>
<body>
<header>
  <a class="marke" href="{start}">{marke}</a>
  <span class="zusatz">{zusatz}</span>
  <nav class="sprachen" aria-label="{sprache}">
    <details>
      <summary>{sprache}: {name}</summary>
      <ul>
{auswahl}      </ul>
    </details>
  </nav>
</header>
<main{main_lang}>
{hinweis}{inhalt}</main>
<footer>
  {fuss}
</footer>
</body>
</html>
"#,
            start = sprachpfad(code),
            zusatz = maskieren(zusatz),
            sprache = maskieren(self.text(code, "nav.sprache")?),
            name = maskieren(&s.name),
        ))
    }

    fn fuellen(&self, seite: Seite, code: &str) -> Result<String, String> {
        let mut aus = String::new();
        let mut rest = self.vorlagen[seite.name].as_str();
        while let Some((vor, nach)) = rest.split_once("{{") {
            let (k, danach) = nach
                .split_once("}}")
                .ok_or_else(|| format!("Vorlage {}: }}}} fehlt", seite.name))?;
            aus += vor;
            if let Some(angabe) = k.strip_prefix('!') {
                let wert = self
                    .angaben
                    .get(angabe)
                    .ok_or_else(|| format!("texte/angaben.json: {angabe} fehlt"))?;
                aus += &format!(
                    "<!--AUSFUELLEN:{angabe}-->{}<!--/AUSFUELLEN-->",
                    maskieren(wert)
                );
            } else {
                aus += &auszeichnen(self.text(code, k)?, seite)?;
            }
            rest = danach;
        }
        Ok(aus + rest)
    }
}

/// Alle `{{…}}`-Schlüssel einer Vorlage, Angaben mit führendem `!`.
pub fn schluessel(vorlage: &str) -> Vec<&str> {
    vorlage
        .split("{{")
        .skip(1)
        .filter_map(|t| t.split_once("}}").map(|(k, _)| k))
        .collect()
}

fn sprachpfad(code: &str) -> String {
    if code == HAUPTSPRACHE {
        "/".into()
    } else {
        format!("/{code}/")
    }
}

/// Pfad der Seite in einer Sprache, z. B. `/en/impressum/`.
pub fn adresse(seite: Seite, code: &str) -> String {
    format!("{}{}", sprachpfad(code), seite.pfad)
}

fn maskieren(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Ziel und Standardtext eines `[[…]]`-Verweises.
fn verweis(name: &str, seite: Seite) -> Result<(String, &'static str), String> {
    Ok(match name {
        "de" => (adresse(seite, HAUPTSPRACHE), "Deutsch"),
        "repo" => (REPO.into(), "github.com/WPreier/tesla-fahrtenbuch"),
        "sicherheit" => (format!("{REPO}/blob/main/SECURITY.md"), "SECURITY.md"),
        "kap25" => (
            format!("{REPO}/blob/main/docs/25-eigene-ca.md"),
            "25-eigene-ca.md",
        ),
        "ris" => ("https://www.ris.bka.gv.at".into(), "www.ris.bka.gv.at"),
        "dsb" => ("https://www.dsb.gv.at".into(), "www.dsb.gv.at"),
        _ => return Err(format!("unbekannter Verweis [[{name}]]")),
    })
}

/// Maskiert den Text und setzt `` `code` `` und `[[ziel|Text]]` um.
fn auszeichnen(t: &str, seite: Seite) -> Result<String, String> {
    let mut aus = String::new();
    let mut rest = t;
    while let Some(i) = rest.find(['`', '[']) {
        aus += &maskieren(&rest[..i]);
        rest = &rest[i..];
        if let Some(nach) = rest.strip_prefix('`') {
            let (c, danach) = nach
                .split_once('`')
                .ok_or_else(|| format!("offenes ` in: {t}"))?;
            aus += &format!("<code>{}</code>", maskieren(c));
            rest = danach;
        } else if let Some(nach) = rest.strip_prefix("[[") {
            let (v, danach) = nach
                .split_once("]]")
                .ok_or_else(|| format!("offenes [[ in: {t}"))?;
            let (name, eigener) = match v.split_once('|') {
                Some((n, e)) => (n, Some(e)),
                None => (v, None),
            };
            let (ziel, standard) = verweis(name, seite)?;
            let sprache = if name == "de" { " hreflang=\"de\"" } else { "" };
            aus += &format!(
                "<a href=\"{ziel}\"{sprache}>{}</a>",
                maskieren(eigener.unwrap_or(standard))
            );
            rest = danach;
        } else {
            aus.push('[');
            rest = &rest[1..];
        }
    }
    Ok(aus + &maskieren(rest))
}
