-- Rückwärtsskript zu 0004: Stand von 0003.
CREATE OR REPLACE FUNCTION schutz.nur_benutzereingaben() RETURNS trigger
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
