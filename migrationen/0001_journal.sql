-- 0001 Journal fb/1: Rollen, Typenverzeichnis, Jahresschlüssel, Ereignisse,
-- geschützte Schreibfunktion journal.buchen(), Schutz-Trigger.
-- docs/05-datenmodell-journal.md, ADR-005, ADR-007, ADR-019.
-- Grundlage: migrationen/vorlage-ppcshop/0001_journal.sql (PPCShop c2865aa).
--
-- Der Migrationslauf (fb-ledger) setzt SET LOCAL fb.migration = 'aktiv'.
-- Diese Datei wird nach der Auslieferung nie mehr geändert.

-- Rollen gelten für den ganzen Cluster; nur anlegen, wenn sie fehlen.
DO $$
DECLARE r text;
BEGIN
  FOREACH r IN ARRAY ARRAY['fb_migrate', 'fb_ledger', 'fb_core', 'fb_verify'] LOOP
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = r) THEN
      BEGIN
        IF r = 'fb_migrate' THEN
          EXECUTE format('CREATE ROLE %I NOLOGIN', r);   -- Eigentümer, im Alltag gesperrt
        ELSE
          EXECUTE format('CREATE ROLE %I LOGIN', r);
        END IF;
      EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;  -- gleichzeitig von einer anderen Datenbank im Cluster angelegt
      END;
    END IF;
  END LOOP;
END $$;

CREATE SCHEMA journal AUTHORIZATION fb_migrate;
CREATE SCHEMA schutz  AUTHORIZATION fb_migrate;   -- Schutzfunktionen getrennt vom Journal
REVOKE ALL ON SCHEMA journal, schutz FROM PUBLIC;
GRANT USAGE ON SCHEMA journal TO fb_ledger, fb_core, fb_verify;

-- Typenverzeichnis.
-- bezug_pflicht:  das Ereignis muss auf ein früheres verweisen.
-- nach_abschluss: darf auf ein Ereignis eines abgeschlossenen Monats verweisen
--                 (nur der Vermerk im nächsten offenen Monat, docs/06).
CREATE TABLE journal.typ (
    name           text     PRIMARY KEY CHECK (name ~ '^[A-Z][A-Z0-9_]{2,63}$'),
    schema_max     smallint NOT NULL CHECK (schema_max >= 1),
    bezug_pflicht  boolean  NOT NULL,
    nach_abschluss boolean  NOT NULL DEFAULT false
);
ALTER TABLE journal.typ OWNER TO fb_migrate;
REVOKE ALL ON journal.typ FROM PUBLIC;
GRANT SELECT ON journal.typ TO fb_ledger, fb_core, fb_verify;

INSERT INTO journal.typ (name, schema_max, bezug_pflicht, nach_abschluss) VALUES
    ('BEFEHL_ANGEFORDERT',        1, false, false),
    ('BEFEHL_ERGEBNIS',           1, true,  false),
    ('BELEG_ERFASST',             1, false, false),
    ('BELEG_ZUGEORDNET',          1, true,  false),
    ('EXPORT_ERSTELLT',           1, false, false),
    ('FAHRER_ABGEMELDET',         1, false, false),
    ('FAHRER_ANGEMELDET',         1, false, false),
    ('FAHRER_ZUGEORDNET',         1, true,  false),
    ('FAHRT_BEENDET',             1, true,  false),
    ('FAHRT_BEGONNEN',            1, false, false),
    ('FAHRT_HINZUGEFUEGT',        1, false, false),
    ('FAHRT_IGNORIERT',           1, true,  false),
    ('FAHRT_WIEDER_AUFGENOMMEN',  1, true,  false),
    ('KORREKTUR',                 1, true,  false),
    ('LADEN_BEENDET',             1, true,  false),
    ('LADEN_BEGONNEN',            1, false, false),
    ('LUECKE_ERKANNT',            1, false, false),
    ('MONAT_ABGESCHLOSSEN',       1, false, false),
    ('REISE_GEBILDET',            1, false, false),
    ('SCHLUESSEL_VERNICHTET',     1, false, false),
    ('STAMMDATEN_GEAENDERT',      1, false, false),
    ('STAMMFAHRER_GESETZT',       1, false, false),
    ('SUPERCHARGER_SITZUNG',      1, false, false),
    ('TELEMETRIE_KONFIGURIERT',   1, false, false),
    ('VERMERK',                   1, true,  true),
    ('ZIEL_GEAENDERT',            1, true,  false),
    ('ZUGANG_GEAENDERT',          1, false, false),
    ('ZWECK_GESETZT',             1, true,  false);

