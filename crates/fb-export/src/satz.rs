//! Kleiner Schriftsatz für Listen: Absätze und Tabellen mit Zeilenumbruch und
//! wiederholter Kopfzeile, ausgegeben als PDF/A-3b.
//!
//! Bewusst kein großes Satzprogramm: Für Aufstellungen genügt das hier, und
//! jede Abhängigkeit weniger muss niemand auf Schwachstellen beobachten.
//! Gerechnet wird in Tausendstel Punkt, damit das Ergebnis auf jedem Rechner
//! gleich ist.

use jiff::civil::Date;
use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::embed::{AssociationKind, EmbeddedFile, MimeType};
use krilla::geom::{PathBuilder, Point};
use krilla::metadata::{DateTime, Metadata};
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::{Document, SerializeSettings};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

static NORMAL: &[u8] = include_bytes!("../../../vorlagen/schriften/SourceSans3-Regular.otf");
static FETT: &[u8] = include_bytes!("../../../vorlagen/schriften/SourceSans3-Bold.otf");

// A4 quer.
const BREITE: i64 = 841_890;
const HOEHE: i64 = 595_276;
const RAND: i64 = 34_000;
const UNTEN: i64 = HOEHE - 46_000;
/// Nutzbare Breite einer Zeile.
pub const SATZBREITE: i64 = BREITE - 2 * RAND;
const ZELLRAND: i64 = 4_000;

type Farbe = (u8, u8, u8);
const SCHWARZ: Farbe = (0, 0, 0);
const GRAU: Farbe = (0x55, 0x60, 0x6e);
const LINIE: Farbe = (0xc9, 0xd1, 0xda);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stil {
    groesse: i64,
    fett: bool,
    farbe: Farbe,
}

pub const TITEL: Stil = Stil {
    groesse: 18_000,
    fett: true,
    farbe: SCHWARZ,
};
pub const KAPITEL: Stil = Stil {
    groesse: 11_000,
    ..TITEL
};
pub const TEXT: Stil = Stil {
    groesse: 8_500,
    fett: false,
    farbe: SCHWARZ,
};
pub const STARK: Stil = Stil { fett: true, ..TEXT };
pub const LEISE: Stil = Stil {
    farbe: GRAU,
    ..TEXT
};
const KLEIN: Stil = Stil {
    groesse: 7_000,
    ..LEISE
};

impl Stil {
    fn zeile(self) -> i64 {
        self.groesse * 13 / 10
    }
}

/// Text einer Zelle: Absätze untereinander, leere entfallen.
pub type Zelle = Vec<(Stil, String)>;

pub fn zelle(s: Stil, t: impl Into<String>) -> Zelle {
    vec![(s, t.into())]
}

#[derive(Debug, Clone, Copy)]
pub struct Spalte {
    pub titel: &'static str,
    pub breite: i64,
    pub rechts: bool,
}

pub const fn links(titel: &'static str, breite: i64) -> Spalte {
    Spalte {
        titel,
        breite,
        rechts: false,
    }
}

pub const fn rechts(titel: &'static str, breite: i64) -> Spalte {
    Spalte {
        titel,
        breite,
        rechts: true,
    }
}

/// Angaben zum ganzen Dokument.
#[derive(Debug, Clone)]
pub struct Angaben<'a> {
    pub titel: String,
    pub kennung: String,
    pub datum: Date,
    /// Links in jeder Fußzeile; rechts steht die Seite.
    pub fuss: String,
    /// Eingebettete Tabelle: Dateiname und Inhalt.
    pub csv: Option<(String, &'a [u8])>,
}

enum Stueck {
    Text {
        x: i64,
        y: i64,
        stil: Stil,
        text: String,
    },
    Linie {
        x: i64,
        bis: i64,
        y: i64,
        breite: i64,
        farbe: Farbe,
    },
}

struct Schrift {
    messen: FontRef<'static>,
    zeichnen: Font,
    /// Einheiten je Geviert.
    geviert: i64,
}

impl Schrift {
    fn neu(daten: &'static [u8]) -> Result<Self, String> {
        let messen = FontRef::new(daten).map_err(|e| e.to_string())?;
        Ok(Self {
            geviert: messen
                .metrics(Size::unscaled(), LocationRef::default())
                .units_per_em
                .into(),
            messen,
            zeichnen: Font::new(daten.into(), 0).ok_or("Schrift nicht lesbar")?,
        })
    }

