-- Rückwärtsskript zu 0005. Danach muss das Tesla-Konto neu verbunden werden.
DROP TRIGGER nur_teslaereignisse ON journal.ereignis;
DROP FUNCTION schutz.nur_teslaereignisse();
REVOKE ALL ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) FROM fb_fleet;
REVOKE ALL ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) FROM fb_fleet;
REVOKE ALL ON journal.jahresschluessel FROM fb_fleet;
REVOKE ALL ON SCHEMA journal FROM fb_fleet;
DROP SCHEMA fleet CASCADE;
-- Die Rolle bleibt bestehen (sie gilt für den ganzen Cluster).
