//! Tests gegen eine echte PostgreSQL-Datenbank.
//!
//! `FB_TEST_DATABASE_URL` zeigt auf einen Superuser eines Wegwerf-Clusters,
//! z. B. `host=/tmp/pg user=postgres`. Jeder Test legt eine eigene Datenbank
//! an. Ohne die Variable werden die Tests übersprungen, in der CI (`CI`
//! gesetzt) scheitern sie dann.

#![allow(clippy::unwrap_used)]

use fb_ledger::journal::{self, Antrag, Gebucht};
use fb_ledger::migration;
use fb_ledger::schluessel::{Hauptschluessel, zufall};
use fb_ledger::{Fehler, schluessel};
use postgres::{Client, Config, NoTls};
use serde_json::{Value, json};
use uuid::Uuid;

struct Umgebung {
    cfg: Config,
    db: String,
    admin: Client,
    haupt: Hauptschluessel,
}

impl Umgebung {
    /// Neue, migrierte Datenbank; `None`, wenn kein Cluster angegeben ist.
    fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("FB_TEST_DATABASE_URL") else {
            assert!(
                std::env::var("CI").is_err(),
                "FB_TEST_DATABASE_URL fehlt in der CI"
            );
            eprintln!("übersprungen: FB_TEST_DATABASE_URL ist nicht gesetzt");
            return None;
        };
        let mut cfg: Config = url.parse().unwrap();
        let db = format!("fb_test_{}", Uuid::new_v4().simple());
        cfg.connect(NoTls)
            .unwrap()
            .batch_execute(&format!("CREATE DATABASE {db}"))
            .unwrap();
        cfg.dbname(&db);
        let mut admin = cfg.connect(NoTls).unwrap();
        assert_eq!(
            migration::migrieren(&mut admin).unwrap().angewendet,
            [1, 2, 3, 4, 5, 6, 7]
        );
        let haupt = Hauptschluessel::neu(zufall().unwrap()).unwrap();
        Some(Self {
            cfg,
            db,
            admin,
            haupt,
        })
    }

    /// Verbindung mit den Rechten einer Dienst-Rolle.
    fn als(&self, rolle: &str) -> Client {
        let mut c = self.cfg.connect(NoTls).unwrap();
        c.batch_execute(&format!("SET SESSION AUTHORIZATION {rolle}"))
            .unwrap();
        c
    }

    fn buchen(&self, c: &mut Client, a: &Antrag) -> Result<Gebucht, Fehler> {
        journal::buchen(c, &self.haupt, a)
    }

    fn pruefen(&self, c: &mut Client) -> Result<fb_verify::Bericht, fb_verify::Befund> {
        let mut aus = Vec::new();
        journal::export_jsonl(c, 1, &mut aus).unwrap();
        let text = String::from_utf8(aus).unwrap();
        assert!(text.is_empty() || fb_verify::fb1::erkannt(&text));
        fb_verify::fb1::pruefen(&fb_verify::fb1::jsonl_lesen(&text).unwrap())
    }
}

impl Drop for Umgebung {
    fn drop(&mut self) {
        // Verbindungen dieses Tests dürfen noch offen sein.
        let mut cfg = self.cfg.clone();
        cfg.dbname("postgres");
        if let Ok(mut c) = cfg.connect(NoTls) {
            let _ = c.batch_execute(&format!("DROP DATABASE {} WITH (FORCE)", self.db));
        }
    }
}

fn antrag(monat: &str, typ: &str, inhalt: Value) -> Antrag {
    Antrag {
        event_id: Uuid::new_v4(),
        mandant: "ppc".into(),
        monat: monat.into(),
        typ: typ.into(),
        schema: 1,
        inhalt,
        bezug: None,
        belege: Vec::new(),
    }
}

fn mit_bezug(monat: &str, typ: &str, bezug: Uuid) -> Antrag {
    Antrag {
        bezug: Some(bezug),
        ..antrag(monat, typ, json!({"text": "x"}))
    }
}

/// Meldung der Datenbank, sonst Text des Fehlers.
fn meldung<T: std::fmt::Debug>(r: Result<T, Fehler>) -> String {
    r.unwrap_err().to_string()
}