    /// Zeichen, die die Schrift nicht hat, werden zu „?“: PDF/A verbietet
    /// leere Kästchen. In der CSV steht der Text unverändert.
    fn sichtbar(&self, t: &str) -> String {
        let karte = self.messen.charmap();
        t.chars()
            .map(|c| match c {
                c if c.is_control() => ' ',
                c if karte.map(c).is_none() => '?',
                c => c,
            })
            .collect()
    }

    /// Zeichen mit Nummer und Breite in Schrifteinheiten.
    #[allow(clippy::cast_possible_truncation)] // ganze, kleine Zahlen aus der Schriftdatei
    fn zeichen<'t>(&self, t: &'t str) -> impl Iterator<Item = (usize, char, u32, i64)> + 't
    where
        Self: 't,
    {
        let karte = self.messen.charmap();
        let masse = self
            .messen
            .glyph_metrics(Size::unscaled(), LocationRef::default());
        t.char_indices().map(move |(i, c)| {
            let g = karte.map(c).unwrap_or_default();
            let b = masse.advance_width(g).unwrap_or_default() as i64;
            (i, c, g.to_u32(), b)
        })
    }
}

/// Ein Dokument im Entstehen.
pub struct Satz {
    normal: Schrift,
    fett: Schrift,
    seiten: Vec<Vec<Stueck>>,
    y: i64,
}

impl std::fmt::Debug for Satz {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Satz({} Seiten)", self.seiten.len())
    }
}

impl Satz {
    pub fn neu() -> Result<Self, String> {
        Ok(Self {
            normal: Schrift::neu(NORMAL)?,
            fett: Schrift::neu(FETT)?,
            seiten: vec![Vec::new()],
            y: RAND,
        })
    }

    fn schrift(&self, s: Stil) -> &Schrift {
        if s.fett { &self.fett } else { &self.normal }
    }

    fn breite(&self, s: Stil, t: &str) -> i64 {
        let f = self.schrift(s);
        f.zeichen(t).map(|(_, _, _, b)| b).sum::<i64>() * s.groesse / f.geviert
    }

    /// Bricht an Leerzeichen um, zu lange Wörter mitten im Wort.
    fn umbrechen(&self, s: Stil, t: &str, max: i64) -> Vec<String> {
        let t = self.schrift(s).sichtbar(t);
        let mut zeilen = Vec::new();
        let mut z = String::new();
        for wort in t.split(' ').filter(|w| !w.is_empty()) {
            let mit = if z.is_empty() {
                wort.to_string()
            } else {
                format!("{z} {wort}")
            };
            if self.breite(s, &mit) <= max {
                z = mit;
                continue;
            }
            if !z.is_empty() {
                zeilen.push(std::mem::take(&mut z));
            }
            for c in wort.chars() {
                z.push(c);
                if self.breite(s, &z) > max && z.chars().count() > 1 {
                    z.pop();
                    zeilen.push(std::mem::replace(&mut z, c.into()));
                }
            }
        }
        if !z.is_empty() {
            zeilen.push(z);
        }
        zeilen
    }

    fn dazu(&mut self, s: Stueck) {
        if let Some(l) = self.seiten.last_mut() {
            l.push(s);
        }
    }

    fn neue_seite(&mut self) {
        self.seiten.push(Vec::new());
        self.y = RAND;
    }

    pub fn abstand(&mut self, h: i64) {
        self.y += h;
    }

    /// Höhe auf der Seite, um Spalten nebeneinander zu setzen.
    pub fn hoehe(&self) -> i64 {
        self.y
    }

    pub fn zurueck_auf(&mut self, y: i64) {
        self.y = y;
    }

    /// Eine Zeile an fester Stelle, ohne Umbruch und ohne Vorschub.
    pub fn stelle(&mut self, x: i64, rechtsbuendig: bool, s: Stil, t: &str) {
        let text = self.schrift(s).sichtbar(t);
        let links = if rechtsbuendig {
            x - self.breite(s, &text)
        } else {
            x
        };
        self.dazu(Stueck::Text {
            x: RAND + links,
            y: self.y + s.groesse,
            stil: s,
            text,
        });
    }

