# 23 Offene Punkte

Stand 0.1.0. Erledigte Punkte bleiben mit Ergebnis stehen.

| Nr. | Frage | Vorschlag | Wer | Status |
|---|---|---|---|---|
| O-01 | Produktname: „tesla-fahrtenbuch“ enthält eine fremde Marke | Repository-Name bleibt; Produkt z. B. „PPC Fahrtenbuch – für Tesla-Fahrzeuge“, kein Tesla-Logo | Wolfgang | offen |
| O-02 | Wie viele Fahrzeuge, wem zugeordnet (Betrieb, privat, GmbH)? | – | Wolfgang | offen |
| O-03 | Fahren Mitarbeiter? Gibt es einen Betriebsrat? | bestimmt BV oder Zustimmung, DSFA | Wolfgang | offen |
| O-04 | Betriebsart: nur selbst (A), Open Source (B), später gehostet (C)? | A und B jetzt, C offenhalten | Wolfgang | offen |
| O-05 | Tesla-Konto: eines für alle Fahrzeuge oder je Fahrer? | eines je Unternehmen | Wolfgang | offen |
| O-06 | App-Schlüssel mit Rolle `charging_manager`/`vehicle_monitor` koppelbar? | am eigenen Fahrzeug testen | Umsetzung MW 3 | offen |
| O-07 | Server: Büro oder Malama? | Malama mit AVV, Sicherung im Büro | Wolfgang | offen |
| O-08 | Kann sedat Telemetrie per SNI durchleiten (TLS-Passthrough)? | sonst eigener Port | sedat | offen |
| O-09 | Telemetrie-Zertifikat: eigene CA oder Let's Encrypt? | eigene Offline-CA | Wolfgang | offen |
| O-10 | Domain für Tesla-Registrierung | Unterdomain von ppc.at | Wolfgang | offen |
| O-11 | Heimladen: Tesla Wall Connector, andere Wallbox mit Zähler, Steckdose? | geeichter Zähler | Wolfgang | offen |
| O-12 | Welche Ladekarten und Fremdanbieter? | für Mail-Erkennung | Wolfgang | offen |
| O-13 | Welche Abos laufen (Premium Connectivity, FSD-Abo)? | – | Wolfgang | offen |
| O-14 | KMB: Wird ein elektronisches Fahrtenbuch mit Journal und Korrekturprotokoll anerkannt? Genügen Ort und PLZ bei Privatfahrten? | – | KMB | offen |
| O-15 | KMB: Konten, Steuercodes, Format der BMD-Übergabe; PAdES-Siegel auf Exporten nötig? | BuErf wie ShopPlan | KMB | offen |
| O-16 | KMB: 500-km-Regel (halber Sachbezug) ab 2027 auch für E-Firmenautos? Taggeld-Sätze | – | KMB | offen |
| O-17 | Clockify: Datenregion, Vertrag, Übermittlungsgrundlage | EU-Region | Wolfgang | offen |
| O-18 | Kalender: Microsoft 365 oder CalDAV? | Microsoft 365 | Wolfgang | offen |
| O-19 | Native Apps wann? | erst nach S4, PWA zuerst | Wolfgang | offen |
| O-20 | S3XY Commander: gibt es eine Schnittstelle für eigene Knöpfe? | bei enhauto anfragen | Wolfgang | offen |
| O-21 | Liefert Fleet Telemetry ein Signal für ausgelösten Wachmodus? | in `vehicle_data.proto` prüfen | Umsetzung MW 14 | offen |
| O-22 | Qualifizierter Zeitstempel: welcher Anbieter, Kosten? | über ppc-sealservice | Wolfgang | offen |
| O-23 | Eigener Rust-Empfänger für Telemetrie statt Teslas Go-Programm? | frühestens nach einem Jahr stabilen Protokolls | später | offen |
| O-24 | Repository bleibt öffentlich? | ja, enthält keine Geheimnisse und keine internen Adressen | Wolfgang | offen |
