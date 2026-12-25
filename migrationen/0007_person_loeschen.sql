-- 0007 fb_api darf Personen löschen, die nirgends vorkommen (docs/09).
--
-- Wer im Zugriffsprotokoll oder an einem Tesla-Konto steht, bleibt durch die
-- Fremdschlüssel geschützt; das Fahrtenbuch prüft fb_api selbst.
-- Diese Datei wird nach der Auslieferung nie mehr geändert.

GRANT DELETE ON zugang.person TO fb_api;