-- Datenschlüssel je Mandant und Jahr, verschlüsselt mit dem Hauptschlüssel.
-- Einzige erlaubte Änderung: Vernichten nach Ablauf der Frist (Trigger unten).
CREATE TABLE journal.jahresschluessel (
    mandant          text        NOT NULL CHECK (mandant ~ '^[a-z0-9][a-z0-9-]{0,31}$'),
    jahr             integer     NOT NULL CHECK (jahr BETWEEN 2000 AND 2999),
    umhuellt         bytea       CHECK (length(umhuellt) = 72),   -- Nonce 24 + Schlüssel 32 + Tag 16
    hauptschluessel  text        NOT NULL,                        -- Kennung, nie der Schlüssel
    angelegt_am      timestamptz NOT NULL DEFAULT clock_timestamp(),
    vernichtet_am    timestamptz,
    vernichtet_durch uuid        UNIQUE,                          -- Ereignis SCHLUESSEL_VERNICHTET
    PRIMARY KEY (mandant, jahr),
    CHECK ((umhuellt IS NULL) = (vernichtet_am IS NOT NULL)),
    CHECK ((umhuellt IS NULL) = (vernichtet_durch IS NOT NULL))
);
ALTER TABLE journal.jahresschluessel OWNER TO fb_migrate;
REVOKE ALL ON journal.jahresschluessel FROM PUBLIC;
GRANT SELECT ON journal.jahresschluessel TO fb_ledger, fb_core;

CREATE TABLE journal.ereignis (
    seq       bigint      PRIMARY KEY CHECK (seq >= 1),
    event_id  uuid        NOT NULL UNIQUE,      -- zugleich Antrags-UUID (Idempotenz)
    mandant   text        NOT NULL,
    monat     text        NOT NULL CHECK (monat ~ '^[0-9]{4}-(0[1-9]|1[0-2])$'),
    typ       text        NOT NULL REFERENCES journal.typ (name),
    schema    smallint    NOT NULL CHECK (schema >= 1),
    zeit      timestamptz NOT NULL,
    bezug     uuid        REFERENCES journal.ereignis (event_id),
    belege    bytea[]     NOT NULL,
    chiffrat  bytea       NOT NULL CHECK (length(chiffrat) >= 42),  -- Nonce 24 + "{}" + Tag 16
    prev_hash bytea       NOT NULL CHECK (length(prev_hash) = 32),
    hash      bytea       NOT NULL CHECK (length(hash) = 32),
    FOREIGN KEY (mandant, jahr) REFERENCES journal.jahresschluessel (mandant, jahr),
    jahr      integer     NOT NULL GENERATED ALWAYS AS (substr(monat, 1, 4)::integer) STORED
);
ALTER TABLE journal.ereignis OWNER TO fb_migrate;
CREATE INDEX ereignis_bezug ON journal.ereignis (bezug) WHERE bezug IS NOT NULL;
CREATE UNIQUE INDEX ereignis_abschluss ON journal.ereignis (mandant, monat)
  WHERE typ = 'MONAT_ABGESCHLOSSEN';
REVOKE ALL ON journal.ereignis FROM PUBLIC;
GRANT SELECT ON journal.ereignis TO fb_ledger, fb_core, fb_verify;

