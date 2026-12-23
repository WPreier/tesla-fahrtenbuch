//! Buchen, Lesen und Export des Journals `fb/1`.

use fb_journal::fb1::{self, Kopf};
use fb_journal::kanon::kanonisch;
use fb_texte::text;
use postgres::GenericClient;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Fehler;
use crate::schluessel::{
    Hauptschluessel, entschluesseln, jahresschluessel, jahresschluessel_oder_neu, verschluesseln,
};

/// Ein Buchungsantrag.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Antrag {
    /// Antrags-UUID; dieselbe UUID ein zweites Mal erzeugt kein zweites Ereignis.
    pub event_id: Uuid,
    pub mandant: String,
    /// Fachlicher Monat `JJJJ-MM`.
    pub monat: String,
    pub typ: String,
    #[serde(default = "eins")]
    pub schema: u16,
    /// Fachlicher Inhalt; wird verschlüsselt. Hierher gehören alle Angaben zu
    /// Person, Fahrzeug, Ort und Zeit der Fahrt.
    pub inhalt: Value,
    #[serde(default)]
    pub bezug: Option<Uuid>,
    /// SHA-256 der Belege als Hex.
    #[serde(default)]
    pub belege: Vec<String>,
}

fn eins() -> u16 {
    1
}

/// Antwort auf eine Buchung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gebucht {
    pub seq: i64,
    pub hash: Vec<u8>,
    /// `false`, wenn der Antrag schon gebucht war (Wiederholung).
    pub neu: bool,
}

/// Ein gespeichertes Ereignis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gespeichert {
    pub kopf: Kopf,
    pub chiffrat: Vec<u8>,
    pub prev_hash: Vec<u8>,
    pub hash: Vec<u8>,
}

/// Bucht ein Ereignis in der laufenden Transaktion des Aufrufers.
pub fn buchen<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    a: &Antrag,
) -> Result<Gebucht, Fehler> {
    let form = |feld: &str| Fehler::Schluessel(text("ledger.form", &[("feld", &feld)]));
    let jahr = fb1::jahr(&a.monat).ok_or_else(|| form("monat"))?;
    let schema = i16::try_from(a.schema).map_err(|_| form("schema"))?;
    let belege = a
        .belege
        .iter()
        .map(|b| hex::decode(b).map_err(|_| form("belege")))
        .collect::<Result<Vec<_>, _>>()?;
    let klar = kanonisch(&a.inhalt)?;
    let aad = fb1::zusatzdaten(a.event_id, &a.mandant, &a.monat, &a.typ, a.schema, a.bezug)?;
    let schluessel = jahresschluessel_oder_neu(c, haupt, &a.mandant, jahr)?;
    let chiffrat = verschluesseln(&schluessel, &aad, &klar).map_err(Fehler::Schluessel)?;

    let r = c.query_one(
        "SELECT ergebnis_seq, ergebnis_hash, neu, vorhandenes_chiffrat
           FROM journal.buchen($1, $2, $3, $4, $5, $6, $7, $8)",
        &[
            &a.event_id,
            &a.mandant,
            &a.monat,
            &a.typ,
            &schema,
            &chiffrat,
            &a.bezug,
            &belege,
        ],
    )?;
    let vorhanden: Option<Vec<u8>> = r.get(3);
    if let Some(v) = vorhanden {
        let alt = entschluesseln(&schluessel, &aad, &v).map_err(Fehler::Schluessel)?;
        if *alt != klar {
            return Err(Fehler::AndererInhalt(a.event_id));
        }
    }
    Ok(Gebucht {
        seq: r.get(0),
        hash: r.get(1),
        neu: r.get(2),
    })
}

/// Liest höchstens `anzahl` Ereignisse ab `ab_seq` in Reihenfolge.
pub fn lesen<C: GenericClient>(
    c: &mut C,
    ab_seq: i64,
    anzahl: i64,
) -> Result<Vec<Gespeichert>, Fehler> {
    let zeilen = c.query(
        "SELECT seq, event_id, mandant, monat, typ, schema,
                (extract(epoch FROM zeit) * 1000000)::bigint, bezug, belege,
                chiffrat, prev_hash, hash
           FROM journal.ereignis WHERE seq >= $1 ORDER BY seq LIMIT $2",
        &[&ab_seq, &anzahl],
    )?;
    Ok(zeilen
        .iter()
        .map(|r| {
            let belege: Vec<Vec<u8>> = r.get(8);
            Gespeichert {
                kopf: Kopf {
                    seq: u64::try_from(r.get::<_, i64>(0)).unwrap_or(0),
                    event_id: r.get(1),
                    mandant: r.get(2),
                    monat: r.get(3),
                    typ: r.get(4),
                    schema: u16::try_from(r.get::<_, i16>(5)).unwrap_or(0),
                    zeit_us: r.get(6),
                    bezug: r.get(7),
                    // Falsche Längen werden zu Nullen; die Kettenprüfung meldet den Bruch.
                    belege: belege
                        .iter()
                        .map(|b| b.as_slice().try_into().unwrap_or([0; 32]))
                        .collect(),
                },
                chiffrat: r.get(9),
                prev_hash: r.get(10),
                hash: r.get(11),
            }
        })
        .collect())
}