fn sql_fehler(c: &mut Client, sql: &str) -> String {
    let e = c.batch_execute(sql).expect_err(sql);
    e.as_db_error()
        .map_or_else(|| e.to_string(), |d| d.message().to_string())
}

#[test]
fn buchen_lesen_pruefen() {
    let Some(u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    let inhalt = json!({"vin": "TESTVIN0000000001", "km": "12345.6", "ort": "Straße „Ä“ 1"});
    let mut a = antrag("2026-10", "FAHRT_BEGONNEN", inhalt.clone());
    a.belege = vec!["11".repeat(32), "fe".repeat(32)];
    let g = u.buchen(&mut c, &a).unwrap();
    assert!((g.seq, g.neu) == (1, true));
    let ende = mit_bezug("2026-10", "FAHRT_BEENDET", a.event_id);
    assert_eq!(u.buchen(&mut c, &ende).unwrap().seq, 2);

    let e = journal::lesen(&mut c, 1, 10).unwrap();
    assert_eq!(journal::inhalt(&mut c, &u.haupt, &e[0]).unwrap(), inhalt);
    // In der Datenbank steht kein Klartext.
    assert!(!e[0].chiffrat.windows(7).any(|w| w == b"TESTVIN"));
    // Rust rechnet denselben Hash wie SQL, fb-verify ebenfalls.
    assert_eq!(
        e[0].kopf.hash(&[0; 32], &e[0].chiffrat).unwrap().to_vec(),
        e[0].hash
    );
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 2);

    // Falscher Hauptschlüssel wird erkannt, bevor etwas entschlüsselt wird.
    let fremd = Hauptschluessel::neu(zufall().unwrap()).unwrap();
    assert!(meldung(journal::inhalt(&mut c, &fremd, &e[0])).contains("falscher Hauptschlüssel"));
}

#[test]
fn wiederholung_bucht_nicht_doppelt() {
    let Some(u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    let a = antrag("2026-10", "FAHRT_BEGONNEN", json!({"km": "1", "z": "2"}));
    let g = u.buchen(&mut c, &a).unwrap();
    let w = u.buchen(&mut c, &a).unwrap();
    assert!(!w.neu && w.seq == g.seq && w.hash == g.hash);
    let mut anders = a.clone();
    anders.inhalt = json!({"km": "2", "z": "2"});
    assert!(matches!(
        u.buchen(&mut c, &anders),
        Err(Fehler::AndererInhalt(_))
    ));
    let mut anders = a.clone();
    anders.monat = "2026-09".into();
    assert!(meldung(u.buchen(&mut c, &anders)).contains("anderem Inhalt"));
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 1);
}

#[test]
fn gleichzeitige_schreiber_ergeben_eine_kette() {
    let Some(u) = Umgebung::neu() else { return };
    let haupt = &u.haupt;
    std::thread::scope(|s| {
        for _ in 0..4 {
            let mut c = u.als("fb_ledger");
            s.spawn(move || {
                for i in 0..25 {
                    // Alle legen denselben Jahresschlüssel gleichzeitig an.
                    let a = antrag("2026-10", "FAHRT_BEGONNEN", json!({"i": i}));
                    journal::buchen(&mut c, haupt, &a).unwrap();
                }
            });
        }
    });
    let mut c = u.als("fb_verify");
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 100);
    let mut c = u.als("fb_ledger");
    for e in journal::lesen(&mut c, 1, 1000).unwrap() {
        journal::inhalt(&mut c, &u.haupt, &e).unwrap();
    }
}