    pub fn weiter(&mut self, s: Stil) {
        self.y += s.zeile();
    }

    pub fn strich(&mut self, x: i64, bis: i64) {
        self.dazu(Stueck::Linie {
            x: RAND + x,
            bis: RAND + bis,
            y: self.y,
            breite: 600,
            farbe: SCHWARZ,
        });
    }

    pub fn absatz(&mut self, s: Stil, t: &str) {
        for z in self.umbrechen(s, t, SATZBREITE) {
            if self.y + s.zeile() > UNTEN {
                self.neue_seite();
            }
            self.stelle(0, false, s, &z);
            self.weiter(s);
        }
    }

    /// Überschrift, die nie allein am Seitenende steht.
    pub fn kapitel(&mut self, t: &str) {
        if self.y + 75_000 > UNTEN {
            self.neue_seite();
        } else {
            self.abstand(16_000);
        }
        self.absatz(KAPITEL, t);
        self.abstand(4_000);
    }

    fn kopfzeile(&mut self, spalten: &[Spalte]) {
        let mut x = 0;
        for s in spalten {
            let wo = if s.rechts {
                x + s.breite - ZELLRAND
            } else {
                x + ZELLRAND
            };
            self.stelle(wo, s.rechts, STARK, s.titel);
            x += s.breite;
        }
        self.weiter(STARK);
        self.abstand(2_000);
    }

    /// Die Spaltenbreiten zusammen sollen [`SATZBREITE`] nicht überschreiten.
    pub fn tabelle(&mut self, spalten: &[Spalte], zeilen: &[Vec<Zelle>]) {
        self.kopfzeile(spalten);
        for z in zeilen {
            let gesetzt: Vec<Vec<(Stil, String)>> = z
                .iter()
                .zip(spalten)
                .map(|(zelle, s)| {
                    let innen = s.breite - 2 * ZELLRAND;
                    zelle
                        .iter()
                        .flat_map(|(st, t)| {
                            let l = self.umbrechen(*st, t, innen);
                            l.into_iter().map(|t| (*st, t))
                        })
                        .collect()
                })
                .collect();
            let hoch = gesetzt
                .iter()
                .map(|l| l.iter().map(|(s, _)| s.zeile()).sum::<i64>())
                .max()
                .unwrap_or_default()
                .max(TEXT.zeile())
                + 5_000;
            if self.y + hoch > UNTEN {
                self.neue_seite();
                self.kopfzeile(spalten);
            }
            let oben = self.y;
            self.dazu(Stueck::Linie {
                x: RAND,
                bis: RAND + spalten.iter().map(|s| s.breite).sum::<i64>(),
                y: oben,
                breite: 400,
                farbe: LINIE,
            });
            let mut x = 0;
            for (l, s) in gesetzt.iter().zip(spalten) {
                self.y = oben + 2_000;
                let wo = if s.rechts {
                    x + s.breite - ZELLRAND
                } else {
                    x + ZELLRAND
                };
                for (st, t) in l {
                    self.stelle(wo, s.rechts, *st, t);
                    self.weiter(*st);
                }
                x += s.breite;
            }
            self.y = oben + hoch;
        }
    }