-- Hash-Vertrag fb/1. Muss testdaten/journal-vektoren-fb1.json bestehen.
-- Die Felder sind so eingeschränkt, dass keines in JSON maskiert werden muss.
CREATE FUNCTION journal.hash_fb1(
    p_seq bigint, p_event_id uuid, p_mandant text, p_monat text, p_typ text,
    p_schema smallint, p_zeit_us bigint, p_bezug uuid, p_belege bytea[],
    p_chiffrat bytea, p_prev_hash bytea
) RETURNS bytea
LANGUAGE plpgsql IMMUTABLE
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE v_belege text;
BEGIN
  SELECT coalesce(string_agg('"' || encode(b, 'hex') || '"', ',' ORDER BY nr), '')
    INTO v_belege FROM unnest(p_belege) WITH ORDINALITY AS t(b, nr);
  RETURN sha256(
       p_prev_hash
    || convert_to(
         '{"belege":[' || v_belege || '],"bezug":'
         || coalesce('"' || p_bezug::text || '"', 'null')
         || ',"event_id":"' || p_event_id::text
         || '","mandant":"' || p_mandant
         || '","monat":"' || p_monat
         || '","schema":' || p_schema::text
         || ',"seq":' || p_seq::text
         || ',"typ":"' || p_typ
         || '","v":"fb/1","zeit_us":' || p_zeit_us::text || '}', 'UTF8')
    || sha256(p_chiffrat));
