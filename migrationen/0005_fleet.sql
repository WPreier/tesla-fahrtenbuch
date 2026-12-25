-- 0005 Verbindung mit dem Tesla-Konto, Rolle fb_fleet.
-- docs/03-tesla-schnittstellen.md, ADR-024.
--
-- fb_api nimmt die Anmeldung im Browser entgegen und legt sie als Auftrag ab.
-- Nur fb_fleet spricht mit Tesla und kann die Zugangsdaten lesen.
-- Diese Datei wird nach der Auslieferung nie mehr geändert.

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'fb_fleet') THEN
    CREATE ROLE fb_fleet LOGIN;
  END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
  NULL;  -- gleichzeitig von einer anderen Datenbank im Cluster angelegt
END $$;

CREATE SCHEMA fleet AUTHORIZATION fb_migrate;
REVOKE ALL ON SCHEMA fleet FROM PUBLIC;
GRANT USAGE ON SCHEMA fleet TO fb_api, fb_fleet;

-- Begonnene Anmeldungen: SHA-256 des Zeichens, das über Tesla zurückkommt.
CREATE TABLE fleet.versuch (
    zeichen     bytea       PRIMARY KEY CHECK (length(zeichen) = 32),
    person      uuid        NOT NULL REFERENCES zugang.person (id),
    gueltig_bis timestamptz NOT NULL
);

-- Was fb_fleet tun soll. Der Code von Tesla ist verschlüsselt.
CREATE TABLE fleet.auftrag (
    id       bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    art      text        NOT NULL CHECK (art IN ('verbinden', 'trennen', 'abgleichen')),
    code     bytea       CHECK (length(code) >= 40),   -- Nonce 24 + Tag 16
    angelegt timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK ((art = 'verbinden') = (code IS NOT NULL))
);

-- Refresh-Token, verschlüsselt. Nur für fb_fleet, auch fb_api kommt nicht heran.
CREATE TABLE fleet.zugang (
    einzig   boolean     PRIMARY KEY DEFAULT true CHECK (einzig),
    chiffrat bytea       NOT NULL CHECK (length(chiffrat) >= 40),
    seit     timestamptz NOT NULL DEFAULT clock_timestamp(),
    erneuert timestamptz NOT NULL DEFAULT clock_timestamp()
);

-- Was die Oberfläche zeigt.
CREATE TABLE fleet.stand (
    einzig      boolean     PRIMARY KEY DEFAULT true CHECK (einzig),
    zustand     text        NOT NULL CHECK (zustand IN ('getrennt', 'verbunden', 'neu_anmelden')),
    seit        timestamptz NOT NULL DEFAULT clock_timestamp(),
    abgeglichen timestamptz,
    fehler      text        CHECK (fehler ~ '^[a-z_]{2,32}$'),
    fahrzeuge   bytea                                       -- verschlüsselte Liste mit VIN und Name
);
INSERT INTO fleet.stand (zustand) VALUES ('getrennt');

ALTER TABLE fleet.versuch OWNER TO fb_migrate;
ALTER TABLE fleet.auftrag OWNER TO fb_migrate;
ALTER TABLE fleet.zugang  OWNER TO fb_migrate;
ALTER TABLE fleet.stand   OWNER TO fb_migrate;
REVOKE ALL ON ALL TABLES IN SCHEMA fleet FROM PUBLIC;
GRANT SELECT, INSERT, DELETE         ON fleet.versuch TO fb_api;
GRANT INSERT, SELECT (id, art)       ON fleet.auftrag TO fb_api;   -- den Code nie lesen
GRANT SELECT                         ON fleet.stand   TO fb_api;
GRANT SELECT, DELETE                 ON fleet.auftrag TO fb_fleet;
GRANT SELECT, INSERT, UPDATE, DELETE ON fleet.zugang  TO fb_fleet;
GRANT SELECT, UPDATE                 ON fleet.stand   TO fb_fleet;

-- fb_fleet bucht nur, was Tesla über das Laden meldet.
GRANT USAGE ON SCHEMA journal TO fb_fleet;
GRANT SELECT ON journal.jahresschluessel TO fb_fleet;
GRANT EXECUTE ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) TO fb_fleet;
GRANT EXECUTE ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) TO fb_fleet;

CREATE FUNCTION schutz.nur_teslaereignisse() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF session_user = 'fb_fleet' AND NEW.typ <> 'SUPERCHARGER_SITZUNG' THEN
    RAISE EXCEPTION 'fb_fleet darf % nicht buchen', NEW.typ USING ERRCODE = 'insufficient_privilege';
  END IF;
  RETURN NEW;
END $$;
ALTER FUNCTION schutz.nur_teslaereignisse() OWNER TO fb_migrate;
CREATE TRIGGER nur_teslaereignisse BEFORE INSERT ON journal.ereignis
  FOR EACH ROW EXECUTE FUNCTION schutz.nur_teslaereignisse();
