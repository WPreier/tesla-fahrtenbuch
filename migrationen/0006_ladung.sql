-- 0006 Von Hand eingetragene Ladungen, zu Hause, in der Firma oder bei
-- fremden Anbietern (docs/07). Diese Datei wird nach der Auslieferung nie mehr geändert.

INSERT INTO journal.typ (name, schema_max, bezug_pflicht, nach_abschluss) VALUES
    ('LADUNG_HINZUGEFUEGT', 1, false, false),
    ('LADUNG_STORNIERT',    1, true,  false)
-- Das Typenverzeichnis ist unveränderlich, beim Zurücknehmen bleiben sie stehen.
ON CONFLICT DO NOTHING;

CREATE OR REPLACE FUNCTION schutz.nur_benutzereingaben() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF session_user = 'fb_api' AND NEW.typ NOT IN
     ('FAHRER_ANGEMELDET', 'FAHRER_ABGEMELDET', 'FAHRER_ZUGEORDNET', 'STAMMFAHRER_GESETZT',
      'FAHRT_HINZUGEFUEGT', 'FAHRT_IGNORIERT', 'FAHRT_WIEDER_AUFGENOMMEN', 'ZIEL_GEAENDERT',
      'ZWECK_GESETZT', 'KORREKTUR', 'REISE_GEBILDET', 'MONAT_ABGESCHLOSSEN',
      'STAMMDATEN_GEAENDERT', 'ZUGANG_GEAENDERT', 'VERMERK', 'EXPORT_ERSTELLT',
      'LADUNG_HINZUGEFUEGT', 'LADUNG_STORNIERT') THEN
    RAISE EXCEPTION 'fb_api darf % nicht buchen', NEW.typ USING ERRCODE = 'insufficient_privilege';
  END IF;
  RETURN NEW;
END $$;
