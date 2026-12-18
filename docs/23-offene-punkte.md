# 23 Offene Punkte

Stand 0.5.0. Erledigte Punkte bleiben mit Ergebnis stehen.

| Nr. | Frage | Vorschlag | Wer | Status |
|---|---|---|---|---|
| O-01 | Produktname: „tesla-fahrtenbuch“ enthält eine fremde Marke | Repository-Name bleibt; Produkt „PPC Fahrtenbuch – für Tesla-Fahrzeuge“, kein Tesla-Logo | Wolfgang | **erledigt 0.3.0:** Name wie vorgeschlagen, Apache-2.0, Hersteller Wolfgang Preier (Einzelunternehmen), Claude Co-Autor |
| O-02 | Wie viele Fahrzeuge, wem zugeordnet? | – | Wolfgang | **erledigt 0.2.0:** 5 Fahrzeuge, Eigentum Wolfgang Preier |
| O-03 | Fahren Mitarbeiter? | – | Wolfgang | **erledigt 0.2.0:** ja, jeder darf jedes Fahrzeug jederzeit fahren; Vertraulichkeit und Datenschutz gelten vollständig |
| O-04 | Betriebsart | – | Wolfgang | **erledigt 0.2.0:** A und B jetzt, C offen; CRA trotzdem voll eingebaut |
| O-05 | Tesla-Konto: eines für alle Fahrzeuge oder je Fahrer? | eines je Unternehmen | Wolfgang | **erledigt 0.3.0:** ein Konto des Unternehmens auf die Firmen-Mailadresse von Wolfgang Preier (Adresse bewusst nicht im öffentlichen Repository) |
| O-06 | App-Schlüssel mit Rolle `charging_manager`/`vehicle_monitor` koppelbar? | am eigenen Fahrzeug testen | Umsetzung MW 3 | offen |
| O-07 | Server: Büro oder Malama? Ist Malama eine eigene Gesellschaft (dann AVV)? | beide Standorte, Malama Hauptstandort | Wolfgang | **erledigt 0.2.1:** Malama IT GmbH ist eine eigene Gesellschaft (GF Wolfgang Preier, voll zeichnungsberechtigt); AVV zwischen Wolfgang Preier (Einzelunternehmen) und Malama IT GmbH erstellt Wolfgang (V-05) |
| O-08 | ersetzt durch O-25 | – | – | ersetzt |
| O-09 | Telemetrie-Zertifikat: eigene CA oder Let's Encrypt? | eigene CA | Wolfgang | **erledigt 0.4.0:** eigene Offline-CA `ca.tfb.ppc.at` im Büro, Programme `fb-ca` und `fb-zert` ([25](25-eigene-ca.md), ADR-020) |
| O-10 | Domain für Tesla-Registrierung | Unterdomain von ppc.at | Wolfgang | **erledigt 0.3.0:** `tfb.ppc.at`; Telemetrie `tm.tfb.ppc.at`, CA `ca.tfb.ppc.at` (0.4.0) |
| O-11 | Heimladen: Tesla Wall Connector, andere Wallbox mit Zähler, Steckdose? | geeichter Zähler | Wolfgang | offen |
| O-12 | Welche Ladekarten und Fremdanbieter? | für Mail-Erkennung | Wolfgang | offen |
| O-13 | Welche Abos laufen (Premium Connectivity, FSD-Abo)? | – | Wolfgang | offen |
| O-14 | KMB: Wird ein elektronisches Fahrtenbuch mit Journal und Korrekturprotokoll anerkannt? Genügen Ort und PLZ bei Privatfahrten? Monatsabschluss am 15. des Folgemonats ist festgelegt ([06](06-fahrtenbuch-logik.md#korrekturen-und-monatsabschluss)); KMB nur noch zur Kenntnis. | – | KMB | offen |
| O-15 | KMB: Konten, Steuercodes, Format der BMD-Übergabe; PAdES-Siegel auf Exporten nötig? | BuErf wie ShopPlan | KMB | offen |
| O-16 | KMB: 500-km-Regel (halber Sachbezug) ab 2027 für E-Firmenautos? Berechnung und Aufteilung des Sachbezugs bei einem Fahrzeugpool mit wechselnden Fahrern? Taggeld-Sätze | – | KMB | **teilweise erledigt 0.4.1:** LV-Meldung am Monatsende, spätere Änderungen per Aufrollung, individuell, nicht automatisiert; 500-km-Regel, Pool-Aufteilung und Taggeld offen |
| O-17 | Clockify: Datenregion, Vertrag, Übermittlungsgrundlage | EU-Region | Wolfgang | offen |
| O-18 | Kalender: Microsoft 365 oder CalDAV? | Microsoft 365 | Wolfgang | offen |
| O-19 | Native Apps wann? | erst nach S4, PWA zuerst | Wolfgang | offen |
| O-20 | S3XY Commander: gibt es eine Schnittstelle für eigene Knöpfe? | bei enhauto anfragen | Wolfgang | offen |
| O-21 | Liefert Fleet Telemetry ein Signal für ausgelösten Wachmodus? | in `vehicle_data.proto` prüfen | Umsetzung MW 14 | offen |
| O-22 | Qualifizierter Zeitstempel: welcher Anbieter, Kosten? | eigener TSA-Vertrag, `fb-zeitstempel` | Wolfgang | offen |
| O-23 | Eigener Rust-Empfänger für Telemetrie statt Teslas Go-Programm? | frühestens nach einem Jahr stabilen Protokolls | später | offen |
| O-24 | Repository bleibt öffentlich? | ja, enthält keine Geheimnisse und keine internen Adressen | Wolfgang | **erledigt 0.3.0:** öffentlich |
| O-25 | Telemetrie über sedat: TLS-Durchleitung nach SNI (Weg A) oder Client-Zertifikat plus WebSocket (Weg B) in sedat ergänzen? | Weg A in sedat; bis dahin Weg C | Wolfgang (sedat) | **erledigt 0.5.0:** Weg A in sedat 0.3.2 (`[[passthrough]]`, Roadmap P18); Eintrag für `tm.tfb.ppc.at` in [deploy/sedat/tfb.toml](../deploy/sedat/tfb.toml) |
| O-26 | Gibt es einen Betriebsrat? | bestimmt Betriebsvereinbarung oder Einzelzustimmung | Wolfgang | **erledigt 0.2.1:** kein Betriebsrat; Zustimmung aller Fahrer nach § 10 AVRAG liegt vor, Privatfahrten werden mit aufgezeichnet |
| O-27 | Fahrer-Check-in: NFC-Aufkleber in allen 5 Fahrzeugen? | ja, plus PIN auf der Fahrzeug-Seite | Wolfgang | **erledigt 0.3.0:** jedes Fahrzeug hat einen Stammfahrer; ohne andere Angabe fährt er; NFC und PIN melden einen anderen Fahrer für eine Fahrt an und kennzeichnen sie als beruflich ([09](09-anmeldung-zugriffsschutz.md#fahrer-check-in), [06](06-fahrtenbuch-logik.md#korrekturen-und-monatsabschluss)) |
| O-28 | Fahrtenschreiber-Export: gibt es ein Auswerteprogramm, das Fremddaten im Anhang-IC-Aufbau einliest? | JSON/CSV/PDF zuerst | Umsetzung S4 | offen |
| O-29 | Rechtsform: Einzelunternehmen (Privatanteil) oder Gesellschaft? | bestimmt Privatanteil vs. Sachbezug des Inhabers | Wolfgang, KMB | **erledigt 0.2.1:** Einzelunternehmen, alle 5 Fahrzeuge im Betriebsvermögen; Inhaber: Privatanteil, Mitarbeiter: Sachbezug |
