//! Ladekosten aller Fahrzeuge (docs/07) und Kilometergeld einer Person
//! (docs/12), je Monat als PDF und CSV.

use fb_sicht::Sicht;
use fb_sicht::kilometergeld::Kilometergeld;
use fb_sicht::ladung::{Ladekosten, Ladeort, Ladung};
use fb_sicht::zeit::wien;
use jiff::Timestamp;
use uuid::Uuid;

use crate::Export;
use crate::buch::{km, kurz, monatsname, ort, tag, uhr};
use crate::csv::{Tabelle, zeit};
use crate::satz::{
    Angaben, LEISE, SATZBREITE, STARK, Satz, Spalte, TEXT, TITEL, Zelle, links, rechts, zelle,
};

pub const FORMAT_LADEN: &str = "ladekosten/1";
pub const FORMAT_KILOMETERGELD: &str = "kilometergeld/1";

/// Welcher Stand des Journals in der Datei steckt.
struct Stempel {
    monat: String,
    abgeschlossen: Option<Timestamp>,
    erstellt: Timestamp,
    seq: u64,
    hash: String,
}

impl Stempel {
    fn neu(s: &Sicht, monat: &str, jetzt: Timestamp) -> Self {
        let a = s.abgeschlossen.get(monat);
        Self {
            monat: monat.into(),
            abgeschlossen: a.map(|a| a.zeit),
            erstellt: a.map_or(jetzt, |a| a.zeit),
            seq: a.map_or(s.seq, |a| a.seq),
            hash: a.map_or_else(|| s.hash.clone(), |a| a.hash.clone()),
        }
    }

    fn dateiname(&self, art: &str, wer: &str) -> String {
        let wer = kurz(wer);
        let trenner = if wer.is_empty() { "" } else { "-" };
        let ende = if self.abgeschlossen.is_some() {
            ""
        } else {
            "-vorlaeufig"
        };
        format!("{art}-{}{trenner}{wer}{ende}", self.monat)
    }

    fn status(&self) -> String {
        match self.abgeschlossen {
            Some(t) => format!("abgeschlossen am {} um {}", tag(t), uhr(t)),
            None => format!(
                "vorläufig, Stand {} {}",
                tag(self.erstellt),
                uhr(self.erstellt)
            ),
        }
    }

    fn fertig(
        &self,
        mut s: Satz,
        titel: &str,
        format: &str,
        name: String,
        csv: Vec<u8>,
    ) -> Result<Export, String> {
        s.absatz(
            LEISE,
            &format!(
                "Journal-Stand: Ereignis {}, SHA-256 {}",
                self.seq, self.hash
            ),
        );
        let pdf = s.fertig(&Angaben {
            titel: titel.into(),
            kennung: format!("{format} {name} {}", self.hash),
            datum: wien(self.erstellt).date(),
            fuss: format!("{titel} · Journal-Stand {} · {format}", self.seq),
            csv: Some((format!("{name}.csv"), &csv)),
        })?;
        Ok(Export { name, pdf, csv })
    }
}

/// Cent mit Komma und Währung.
pub fn betrag(cent: i64, waehrung: &str) -> String {
    let zeichen = if waehrung == "EUR" { "€" } else { waehrung };
    format!("{} {zeichen}", zahl(cent))
}

fn zahl(cent: i64) -> String {
    let minus = if cent < 0 { "-" } else { "" };
    format!("{minus}{}", km(cent.abs() * 10, 2))
}

fn ladeort(a: Ladeort) -> &'static str {
    match a {
        Ladeort::Supercharger => "Supercharger",
        Ladeort::Zuhause => "zu Hause",
        Ladeort::Firma => "Firma",
        Ladeort::Fremd => "fremder Anbieter",
    }
}

fn ladehinweise(l: &Ladung) -> String {
    let mut h = Vec::new();
    if l.person.is_some() {
        h.push("von Hand eingetragen".to_string());
    }
    if !l.bezahlt {
        h.push("noch nicht bezahlt".into());
    }
    if let Some(g) = &l.storniert {
        h.push(format!("zurückgenommen: {g}"));
    }
    h.join(", ")
}

