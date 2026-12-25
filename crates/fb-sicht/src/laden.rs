//! Liest das Journal in die Sicht.

use std::collections::BTreeSet;

use fb_ledger::Fehler;
use fb_ledger::journal;
use fb_ledger::schluessel::Hauptschluessel;
use jiff::Timestamp;
use postgres::GenericClient;

use crate::{Kopf, Sicht};

const SEITE: i64 = 500;

/// Holt nach, was seit dem letzten Mal dazugekommen ist.
pub fn nachlesen<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    mandant: &str,
    s: &mut Sicht,
) -> Result<(), Fehler> {
    let mut vernichtet = jahre_ohne_schluessel(c, mandant)?;
    loop {
        let ab = i64::try_from(s.seq).unwrap_or(i64::MAX - 1) + 1;
        let seite = journal::lesen(c, ab, SEITE)?;
        if seite.is_empty() {
            return Ok(());
        }
        for g in &seite {
            let k = &g.kopf;
            if k.mandant == mandant && k.typ == "SCHLUESSEL_VERNICHTET" && s.seq > 0 {
                // Gelöschte Jahre dürfen auch hier nicht weiterleben: neu aufbauen.
                *s = Sicht::default();
                vernichtet = jahre_ohne_schluessel(c, mandant)?;
                let letzte = k.seq;
                aufbauen(c, haupt, mandant, &vernichtet, s, letzte)?;
                continue;
            }
            eins(c, haupt, mandant, &vernichtet, s, g)?;
        }
    }
}

fn aufbauen<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    mandant: &str,
    vernichtet: &BTreeSet<String>,
    s: &mut Sicht,
    bis: u64,
) -> Result<(), Fehler> {
    while s.seq < bis {
        let ab = i64::try_from(s.seq).unwrap_or(i64::MAX - 1) + 1;
        for g in journal::lesen(c, ab, SEITE)?
            .iter()
            .filter(|g| g.kopf.seq <= bis)
        {
            eins(c, haupt, mandant, vernichtet, s, g)?;
        }
    }
    Ok(())
}

fn eins<C: GenericClient>(
    c: &mut C,
    haupt: &Hauptschluessel,
    mandant: &str,
    vernichtet: &BTreeSet<String>,
    s: &mut Sicht,
    g: &journal::Gespeichert,
) -> Result<(), Fehler> {
    let k = &g.kopf;
    if k.mandant != mandant || vernichtet.contains(k.monat.get(..4).unwrap_or_default()) {
        s.seq = k.seq;
        s.hash = hex::encode(&g.hash);
        return Ok(());
    }
    let inhalt = journal::inhalt(c, haupt, g)?;
    let kopf = Kopf {
        seq: k.seq,
        id: k.event_id,
        monat: k.monat.clone(),
        typ: k.typ.clone(),
        zeit: Timestamp::from_microsecond(k.zeit_us).unwrap_or_default(),
        bezug: k.bezug,
        hash: hex::encode(&g.hash),
    };
    s.anwenden(&kopf, &inhalt);
    Ok(())
}

fn jahre_ohne_schluessel<C: GenericClient>(
    c: &mut C,
    mandant: &str,
) -> Result<BTreeSet<String>, Fehler> {
    Ok(c.query(
        "SELECT jahr::text FROM journal.jahresschluessel WHERE mandant = $1 AND umhuellt IS NULL",
        &[&mandant],
    )?
    .iter()
    .map(|z| z.get(0))
    .collect())
}
