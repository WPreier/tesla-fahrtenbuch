//! Eine Nachricht, eine Transaktion.
//!
//! Rohsignal, Zustand der Erkennung und Journal-Buchungen werden gemeinsam
//! gespeichert oder gar nicht. Nach jedem Fehler wird die Verbindung verworfen
//! und der Zustand neu aus der Datenbank gelesen; auch wenn unklar ist, ob ein
//! `COMMIT` noch ankam, stimmt danach beides wieder überein.

use std::collections::BTreeSet;

use fb_fahrt::buchung::Buchung;
use fb_fahrt::erkennung::Aufnahme;
use fb_fahrt::flotte::{Ergebnis, Flotte};
use fb_fahrt::telemetrie;
use fb_ledger::journal::{self, Antrag};
use fb_ledger::schluessel::{Hauptschluessel, Schluessel, entschluesseln, verschluesseln};
use fb_ledger::{Fehler, verbindung};
use fb_texte::text;
use hmac::{Hmac, Mac};
use jiff::Timestamp;
use postgres::{Client, Transaction};
use sha2::Sha256;

/// Nur ein `fb-ingest` je Datenbank ('FBIN').
const SPERRE: i64 = 0x4642_494E;

/// Etwas, das jemand wissen muss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hinweis {
    Fremd,
    Unlesbar,
    Zukunft,
    KmStand,
    Zurueckgestellt { id: String, grund: String },
}

/// Feste Angaben des Dienstes.
pub struct Speicher {
    adresse: String,
    mandant: String,
    vins: BTreeSet<String>,
    haupt: Hauptschluessel,
    inhalt: Schluessel,
    abdruck: Schluessel,
}

impl std::fmt::Debug for Speicher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Speicher({} Fahrzeuge)", self.vins.len())
    }
}

/// Offene Verbindung mit dem Zustand, der zu ihr gehört.
pub struct Sitzung {
    db: Client,
    flotte: Flotte,
}

impl std::fmt::Debug for Sitzung {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sitzung")
    }
}

fn db(e: postgres::Error) -> String {
    Fehler::from(e).to_string()
}

impl Speicher {
    pub fn neu(
        adresse: String,
        mandant: String,
        vins: BTreeSet<String>,
        haupt: Hauptschluessel,
    ) -> Self {
        Self {
            inhalt: haupt.ableiten("roh.inhalt"),
            abdruck: haupt.ableiten("roh.abdruck"),
            adresse,
            mandant,
            vins,
            haupt,
        }
    }

    pub fn fahrzeuge(&self) -> usize {
        self.vins.len()
    }

    /// Verbindet, prüft den Hauptschlüssel und liest den Zustand.
    pub fn oeffnen(&self) -> Result<Sitzung, String> {
        let mut c = verbindung::verbinden(&self.adresse)?;
        let frei: bool = c
            .query_one("SELECT pg_try_advisory_lock($1)", &[&SPERRE])
            .map_err(db)?
            .get(0);
        if !frei {
            return Err(text("ingest.zweiter", &[]));
        }
        let ist = self.haupt.kennung();
        let falsch = c
            .query_opt(
                "SELECT 1 FROM journal.jahresschluessel
                  WHERE hauptschluessel <> $1 AND umhuellt IS NOT NULL LIMIT 1",
                &[&ist],
            )
            .map_err(db)?;
        if falsch.is_some() {
            return Err(text("ingest.haupt", &[("ist", &ist)]));
        }
        c.execute("SELECT roh.wartung()", &[]).map_err(db)?;
        let zeile = c
            .query_opt("SELECT chiffrat FROM roh.zustand", &[])
            .map_err(db)?;
        let mut flotte = match zeile {
            None => Flotte::neu([]),
            Some(z) => {
                let kaputt = |e: &dyn std::fmt::Display| text("ingest.zustand", &[("fehler", e)]);
                let klar = entschluesseln(&self.inhalt, b"roh.zustand", z.get(0))
                    .map_err(|e| kaputt(&e))?;
                serde_json::from_slice(&klar).map_err(|e| kaputt(&e))?
            }
        };
        for v in &self.vins {
            flotte.aufnehmen(v);
        }
        Ok(Sitzung { db: c, flotte })
    }

