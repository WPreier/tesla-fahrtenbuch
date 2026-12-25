//! Ein Monat von der Sicht bis zu PDF und CSV.
#![allow(clippy::unwrap_used)]

use fb_export::{Auswahl, Buch, erzeugen};
use fb_sicht::{Kopf, Sicht};
use jiff::Timestamp;
use serde_json::{Value, json};
use uuid::Uuid;

const VIN: &str = "XP7YGTEST00000001";

struct Bau(Sicht);

impl Bau {
    fn dazu(&mut self, typ: &str, bezug: Option<Uuid>, um: &str, v: &Value) -> Uuid {
        let seq = self.0.seq + 1;
        let k = Kopf {
            seq,
            id: Uuid::from_u128(seq.into()),
            monat: "2026-11".into(),
            typ: typ.into(),
            zeit: um.parse().unwrap(),
            bezug,
            hash: format!("{seq:064x}"),
        };
        self.0.anwenden(&k, v);
        assert!(self.0.unlesbar.is_empty(), "{typ}");
        k.id
    }

    fn fahrt(&mut self, tag: u8, km: i64, m: i64, mehr: &Value) -> Uuid {
        let (von, bis) = (
            format!("2026-11-{tag:02}T07:00:00Z"),
            format!("2026-11-{tag:02}T07:42:00Z"),
        );
        let ort = json!({"lat_e6": 48_208_174, "lon_e6": 16_373_819});
        let id = self.dazu(
            "FAHRT_BEGONNEN",
            None,
            &von,
            &json!({"vin": VIN, "zeit": von, "stand": {"km_stand_m": km, "ort": ort}}),
        );
        self.dazu(
            "FAHRT_BEENDET",
            Some(id),
            &bis,
            &json!({"zeit": bis, "strecke_m": m, "stand": {"km_stand_m": km + m, "ort": ort}}),
        );
        self.dazu(
            "ZWECK_GESETZT",
            Some(id),
            &bis,
            &json!({"neu": mehr, "durch": person()}),
        );
        id
    }
}

fn person() -> Uuid {
    Uuid::from_u128(77)
}

fn monat(fahrten: u8) -> Bau {
    let mut b = Bau(Sicht::default());
    let um = "2026-11-01T00:00:00Z";
    b.dazu(
        "STAMMDATEN_GEAENDERT",
        None,
        um,
        &json!({"tabelle": "person", "schluessel": person(), "neu": {"name": "Jörg Muster"}}),
    );
    b.dazu(
        "STAMMDATEN_GEAENDERT",
        None,
        um,
        &json!({"tabelle": "fahrzeug", "schluessel": VIN,
        "neu": {"name": "Hedwig Süd", "kennzeichen": "OP 123 AB", "modell": "Model Y"}}),
    );
    b.dazu(
        "STAMMFAHRER_GESETZT",
        None,
        um,
        &json!({"vin": VIN, "person": person(), "ab": um}),
    );
    let mut km = 107_107_000;
    for i in 0..fahrten {
        let mehr = match i % 3 {
            0 => {
                json!({"kategorie": "betrieblich", "zweck": "Montage der neuen Schaltschränke und Einschulung", "kunde": "Muster GmbH", "start": "Pilgersdorf", "ziel": "Wien"})
            }
            1 => json!({"kategorie": "privat", "zweck": "Geheimnis", "ziel": "Versteck"}),
            _ => json!({"kategorie": "arbeitsweg"}),
        };
        b.fahrt(1 + i % 28, km, 10_050, &mehr);
        km += 10_050;
    }
    b
}

fn buch(b: &Bau) -> Buch {
    let jetzt: Timestamp = "2026-12-01T10:00:00Z".parse().unwrap();
    Buch::neu(&b.0, "2026-11", &Auswahl::Fahrzeug(VIN.into()), jetzt).unwrap()
}

/// T-EXP-01: Summen stimmen, Privates bleibt privat, Ausgenommenes zählt nicht.
#[test]
fn inhalt() {
    let mut b = monat(6);
    let id = b.fahrt(
        28,
        200_000_000,
        700,
        &json!({"kategorie": "betrieblich", "zweck": "=1+1;\"x\""}),
    );
    b.dazu(
        "FAHRT_IGNORIERT",
        Some(id),
        "2026-11-28T09:00:00Z",
        &json!({"grund": "Rangieren", "durch": person()}),
    );
    let buch = buch(&b);
    let s = &buch.summen;
    assert_eq!(
        (s.gesamt_m, s.betrieblich_m, s.privat_m, s.arbeitsweg_m),
        (60_300, 20_100, 20_100, 20_100)
    );
    let e = erzeugen(&buch).unwrap();
    assert_eq!(e.name, "fahrtenbuch-2026-11-hedwig-sued-vorlaeufig");
    let csv = String::from_utf8(e.csv).unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert_eq!(csv.lines().count(), 8);
    assert!(csv.contains("1;2026-11-01 08:00:00;2026-11-01 08:42:00;Hedwig Süd;OP 123 AB;Jörg Muster;Pilgersdorf;Wien;107107,000;107117,050;10,050;betrieblich;"), "{csv}");
    assert!(csv.contains(";\"'=1+1;\"\"x\"\"\";"), "{csv}");
    assert!(csv.contains("ausgenommen: Rangieren"));
    for geheim in ["Geheimnis", "Versteck"] {
        assert!(!csv.contains(geheim));
        assert!(buch.aenderungen.iter().all(|a| a.neu != geheim));
    }
    // Die Fahrt der zweiten Zeile ist privat: ohne Koordinaten.
    assert!(
        csv.lines().nth(2).unwrap().contains(";Jörg Muster;;;"),
        "{csv}"
    );
}

/// Mit `FB_EXPORT_AUS=<Ordner>` bleiben die Dateien zum Ansehen liegen.
#[test]
fn pdf_ist_bytegleich_und_mehrseitig() {
    let mut b = monat(70);
    b.dazu(
        "MONAT_ABGESCHLOSSEN",
        None,
        "2026-12-15T23:00:00Z",
        &json!({"fahrten": 70, "offen": [], "durch": "dienst"}),
    );
    let eins = erzeugen(&buch(&b)).unwrap();
    // Später Gebuchtes ändert am abgeschlossenen Monat nichts.
    b.dazu("ZUGANG_GEAENDERT", None, "2026-12-20T00:00:00Z", &json!({}));
    let zwei = erzeugen(&buch(&b)).unwrap();
    assert_eq!(eins.pdf, zwei.pdf);
    assert_eq!(eins.name, "fahrtenbuch-2026-11-hedwig-sued");
    let hat = |w: &[u8]| eins.pdf.windows(w.len()).any(|f| f == w);
    assert!(hat(b"/EmbeddedFiles") && hat(b"<pdfaid:part>3</pdfaid:part>"));
    if let Ok(o) = std::env::var("FB_EXPORT_AUS") {
        std::fs::write(format!("{o}/{}.pdf", eins.name), &eins.pdf).unwrap();
        std::fs::write(format!("{o}/{}.csv", eins.name), &eins.csv).unwrap();
        let leer = erzeugen(&buch(&monat(4))).unwrap();
        std::fs::write(format!("{o}/{}.pdf", leer.name), &leer.pdf).unwrap();
    }
}