/// T-JOU-01: auch der Superuser kann das Journal nicht ändern.
#[test]
fn journal_ist_unveraenderlich() {
    let Some(mut u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    u.buchen(&mut c, &antrag("2026-10", "FAHRT_BEGONNEN", json!({})))
        .unwrap();
    for sql in [
        "UPDATE journal.ereignis SET monat = '2026-09'",
        "DELETE FROM journal.ereignis",
        "UPDATE journal.typ SET schema_max = 9",
        "DELETE FROM journal.jahresschluessel",
        "UPDATE journal.jahresschluessel SET jahr = 2025",
        "UPDATE journal.jahresschluessel SET umhuellt = NULL, vernichtet_am = now(), vernichtet_durch = gen_random_uuid()",
        "TRUNCATE journal.ereignis CASCADE",
        "TRUNCATE journal.jahresschluessel CASCADE",
    ] {
        let f = sql_fehler(&mut u.admin, sql);
        assert!(
            f.contains("unveränderlich") || f.contains("Aufbewahrungsfrist"),
            "{sql}: {f}"
        );
    }
    for sql in [
        "ALTER TABLE journal.ereignis DISABLE TRIGGER ALL",
        "DROP TRIGGER kein_update ON journal.ereignis",
        "DROP TABLE journal.ereignis CASCADE",
        "DROP SCHEMA journal CASCADE",
        "CREATE TABLE journal.neu (x int)",
        "ALTER SCHEMA journal RENAME TO alt",
    ] {
        let f = sql_fehler(&mut u.admin, sql);
        assert!(f.contains("protokollierter Migration"), "{sql}: {f}");
    }
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 1);
}

#[test]
fn rollen_duerfen_nur_das_noetige() {
    let Some(u) = Umgebung::neu() else { return };
    let mut ledger = u.als("fb_ledger");
    let mut a = antrag("2026-10", "FAHRT_BEGONNEN", json!({}));
    u.buchen(&mut ledger, &a).unwrap();
    // Selbst der Schreiber kommt nur über journal.buchen() ins Journal.
    let direkt = "INSERT INTO journal.ereignis (seq, event_id, mandant, monat, typ, schema, zeit, belege, chiffrat, prev_hash, hash)
         SELECT 2, gen_random_uuid(), mandant, monat, typ, schema, zeit, belege, chiffrat, hash, hash FROM journal.ereignis";
    assert!(sql_fehler(&mut ledger, direkt).contains("permission denied"));
    for rolle in ["fb_core", "fb_verify"] {
        let mut c = u.als(rolle);
        assert_eq!(journal::lesen(&mut c, 1, 10).unwrap().len(), 1);
        a.event_id = Uuid::new_v4();
        assert!(meldung(u.buchen(&mut c, &a)).contains("permission denied"));
    }
    // Das Prüfprogramm sieht keine Schlüssel.
    let f = sql_fehler(
        &mut u.als("fb_verify"),
        "SELECT * FROM journal.jahresschluessel",
    );
    assert!(f.contains("permission denied"));
}

#[test]
fn ungueltige_antraege() {
    let Some(u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    let ok = antrag("2026-10", "FAHRT_BEGONNEN", json!({}));
    type Aenderung = fn(&mut Antrag);
    let faelle: [(Aenderung, &str); 8] = [
        (|a| a.typ = "GIBTSNICHT".into(), "unbekannter Ereignistyp"),
        (|a| a.schema = 2, "nicht zulässig"),
        (|a| a.monat = "2026-13".into(), "monat"),
        (
            |a| a.mandant = "PPC \"x\"".into(),
            "violates check constraint",
        ),
        (|a| a.inhalt = json!({"km": 1.5}), "Gleitkommazahl"),
        (|a| a.belege = vec!["11".into()], "32 Bytes"),
        (|a| a.typ = "FAHRT_BEENDET".into(), "braucht den Verweis"),
        (|a| a.bezug = Some(Uuid::nil()), "gibt es nicht"),
    ];
    for (aendern, erwartet) in faelle {
        let mut a = ok.clone();
        aendern(&mut a);
        let f = meldung(u.buchen(&mut c, &a));
        assert!(f.contains(erwartet), "{erwartet}: {f}");
    }
    // Bezug über Mandanten hinweg.
    u.buchen(&mut c, &ok).unwrap();
    let mut fremd = mit_bezug("2026-10", "FAHRT_BEENDET", ok.event_id);
    fremd.mandant = "andere".into();
    assert!(meldung(u.buchen(&mut c, &fremd)).contains("gibt es nicht"));
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 1);
}