    /// Nimmt eine Nachricht auf. Bei `Ok` ist sie dauerhaft gespeichert, war
    /// schon da oder kam von einem fremden Fahrzeug und ist verworfen.
    pub fn nachricht(
        &self,
        s: &mut Sitzung,
        jetzt: Timestamp,
        vin: &str,
        protobuf: &[u8],
    ) -> Result<Vec<Hinweis>, String> {
        // Von fremden Fahrzeugen wird nichts gespeichert.
        if !self.vins.contains(vin) {
            return Ok(vec![Hinweis::Fremd]);
        }
        let mut m =
            <Hmac<Sha256> as Mac>::new_from_slice(&*self.abdruck).map_err(|e| e.to_string())?;
        m.update(vin.as_bytes());
        m.update(&telemetrie::ohne_wiederholung(protobuf));
        let abdruck = m.finalize().into_bytes().to_vec();

        let mut tx = s.db.transaction().map_err(db)?;
        let bekannt = tx
            .query_opt(
                "SELECT 1 FROM roh.signal WHERE abdruck = $1 LIMIT 1",
                &[&abdruck],
            )
            .map_err(db)?;
        if bekannt.is_some() {
            return Ok(Vec::new());
        }

        let mut flotte = s.flotte.clone();
        let mut buchungen = Vec::new();
        let mut hinweise = Vec::new();
        let gleiche_vin = telemetrie::lesen(protobuf).is_none_or(|m| m.vin == vin);
        let ergebnis = if gleiche_vin {
            flotte.nachricht(jetzt, protobuf, &mut buchungen)
        } else {
            // Der Server setzt beide aus dem Zertifikat ein; Abweichung = Fälschung.
            Ergebnis::FremdeVin(vin.into())
        };
        let wort = match ergebnis {
            Ergebnis::Aufgenommen(Aufnahme::Verarbeitet) => "verarbeitet",
            Ergebnis::Aufgenommen(Aufnahme::Doppelt) => "doppelt",
            Ergebnis::Aufgenommen(Aufnahme::Verspaetet) => "verspaetet",
            Ergebnis::Aufgenommen(Aufnahme::KmStandUnmoeglich) => {
                hinweise.push(Hinweis::KmStand);
                "km_stand_unmoeglich"
            }
            Ergebnis::Unlesbar => {
                hinweise.push(Hinweis::Unlesbar);
                "unlesbar"
            }
            Ergebnis::Zukunft => {
                hinweise.push(Hinweis::Zukunft);
                "zukunft"
            }
            Ergebnis::FremdeVin(_) => return Ok(vec![Hinweis::Fremd]),
        };
        let chiffrat = verschluesseln(&self.inhalt, &aad("roh.signal", &abdruck), protobuf)?;
        tx.execute(
            "INSERT INTO roh.signal (abdruck, ergebnis, chiffrat) VALUES ($1, $2, $3)",
            &[&abdruck, &wort, &chiffrat],
        )
        .map_err(db)?;
        self.abschliessen(tx, &s.flotte, &flotte, &buchungen, &mut hinweise)?;
        s.flotte = flotte;
        Ok(hinweise)
    }

    /// Schließt geparkte Fahrten ab, von denen nichts mehr kommt.
    pub fn uhr(&self, s: &mut Sitzung, jetzt: Timestamp) -> Result<Vec<Hinweis>, String> {
        let mut flotte = s.flotte.clone();
        let mut buchungen = Vec::new();
        flotte.uhr(jetzt, &mut buchungen);
        let mut hinweise = Vec::new();
        let mut tx = s.db.transaction().map_err(db)?;
        // Erkennt auch ohne Fahrt eine abgerissene Verbindung.
        tx.execute("SELECT 1", &[]).map_err(db)?;
        self.abschliessen(tx, &s.flotte, &flotte, &buchungen, &mut hinweise)?;
        s.flotte = flotte;
        Ok(hinweise)
    }

