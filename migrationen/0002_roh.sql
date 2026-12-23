-- 0002 Rohsignale und Zustand der Fahrterkennung, Rolle fb_ingest.
-- docs/04-architektur.md, docs/05-datenmodell-journal.md, ADR-022.
--
-- Alle Inhalte sind mit einem aus dem Hauptschlüssel abgeleiteten Schlüssel
-- verschlüsselt: Ohne ihn verrät auch eine Sicherung keine VIN und keinen Ort.
-- Diese Datei wird nach der Auslieferung nie mehr geändert.

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'fb_ingest') THEN
    CREATE ROLE fb_ingest LOGIN;
  END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
  NULL;  -- gleichzeitig von einer anderen Datenbank im Cluster angelegt
END $$;

CREATE SCHEMA roh AUTHORIZATION fb_migrate;
REVOKE ALL ON SCHEMA roh FROM PUBLIC;
GRANT USAGE ON SCHEMA roh TO fb_ingest;

-- Nachrichten im Original, je Monat (UTC) eine Partition.
CREATE TABLE roh.signal (
    id        bigint      GENERATED ALWAYS AS IDENTITY,
    empfangen timestamptz NOT NULL DEFAULT clock_timestamp(),
    abdruck   bytea       NOT NULL CHECK (length(abdruck) = 32),   -- erkennt Wiederholungen
    ergebnis  text        NOT NULL CHECK (ergebnis ~ '^[a-z_]{2,32}$'),
    chiffrat  bytea       NOT NULL CHECK (length(chiffrat) >= 40), -- Nonce 24 + Tag 16
    PRIMARY KEY (empfangen, id)
) PARTITION BY RANGE (empfangen);
ALTER TABLE roh.signal OWNER TO fb_migrate;
CREATE INDEX signal_abdruck ON roh.signal (abdruck);
REVOKE ALL ON roh.signal FROM PUBLIC;
GRANT SELECT, INSERT ON roh.signal TO fb_ingest;

-- Zustand der Fahrterkennung; genau eine Zeile.
CREATE TABLE roh.zustand (
    einzig   boolean     PRIMARY KEY DEFAULT true CHECK (einzig),
    chiffrat bytea       NOT NULL,
    stand    timestamptz NOT NULL DEFAULT clock_timestamp()
);
ALTER TABLE roh.zustand OWNER TO fb_migrate;
REVOKE ALL ON roh.zustand FROM PUBLIC;
GRANT SELECT, INSERT, UPDATE ON roh.zustand TO fb_ingest;

-- Was das Journal aus fachlichen Gründen ablehnt, etwa zu einem abgeschlossenen
-- Monat. Es geht nicht verloren und hält die folgenden Fahrten nicht auf.
CREATE TABLE roh.zurueckgestellt (
    event_id uuid        PRIMARY KEY,
    seit     timestamptz NOT NULL DEFAULT clock_timestamp(),
    grund    text        NOT NULL,
    chiffrat bytea       NOT NULL
);
ALTER TABLE roh.zurueckgestellt OWNER TO fb_migrate;
REVOKE ALL ON roh.zurueckgestellt FROM PUBLIC;
GRANT SELECT, INSERT ON roh.zurueckgestellt TO fb_ingest;

-- Legt die Partitionen für diesen und den nächsten Monat an und löscht alles,
-- was älter als 90 Tage ist: ganze Partitionen und im angebrochenen Monat die
-- einzelnen Zeilen. Gibt die Zahl der gelöschten Partitionen zurück.
CREATE FUNCTION roh.wartung() RETURNS integer
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
SET timezone = 'UTC'
AS $$
DECLARE
  v_monat    date := date_trunc('month', clock_timestamp())::date;
  v_grenze   timestamptz := clock_timestamp() - interval '90 days';
  v_geloescht integer := 0;
  v_name     text;
  m          date;
BEGIN
  FOREACH m IN ARRAY ARRAY[v_monat, (v_monat + interval '1 month')::date] LOOP
    v_name := 'signal_' || to_char(m, 'YYYYMM');
    IF to_regclass('roh.' || v_name) IS NULL THEN
      EXECUTE format('CREATE TABLE roh.%I PARTITION OF roh.signal FOR VALUES FROM (%L) TO (%L)',
                     v_name, m::timestamptz, (m + interval '1 month')::timestamptz);
      EXECUTE format('REVOKE ALL ON roh.%I FROM PUBLIC', v_name);
    END IF;
  END LOOP;
  FOR v_name IN
    SELECT c.relname FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
     WHERE i.inhparent = 'roh.signal'::regclass AND c.relname ~ '^signal_[0-9]{6}$'
       AND to_date(substr(c.relname, 8), 'YYYYMM') + interval '1 month' <= v_grenze
  LOOP
    EXECUTE format('DROP TABLE roh.%I', v_name);
    v_geloescht := v_geloescht + 1;
  END LOOP;
  DELETE FROM roh.signal WHERE empfangen < v_grenze;
  RETURN v_geloescht;
END $$;
ALTER FUNCTION roh.wartung() OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION roh.wartung() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION roh.wartung() TO fb_ingest;

-- fb_ingest bucht mit derselben geschützten Funktion wie fb_ledger, aber nur,
-- was das Fahrzeug selbst meldet.
GRANT USAGE ON SCHEMA journal TO fb_ingest;
GRANT SELECT ON journal.jahresschluessel TO fb_ingest;
GRANT EXECUTE ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) TO fb_ingest;
GRANT EXECUTE ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) TO fb_ingest;

CREATE FUNCTION schutz.nur_fahrzeugereignisse() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  -- session_user bleibt auch in SECURITY-DEFINER-Funktionen der angemeldete Dienst.
  IF session_user = 'fb_ingest' AND NEW.typ NOT IN
     ('FAHRT_BEGONNEN', 'FAHRT_BEENDET', 'LUECKE_ERKANNT', 'LADEN_BEGONNEN', 'LADEN_BEENDET') THEN
    RAISE EXCEPTION 'fb_ingest darf % nicht buchen', NEW.typ USING ERRCODE = 'insufficient_privilege';
  END IF;
  RETURN NEW;
END $$;
ALTER FUNCTION schutz.nur_fahrzeugereignisse() OWNER TO fb_migrate;
CREATE TRIGGER nur_fahrzeugereignisse BEFORE INSERT ON journal.ereignis
  FOR EACH ROW EXECUTE FUNCTION schutz.nur_fahrzeugereignisse();
