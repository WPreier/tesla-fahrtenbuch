//! Sitzungen, Passkeys, PIN und Einladungen (docs/09).

use std::collections::BTreeMap;

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use fb_ledger::schluessel::{Hauptschluessel, Schluessel, zufall};
use hmac::{Hmac, Mac};
use jiff::{SignedDuration, Timestamp};
use postgres::GenericClient;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::webauthn::{self, Partei, Registriert};
use crate::{Nein, b64};

pub const LEERLAUF: SignedDuration = SignedDuration::from_hours(12);
pub const SITZUNG_MAX: SignedDuration = SignedDuration::from_hours(7 * 24);
pub const EINLADUNG: SignedDuration = SignedDuration::from_hours(24);
const CHALLENGE: SignedDuration = SignedDuration::from_mins(5);
const PIN_VERSUCHE: i32 = 5;
const PIN_SPERRE: SignedDuration = SignedDuration::from_mins(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rolle {
    Fahrer,
    Verwaltung,
}

impl Rolle {
    pub fn wort(self) -> &'static str {
        match self {
            Self::Fahrer => "fahrer",
            Self::Verwaltung => "verwaltung",
        }
    }

    fn aus(w: &str) -> Self {
        if w == "verwaltung" {
            Self::Verwaltung
        } else {
            Self::Fahrer
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    pub id: Uuid,
    pub rolle: Rolle,
    pub aktiv: bool,
    pub hat_pin: bool,
    pub passkeys: i64,
}

fn zeit(t: Timestamp) -> String {
    t.to_string()
}

pub fn person<C: GenericClient>(c: &mut C, id: Uuid) -> Result<Option<Person>, Nein> {
    Ok(personen_wo(c, Some(id))?.pop())
}

pub fn personen<C: GenericClient>(c: &mut C) -> Result<Vec<Person>, Nein> {
    personen_wo(c, None)
}

fn personen_wo<C: GenericClient>(c: &mut C, id: Option<Uuid>) -> Result<Vec<Person>, Nein> {
    Ok(c.query(
        "SELECT p.id, p.rolle, p.aktiv, p.pin IS NOT NULL,
                (SELECT count(*) FROM zugang.passkey k WHERE k.person = p.id)
           FROM zugang.person p WHERE $1::uuid IS NULL OR p.id = $1 ORDER BY p.angelegt",
        &[&id],
    )?
    .iter()
    .map(|z| Person {
        id: z.get(0),
        rolle: Rolle::aus(z.get(1)),
        aktiv: z.get(2),
        hat_pin: z.get(3),
        passkeys: z.get(4),
    })
    .collect())
}

fn abdruck(zeichen: &str) -> Vec<u8> {
    Sha256::digest(zeichen.as_bytes()).to_vec()
}

fn neues_zeichen() -> Result<String, Nein> {
    Ok(b64::encode(&zufall::<32>().map_err(Nein::intern)?))
}

/// Legt eine Sitzung an und gibt das Zeichen für das Cookie zurück.
pub fn sitzung_anlegen<C: GenericClient>(
    c: &mut C,
    person: Uuid,
    jetzt: Timestamp,
) -> Result<String, Nein> {
    let z = neues_zeichen()?;
    c.execute(
        "INSERT INTO zugang.sitzung (zeichen, person, begonnen, zuletzt)
         VALUES ($1, $2, $3::text::timestamptz, $3::text::timestamptz)",
        &[&abdruck(&z), &person, &zeit(jetzt)],
    )?;
    Ok(z)
}

/// Person einer gültigen Sitzung; verlängert sie.
pub fn sitzung<C: GenericClient>(
    c: &mut C,
    zeichen: &str,
    jetzt: Timestamp,
) -> Result<Option<Person>, Nein> {
    let z = c.query_opt(
        "UPDATE zugang.sitzung s SET zuletzt = $2::text::timestamptz
           FROM zugang.person p
          WHERE s.zeichen = $1 AND p.id = s.person AND p.aktiv
            AND s.zuletzt > $3::text::timestamptz AND s.begonnen > $4::text::timestamptz
          RETURNING s.person",
        &[
            &abdruck(zeichen),
            &zeit(jetzt),
            &zeit(jetzt - LEERLAUF),
            &zeit(jetzt - SITZUNG_MAX),
        ],
    )?;
    match z {
        Some(z) => person(c, z.get(0)),
        None => Ok(None),
    }
}

pub fn sitzung_beenden<C: GenericClient>(
    c: &mut C,
    zeichen: &str,
    alle: Option<Uuid>,
) -> Result<(), Nein> {
    c.execute(
        "DELETE FROM zugang.sitzung WHERE zeichen = $1 OR person = $2",
        &[&abdruck(zeichen), &alle],
    )?;
    Ok(())
}

/// Neue Einladung; frühere derselben Person verfallen.
pub fn einladen<C: GenericClient>(
    c: &mut C,
    person: Uuid,
    jetzt: Timestamp,
) -> Result<String, Nein> {
    let z = neues_zeichen()?;
    c.execute("DELETE FROM zugang.einladung WHERE person = $1", &[&person])?;
    c.execute(
        "INSERT INTO zugang.einladung (zeichen, person, gueltig_bis)
         VALUES ($1, $2, $3::text::timestamptz)",
        &[&abdruck(&z), &person, &zeit(jetzt + EINLADUNG)],
    )?;
    Ok(z)
}

pub fn eingeladen<C: GenericClient>(
    c: &mut C,
    zeichen: &str,
    jetzt: Timestamp,
) -> Result<Uuid, Nein> {
    c.query_opt(
        "SELECT e.person FROM zugang.einladung e JOIN zugang.person p ON p.id = e.person
          WHERE e.zeichen = $1 AND e.gueltig_bis > $2::text::timestamptz AND p.aktiv",
        &[&abdruck(zeichen), &zeit(jetzt)],
    )?
    .map(|z| z.get(0))
    .ok_or(Nein::neu(410, "einladung_ungueltig"))
}

/// Offene Einladungen mit Person und Ablauf.
pub fn einladungen<C: GenericClient>(
    c: &mut C,
    jetzt: Timestamp,
) -> Result<Vec<(Uuid, Timestamp)>, Nein> {
    Ok(c.query(
        "SELECT person, (extract(epoch FROM gueltig_bis))::bigint FROM zugang.einladung
          WHERE gueltig_bis > $1::text::timestamptz ORDER BY gueltig_bis",
        &[&zeit(jetzt)],
    )?
    .iter()
    .map(|z| {
        (
            z.get(0),
            Timestamp::from_second(z.get(1)).unwrap_or_default(),
        )
    })
    .collect())
}

pub fn einladung_verbrauchen<C: GenericClient>(c: &mut C, zeichen: &str) -> Result<(), Nein> {
    let n = c.execute(
        "DELETE FROM zugang.einladung WHERE zeichen = $1",
        &[&abdruck(zeichen)],
    )?;
    if n == 1 {
        Ok(())
    } else {
        Err(Nein::neu(410, "einladung_ungueltig"))
    }
}

/// Sechs Ziffern, die nicht jeder zuerst probiert.
pub fn pin_gut(pin: &str) -> bool {
    let z = pin.as_bytes();
    let schritt = |d: i16| z.windows(2).all(|w| i16::from(w[1]) - i16::from(w[0]) == d);
    z.len() == 6
        && z.iter().all(u8::is_ascii_digit)
        && ![0, 1, -1].into_iter().any(schritt)
        && z[..3] != z[3..]
        && !(z[0..2] == z[2..4] && z[2..4] == z[4..6])
}

pub fn pin_setzen<C: GenericClient>(c: &mut C, person: Uuid, pin: &str) -> Result<(), Nein> {
    if !pin_gut(pin) {
        return Err(Nein::neu(400, "pin_schwach"));
    }
    let salz =
        SaltString::encode_b64(&zufall::<16>().map_err(Nein::intern)?).map_err(Nein::intern)?;
    let hash = Argon2::default()
        .hash_password(pin.as_bytes(), &salz)
        .map_err(Nein::intern)?
        .to_string();
    c.execute(
        "UPDATE zugang.person SET pin = $2, pin_fehler = 0, pin_gesperrt = NULL WHERE id = $1",
        &[&person, &hash],
    )?;
    Ok(())
}

/// Prüft die PIN. Der Fehlversuch ist gespeichert, bevor die Antwort hinausgeht.
pub fn pin_pruefen<C: GenericClient>(
    c: &mut C,
    person: Uuid,
    pin: &str,
    jetzt: Timestamp,
) -> Result<(), Nein> {
    let z = c.query_one(
        "SELECT pin, coalesce(pin_gesperrt > $2::text::timestamptz, false), pin_fehler
           FROM zugang.person WHERE id = $1",
        &[&person, &zeit(jetzt)],
    )?;
    let Some(hash) = z.get::<_, Option<String>>(0) else {
        return Err(Nein::neu(409, "pin_fehlt"));
    };
    if z.get(1) {
        return Err(Nein::neu(429, "pin_gesperrt"));
    }
    let hash = PasswordHash::new(&hash).map_err(Nein::intern)?;
    let gut = Argon2::default()
        .verify_password(pin.as_bytes(), &hash)
        .is_ok();
    let fehler: i32 = if gut { 0 } else { z.get::<_, i32>(2) + 1 };
    let sperren = fehler >= PIN_VERSUCHE;
    c.execute(
        "UPDATE zugang.person SET pin_fehler = $2, pin_gesperrt = $3::text::timestamptz
          WHERE id = $1",
        &[
            &person,
            &(if sperren { 0 } else { fehler }),
            &sperren.then(|| zeit(jetzt + PIN_SPERRE)),
        ],
    )?;
    match (gut, sperren) {
        (true, _) => Ok(()),
        (false, true) => Err(Nein::neu(429, "pin_gesperrt")),
        (false, false) => Err(Nein::neu(403, "pin_falsch")),
    }
}

/// Antwort des Browsers beim Anlegen eines Passkeys (base64url).
#[derive(Debug, Deserialize)]
pub struct NeuerPasskey {
    pub client_data: String,
    pub attestation: String,
}

/// Antwort des Browsers bei einer Anmeldung oder Bestätigung (base64url).
#[derive(Debug, Deserialize)]
pub struct Nachweis {
    pub kennung: String,
    pub client_data: String,
    pub auth_data: String,
    pub signatur: String,
}

fn bytes(t: &str) -> Result<Vec<u8>, Nein> {
    b64::decode(t).ok_or(Nein::neu(400, "form"))
}

/// Schlüssel des Dienstes und verbrauchte Aufgaben.
pub struct Zeichner {
    schluessel: Schluessel,
    /// Aufgaben gelten einmal; hier stehen die verbrauchten, bis sie ablaufen.
    verbraucht: BTreeMap<Vec<u8>, Timestamp>,
}

impl std::fmt::Debug for Zeichner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Zeichner")
    }
}