    /// Partitionen anlegen und Rohsignale nach 90 Tagen löschen.
    pub fn wartung(&self, s: &mut Sitzung) -> Result<i32, String> {
        Ok(s.db
            .query_one("SELECT roh.wartung()", &[])
            .map_err(db)?
            .get(0))
    }

    /// Zahl der zurückgestellten Buchungen.
    pub fn offen(&self, s: &mut Sitzung) -> Result<i64, String> {
        Ok(s.db
            .query_one("SELECT count(*) FROM roh.zurueckgestellt", &[])
            .map_err(db)?
            .get(0))
    }

    fn abschliessen(
        &self,
        mut tx: Transaction<'_>,
        alt: &Flotte,
        neu: &Flotte,
        buchungen: &[Buchung],
        hinweise: &mut Vec<Hinweis>,
    ) -> Result<(), String> {
        for b in buchungen {
            if let Some(grund) = self.buchen(&mut tx, b)? {
                hinweise.push(Hinweis::Zurueckgestellt {
                    id: b.event_id.to_string(),
                    grund,
                });
            }
        }
        if neu != alt {
            let klar = serde_json::to_vec(neu).map_err(|e| e.to_string())?;
            let chiffrat = verschluesseln(&self.inhalt, b"roh.zustand", &klar)?;
            tx.execute(
                "INSERT INTO roh.zustand (chiffrat) VALUES ($1)
                 ON CONFLICT (einzig) DO UPDATE
                    SET chiffrat = EXCLUDED.chiffrat, stand = clock_timestamp()",
                &[&chiffrat],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)
    }

    /// Bucht ins Journal. Lehnt es aus fachlichen Gründen ab, wird die Buchung
    /// zurückgestellt und der Grund zurückgegeben: Ein erneuter Versuch hätte
    /// dasselbe Ergebnis und würde alle folgenden Nachrichten aufhalten.
    fn buchen(&self, tx: &mut Transaction<'_>, b: &Buchung) -> Result<Option<String>, String> {
        let antrag = Antrag {
            event_id: b.event_id,
            mandant: self.mandant.clone(),
            monat: b.monat.clone(),
            typ: b.typ.into(),
            schema: 1,
            inhalt: b.inhalt.clone(),
            bezug: b.bezug,
            belege: Vec::new(),
        };
        let mut punkt = tx.transaction().map_err(db)?;
        let grund = match journal::buchen(&mut punkt, &self.haupt, &antrag) {
            Ok(_) => {
                punkt.commit().map_err(db)?;
                return Ok(None);
            }
            Err(e) if fachlich(&e) => e.to_string(),
            Err(e) => return Err(e.to_string()),
        };
        punkt.rollback().map_err(db)?;
        let klar = serde_json::json!({
            "monat": b.monat, "typ": b.typ, "inhalt": b.inhalt,
            "bezug": b.bezug.map(|x| x.to_string()),
        });
        let chiffrat = verschluesseln(
            &self.inhalt,
            &aad("roh.zurueckgestellt", b.event_id.as_bytes()),
            klar.to_string().as_bytes(),
        )?;
        tx.execute(
            "INSERT INTO roh.zurueckgestellt (event_id, grund, chiffrat) VALUES ($1, $2, $3)
             ON CONFLICT (event_id) DO NOTHING",
            &[&b.event_id, &grund, &chiffrat],
        )
        .map_err(db)?;
        Ok(Some(grund))
    }
}

fn aad(zweck: &str, kennung: &[u8]) -> Vec<u8> {
    [zweck.as_bytes(), b"\0", kennung].concat()
}

/// Liegt es am Inhalt (SQLSTATE-Klasse 23, falscher Schlüssel, andere Daten)
/// und nicht an der Datenbank?
fn fachlich(e: &Fehler) -> bool {
    match e {
        Fehler::Datenbank(d) => d.code().is_some_and(|c| c.code().starts_with("23")),
        Fehler::Ausgabe(_) => false,
        Fehler::Inhalt(_) | Fehler::Schluessel(_) | Fehler::AndererInhalt(_) => true,
    }
}
