//! Speicher in PostgreSQL: Mandanten, Einträge des Logs, Checkpoints, verbrauchte Nonces.
//!
//! Einträge und Checkpoints sind unveränderlich: Ein Trigger lehnt `UPDATE` und `DELETE` ab.
//! Die Tabellen legt `seal-api` beim Start selbst an (`CREATE … IF NOT EXISTS`).

use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use tokio_postgres::NoTls;
use uuid::Uuid;

/// Fehler aus der Datenbank, als Text für Log und Antwort.
pub type Ergebnis<T> = Result<T, String>;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS mandanten (
    id          uuid PRIMARY KEY,
    name        text NOT NULL UNIQUE,
    schluessel  bytea NOT NULL,
    aktiv       boolean NOT NULL DEFAULT true,
    angelegt    timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS eintraege (
    jahr      integer NOT NULL,
    idx       bigint NOT NULL CHECK (idx >= 0),
    mandant   uuid NOT NULL REFERENCES mandanten(id),
    hash      bytea NOT NULL CHECK (octet_length(hash) = 32),
    bezug     text CHECK (bezug IS NULL OR char_length(bezug) <= 64),
    angelegt  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (jahr, idx),
    UNIQUE (mandant, hash)
);
CREATE TABLE IF NOT EXISTS checkpoints (
    jahr      integer NOT NULL,
    groesse   bigint NOT NULL CHECK (groesse >= 0),
    notiz     text NOT NULL,
    erstellt  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (jahr, groesse)
);
CREATE TABLE IF NOT EXISTS nonces (
    mandant  uuid NOT NULL,
    nonce    text NOT NULL,
    zeit     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (mandant, nonce)
);
CREATE OR REPLACE FUNCTION seal_unveraenderlich() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'PPC-Seal: % in % ist nicht erlaubt (unveränderlich)', TG_OP, TG_TABLE_NAME;
END $$;
DROP TRIGGER IF EXISTS eintraege_unveraenderlich ON eintraege;
CREATE TRIGGER eintraege_unveraenderlich BEFORE UPDATE OR DELETE ON eintraege
    FOR EACH ROW EXECUTE FUNCTION seal_unveraenderlich();
DROP TRIGGER IF EXISTS checkpoints_unveraenderlich ON checkpoints;
CREATE TRIGGER checkpoints_unveraenderlich BEFORE UPDATE OR DELETE ON checkpoints
    FOR EACH ROW EXECUTE FUNCTION seal_unveraenderlich();
"#;

/// Verbindungspool zu PostgreSQL.
#[derive(Clone)]
pub struct Speicher {
    pool: Pool,
}

/// Ein Mandant (Kunde).
#[derive(Debug, Clone)]
pub struct Mandant {
    /// Kennung, steht in jedem Blatt.
    pub id: Uuid,
    /// Anzeigename.
    pub name: String,
    /// HMAC-Schlüssel (32 Bytes).
    pub schluessel: Vec<u8>,
    /// Gesperrte Mandanten können sich nicht anmelden.
    pub aktiv: bool,
}

/// Ein gespeicherter Eintrag des Logs.
#[derive(Debug, Clone)]
pub struct Eintrag {
    /// Kalenderjahr (UTC) und damit Log.
    pub jahr: i32,
    /// Index im Log des Jahres.
    pub index: u64,
    /// Mandant.
    pub mandant: Uuid,
    /// Eingereichter Hash.
    pub hash: [u8; 32],
}

fn db(e: impl std::fmt::Display) -> String {
    format!("Datenbank: {e}")
}

fn zahl(i: i64) -> Ergebnis<u64> {
    u64::try_from(i).map_err(|_| "Datenbank: negativer Index".to_string())
}

fn hash32(b: Vec<u8>) -> Ergebnis<[u8; 32]> {
    b.try_into()
        .map_err(|_| "Datenbank: Hash nicht 32 Bytes".to_string())
}

impl Speicher {
    /// Baut den Pool. Fehlt in der Verbindung der Benutzer, gilt der Systembenutzer (`$USER`) oder `seal`.
    pub fn neu(verbindung: &str) -> Ergebnis<Self> {
        let mut cfg: tokio_postgres::Config = verbindung
            .parse()
            .map_err(|e| format!("SEAL_DATENBANK ungültig: {e}"))?;
        if cfg.get_user().is_none() {
            let benutzer = std::env::var("USER").unwrap_or_else(|_| "seal".to_string());
            cfg.user(&benutzer);
        }
        cfg.application_name("seal-api");
        let mgr = Manager::from_config(
            cfg,
            NoTls,
            ManagerConfig {
                recycling_method: RecyclingMethod::Fast,
            },
        );
        let pool = Pool::builder(mgr).max_size(16).build().map_err(db)?;
        Ok(Self { pool })
    }

    async fn verbindung(&self) -> Ergebnis<deadpool_postgres::Object> {
        self.pool.get().await.map_err(db)
    }

    /// Legt die Tabellen an (falls nötig).
    pub async fn einrichten(&self) -> Ergebnis<()> {
        let c = self.verbindung().await?;
        c.batch_execute(SCHEMA).await.map_err(db)
    }

    /// Prüft die Verbindung (für `/v1/gesund`).
    pub async fn gesund(&self) -> Ergebnis<()> {
        let c = self.verbindung().await?;
        c.query_one("SELECT 1", &[]).await.map_err(db)?;
        Ok(())
    }

    /// Legt einen Mandanten an.
    pub async fn mandant_anlegen(&self, name: &str, schluessel: &[u8]) -> Ergebnis<Uuid> {
        let id = Uuid::new_v4();
        let c = self.verbindung().await?;
        c.execute(
            "INSERT INTO mandanten (id, name, schluessel) VALUES ($1, $2, $3)",
            &[&id, &name, &schluessel],
        )
        .await
        .map_err(db)?;
        Ok(id)
    }

    /// Sperrt (`false`) oder entsperrt (`true`) einen Mandanten. Liefert, ob es ihn gibt.
    pub async fn mandant_aktiv(&self, id: Uuid, aktiv: bool) -> Ergebnis<bool> {
        let c = self.verbindung().await?;
        let n = c
            .execute(
                "UPDATE mandanten SET aktiv = $2 WHERE id = $1",
                &[&id, &aktiv],
            )
            .await
            .map_err(db)?;
        Ok(n == 1)
    }

    /// Ein Mandant nach Kennung.
    pub async fn mandant(&self, id: Uuid) -> Ergebnis<Option<Mandant>> {
        let c = self.verbindung().await?;
        let z = c
            .query_opt(
                "SELECT id, name, schluessel, aktiv FROM mandanten WHERE id = $1",
                &[&id],
            )
            .await
            .map_err(db)?;
        Ok(z.map(|z| Mandant {
            id: z.get(0),
            name: z.get(1),
            schluessel: z.get(2),
            aktiv: z.get(3),
        }))
    }

    /// Alle Mandanten mit Anzahl Einträge: (id, name, aktiv, angelegt, einträge).
    pub async fn mandanten(&self) -> Ergebnis<Vec<(Uuid, String, bool, String, i64)>> {
        let c = self.verbindung().await?;
        let z = c
            .query(
                "SELECT m.id, m.name, m.aktiv, to_char(m.angelegt, 'YYYY-MM-DD HH24:MI'), \
                 (SELECT count(*) FROM eintraege e WHERE e.mandant = m.id) \
                 FROM mandanten m ORDER BY m.angelegt",
                &[],
            )
            .await
            .map_err(db)?;
        Ok(z.iter()
            .map(|z| (z.get(0), z.get(1), z.get(2), z.get(3), z.get(4)))
            .collect())
    }

    /// Merkt eine Nonce. `false`, wenn sie für diesen Mandanten schon verwendet wurde.
    pub async fn nonce_merken(&self, mandant: Uuid, nonce: &str) -> Ergebnis<bool> {
        let c = self.verbindung().await?;
        let n = c
            .execute(
                "INSERT INTO nonces (mandant, nonce) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                &[&mandant, &nonce],
            )
            .await
            .map_err(db)?;
        Ok(n == 1)
    }

    /// Löscht Nonces, die älter als 10 Minuten sind (Zeitfenster ist ±2 Minuten).
    pub async fn nonces_aufraeumen(&self) -> Ergebnis<u64> {
        let c = self.verbindung().await?;
        c.execute(
            "DELETE FROM nonces WHERE zeit < now() - interval '10 minutes'",
            &[],
        )
        .await
        .map_err(db)
    }

    /// Alle Einträge in Log-Reihenfolge (für den Start).
    pub async fn alle_eintraege(&self) -> Ergebnis<Vec<Eintrag>> {
        let c = self.verbindung().await?;
        let z = c
            .query(
                "SELECT jahr, idx, mandant, hash FROM eintraege ORDER BY jahr, idx",
                &[],
            )
            .await
            .map_err(db)?;
        z.into_iter()
            .map(|z| {
                Ok(Eintrag {
                    jahr: z.get(0),
                    index: zahl(z.get(1))?,
                    mandant: z.get(2),
                    hash: hash32(z.get(3))?,
                })
            })
            .collect()
    }

    /// Schon eingetragene Hashes eines Mandanten: (hash, jahr, index).
    pub async fn vorhandene(
        &self,
        mandant: Uuid,
        hashes: &[Vec<u8>],
    ) -> Ergebnis<Vec<([u8; 32], i32, u64)>> {
        let c = self.verbindung().await?;
        let z = c
            .query(
                "SELECT hash, jahr, idx FROM eintraege WHERE mandant = $1 AND hash = ANY($2)",
                &[&mandant, &hashes],
            )
            .await
            .map_err(db)?;
        z.into_iter()
            .map(|z| Ok((hash32(z.get(0))?, z.get(1), zahl(z.get(2))?)))
            .collect()
    }

    /// Ein Eintrag eines Mandanten nach Hash: (jahr, index).
    pub async fn eintrag(&self, mandant: Uuid, hash: &[u8]) -> Ergebnis<Option<(i32, u64)>> {
        let c = self.verbindung().await?;
        let z = c
            .query_opt(
                "SELECT jahr, idx FROM eintraege WHERE mandant = $1 AND hash = $2",
                &[&mandant, &hash],
            )
            .await
            .map_err(db)?;
        z.map(|z| Ok((z.get(0), zahl(z.get(1))?))).transpose()
    }

    /// Trägt neue Hashes ab Index `erster` in einem Schritt ein (alle oder keiner).
    pub async fn eintragen(
        &self,
        jahr: i32,
        erster: u64,
        mandant: Uuid,
        hashes: &[Vec<u8>],
        bezug: Option<&str>,
    ) -> Ergebnis<()> {
        let erster = i64::try_from(erster).map_err(db)?;
        let indizes: Vec<i64> = (0..hashes.len() as i64).map(|i| erster + i).collect();
        let c = self.verbindung().await?;
        c.execute(
            "INSERT INTO eintraege (jahr, idx, mandant, hash, bezug) \
             SELECT $1, t.i, $2, t.h, $3 FROM UNNEST($4::bigint[], $5::bytea[]) AS t(i, h)",
            &[&jahr, &mandant, &bezug, &indizes, &hashes],
        )
        .await
        .map_err(db)?;
        Ok(())
    }

    /// Letzter Checkpoint je Jahr: (jahr, größe, notiz).
    pub async fn letzte_checkpoints(&self) -> Ergebnis<Vec<(i32, u64, String)>> {
        let c = self.verbindung().await?;
        let z = c
            .query(
                "SELECT DISTINCT ON (jahr) jahr, groesse, notiz FROM checkpoints \
                 ORDER BY jahr, groesse DESC",
                &[],
            )
            .await
            .map_err(db)?;
        z.into_iter()
            .map(|z| Ok((z.get(0), zahl(z.get(1))?, z.get(2))))
            .collect()
    }

    /// Speichert einen signierten Checkpoint.
    pub async fn checkpoint_speichern(&self, jahr: i32, groesse: u64, notiz: &str) -> Ergebnis<()> {
        let g = i64::try_from(groesse).map_err(db)?;
        let c = self.verbindung().await?;
        c.execute(
            "INSERT INTO checkpoints (jahr, groesse, notiz) VALUES ($1, $2, $3) \
             ON CONFLICT DO NOTHING",
            &[&jahr, &g, &notiz],
        )
        .await
        .map_err(db)?;
        Ok(())
    }

    /// Leert alle Tabellen (nur für Tests mit eigener Testdatenbank).
    #[cfg(test)]
    pub async fn leeren(&self) -> Ergebnis<()> {
        let c = self.verbindung().await?;
        c.batch_execute("TRUNCATE eintraege, checkpoints, nonces, mandanten")
            .await
            .map_err(db)
    }
}