/// T-ABSCHLUSS-01
#[test]
fn abgeschlossener_monat_ist_fest() {
    let Some(u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    let fahrt = antrag("2026-10", "FAHRT_BEGONNEN", json!({}));
    u.buchen(&mut c, &fahrt).unwrap();
    u.buchen(&mut c, &antrag("2026-10", "MONAT_ABGESCHLOSSEN", json!({})))
        .unwrap();
    for a in [
        antrag("2026-10", "FAHRT_HINZUGEFUEGT", json!({})),
        antrag("2026-10", "MONAT_ABGESCHLOSSEN", json!({})),
        mit_bezug("2026-10", "KORREKTUR", fahrt.event_id),
        mit_bezug("2026-11", "KORREKTUR", fahrt.event_id),
    ] {
        assert!(meldung(u.buchen(&mut c, &a)).contains("abgeschlossen"));
    }
    u.buchen(&mut c, &mit_bezug("2026-11", "VERMERK", fahrt.event_id))
        .unwrap();
    // Ein anderer Mandant ist nicht betroffen, ein laufender Monat nicht abschließbar.
    let mut andere = antrag("2026-10", "FAHRT_BEGONNEN", json!({}));
    andere.mandant = "andere".into();
    u.buchen(&mut c, &andere).unwrap();
    let f = meldung(u.buchen(&mut c, &antrag("2999-01", "MONAT_ABGESCHLOSSEN", json!({}))));
    assert!(f.contains("noch nicht zu Ende"));
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 4);
}

/// T-JOU-03: Schlüssel vernichtet, Kette prüfbar, Inhalt weg.
#[test]
fn jahresschluessel_vernichten() {
    let Some(mut u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    u.buchen(
        &mut c,
        &antrag("2015-05", "FAHRT_BEGONNEN", json!({"ort": "weg"})),
    )
    .unwrap();
    u.buchen(
        &mut c,
        &antrag("2026-10", "FAHRT_BEGONNEN", json!({"ort": "da"})),
    )
    .unwrap();

    // Frist läuft: abgelehnt, und auch das Ereignis dazu entsteht nicht.
    let f = meldung(journal::schluessel_vernichten(
        &mut c, &u.haupt, "ppc", 2026, "2027-01", "Test",
    ));
    assert!(f.contains("Aufbewahrungsfrist"), "{f}");
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 2);
    // Ohne Ereignis geht es auch nach der Frist nicht.
    let f = sql_fehler(
        &mut u.admin,
        "SELECT journal.jahresschluessel_vernichten('ppc', 2015, gen_random_uuid())",
    );
    assert!(f.contains("ohne Ereignis"), "{f}");

    journal::schluessel_vernichten(&mut c, &u.haupt, "ppc", 2015, "2026-11", "Frist").unwrap();
    let e = journal::lesen(&mut c, 1, 10).unwrap();
    assert!(meldung(journal::inhalt(&mut c, &u.haupt, &e[0])).contains("vernichtet"));
    assert_eq!(
        journal::inhalt(&mut c, &u.haupt, &e[1]).unwrap()["ort"],
        "da"
    );
    assert_eq!(
        journal::inhalt(&mut c, &u.haupt, &e[2]).unwrap()["jahr"],
        2015
    );
    assert_eq!(u.pruefen(&mut c).unwrap().anzahl, 3);
    // Es entsteht auch kein neuer Schlüssel für das vernichtete Jahr.
    let spaet = antrag("2015-06", "FAHRT_BEGONNEN", json!({}));
    assert!(meldung(u.buchen(&mut c, &spaet)).contains("vernichtet"));
}

/// Wer als Superuser den Schutz entfernt, fällt beim Prüfen auf.
#[test]
fn manipulation_am_schutz_vorbei_faellt_auf() {
    let Some(mut u) = Umgebung::neu() else { return };
    let mut c = u.als("fb_ledger");
    for _ in 0..3 {
        u.buchen(&mut c, &antrag("2026-10", "FAHRT_BEGONNEN", json!({})))
            .unwrap();
    }
    u.admin
        .batch_execute(
            "SET session_replication_role = replica;
             UPDATE journal.ereignis SET monat = '2026-09' WHERE seq = 2;",
        )
        .unwrap();
    assert_eq!(u.pruefen(&mut c).unwrap_err().seq, 2);
}

