-- 0003 Anmeldung, Sitzungen, Zugriffsprotokoll, Rolle fb_api.
-- docs/09-anmeldung-zugriffsschutz.md.
--
-- Hier stehen keine Namen: Wer sich hinter einer Kennung verbirgt, steht nur
-- verschlüsselt im Journal (STAMMDATEN_GEAENDERT).
-- Diese Datei wird nach der Auslieferung nie mehr geändert.

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'fb_api') THEN
    CREATE ROLE fb_api LOGIN;
  END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
  NULL;  -- gleichzeitig von einer anderen Datenbank im Cluster angelegt
END $$;

CREATE SCHEMA zugang AUTHORIZATION fb_migrate;
CREATE SCHEMA protokoll AUTHORIZATION fb_migrate;
REVOKE ALL ON SCHEMA zugang, protokoll FROM PUBLIC;
GRANT USAGE ON SCHEMA zugang, protokoll TO fb_api;

CREATE TABLE zugang.person (
    id            uuid        PRIMARY KEY,
    rolle         text        NOT NULL CHECK (rolle IN ('fahrer', 'verwaltung')),
    aktiv         boolean     NOT NULL DEFAULT true,
    -- Argon2id-Hash der persönlichen PIN für den Fahrer-Check-in.
    pin           text        CHECK (pin LIKE '$argon2id$%'),
    pin_fehler    integer     NOT NULL DEFAULT 0 CHECK (pin_fehler >= 0),
    pin_gesperrt  timestamptz,
    angelegt      timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE zugang.passkey (
    kennung       bytea       PRIMARY KEY CHECK (length(kennung) BETWEEN 16 AND 1023),
    person        uuid        NOT NULL REFERENCES zugang.person (id),
    cose          bytea       NOT NULL,
    zaehler       bigint      NOT NULL CHECK (zaehler >= 0),
    hardware      boolean     NOT NULL,   -- nicht mit anderen Geräten abgeglichen
    angelegt      timestamptz NOT NULL DEFAULT clock_timestamp(),
    benutzt       timestamptz
);
CREATE INDEX passkey_person ON zugang.passkey (person);

-- Von Sitzungen und Einladungen steht nur der SHA-256 des Zeichens hier.
CREATE TABLE zugang.sitzung (
    zeichen       bytea       PRIMARY KEY CHECK (length(zeichen) = 32),
    person        uuid        NOT NULL REFERENCES zugang.person (id),
    begonnen      timestamptz NOT NULL DEFAULT clock_timestamp(),
    zuletzt       timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX sitzung_person ON zugang.sitzung (person);

CREATE TABLE zugang.einladung (
    zeichen       bytea       PRIMARY KEY CHECK (length(zeichen) = 32),
    person        uuid        NOT NULL REFERENCES zugang.person (id),
    gueltig_bis   timestamptz NOT NULL
);

-- Wer hat wessen Fahrten gesehen?
CREATE TABLE protokoll.zugriff (
    id            bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    zeit          timestamptz NOT NULL DEFAULT clock_timestamp(),
    wer           uuid        NOT NULL REFERENCES zugang.person (id),
    wessen        uuid        NOT NULL REFERENCES zugang.person (id),
    was           text        NOT NULL CHECK (was ~ '^[a-z_]{2,32}$'),
    monat         text        NOT NULL CHECK (monat ~ '^[0-9]{4}-(0[1-9]|1[0-2])$')
);
CREATE INDEX zugriff_wessen ON protokoll.zugriff (wessen, zeit);

ALTER TABLE zugang.person      OWNER TO fb_migrate;
ALTER TABLE zugang.passkey     OWNER TO fb_migrate;
ALTER TABLE zugang.sitzung     OWNER TO fb_migrate;
ALTER TABLE zugang.einladung   OWNER TO fb_migrate;
ALTER TABLE protokoll.zugriff  OWNER TO fb_migrate;
REVOKE ALL ON ALL TABLES IN SCHEMA zugang, protokoll FROM PUBLIC;
GRANT SELECT, INSERT, UPDATE         ON zugang.person    TO fb_api;
GRANT SELECT, INSERT, UPDATE, DELETE ON zugang.passkey   TO fb_api;
GRANT SELECT, INSERT, UPDATE, DELETE ON zugang.sitzung   TO fb_api;
GRANT SELECT, INSERT, DELETE         ON zugang.einladung TO fb_api;
GRANT SELECT, INSERT                 ON protokoll.zugriff TO fb_api;

-- Räumt Abgelaufenes weg; das Zugriffsprotokoll nach zwei Jahren (docs/11).
CREATE FUNCTION zugang.wartung() RETURNS void
LANGUAGE sql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
  DELETE FROM zugang.sitzung
   WHERE zuletzt < clock_timestamp() - interval '12 hours'
      OR begonnen < clock_timestamp() - interval '7 days';
  DELETE FROM zugang.einladung WHERE gueltig_bis < clock_timestamp();
  DELETE FROM protokoll.zugriff WHERE zeit < clock_timestamp() - interval '2 years';
$$;
ALTER FUNCTION zugang.wartung() OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION zugang.wartung() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION zugang.wartung() TO fb_api;

-- fb_api bucht mit derselben geschützten Funktion wie die anderen Dienste,
-- aber nur, was Menschen eingeben.
GRANT USAGE ON SCHEMA journal TO fb_api;
GRANT SELECT ON journal.ereignis, journal.typ, journal.jahresschluessel TO fb_api;
GRANT EXECUTE ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) TO fb_api;
GRANT EXECUTE ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) TO fb_api;

CREATE FUNCTION schutz.nur_benutzereingaben() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF session_user = 'fb_api' AND NEW.typ NOT IN
     ('FAHRER_ANGEMELDET', 'FAHRER_ABGEMELDET', 'FAHRER_ZUGEORDNET', 'STAMMFAHRER_GESETZT',
      'FAHRT_HINZUGEFUEGT', 'FAHRT_IGNORIERT', 'FAHRT_WIEDER_AUFGENOMMEN', 'ZIEL_GEAENDERT',
      'ZWECK_GESETZT', 'KORREKTUR', 'REISE_GEBILDET', 'MONAT_ABGESCHLOSSEN',
      'STAMMDATEN_GEAENDERT', 'ZUGANG_GEAENDERT', 'VERMERK') THEN
    RAISE EXCEPTION 'fb_api darf % nicht buchen', NEW.typ USING ERRCODE = 'insufficient_privilege';
  END IF;
  RETURN NEW;
END $$;
ALTER FUNCTION schutz.nur_benutzereingaben() OWNER TO fb_migrate;
CREATE TRIGGER nur_benutzereingaben BEFORE INSERT ON journal.ereignis
  FOR EACH ROW EXECUTE FUNCTION schutz.nur_benutzereingaben();
