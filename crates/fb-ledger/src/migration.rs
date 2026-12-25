//! Migrationslauf.
//!
//! Übernommen aus PPCShop c2865aa `crates/ppc-db/src/migration.rs`.
//! Regeln (erweitern, dann aufräumen):
//! * Eine ausgelieferte Migration wird nie geändert. Der Lauf vergleicht die
//!   SHA-256 jeder Datei mit dem Protokoll und bricht bei Abweichung ab.
//! * Jede Migration hat ein Rückwärtsskript (`NNNN_name.zurueck.sql`).
//! * Jede Migration läuft in einer eigenen Transaktion mit
//!   `SET LOCAL fb.migration = 'aktiv'`; nur dann erlauben die Event-Trigger
//!   DDL auf den Schemas `journal` und `schutz`.

use fb_texte::text;
use postgres::{Client, Transaction};
use sha2::{Digest, Sha256};

/// Eine Migration mit Vorwärts- und Rückwärtsskript.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub nummer: i32,
    pub name: &'static str,
    pub vorwaerts: &'static str,
    pub zurueck: &'static str,
}

impl Migration {
    pub fn pruefsumme(&self) -> Vec<u8> {
        Sha256::digest(self.vorwaerts.as_bytes()).to_vec()
    }
}

/// Alle Migrationen in Reihenfolge.
pub const MIGRATIONEN: &[Migration] = &[
    Migration {
        nummer: 1,
        name: "journal",
        vorwaerts: include_str!("../../../migrationen/0001_journal.sql"),
        zurueck: include_str!("../../../migrationen/0001_journal.zurueck.sql"),
    },
    Migration {
        nummer: 2,
        name: "roh",
        vorwaerts: include_str!("../../../migrationen/0002_roh.sql"),
        zurueck: include_str!("../../../migrationen/0002_roh.zurueck.sql"),
    },
    Migration {
        nummer: 3,
        name: "zugang",
        vorwaerts: include_str!("../../../migrationen/0003_zugang.sql"),
        zurueck: include_str!("../../../migrationen/0003_zugang.zurueck.sql"),
    },
    Migration {
        nummer: 4,
        name: "export",
        vorwaerts: include_str!("../../../migrationen/0004_export.sql"),
        zurueck: include_str!("../../../migrationen/0004_export.zurueck.sql"),
    },
    Migration {
        nummer: 5,
        name: "fleet",
        vorwaerts: include_str!("../../../migrationen/0005_fleet.sql"),
        zurueck: include_str!("../../../migrationen/0005_fleet.zurueck.sql"),
    },
    Migration {
        nummer: 6,
        name: "ladung",
        vorwaerts: include_str!("../../../migrationen/0006_ladung.sql"),
        zurueck: include_str!("../../../migrationen/0006_ladung.zurueck.sql"),
    },
    Migration {
        nummer: 7,
        name: "person_loeschen",
        vorwaerts: include_str!("../../../migrationen/0007_person_loeschen.sql"),
        zurueck: include_str!("../../../migrationen/0007_person_loeschen.zurueck.sql"),
    },
];

/// Schlüssel der Advisory-Sperre für Migrationen ('FBMG').
const SPERRE: i64 = 0x4642_4D47;

#[derive(Debug)]
pub enum MigrationsFehler {
    Datenbank(postgres::Error),
    /// Eine angewendete Migration wurde nachträglich verändert.
    Veraendert {
        nummer: i32,
        name: String,
    },
    /// In der Datenbank ist eine Migration, die dieses Programm nicht kennt
    /// (neuere Version lief schon). Rückfall bleibt erlaubt, weil Migrationen nur
    /// erweitern; gemeldet wird es trotzdem.
    Unbekannt(i32),
    NichtsZurueckzunehmen,
}

impl std::fmt::Display for MigrationsFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Self::Datenbank(e) => match e.as_db_error() {
                Some(d) => text("ledger.db", &[("fehler", &d.message())]),
                None => text("ledger.db", &[("fehler", &e)]),
            },
            Self::Veraendert { nummer, name } => text(
                "ledger.m_veraendert",
                &[("nummer", &nummer), ("name", &name)],
            ),
            Self::Unbekannt(n) => text("ledger.m_unbekannt", &[("nummer", &n)]),
            Self::NichtsZurueckzunehmen => text("ledger.m_nichts", &[]),
        })
    }
}