/// Die Vektoren bestehen auch in SQL und mit der Entschlüsselung.
#[test]
fn vektoren_in_sql() {
    let Some(mut u) = Umgebung::neu() else { return };
    let d: Value =
        serde_json::from_str(include_str!("../../../testdaten/journal-vektoren-fb1.json")).unwrap();
    let t = |e: &Value, f: &str| e[f].as_str().unwrap().to_string();
    let h = |e: &Value, f: &str| hex::decode(t(e, f)).unwrap();
    for e in d["ereignisse"].as_array().unwrap() {
        let belege: Vec<Vec<u8>> = e["belege"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| hex::decode(b.as_str().unwrap()).unwrap())
            .collect();
        let bezug: Option<Uuid> = e["bezug"].as_str().map(|b| b.parse().unwrap());
        let hash: Vec<u8> = u
            .admin
            .query_one(
                "SELECT journal.hash_fb1($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                &[
                    &e["seq"].as_i64().unwrap(),
                    &t(e, "event_id").parse::<Uuid>().unwrap(),
                    &t(e, "mandant"),
                    &t(e, "monat"),
                    &t(e, "typ"),
                    &1i16,
                    &e["zeit_us"].as_i64().unwrap(),
                    &bezug,
                    &belege,
                    &h(e, "chiffrat"),
                    &h(e, "prev_hash"),
                ],
            )
            .unwrap()
            .get(0);
        assert_eq!(hash, h(e, "hash"), "seq {}", e["seq"]);
    }
}

#[test]
fn migration_vor_und_zurueck() {
    let Some(mut u) = Umgebung::neu() else { return };
    let l = migration::migrieren(&mut u.admin).unwrap();
    assert!(l.angewendet.is_empty() && l.schon_da == [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 7);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 6);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 5);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 4);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 3);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 2);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 1);
    assert_eq!(
        migration::migrieren(&mut u.admin).unwrap().angewendet,
        [1, 2, 3, 4, 5, 6, 7]
    );

    // Mit Ereignissen wird nie zurückgebaut.
    let mut c = u.als("fb_ledger");
    u.buchen(&mut c, &antrag("2026-10", "FAHRT_BEGONNEN", json!({})))
        .unwrap();
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 7);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 6);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 5);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 4);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 3);
    assert_eq!(migration::zuruecknehmen(&mut u.admin).unwrap(), 2);
    let f = migration::zuruecknehmen(&mut u.admin)
        .unwrap_err()
        .to_string();
    assert!(f.contains("verweigert"), "{f}");

    let veraendert = [migration::Migration {
        vorwaerts: "SELECT 1",
        ..migration::MIGRATIONEN[0]
    }];
    assert!(matches!(
        migration::migrieren_mit(&mut u.admin, &veraendert),
        Err(migration::MigrationsFehler::Veraendert { nummer: 1, .. })
    ));
}

/// Entschlüsselung der Vektoren, ohne Datenbank.
#[test]
fn vektoren_entschluesseln() {
    let d: Value =
        serde_json::from_str(include_str!("../../../testdaten/journal-vektoren-fb1.json")).unwrap();
    let s: [u8; 32] = hex::decode(d["schluessel"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    for e in d["ereignisse"].as_array().unwrap() {
        let t = |f: &str| e[f].as_str().unwrap();
        let aad = fb_journal::fb1::zusatzdaten(
            t("event_id").parse().unwrap(),
            t("mandant"),
            t("monat"),
            t("typ"),
            1,
            e["bezug"].as_str().map(|b| b.parse().unwrap()),
        )
        .unwrap();
        let klar =
            schluessel::entschluesseln(&s, &aad, &hex::decode(t("chiffrat")).unwrap()).unwrap();
        assert_eq!(&**klar, t("klartext").as_bytes());
    }
}
