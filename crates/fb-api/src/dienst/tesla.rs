//! Verbindung mit dem Tesla-Konto: Der Browser holt die Zustimmung, den Rest
//! macht `fb-fleet` (ADR-024). Dieser Dienst spricht nie selbst mit Tesla und
//! kann die Zugangsdaten nicht lesen.

use fb_ledger::fleet::{SCOPES, ZWECK_CODE, ZWECK_FAHRZEUGE, prozent, ruecksprung};
use fb_ledger::schluessel::{entschluesseln, verschluesseln, zufall};
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Anfrage, Antwort, Bestaetigt, FEHLT, Lauf, buchen, durch};
use crate::zugang::Person;
use crate::{Nein, b64};

/// So lange darf die Anmeldung bei Tesla dauern.
const VERSUCH_GILT: SignedDuration = SignedDuration::from_mins(15);

/// Code und Zeichen kommen über die Adresszeile zurück.
fn sauber(w: &str) -> bool {
    (1..=2048).contains(&w.len())
        && w.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~'))
}

fn pg(t: Timestamp) -> String {
    t.to_string()
}

impl Lauf<'_> {
    /// Hierher schickt Tesla den Browser. Das Sitzungscookie fehlt dabei, weil
    /// der Weg von einer fremden Seite kommt; deshalb geht es in der Oberfläche
    /// weiter. Der Teil hinter `#` erscheint in keinem Server-Protokoll.
    pub(super) fn tesla_zurueck(&self, a: &Anfrage) -> Result<Antwort, Nein> {
        let app = format!("{}/app/", self.a.partei.origins[0]);
        let gut = |n: &str| a.wert(n).filter(|w| sauber(w));
        let ziel = match (gut("code"), gut("state")) {
            (Some(c), Some(z)) => format!("{app}#tesla/{z}/{c}"),
            _ => format!("{app}#tesla"),
        };
        Ok(Antwort {
            status: 303,
            weiter: Some(ziel),
            ..json!({}).into()
        })
    }

    /// Alles hier nur für die Verwaltung.
    pub(super) fn tesla(
        &mut self,
        ich: Person,
        schreibt: bool,
        weg: &[&str],
        a: &Anfrage,
    ) -> Result<Antwort, Nein> {
        match (schreibt, weg) {
            (false, []) => self.tesla_stand(),
            (true, ["beginnen"]) => self.tesla_beginnen(ich, a),
            (true, ["abschliessen"]) => self.tesla_abschliessen(ich, a),
            (true, ["abgleichen"]) => {
                self.db.execute(
                    "INSERT INTO fleet.auftrag (art)
                     SELECT 'abgleichen' WHERE NOT EXISTS
                         (SELECT id FROM fleet.auftrag WHERE art = 'abgleichen')",
                    &[],
                )?;
                Ok(json!({}).into())
            }
            (true, ["trennen"]) => {
                let e: Bestaetigt<Value> = a.lesen()?;
                self.bestaetigt(ich, &e.nachweis)?;
                let mut tx = self.db.transaction()?;
                tx.execute("INSERT INTO fleet.auftrag (art) VALUES ('trennen')", &[])?;
                let i = json!({"person": ich.id, "was": "tesla_getrennt", "durch": durch(Some(ich.id))});
                buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
                tx.commit()?;
                Ok(json!({}).into())
            }
            _ => Err(FEHLT),
        }
    }

    fn tesla_stand(&mut self) -> Result<Antwort, Nein> {
        let z = self.db.query_one(
            "SELECT zustand, to_char(seit AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                    to_char(abgeglichen AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                    fehler, fahrzeuge, EXISTS (SELECT id FROM fleet.auftrag)
               FROM fleet.stand",
            &[],
        )?;
        let mut fahrzeuge = json!([]);
        if let Some(c) = z.get::<_, Option<Vec<u8>>>(4) {
            let schluessel = self.a.haupt.ableiten(ZWECK_FAHRZEUGE);
            let klar = entschluesseln(&schluessel, ZWECK_FAHRZEUGE.as_bytes(), &c)
                .map_err(Nein::intern)?;
            fahrzeuge = serde_json::from_slice(&klar).map_err(Nein::intern)?;
        }
        for f in fahrzeuge.as_array_mut().into_iter().flatten() {
            let bekannt = f["vin"]
                .as_str()
                .is_some_and(|v| self.sicht.fahrzeuge.contains_key(v));
            f["bekannt"] = json!(bekannt);
        }
        Ok(json!({
            "eingerichtet": self.a.tesla.is_some(),
            "zustand": z.get::<_, String>(0), "seit": z.get::<_, String>(1),
            "abgeglichen": z.get::<_, Option<String>>(2), "fehler": z.get::<_, Option<String>>(3),
            "wartet": z.get::<_, bool>(5), "fahrzeuge": fahrzeuge,
        })
        .into())
    }

    /// Gibt die Adresse bei Tesla zurück, auf der die Verwaltung zustimmt.
    fn tesla_beginnen(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        let e: Bestaetigt<Value> = a.lesen()?;
        self.bestaetigt(ich, &e.nachweis)?;
        let app = self.a.tesla.as_ref().ok_or(Nein::neu(409, "tesla_fehlt"))?;
        let zeichen = b64::encode(&zufall::<32>().map_err(Nein::intern)?);
        let mut tx = self.db.transaction()?;
        tx.execute(
            "DELETE FROM fleet.versuch WHERE person = $1 OR gueltig_bis < $2::text::timestamptz",
            &[&ich.id, &pg(self.jetzt)],
        )?;
        tx.execute(
            "INSERT INTO fleet.versuch (zeichen, person, gueltig_bis)
             VALUES ($1, $2, $3::text::timestamptz)",
            &[
                &Sha256::digest(zeichen.as_bytes()).to_vec(),
                &ich.id,
                &pg(self.jetzt + VERSUCH_GILT),
            ],
        )?;
        tx.commit()?;
        let adresse = format!(
            "{}/oauth2/v3/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}\
             &state={zeichen}&prompt=login&prompt_missing_scopes=true&require_requested_scopes=true",
            app.anmeldung,
            prozent(&app.client_id),
            prozent(&ruecksprung(&self.a.partei.origins[0])),
            prozent(SCOPES),
        );
        Ok(json!({ "adresse": adresse }).into())
    }

    /// Nur wer begonnen hat, kann abschließen, und nur einmal.
    fn tesla_abschliessen(&mut self, ich: Person, a: &Anfrage) -> Result<Antwort, Nein> {
        #[derive(Deserialize)]
        struct E {
            zeichen: String,
            code: String,
        }
        let e: E = a.lesen()?;
        if !sauber(&e.code) {
            return Err(Nein::neu(400, "form"));
        }
        let code = verschluesseln(
            &self.a.haupt.ableiten(ZWECK_CODE),
            ZWECK_CODE.as_bytes(),
            e.code.as_bytes(),
        )
        .map_err(Nein::intern)?;
        let mut tx = self.db.transaction()?;
        let n = tx.execute(
            "DELETE FROM fleet.versuch
              WHERE zeichen = $1 AND person = $2 AND gueltig_bis >= $3::text::timestamptz",
            &[
                &Sha256::digest(e.zeichen.as_bytes()).to_vec(),
                &ich.id,
                &pg(self.jetzt),
            ],
        )?;
        if n != 1 {
            return Err(Nein::neu(410, "tesla_abgelaufen"));
        }
        tx.execute(
            "INSERT INTO fleet.auftrag (art, code) VALUES ('verbinden', $1)",
            &[&code],
        )?;
        let i = json!({"person": ich.id, "was": "tesla_verbunden", "durch": durch(Some(ich.id))});
        buchen(&mut tx, self.a, self.jetzt, "ZUGANG_GEAENDERT", None, i)?;
        tx.commit()?;
        Ok(json!({}).into())
    }
}