const UEBERSICHT: [Spalte; 8] = [
    links("Fahrzeug", 150_000),
    links("Kennzeichen", 90_000),
    rechts("Ladungen", 60_000),
    rechts("kWh", 70_000),
    rechts("Kosten", 105_000),
    rechts("Kilometer", 88_000),
    rechts("je 100 km", 90_000),
    rechts("davon Privatfahrten", 120_000),
];
const LADUNGEN: [Spalte; 6] = [
    links("Datum und Zeit", 90_000),
    links("Art", 90_000),
    links("Ort", 250_000),
    rechts("kWh", 60_000),
    rechts("Betrag", 85_000),
    links("Hinweise", 198_000),
];

fn kosten(k: &Ladekosten) -> Zelle {
    let mut z = zelle(STARK, betrag(k.eur_cent, "EUR"));
    z.extend(k.andere.iter().map(|(w, c)| (TEXT, betrag(*c, w))));
    z
}

/// Alle Fahrzeuge, die im Monat fuhren oder luden.
pub fn ladekosten(s: &Sicht, monat: &str, jetzt: Timestamp) -> Result<Export, String> {
    let st = Stempel::neu(s, monat, jetzt);
    let alle = s.ladekosten(monat);
    let auto = |vin: &str| s.fahrzeuge.get(vin).cloned().unwrap_or_default();
    let name = |vin: &str| {
        Some(auto(vin).name)
            .filter(|n| !n.is_empty())
            .unwrap_or(vin.into())
    };

    let mut csv = Tabelle::neu(&[
        "Beginn",
        "Fahrzeug",
        "Kennzeichen",
        "Art",
        "Ort",
        "kWh",
        "Betrag",
        "Währung",
        "Hinweise",
        "Zählt",
        "Kennung",
        "Format",
    ]);
    for l in alle.iter().flat_map(|k| &k.ladungen) {
        csv.zeile(&[
            zeit(l.beginn),
            name(&l.vin),
            auto(&l.vin).kennzeichen,
            ladeort(l.art).into(),
            l.ort.clone(),
            km(l.wh, 3),
            zahl(l.cent),
            l.waehrung.clone(),
            ladehinweise(l),
            if l.storniert.is_none() { "ja" } else { "nein" }.into(),
            l.id.to_string(),
            FORMAT_LADEN.into(),
        ]);
    }

    let titel = format!("Ladekosten {}", monatsname(monat));
    let mut p = Satz::neu()?;
    p.absatz(TITEL, &titel);
    p.absatz(LEISE, &st.status());
    p.abstand(6_000);
    if alle.is_empty() {
        p.absatz(TEXT, "In diesem Monat gibt es weder Fahrten noch Ladungen.");
    } else {
        let zeilen: Vec<Vec<Zelle>> = alle
            .iter()
            .map(|k| {
                let euro = |c: Option<i64>| c.map_or("–".into(), |c| betrag(c, "EUR"));
                let gezaehlt = k.ladungen.iter().filter(|l| l.storniert.is_none()).count();
                vec![
                    zelle(STARK, name(&k.vin)),
                    zelle(TEXT, auto(&k.vin).kennzeichen),
                    zelle(TEXT, gezaehlt.to_string()),
                    zelle(TEXT, km(k.wh, 1)),
                    kosten(k),
                    zelle(TEXT, km(k.gefahren_m, 1)),
                    zelle(TEXT, euro(k.cent_je_100_km())),
                    zelle(TEXT, euro(k.privat_cent())),
                ]
            })
            .collect();
        p.tabelle(&UEBERSICHT, &zeilen);
    }
    for k in alle.iter().filter(|k| !k.ladungen.is_empty()) {
        p.kapitel(&name(&k.vin));
        let zeilen: Vec<Vec<Zelle>> = k
            .ladungen
            .iter()
            .map(|l| {
                vec![
                    zelle(TEXT, format!("{} {}", tag(l.beginn), uhr(l.beginn))),
                    zelle(TEXT, ladeort(l.art)),
                    zelle(TEXT, &l.ort),
                    zelle(TEXT, km(l.wh, 1)),
                    zelle(STARK, betrag(l.cent, &l.waehrung)),
                    zelle(TEXT, ladehinweise(l)),
                ]
            })
            .collect();
        p.tabelle(&LADUNGEN, &zeilen);
    }
    p.kapitel("Zu dieser Aufstellung");
    for t in [
        "Supercharger-Sitzungen kommen aus der Abrechnung von Tesla, alle anderen Ladungen sind von Hand eingetragen. Es fehlt, was niemand eingetragen hat.",
        "Beträge wie auf der Rechnung, also einschließlich Umsatzsteuer. Diese Aufstellung ersetzt keine Rechnung.",
        "„Davon Privatfahrten“ teilt die Kosten nach gefahrenen Kilometern auf. Andere Währungen als Euro zählen in keiner Kennzahl.",
    ] {
        p.absatz(LEISE, t);
    }
    st.fertig(
        p,
        &titel,
        FORMAT_LADEN,
        st.dateiname("ladekosten", ""),
        csv.fertig(),
    )
}