END $$;
ALTER FUNCTION journal.hash_fb1(bigint, uuid, text, text, text, smallint, bigint, uuid, bytea[], bytea, bytea) OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION journal.hash_fb1(bigint, uuid, text, text, text, smallint, bigint, uuid, bytea[], bytea, bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.hash_fb1(bigint, uuid, text, text, text, smallint, bigint, uuid, bytea[], bytea, bytea)
  TO fb_ledger, fb_core, fb_verify;

CREATE FUNCTION journal.ist_abgeschlossen(p_mandant text, p_monat text) RETURNS boolean
LANGUAGE sql STABLE
SET search_path = pg_catalog, pg_temp
AS $$
  SELECT EXISTS (SELECT 1 FROM journal.ereignis e
                  WHERE e.mandant = p_mandant AND e.monat = p_monat
                    AND e.typ = 'MONAT_ABGESCHLOSSEN')
$$;
ALTER FUNCTION journal.ist_abgeschlossen(text, text) OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION journal.ist_abgeschlossen(text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.ist_abgeschlossen(text, text) TO fb_ledger, fb_core, fb_verify;

-- Einziger Weg ins Journal. Läuft in der Transaktion des Aufrufers.
-- Bei bekannter event_id kommt das gespeicherte Chiffrat zurück; fb-ledger
-- entschlüsselt es und vergleicht den Inhalt (jede Verschlüsselung hat eine
-- neue Nonce, die Chiffrate selbst sind also nie gleich).
CREATE FUNCTION journal.buchen(
    p_event_id uuid, p_mandant text, p_monat text, p_typ text, p_schema smallint,
    p_chiffrat bytea, p_bezug uuid DEFAULT NULL, p_belege bytea[] DEFAULT '{}'
) RETURNS TABLE (ergebnis_seq bigint, ergebnis_hash bytea, neu boolean, vorhandenes_chiffrat bytea)
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v_alt      journal.ereignis%ROWTYPE;
  v_typ      journal.typ%ROWTYPE;
  v_original journal.ereignis%ROWTYPE;
  v_seq      bigint;
  v_prev     bytea;
  v_zeit     timestamptz;
  v_hash     bytea;
  v_belege   bytea[] := coalesce(p_belege, '{}');
BEGIN
  -- Eine Sperre für das ganze Journal: lückenlose seq, keine Verzweigung ('FBJ1').
  PERFORM pg_advisory_xact_lock(1178749489);

  SELECT * INTO v_alt FROM journal.ereignis e WHERE e.event_id = p_event_id;
  IF FOUND THEN
    IF (v_alt.mandant, v_alt.monat, v_alt.typ, v_alt.schema, v_alt.bezug, v_alt.belege)
       IS DISTINCT FROM (p_mandant, p_monat, p_typ, p_schema, p_bezug, v_belege) THEN
      RAISE EXCEPTION 'Antrag % ist bereits mit anderem Inhalt gebucht (seq %)', p_event_id, v_alt.seq
        USING ERRCODE = 'unique_violation';
    END IF;
    RETURN QUERY SELECT v_alt.seq, v_alt.hash, false, v_alt.chiffrat;
    RETURN;
  END IF;

  SELECT * INTO v_typ FROM journal.typ t WHERE t.name = p_typ;
  IF NOT FOUND THEN
    RAISE EXCEPTION 'unbekannter Ereignistyp %', p_typ USING ERRCODE = 'check_violation';
  END IF;
  IF p_schema IS NULL OR p_schema < 1 OR p_schema > v_typ.schema_max THEN
    RAISE EXCEPTION 'Schema % für % nicht zulässig (höchstens %)', p_schema, p_typ, v_typ.schema_max
      USING ERRCODE = 'check_violation';
  END IF;
  IF p_monat IS NULL OR p_monat !~ '^[0-9]{4}-(0[1-9]|1[0-2])$' THEN
    RAISE EXCEPTION 'Monat % hat nicht die Form JJJJ-MM', p_monat USING ERRCODE = 'check_violation';
  END IF;
  IF EXISTS (SELECT 1 FROM unnest(v_belege) b WHERE b IS NULL OR length(b) <> 32)
     OR coalesce(array_ndims(v_belege), 1) <> 1 THEN
    RAISE EXCEPTION 'Beleg-Hashes müssen 32 Bytes haben' USING ERRCODE = 'check_violation';
  END IF;

  -- Monatsabschluss (ADR-019): danach kein Ereignis mehr zu diesem Monat.
  IF journal.ist_abgeschlossen(p_mandant, p_monat) THEN
    RAISE EXCEPTION 'Monat % ist abgeschlossen', p_monat USING ERRCODE = 'check_violation';
  END IF;
  IF p_typ = 'MONAT_ABGESCHLOSSEN'
     AND (clock_timestamp() AT TIME ZONE 'Europe/Vienna')
         < (p_monat || '-01')::date + interval '1 month' THEN
    RAISE EXCEPTION 'Monat % ist noch nicht zu Ende', p_monat USING ERRCODE = 'check_violation';
  END IF;

  IF p_bezug IS NOT NULL THEN
    SELECT * INTO v_original FROM journal.ereignis e WHERE e.event_id = p_bezug;
    IF NOT FOUND OR v_original.mandant <> p_mandant THEN
      RAISE EXCEPTION 'Bezug % gibt es nicht', p_bezug USING ERRCODE = 'foreign_key_violation';
    END IF;
    IF NOT v_typ.nach_abschluss AND journal.ist_abgeschlossen(p_mandant, v_original.monat) THEN
      RAISE EXCEPTION 'Bezug % gehört zum abgeschlossenen Monat %, nur VERMERK möglich',
        p_bezug, v_original.monat USING ERRCODE = 'check_violation';
    END IF;
  ELSIF v_typ.bezug_pflicht THEN
    RAISE EXCEPTION '% braucht den Verweis auf das Original', p_typ USING ERRCODE = 'check_violation';
  END IF;

  -- Ohne lebenden Jahresschlüssel wäre der Inhalt nie wieder lesbar.
  IF NOT EXISTS (SELECT 1 FROM journal.jahresschluessel k
                  WHERE k.mandant = p_mandant AND k.jahr = substr(p_monat, 1, 4)::integer
                    AND k.umhuellt IS NOT NULL) THEN
    RAISE EXCEPTION 'kein Jahresschlüssel für % %', p_mandant, substr(p_monat, 1, 4)
      USING ERRCODE = 'check_violation';
  END IF;

  SELECT e.seq, e.hash INTO v_seq, v_prev FROM journal.ereignis e ORDER BY e.seq DESC LIMIT 1;
  IF NOT FOUND THEN
    v_seq  := 0;
    v_prev := '\x0000000000000000000000000000000000000000000000000000000000000000'::bytea;
  END IF;
  v_seq  := v_seq + 1;
  v_zeit := clock_timestamp();                       -- timestamptz: Auflösung 1 µs
  v_hash := journal.hash_fb1(v_seq, p_event_id, p_mandant, p_monat, p_typ, p_schema,
                             (extract(epoch FROM v_zeit) * 1000000)::bigint,
                             p_bezug, v_belege, p_chiffrat, v_prev);

  INSERT INTO journal.ereignis
    (seq, event_id, mandant, monat, typ, schema, zeit, bezug, belege, chiffrat, prev_hash, hash)
  VALUES
    (v_seq, p_event_id, p_mandant, p_monat, p_typ, p_schema, v_zeit, p_bezug, v_belege,
     p_chiffrat, v_prev, v_hash);

  RETURN QUERY SELECT v_seq, v_hash, true, NULL::bytea;
END $$;
ALTER FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) TO fb_ledger;

-- Legt den Schlüssel an; gibt es ihn schon, bleibt der vorhandene.
CREATE FUNCTION journal.jahresschluessel_anlegen(
    p_mandant text, p_jahr integer, p_umhuellt bytea, p_hauptschluessel text
) RETURNS void
LANGUAGE sql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
  INSERT INTO journal.jahresschluessel (mandant, jahr, umhuellt, hauptschluessel)
  VALUES (p_mandant, p_jahr, p_umhuellt, p_hauptschluessel)
  ON CONFLICT (mandant, jahr) DO NOTHING
$$;
ALTER FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) TO fb_ledger;