/// Entschlüsselt den Inhalt eines Ereignisses.
pub fn inhalt<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    g: &Gespeichert,
) -> Result<Value, Fehler> {
    let k = &g.kopf;
    let jahr = fb1::jahr(&k.monat)
        .ok_or_else(|| Fehler::Schluessel(text("ledger.form", &[("feld", &"monat")])))?;
    let schluessel = jahresschluessel(c, haupt, &k.mandant, jahr)?;
    let aad = fb1::zusatzdaten(k.event_id, &k.mandant, &k.monat, &k.typ, k.schema, k.bezug)?;
    let klar = entschluesseln(&schluessel, &aad, &g.chiffrat).map_err(Fehler::Schluessel)?;
    serde_json::from_slice(&klar)
        .map_err(|e| Fehler::Schluessel(text("ledger.inhalt", &[("fehler", &e)])))
}

/// Schreibt das Journal ab `ab_seq` als JSON Lines für `fb-verify kette`.
///
/// Der Export enthält nur Chiffrate und ist ohne Schlüssel prüfbar.
pub fn export_jsonl<C: GenericClient, W: std::io::Write>(
    c: &mut C,
    ab_seq: i64,
    aus: &mut W,
) -> Result<u64, Fehler> {
    const SEITE: i64 = 1000;
    let mut n = 0u64;
    let mut ab = ab_seq;
    loop {
        let seite = lesen(c, ab, SEITE)?;
        let Some(letztes) = seite.last() else {
            return Ok(n);
        };
        ab = i64::try_from(letztes.kopf.seq).unwrap_or(i64::MAX - 1) + 1;
        for g in &seite {
            writeln!(aus, "{}", zeile(g)).map_err(Fehler::Ausgabe)?;
            n += 1;
        }
    }
}

/// Eine Zeile des Exports.
pub fn zeile(g: &Gespeichert) -> Value {
    let k = &g.kopf;
    json!({
        "v": fb1::VERTRAG,
        "seq": k.seq,
        "event_id": k.event_id.to_string(),
        "mandant": k.mandant,
        "monat": k.monat,
        "typ": k.typ,
        "schema": k.schema,
        "zeit_us": k.zeit_us,
        "bezug": k.bezug.map(|b| b.to_string()),
        "belege": k.belege.iter().map(hex::encode).collect::<Vec<_>>(),
        "chiffrat": hex::encode(&g.chiffrat),
        "prev_hash": hex::encode(&g.prev_hash),
        "hash": hex::encode(&g.hash),
    })
}

/// Vernichtet einen Jahresschlüssel und bucht das zugehörige Ereignis.
///
/// Danach ist der Inhalt aller Ereignisse dieses Jahres nicht mehr lesbar, die
/// Kette bleibt prüfbar. Die Datenbank verweigert das vor Ablauf der Frist.
/// `monat` ist der offene Monat, in dem das Ereignis steht.
pub fn schluessel_vernichten(
    c: &mut postgres::Client,
    haupt: &Hauptschluessel,
    mandant: &str,
    jahr: i32,
    monat: &str,
    grund: &str,
) -> Result<Gebucht, Fehler> {
    if fb1::jahr(monat) == Some(jahr) {
        return Err(Fehler::Schluessel(text(
            "ledger.form",
            &[("feld", &"monat")],
        )));
    }
    let antrag = Antrag {
        event_id: Uuid::new_v4(),
        mandant: mandant.into(),
        monat: monat.into(),
        typ: "SCHLUESSEL_VERNICHTET".into(),
        schema: 1,
        inhalt: json!({"jahr": jahr, "grund": grund}),
        bezug: None,
        belege: Vec::new(),
    };
    let mut tx = c.transaction()?;
    let g = buchen(&mut tx, haupt, &antrag)?;
    tx.execute(
        "SELECT journal.jahresschluessel_vernichten($1, $2, $3)",
        &[&mandant, &jahr, &antrag.event_id],
    )?;
    tx.commit()?;
    Ok(g)
}
