-- Rückwärtsskript zu 0002.
-- Zurückgestellte Buchungen stehen nirgends sonst; mit ihnen kein Rückbau.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM roh.zurueckgestellt) THEN
    RAISE EXCEPTION 'Zurückgestellte Buchungen vorhanden: Rückbau von 0002 verweigert';
  END IF;
END $$;

DROP TRIGGER nur_fahrzeugereignisse ON journal.ereignis;
DROP FUNCTION schutz.nur_fahrzeugereignisse();
REVOKE ALL ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) FROM fb_ingest;
REVOKE ALL ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) FROM fb_ingest;
REVOKE ALL ON journal.jahresschluessel FROM fb_ingest;
REVOKE ALL ON SCHEMA journal FROM fb_ingest;
DROP SCHEMA roh CASCADE;
-- Die Rolle bleibt bestehen (sie gilt für den ganzen Cluster).