impl std::error::Error for MigrationsFehler {}

impl From<postgres::Error> for MigrationsFehler {
    fn from(e: postgres::Error) -> Self {
        Self::Datenbank(e)
    }
}

/// Ergebnis eines Laufs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lauf {
    pub angewendet: Vec<i32>,
    pub schon_da: Vec<i32>,
    /// Migrationen einer neueren Programmversion (nur Hinweis, kein Fehler).
    pub neuere: Vec<i32>,
}

fn protokoll_anlegen(c: &mut Client) -> Result<(), postgres::Error> {
    c.batch_execute(
        "CREATE SCHEMA IF NOT EXISTS migration;
         CREATE TABLE IF NOT EXISTS migration.protokoll (
             nummer        integer     PRIMARY KEY,
             name          text        NOT NULL,
             sha256        bytea       NOT NULL,
             angewendet_am timestamptz NOT NULL DEFAULT now(),
             angewendet_von text       NOT NULL DEFAULT current_user
         );",
    )
}

/// Wendet alle fehlenden Migrationen an.
pub fn migrieren(c: &mut Client) -> Result<Lauf, MigrationsFehler> {
    migrieren_mit(c, MIGRATIONEN)
}

pub fn migrieren_mit(c: &mut Client, liste: &[Migration]) -> Result<Lauf, MigrationsFehler> {
    protokoll_anlegen(c)?;
    let mut lauf = Lauf::default();
    let mut tx = c.transaction()?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&SPERRE])?;
    let vorhanden: Vec<(i32, String, Vec<u8>)> = tx
        .query(
            "SELECT nummer, name, sha256 FROM migration.protokoll ORDER BY nummer",
            &[],
        )?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    for (nummer, name, summe) in &vorhanden {
        match liste.iter().find(|m| m.nummer == *nummer) {
            Some(m) if m.pruefsumme() != *summe => {
                return Err(MigrationsFehler::Veraendert {
                    nummer: *nummer,
                    name: name.clone(),
                });
            }
            Some(_) => lauf.schon_da.push(*nummer),
            None => lauf.neuere.push(*nummer),
        }
    }
    for m in liste {
        if vorhanden.iter().any(|(n, _, _)| *n == m.nummer) {
            continue;
        }
        einzeln(&mut tx, m)?;
        lauf.angewendet.push(m.nummer);
    }
    tx.commit()?;
    Ok(lauf)
}

fn einzeln(tx: &mut Transaction<'_>, m: &Migration) -> Result<(), postgres::Error> {
    let mut sp = tx.transaction()?;
    sp.batch_execute("SET LOCAL fb.migration = 'aktiv'")?;
    sp.batch_execute(m.vorwaerts)?;
    sp.execute(
        "INSERT INTO migration.protokoll (nummer, name, sha256) VALUES ($1, $2, $3)",
        &[&m.nummer, &m.name, &m.pruefsumme()],
    )?;
    sp.batch_execute("SET LOCAL fb.migration = ''")?;
    sp.commit()
}

/// Nimmt die zuletzt angewendete Migration mit ihrem Rückwärtsskript zurück.
pub fn zuruecknehmen(c: &mut Client) -> Result<i32, MigrationsFehler> {
    zuruecknehmen_mit(c, MIGRATIONEN)
}

pub fn zuruecknehmen_mit(c: &mut Client, liste: &[Migration]) -> Result<i32, MigrationsFehler> {
    protokoll_anlegen(c)?;
    let mut tx = c.transaction()?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&SPERRE])?;
    let letzte: Option<i32> = tx
        .query_opt("SELECT max(nummer) FROM migration.protokoll", &[])?
        .and_then(|r| r.get(0));
    let nummer = letzte.ok_or(MigrationsFehler::NichtsZurueckzunehmen)?;
    let m = liste
        .iter()
        .find(|m| m.nummer == nummer)
        .ok_or(MigrationsFehler::Unbekannt(nummer))?;
    tx.batch_execute("SET LOCAL fb.migration = 'aktiv'")?;
    tx.batch_execute(m.zurueck)?;
    tx.execute(
        "DELETE FROM migration.protokoll WHERE nummer = $1",
        &[&nummer],
    )?;
    tx.commit()?;
    Ok(nummer)
}