impl Zeichner {
    pub fn neu(haupt: &Hauptschluessel) -> Self {
        Self {
            schluessel: haupt.ableiten("api.zeichen"),
            verbraucht: BTreeMap::new(),
        }
    }

    fn mac(&self, zweck: &str, teile: &[u8]) -> [u8; 32] {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(&*self.schluessel)
            .unwrap_or_else(|_| unreachable!("HMAC nimmt jede Schlüssellänge"));
        m.update(zweck.as_bytes());
        m.update(b"\0");
        m.update(teile);
        m.finalize().into_bytes().into()
    }

    /// Kennung eines Fahrzeugs in Adressen und auf dem NFC-Aufkleber. Aus ihr
    /// lässt sich die VIN nicht berechnen und keine andere erraten.
    pub fn fahrzeug(&self, vin: &str) -> String {
        hex::encode(&self.mac("fahrzeug", vin.as_bytes())[..16])
    }

    /// Zeichen gegen untergeschobene Anfragen (CSRF), je Sitzung eines.
    pub fn sitzung(&self, zeichen: &str) -> String {
        b64::encode(&self.mac("csrf", zeichen.as_bytes()))
    }

    /// Aufgabe für den Passkey. Sie trägt Zeit und Prüfwert selbst: Unangemeldete
    /// können damit keinen Speicher füllen.
    pub fn aufgabe(&self, zweck: &str, jetzt: Timestamp) -> Result<String, Nein> {
        let mut a = jetzt.as_second().to_be_bytes().to_vec();
        a.extend(zufall::<16>().map_err(Nein::intern)?);
        let m = self.mac(&format!("aufgabe:{zweck}"), &a);
        a.extend(m);
        Ok(b64::encode(&a))
    }

