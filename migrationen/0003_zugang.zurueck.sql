-- Rückwärtsskript zu 0003. Danach muss sich jede Person neu einladen lassen.
DROP TRIGGER nur_benutzereingaben ON journal.ereignis;
DROP FUNCTION schutz.nur_benutzereingaben();
REVOKE ALL ON FUNCTION journal.buchen(uuid, text, text, text, smallint, bytea, uuid, bytea[]) FROM fb_api;
REVOKE ALL ON FUNCTION journal.jahresschluessel_anlegen(text, integer, bytea, text) FROM fb_api;
REVOKE ALL ON journal.ereignis, journal.typ, journal.jahresschluessel FROM fb_api;
REVOKE ALL ON SCHEMA journal FROM fb_api;
DROP SCHEMA protokoll CASCADE;
DROP SCHEMA zugang CASCADE;
-- Die Rolle bleibt bestehen (sie gilt für den ganzen Cluster).
