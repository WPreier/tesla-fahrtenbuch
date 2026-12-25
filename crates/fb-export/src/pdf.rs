//! Das Fahrtenbuch als PDF/A-3b mit eingebetteter CSV.

use fb_sicht::zeit::wien;

use crate::buch::{Buch, Zeile, anteil, kategorie, km, monatsname, tag, uhr};
use crate::satz::{
    Angaben, LEISE, SATZBREITE, STARK, Satz, Spalte, TEXT, TITEL, Zelle, links, rechts, zelle,
};

const FAHRTEN: [Spalte; 10] = [
    rechts("Nr.", 26_000),
    links("Datum und Zeit", 72_000),
    links("Fahrer", 88_000),
    links("Start", 112_000),
    links("Ziel", 112_000),
    rechts("km-Stand", 56_000),
    rechts("km", 42_000),
    links("Art", 56_000),
    links("Zweck und Kunde", 126_000),
    links("Hinweise", 83_000),
];

const AENDERUNGEN: [Spalte; 6] = [
    rechts("Fahrt", 36_000),
    links("Zeitpunkt", 84_000),
    links("Durch", 110_000),
    links("Angabe", 76_000),
    links("Vorher", 233_000),
    links("Nachher", 234_000),
];

fn fahrt(z: &Zeile) -> Vec<Zelle> {
    let ende = if tag(z.beginn) == tag(z.ende) {
        uhr(z.ende)
    } else {
        format!("{} {}", tag(z.ende), uhr(z.ende))
    };
    let stand = |m: Option<i64>| m.map_or("–".into(), |m| km(m, 1));
    vec![
        zelle(TEXT, z.nr.to_string()),
        vec![
            (TEXT, tag(z.beginn)),
            (TEXT, format!("{} – {ende}", uhr(z.beginn))),
        ],
        vec![(TEXT, z.fahrer.clone()), (LEISE, z.fahrzeug.clone())],
        zelle(TEXT, &z.start),
        zelle(TEXT, &z.ziel),
        vec![(TEXT, stand(z.km_beginn_m)), (TEXT, stand(z.km_ende_m))],
        zelle(STARK, km(z.strecke_m, 1)),
        zelle(TEXT, kategorie(z.kategorie)),
        vec![(TEXT, z.zweck.clone()), (LEISE, z.kunde.clone())],
        zelle(TEXT, z.hinweise.join(", ")),
    ]
}

fn kopf(s: &mut Satz, b: &Buch, titel: &str) {
    s.absatz(TITEL, titel);
    s.abstand(4_000);
    let oben = s.hoehe();
    let status = match b.abgeschlossen {
        Some(t) => format!("abgeschlossen am {} um {}", tag(t), uhr(t)),
        None => format!("vorläufig, Stand {} {}", tag(b.erstellt), uhr(b.erstellt)),
    };
    for (name, wert) in b.kopf.iter().chain([&("Status".into(), status)]) {
        s.stelle(0, false, LEISE, name);
        s.stelle(86_000, false, STARK, wert);
        s.weiter(TEXT);
    }
    let links_unten = s.hoehe();

    // Rechts daneben die Summen.
    s.zurueck_auf(oben);
    let x = &b.summen;
    let mut summen = vec![
        ("Betrieblich", x.betrieblich_m),
        ("Privat", x.privat_m),
        ("Arbeitsweg", x.arbeitsweg_m),
    ];
    if x.offen_m > 0 {
        summen.push(("Art der Fahrt offen", x.offen_m));
    }
    summen.push(("Gesamt", x.gesamt_m));
    for (name, m) in summen {
        let stil = if name == "Gesamt" {
            s.abstand(1_000);
            s.strich(SATZBREITE - 210_000, SATZBREITE);
            STARK
        } else {
            TEXT
        };
        s.stelle(SATZBREITE - 210_000, false, stil, name);
        s.stelle(SATZBREITE - 60_000, true, stil, &format!("{} km", km(m, 1)));
        s.stelle(SATZBREITE, true, stil, &anteil(m, x.gesamt_m));
        s.weiter(stil);
    }
    s.zurueck_auf(s.hoehe().max(links_unten) + 6_000);

    if b.abgeschlossen.is_none() {
        s.absatz(
            TEXT,
            "Der Monat ist noch nicht abgeschlossen. Angaben können sich noch ändern.",
        );
    }
    if b.laufend > 0 {
        s.absatz(TEXT, "Eine laufende Fahrt fehlt in dieser Aufstellung.");
    }
    if b.offen > 0 {
        let wo = if b.offen == 1 {
            "Bei 1 Fahrt".into()
        } else {
            format!("Bei {} Fahrten", b.offen)
        };
        let ende = if b.abgeschlossen.is_some() {
            "; sie waren beim Abschluss offen"
        } else {
            ""
        };
        s.absatz(TEXT, &format!("{wo} fehlen Angaben{ende}."));
    }
}