    /// Liest die Aufgabe aus der Antwort des Browsers und prüft sie.
    fn einloesen(
        &mut self,
        zweck: &str,
        client_data: &[u8],
        jetzt: Timestamp,
    ) -> Result<Vec<u8>, Nein> {
        #[derive(Deserialize)]
        struct Teil {
            challenge: String,
        }
        let nein = || Nein::neu(401, "anmeldung_abgelehnt");
        let t: Teil = serde_json::from_slice(client_data).map_err(|_| nein())?;
        let a = b64::decode(&t.challenge).ok_or_else(nein)?;
        let (teil, pruefwert) = a.split_at_checked(24).ok_or_else(nein)?;
        let soll = self.mac(&format!("aufgabe:{zweck}"), teil);
        let gleich = pruefwert.len() == soll.len()
            && pruefwert.iter().zip(soll).fold(0, |x, (a, b)| x | (a ^ b)) == 0;
        let seit = teil
            .first_chunk::<8>()
            .and_then(|s| Timestamp::from_second(i64::from_be_bytes(*s)).ok());
        self.verbraucht.retain(|_, bis| *bis > jetzt);
        let frisch = seit.is_some_and(|s| s + CHALLENGE > jetzt);
        if !gleich || !frisch || self.verbraucht.contains_key(&a) {
            return Err(nein());
        }
        Ok(a)
    }

