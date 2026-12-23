//! Erzeugt `testdaten/journal-vektoren-fb1.json` neu:
//! `cargo run -p fb-ledger --example vektoren-fb1 > testdaten/journal-vektoren-fb1.json`
//!
//! Nur nötig, wenn neue Fälle dazukommen. Die Nonces sind zufällig, die Datei
//! ist also bei jedem Lauf anders; geprüft wird sie von drei Umsetzungen
//! (fb-journal, SQL, fb-verify).

use fb_journal::fb1::{Kopf, zusatzdaten};
use fb_journal::kanon::kanonisch;
use fb_ledger::journal::{Gespeichert, zeile};
use fb_ledger::schluessel::{verschluesseln, zufall};
use serde_json::{Value, json};
use uuid::Uuid;

type Fall = (
    &'static str,
    &'static str,
    Value,
    Option<u128>,
    Vec<[u8; 32]>,
);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schluessel: [u8; 32] = zufall()?;
    let id = |n: u128| Uuid::from_u128(0x4000_8000_0000_0000_0000 + n);
    let faelle: Vec<Fall> = vec![
        (
            "2026-10",
            "FAHRT_BEGONNEN",
            json!({"vin": "TESTVIN0000000001", "km": "12345.6", "ort": "Pilgersdorf"}),
            None,
            vec![],
        ),
        (
            "2026-10",
            "FAHRT_BEENDET",
            json!({"km": "12399.1", "ort": "Straße „Ä“ 1"}),
            Some(1),
            vec![],
        ),
        (
            "2026-10",
            "BELEG_ERFASST",
            json!({"betrag_cent": "1290"}),
            None,
            vec![[0x11; 32], [0xfe; 32]],
        ),
        (
            "2026-10",
            "MONAT_ABGESCHLOSSEN",
            json!({"ereignisse": 3}),
            None,
            vec![],
        ),
        (
            "2026-11",
            "VERMERK",
            json!({"text": "Ziel war falsch"}),
            Some(2),
            vec![],
        ),
        ("2026-11", "FAHRT_BEGONNEN", json!({}), None, vec![]),
    ];
    let mut prev = [0u8; 32];
    let mut aus = Vec::new();
    for (i, (monat, typ, inhalt, bezug, belege)) in faelle.into_iter().enumerate() {
        let nr = i as u64 + 1;
        let kopf = Kopf {
            seq: nr,
            event_id: id(u128::from(nr)),
            mandant: "ppc".into(),
            monat: monat.into(),
            typ: typ.into(),
            schema: 1,
            zeit_us: 1_793_520_000_000_000 + i as i64,
            bezug: bezug.map(id),
            belege,
        };
        let klar = kanonisch(&inhalt)?;
        let aad = zusatzdaten(kopf.event_id, "ppc", monat, typ, 1, kopf.bezug)?;
        let chiffrat = verschluesseln(&schluessel, &aad, &klar)?;
        let hash = kopf.hash(&prev, &chiffrat)?;
        let mut z = zeile(&Gespeichert {
            kopf,
            chiffrat,
            prev_hash: prev.into(),
            hash: hash.into(),
        });
        z["klartext"] = String::from_utf8(klar)?.into();
        aus.push(z);
        prev = hash;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "vertrag": "fb/1",
            "hinweis": "Testschlüssel, nur für diese Datei. Hash: docs/05-datenmodell-journal.md",
            "schluessel": hex::encode(schluessel),
            "ereignisse": aus,
        }))?
    );
    Ok(())
}