    pub fn fertig(mut self, a: &Angaben<'_>) -> Result<Vec<u8>, String> {
        let anzahl = self.seiten.len();
        for (i, seite) in self.seiten.iter_mut().enumerate() {
            let rechts = format!("Seite {} von {anzahl}", i + 1);
            let schrift = &self.normal;
            let b = schrift.zeichen(&rechts).map(|(_, _, _, b)| b).sum::<i64>() * KLEIN.groesse
                / schrift.geviert;
            for (x, text) in [
                (RAND, schrift.sichtbar(&a.fuss)),
                (BREITE - RAND - b, rechts),
            ] {
                seite.push(Stueck::Text {
                    x,
                    y: HOEHE - 26_000,
                    stil: KLEIN,
                    text,
                });
            }
        }
        let klein = |n: i8| u8::try_from(n).unwrap_or(1);
        let datum = DateTime::new(u16::try_from(a.datum.year()).unwrap_or_default())
            .month(klein(a.datum.month()))
            .day(klein(a.datum.day()));
        let mut d = Document::new_with(SerializeSettings {
            configuration: ConfigurationBuilder::new()
                .with_archival_validator(Archival::A3_B)
                .finish()
                .map_err(|e| format!("{e:?}"))?,
            ..SerializeSettings::default()
        });
        d.set_metadata(
            Metadata::new()
                .title(a.titel.clone())
                .language("de-AT".into())
                // Ohne Programmversion: Gleicher Stand soll bytegleich bleiben.
                .creator("PPC Fahrtenbuch".into())
                .document_id(a.kennung.clone())
                .creation_date(datum),
        );
        if let Some((name, inhalt)) = &a.csv {
            d.embed_file(EmbeddedFile {
                path: name.clone(),
                mime_type: MimeType::new("text/csv"),
                description: Some("Dieselben Zeilen als Tabelle".into()),
                association_kind: AssociationKind::Data,
                data: inhalt.to_vec().into(),
                modification_date: Some(datum),
                compress: Some(true),
                location: None,
            })
            .ok_or("CSV doppelt eingebettet")?;
        }
        for seite in &self.seiten {
            let masse =
                PageSettings::from_wh(punkt(BREITE), punkt(HOEHE)).ok_or("Seitengröße ungültig")?;
            let mut p = d.start_page_with(masse);
            let mut f = p.surface();
            for s in seite {
                match s {
                    Stueck::Text { x, y, stil, text } => {
                        let schrift = self.schrift(*stil);
                        let zeichen: Vec<KrillaGlyph> = schrift
                            .zeichen(text)
                            .map(|(i, c, g, b)| {
                                KrillaGlyph::new(
                                    GlyphId::new(g),
                                    bruchteil(b, schrift.geviert),
                                    0.0,
                                    0.0,
                                    0.0,
                                    i..i + c.len_utf8(),
                                    None,
                                )
                            })
                            .collect();
                        f.set_stroke(None);
                        f.set_fill(Some(Fill {
                            paint: farbe(stil.farbe).into(),
                            ..Fill::default()
                        }));
                        f.draw_glyphs(
                            Point::from_xy(punkt(*x), punkt(*y)),
                            &zeichen,
                            schrift.zeichnen.clone(),
                            text,
                            punkt(stil.groesse),
                            false,
                        );
                    }
                    Stueck::Linie {
                        x,
                        bis,
                        y,
                        breite,
                        farbe: ton,
                    } => {
                        let mut w = PathBuilder::new();
                        w.move_to(punkt(*x), punkt(*y));
                        w.line_to(punkt(*bis), punkt(*y));
                        f.set_fill(None);
                        f.set_stroke(Some(Stroke {
                            paint: farbe(*ton).into(),
                            width: punkt(*breite),
                            ..Stroke::default()
                        }));
                        if let Some(w) = w.finish() {
                            f.draw_path(&w);
                        }
                    }
                }
            }
            f.finish();
            p.finish();
        }
        d.finish().map_err(|e| format!("{e:?}"))
    }
}

fn farbe((r, g, b): Farbe) -> rgb::Color {
    rgb::Color::new(r, g, b)
}

fn punkt(tausendstel: i64) -> f32 {
    bruchteil(tausendstel, 1000)
}

/// Erst an der Grenze zum PDF wird aus ganzen Zahlen ein Bruch.
#[allow(clippy::float_arithmetic, clippy::cast_precision_loss)]
fn bruchteil(a: i64, b: i64) -> f32 {
    a as f32 / b as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umbruch() {
        let s = Satz::neu().unwrap();
        let max = 60_000;
        let l = s.umbrechen(
            TEXT,
            "Montage der Schaltschränke\nDonaudampfschifffahrtsgesellschaft 🚗",
            max,
        );
        assert!(l.len() > 3);
        assert!(l.iter().all(|z| s.breite(TEXT, z) <= max), "{l:?}");
        assert_eq!(
            l.concat().replace(' ', ""),
            "MontagederSchaltschränkeDonaudampfschifffahrtsgesellschaft?"
        );
        assert!(s.umbrechen(TEXT, "", max).is_empty());
    }
}