    fn merken(&mut self, aufgabe: Vec<u8>, jetzt: Timestamp) {
        self.verbraucht.insert(aufgabe, jetzt + CHALLENGE);
    }

    /// Prüft einen neuen Passkey und speichert ihn.
    pub fn registrieren<C: GenericClient>(
        &mut self,
        c: &mut C,
        p: &Partei,
        zweck: &str,
        person: Uuid,
        n: &NeuerPasskey,
        jetzt: Timestamp,
    ) -> Result<(), Nein> {
        let cd = bytes(&n.client_data)?;
        let aufgabe = self.einloesen(zweck, &cd, jetzt)?;
        let Registriert {
            schluessel,
            zaehler,
            hardware,
            ..
        } = webauthn::registrierung_pruefen(&cd, &bytes(&n.attestation)?, &aufgabe, p)
            .map_err(abgelehnt)?;
        let neu = c.execute(
            "INSERT INTO zugang.passkey (kennung, person, cose, zaehler, hardware)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
            &[
                &schluessel.credential_id,
                &person,
                &schluessel.cose,
                &i64::from(zaehler),
                &hardware,
            ],
        )?;
        if neu == 0 {
            return Err(Nein::neu(409, "passkey_vorhanden"));
        }
        self.merken(aufgabe, jetzt);
        Ok(())
    }

    /// Prüft Anmeldung oder Bestätigung und sagt, wessen Passkey es war.
    pub fn nachweisen<C: GenericClient>(
        &mut self,
        c: &mut C,
        p: &Partei,
        zweck: &str,
        n: &Nachweis,
        jetzt: Timestamp,
    ) -> Result<Uuid, Nein> {
        let cd = bytes(&n.client_data)?;
        let aufgabe = self.einloesen(zweck, &cd, jetzt)?;
        let kennung = bytes(&n.kennung)?;
        let z = c
            .query_opt(
                "SELECT k.person, k.cose, k.zaehler FROM zugang.passkey k
                   JOIN zugang.person p ON p.id = k.person
                  WHERE k.kennung = $1 AND p.aktiv",
                &[&kennung],
            )?
            .ok_or(Nein::neu(401, "anmeldung_abgelehnt"))?;
        let cose: Vec<u8> = z.get(1);
        let a = webauthn::assertion_pruefen(
            &cd,
            &bytes(&n.auth_data)?,
            &bytes(&n.signatur)?,
            &aufgabe,
            &cose,
            z.get(2),
            p,
        )
        .map_err(abgelehnt)?;
        c.execute(
            "UPDATE zugang.passkey SET zaehler = $2, benutzt = $3::text::timestamptz
              WHERE kennung = $1",
            &[&kennung, &i64::from(a.zaehler), &zeit(jetzt)],
        )?;
        self.merken(aufgabe, jetzt);
        Ok(z.get(0))
    }
}

fn abgelehnt(e: webauthn::Abgelehnt) -> Nein {
    Nein {
        status: 401,
        grund: "anmeldung_abgelehnt",
        intern: Some(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schwache_pins() {
        for p in [
            "111111", "123456", "987654", "123123", "121212", "12345", "1234567", "12a456", "",
        ] {
            assert!(!pin_gut(p), "{p}");
        }
        assert!(pin_gut("480217") && pin_gut("112233"));
    }

    #[test]
    fn aufgaben_gelten_einmal_und_kurz() {
        let haupt = Hauptschluessel::neu(zufall().unwrap()).unwrap();
        let mut z = Zeichner::neu(&haupt);
        let t: Timestamp = "2026-12-25T12:00:00Z".parse().unwrap();
        let a = z.aufgabe("anmelden", t).unwrap();
        let cd = format!("{{\"challenge\":\"{a}\"}}");
        let cd = cd.as_bytes();
        assert!(z.einloesen("bestaetigen", cd, t).is_err(), "anderer Zweck");
        assert!(z.einloesen("anmelden", cd, t + CHALLENGE).is_err(), "alt");
        let b = z.einloesen("anmelden", cd, t).unwrap();
        z.merken(b, t);
        assert!(z.einloesen("anmelden", cd, t).is_err(), "zweimal");
        assert!(
            z.einloesen("anmelden", b"{\"challenge\":\"AAAA\"}", t)
                .is_err()
        );
    }
}