pub fn setzen(b: &Buch, csv: &[u8]) -> Result<Vec<u8>, String> {
    let wer = b.kopf.first().map(|(_, w)| w.as_str()).unwrap_or_default();
    let titel = format!("Fahrtenbuch {}", monatsname(&b.monat));
    let mut s = Satz::neu()?;
    kopf(&mut s, b, &titel);

    let zeilen = |zaehlt: bool| -> Vec<Vec<Zelle>> {
        let l = b.zeilen.iter().filter(|z| z.zaehlt == zaehlt);
        l.map(fahrt).collect()
    };
    s.kapitel("Fahrten");
    let gezaehlt = zeilen(true);
    if gezaehlt.is_empty() {
        s.absatz(TEXT, "In diesem Monat gibt es keine Fahrten.");
    } else {
        s.tabelle(&FAHRTEN, &gezaehlt);
    }
    let ausgenommen = zeilen(false);
    if !ausgenommen.is_empty() {
        s.kapitel("Ausgenommene Fahrten");
        s.absatz(
            TEXT,
            "Diese Fahrten sind aufgezeichnet, zählen aber nicht in den Summen.",
        );
        s.abstand(4_000);
        s.tabelle(&FAHRTEN, &ausgenommen);
    }
    if !b.aenderungen.is_empty() {
        s.kapitel("Änderungen nach der Aufzeichnung");
        s.absatz(
            TEXT,
            "Angaben, die zum ersten Mal eingetragen wurden, sind hier nicht angeführt.",
        );
        s.abstand(4_000);
        let voll = |w: &str| if w.is_empty() { "–" } else { w }.to_string();
        let l: Vec<Vec<Zelle>> = b
            .aenderungen
            .iter()
            .map(|a| {
                let zeit = format!("{} {}", tag(a.zeit), uhr(a.zeit));
                [
                    a.nr.to_string(),
                    zeit,
                    voll(&a.person),
                    a.feld.clone(),
                    voll(&a.alt),
                    voll(&a.neu),
                ]
                .map(|t| zelle(TEXT, t))
                .to_vec()
            })
            .collect();
        s.tabelle(&AENDERUNGEN, &l);
    }

    s.kapitel("Zu dieser Aufstellung");
    for t in [
        "Zeiten nach österreichischer Ortszeit. Zeiten, Kilometerstände und Koordinaten meldet das Fahrzeug, sie lassen sich nicht ändern. Fahrten mit dem Hinweis „von Hand eingetragen“ stammen nicht vom Fahrzeug.",
        "Kilometer sind auf eine Stelle gerundet, die Summen aus Metern gerechnet.",
        "Privatfahrten stehen hier ohne Ort und Zweck. Was dazu aufgezeichnet ist, bleibt im Journal gespeichert.",
        "Dieselben Fahrten sind als CSV-Datei in dieses PDF eingebettet.",
    ] {
        s.absatz(LEISE, t);
    }
    s.absatz(
        LEISE,
        &format!(
            "Journal-Stand: Ereignis {}, SHA-256 {}",
            b.stand_seq, b.stand_hash
        ),
    );

    s.fertig(&Angaben {
        titel: format!("{titel}, {wer}"),
        kennung: format!("{} {} {}", crate::FORMAT, b.dateiname(), b.stand_hash),
        datum: wien(b.erstellt).date(),
        fuss: format!(
            "{titel} · {wer} · Journal-Stand {} · {}",
            b.stand_seq,
            crate::FORMAT
        ),
        csv: Some((format!("{}.csv", b.dateiname()), csv)),
    })
}