-- Vernichtet einen Schlüssel nach Ablauf der Aufbewahrung. Die Frist prüft der Trigger.
CREATE FUNCTION journal.jahresschluessel_vernichten(
    p_mandant text, p_jahr integer, p_ereignis uuid
) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  UPDATE journal.jahresschluessel
     SET umhuellt = NULL, vernichtet_am = clock_timestamp(), vernichtet_durch = p_ereignis
   WHERE mandant = p_mandant AND jahr = p_jahr AND umhuellt IS NOT NULL;
  IF NOT FOUND THEN
    RAISE EXCEPTION 'kein Jahresschlüssel für % %', p_mandant, p_jahr USING ERRCODE = 'no_data_found';
  END IF;
END $$;
ALTER FUNCTION journal.jahresschluessel_vernichten(text, integer, uuid) OWNER TO fb_migrate;
REVOKE ALL ON FUNCTION journal.jahresschluessel_vernichten(text, integer, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.jahresschluessel_vernichten(text, integer, uuid) TO fb_ledger;

-- Ebene 1: Zeilen unveränderlich, auch für den Superuser (solange die Trigger aktiv sind).
CREATE FUNCTION schutz.unveraenderlich() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  RAISE EXCEPTION 'Journal ist unveränderlich (% auf %)', TG_OP, TG_TABLE_NAME
    USING ERRCODE = 'insufficient_privilege';
END $$;
ALTER FUNCTION schutz.unveraenderlich() OWNER TO fb_migrate;

-- Jahresschlüssel: nur „lebend → vernichtet“, frühestens 7 Jahre nach Ende des
-- Kalenderjahrs und nur mit gebuchtem Ereignis SCHLUESSEL_VERNICHTET.
CREATE FUNCTION schutz.schluessel_nur_vernichten() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF OLD.umhuellt IS NULL OR NEW.umhuellt IS NOT NULL
     OR (NEW.mandant, NEW.jahr, NEW.hauptschluessel, NEW.angelegt_am)
        IS DISTINCT FROM (OLD.mandant, OLD.jahr, OLD.hauptschluessel, OLD.angelegt_am) THEN
    RAISE EXCEPTION 'Jahresschlüssel ist unveränderlich' USING ERRCODE = 'insufficient_privilege';
  END IF;
  IF (clock_timestamp() AT TIME ZONE 'Europe/Vienna') < make_date(OLD.jahr + 8, 1, 1) THEN
    RAISE EXCEPTION 'Aufbewahrungsfrist für % läuft bis Ende %', OLD.jahr, OLD.jahr + 7
      USING ERRCODE = 'insufficient_privilege';
  END IF;
  IF NOT EXISTS (SELECT 1 FROM journal.ereignis e
                  WHERE e.event_id = NEW.vernichtet_durch AND e.mandant = OLD.mandant
                    AND e.typ = 'SCHLUESSEL_VERNICHTET') THEN
    RAISE EXCEPTION 'Vernichtung ohne Ereignis SCHLUESSEL_VERNICHTET'
      USING ERRCODE = 'insufficient_privilege';
  END IF;
  RETURN NEW;
END $$;
ALTER FUNCTION schutz.schluessel_nur_vernichten() OWNER TO fb_migrate;

CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.ereignis
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.ereignis
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.typ
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.typ
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER nur_vernichten BEFORE UPDATE ON journal.jahresschluessel
  FOR EACH ROW EXECUTE FUNCTION schutz.schluessel_nur_vernichten();
CREATE TRIGGER kein_loeschen BEFORE DELETE ON journal.jahresschluessel
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.jahresschluessel
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Struktur: DDL in journal und schutz nur während einer protokollierten Migration.
CREATE FUNCTION schutz.ddl_sperre() RETURNS event_trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE r record;
BEGIN
  -- Beim Umbenennen meldet PostgreSQL nur den neuen Namen.
  IF (to_regnamespace('journal') IS NULL OR to_regnamespace('schutz') IS NULL)
     AND current_setting('fb.migration', true) IS DISTINCT FROM 'aktiv' THEN
    RAISE EXCEPTION 'Umbenennen von journal oder schutz nur in protokollierter Migration'
      USING ERRCODE = 'insufficient_privilege';
  END IF;
  FOR r IN SELECT * FROM pg_event_trigger_ddl_commands() LOOP
    IF (r.schema_name IN ('journal', 'schutz')
        OR (r.object_type = 'schema' AND r.object_identity IN ('journal', 'schutz')))
       AND current_setting('fb.migration', true) IS DISTINCT FROM 'aktiv' THEN
      RAISE EXCEPTION 'DDL auf % nur in protokollierter Migration', r.object_identity
        USING ERRCODE = 'insufficient_privilege';
    END IF;
  END LOOP;
END $$;
ALTER FUNCTION schutz.ddl_sperre() OWNER TO fb_migrate;

CREATE FUNCTION schutz.drop_sperre() RETURNS event_trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE r record;
BEGIN
  FOR r IN SELECT * FROM pg_event_trigger_dropped_objects() LOOP
    IF (r.schema_name IN ('journal', 'schutz')
        OR (r.object_type = 'schema' AND r.object_identity IN ('journal', 'schutz')))
       AND current_setting('fb.migration', true) IS DISTINCT FROM 'aktiv' THEN
      RAISE EXCEPTION 'DROP auf % nur in protokollierter Migration', r.object_identity
        USING ERRCODE = 'insufficient_privilege';
    END IF;
  END LOOP;
END $$;
ALTER FUNCTION schutz.drop_sperre() OWNER TO fb_migrate;

CREATE EVENT TRIGGER journal_ddl  ON ddl_command_end EXECUTE FUNCTION schutz.ddl_sperre();
CREATE EVENT TRIGGER journal_drop ON sql_drop        EXECUTE FUNCTION schutz.drop_sperre();