const DIENSTFAHRTEN: [Spalte; 8] = [
    rechts("Nr.", 28_000),
    links("Datum und Zeit", 82_000),
    links("Fahrzeug", 95_000),
    links("Start", 125_000),
    links("Ziel", 125_000),
    rechts("km-Stand", 64_000),
    rechts("km", 48_000),
    links("Zweck und Kunde", 206_000),
];

/// `None`, wenn die Person in diesem Monat nicht mit dem eigenen Auto fuhr.
pub fn kilometergeld(
    s: &Sicht,
    monat: &str,
    person: Uuid,
    jetzt: Timestamp,
) -> Option<Result<Export, String>> {
    let g = s.kilometergeld(monat, person)?;
    let wer = s.personen.get(&person).cloned().unwrap_or_default();
    Some(abrechnung(s, &Stempel::neu(s, monat, jetzt), &g, &wer))
}

fn abrechnung(s: &Sicht, st: &Stempel, g: &Kilometergeld<'_>, wer: &str) -> Result<Export, String> {
    let auto = |vin: &str| s.fahrzeuge.get(vin).cloned().unwrap_or_default();
    let mut csv = Tabelle::neu(&[
        "Nr",
        "Beginn",
        "Ende",
        "Fahrer",
        "Fahrzeug",
        "Kennzeichen",
        "Start",
        "Ziel",
        "Kilometerstand Beginn",
        "Kilometerstand Ende",
        "Kilometer",
        "Zweck",
        "Kunde",
        "Satz in Euro",
        "Kennung",
        "Format",
    ]);
    let mut zeilen: Vec<Vec<Zelle>> = Vec::new();
    let satz = km(g.satz_cent * 10, 2);
    for (i, f) in g.fahrten.iter().enumerate() {
        let a = auto(&f.vin);
        let (start, ziel) = (ort(&f.angaben.start, &f.von), ort(&f.angaben.ziel, &f.bis));
        let strecke = f.strecke_m.unwrap_or_default();
        let nr = (i + 1).to_string();
        let ende = f.ende.unwrap_or(f.beginn);
        let genau = |m: Option<i64>| m.map(|m| km(m, 3)).unwrap_or_default();
        csv.zeile(&[
            nr.clone(),
            zeit(f.beginn),
            zeit(ende),
            wer.into(),
            a.name.clone(),
            a.kennzeichen.clone(),
            start.clone(),
            ziel.clone(),
            genau(f.von.km_stand_m),
            genau(f.bis.km_stand_m),
            km(strecke, 3),
            f.angaben.zweck.clone(),
            f.angaben.kunde.clone(),
            satz.clone(),
            f.id.to_string(),
            FORMAT_KILOMETERGELD.into(),
        ]);
        let stand = |m: Option<i64>| (TEXT, m.map_or("–".into(), |m| km(m, 1)));
        zeilen.push(vec![
            zelle(TEXT, nr),
            vec![
                (TEXT, tag(f.beginn)),
                (TEXT, format!("{} – {}", uhr(f.beginn), uhr(ende))),
            ],
            vec![(TEXT, a.name), (LEISE, a.kennzeichen)],
            zelle(TEXT, start),
            zelle(TEXT, ziel),
            vec![stand(f.von.km_stand_m), stand(f.bis.km_stand_m)],
            zelle(STARK, km(strecke, 1)),
            vec![
                (TEXT, f.angaben.zweck.clone()),
                (LEISE, f.angaben.kunde.clone()),
            ],
        ]);
    }

    let titel = format!("Kilometergeld {}", monatsname(&st.monat));
    let mut p = Satz::neu()?;
    p.absatz(TITEL, &titel);
    p.abstand(4_000);
    let mut kopf = vec![
        ("Name", wer.to_string()),
        ("Status", st.status()),
        ("Dienstfahrten", format!("{} km", km(g.strecke_m, 1))),
    ];
    if g.frei_m < g.strecke_m {
        kopf.push(("Davon vergütet", format!("{} km", km(g.frei_m, 1))));
    }
    kopf.push(("Satz", format!("{satz} € je km")));
    kopf.push(("Kilometergeld", betrag(g.cent, "EUR")));
    for (k, w) in kopf {
        p.stelle(0, false, LEISE, k);
        p.stelle(86_000, false, STARK, &w);
        p.weiter(TEXT);
    }
    p.abstand(5_000);
    if g.frei_m < g.strecke_m {
        p.absatz(TEXT, "Mit diesem Monat sind im Kalenderjahr 30.000 km erreicht. Darüber hinaus ist Kilometergeld nicht mehr steuerfrei und hier nicht gerechnet.");
    }
    if g.offen > 0 {
        let was = if g.offen == 1 {
            "1 Fahrt mit dem eigenen Auto fehlen noch Angaben, sie zählt".to_string()
        } else {
            format!(
                "{} Fahrten mit dem eigenen Auto fehlen noch Angaben, sie zählen",
                g.offen
            )
        };
        p.absatz(TEXT, &format!("Bei {was} hier nicht mit."));
    }
    p.kapitel("Dienstfahrten mit dem eigenen Auto");
    if zeilen.is_empty() {
        p.absatz(TEXT, "In diesem Monat gibt es keine.");
    } else {
        p.tabelle(&DIENSTFAHRTEN, &zeilen);
    }
    p.kapitel("Bestätigung");
    p.abstand(24_000);
    let halb = SATZBREITE / 2 - 20_000;
    p.strich(0, halb);
    p.strich(SATZBREITE - halb, SATZBREITE);
    p.abstand(2_000);
    p.stelle(0, false, LEISE, "Datum und Unterschrift Fahrer");
    p.stelle(
        SATZBREITE - halb,
        false,
        LEISE,
        "Datum und Unterschrift Unternehmen",
    );
    p.weiter(LEISE);
    p.abstand(8_000);
    for t in [
        "Kilometergeld gibt es nur für dienstliche Fahrten mit einem Auto, dessen Kosten der Fahrer selbst trägt. Es deckt alle Kosten ab, auch Strom, Parken und Maut. Fahrten mit Fahrzeugen des Unternehmens stehen nicht hier.",
        "Gerechnet wird mit dem amtlichen Satz für Pkw und der Summe der Kilometer. Zuschläge für mitfahrende Personen sind nicht enthalten.",
    ] {
        p.absatz(LEISE, t);
    }
    let titel = format!("{titel}, {wer}");
    st.fertig(
        p,
        &titel,
        FORMAT_KILOMETERGELD,
        st.dateiname("kilometergeld", wer),
        csv.fertig(),
    )
}
