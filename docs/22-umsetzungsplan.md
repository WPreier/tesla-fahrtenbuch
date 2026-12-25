# 22 Umsetzungsplan

**Kurz:** Fünf Stufen in Modulwochen nach dem bewährten Ablauf (KI-Entwicklung mit Cursor, Claude und ChatGPT, Einheits-, Modul- und Praxistests, eigene Sicherheitsprüfung). Nach 6 Modulwochen entsteht das erste prüffähige Fahrtenbuch und der Parallelbetrieb neben TeslaMate beginnt; nach 16 Modulwochen sind Fahrtenbuch, Laden, Bedienung, Integrationen und der Fahrtenschreiber-Export fertig. CRA-Unterlagen entstehen ab Modulwoche 1 mit jedem Release. Alles in Stufe 5 ist Auswahl.

![Stufenplan](../diagramme/04-stufenplan.png)

## Vorab (parallel, ohne Code)

| Kennung | Aufgabe | Wer |
|---|---|---|
| V-01 | Tesla-Entwicklerkonto, App beantragen (Zweck, Scopes, Domain, Datenschutzerklärung); Anleitung und Texte in [deploy/README.md](../deploy/README.md) | Wolfgang |
| V-02 | DNS für `tfb.ppc.at`, `ca.tfb.ppc.at`, `tm.tfb.ppc.at`; Site in seda mit Impressum, Datenschutz und öffentlichem Schlüssel unter `/.well-known/` ([deploy/](../deploy/README.md)) | Wolfgang |
| V-03 | Fragen an KMB (O-14 bis O-16) | Wolfgang, KMB |
| V-04 | Mitarbeiter fahren: Einzelzustimmungen liegen vor (kein Betriebsrat, O-26 erledigt); DSFA **vor** Inbetriebnahme fertigstellen | Wolfgang |
| V-05 | Zwei Standorte vorbereiten: Malama und Büro, WireGuard dazwischen; AVV Wolfgang Preier (Einzelunternehmen) – Malama IT GmbH abschließen | Wolfgang |
| V-06 | Heimladen messen: Wallbox/Zähler klären (O-11) | Wolfgang |
| V-07 | Abrechnungslimit bei Tesla setzen | Wolfgang |
| V-08 | Postfach für Belege anlegen | Wolfgang |
| V-09 | sedat: TLS-Durchleitung nach SNI für die Telemetrie (O-25, Weg A) – **erledigt** in sedat 0.3.2 | Wolfgang (sedat) |
| V-10 | 5 NFC-Aufkleber beschaffen, PIN-Verteilung an die Fahrer planen | Wolfgang |

## Stufe 1: Fahrtenbuch (6 Modulwochen)

| MW | Inhalt | Ergebnis |
|---|---|---|
| 1 | Kopierte Crates `fb-*` bauen und testen, Datenbank und Migrationen (aus `ppc-db`), Journal `fb/1` mit Verschlüsselung je Jahr, CI mit `cargo deny`, OSV und SBOM, CRA-Unterlagen erster Stand | Journal-Tests grün **(erledigt mit 0.6.0)**, erstes versiegeltes CRA-Paket (offen) |
| 2 | `tesla-sim` (Fleet API und Telemetrie-Sender), OAuth und Token-Verwaltung in `fb-fleet` | Simulator **erledigt mit 0.6.0**; Anmeldung am Simulator **erledigt mit 0.13.0**, an Tesla offen |
| 3 | eigene CA mit `fb-ca` und `fb-zert` ([25](25-eigene-ca.md)), fleet-telemetry und Proxy aufsetzen, Schlüssel koppeln, Konfiguration, `fb-ingest` speichert Rohsignale | **echte Daten laufen ein**; `fb-ingest` **am Simulator erledigt mit 0.8.0**, CA, Proxy und echte Fahrzeuge offen |
| 4 | Zustandsmaschine Fahrten, Lückenfahrten, Wiedergabetests | Fahrten erkannt **(am Simulator erledigt mit 0.7.0)**, Wiedergabe echter Daten offen |
| 5 | `fb-geo`, Geozonen, Web-Client in seda, `fb-api` hinter sedat, Passkeys, **Fahrer-Check-in**, Zweck setzen, Erinnerungen über M-Con | Alltag im Browser, jede Fahrt mit Fahrer; Client, `fb-api`, Passkeys, Check-in und Zweck **am Simulator erledigt mit 0.10.0**, `fb-geo` und Erinnerungen offen |
| 6 | Export Fahrtenbuch je Fahrer und Fahrzeug (PDF/A, CSV), Prüfprogramm, lokaler `fb-siegeldienst` mit Transparenz-Log und Zeitstempel | **erstes Monats-Fahrtenbuch** (PDF und CSV **am Simulator erledigt mit 0.11.0**, Signatur, Siegel und Prüfprogramm offen), Gate G1: Parallelbetrieb startet |

## Stufe 2: Laden und Belege (3 Modulwochen)

| MW | Inhalt |
|---|---|
| 7 | Ladeerkennung, Supercharger-Historie und Rechnungs-PDFs, WORM-Ablage |
| 8 | Mail-Import, Upload, PDF-Prüfung, Zuordnung, Abos, Heimladen |
| 9 | Ladeaufstellung, BMD-Übergabe, Prüfung vor dem Export (I-02), öffentliche Prüfseite (I-09) |

Gate G2: vier Wochen Parallelbetrieb erfüllt die Abnahme ([20](20-tests-qualitaet.md#abnahme-parallelbetrieb)), KMB bestätigt das Paket. Ab hier gilt das neue Fahrtenbuch.

## Stufe 3: Bedienung (3 Modulwochen)

| MW | Inhalt |
|---|---|
| 10 | PWA, Web Push, „Meine Daten“, Zugriffsprotokoll |
| 11 | Fahrzeug-Seite mit Kopplung, nur im Stand |
| 12 | Befehle Stufe „erlaubt“ und „zweite Bestätigung“, Limits, Not-Aus |

Gate G3: eigene Sicherheitsprüfung (extern) bestanden; CRA-Unterlagen vollständig und versiegelt.

## Stufe 4: Integrationen (4 Modulwochen)

| MW | Inhalt |
|---|---|
| 13 | Clockify (Abgleich, Webhooks, Vorschläge) |
| 14 | Kalender, Navigation, Fernüberwachung Dienst und Fahrzeuge |
| 15 | Dienstreise und Taggeld (I-01), Fristenplaner (I-05) |
| 16 | Fahrtenschreiber-Export je Fahrer und Fahrzeug (I-19), Grenzübertritte, Tagesdiagramm |

## Stufe 5: Gemeinsam (Auswahl)

| Paket | MW |
|---|---|
| Lagebild | 1 |
| Mehrere Fahrer, Poolfahrzeuge (I-06) | 1 |
| Gemeinsames Lichtspiel | 1 |
| PV-Überschuss, dynamischer Tarif (I-03, I-04) | 1 |
| iPhone-App | 2 |
| Android-App | 2 |
| MCP-Fragen (I-14) | 1 |
| Betriebsart C (Mandanten, AVV, CRA-Dossier, Statusseite) | 2 |

## Kosten im Betrieb (Schätzung, 5 Fahrzeuge)

| Posten | Monat |
|---|---|
| Tesla Fleet API | rund 3,70 USD, damit unter dem Rabatt von 10 USD ([03](03-tesla-schnittstellen.md#schätzung-für-5-fahrzeuge)) |
| Server bei Malama und im Büro | eigene Kosten |
| Qualifizierte Zeitstempel | je nach Anbieter, 1 je Tag |
| Clockify | bestehend |
| NFC-Aufkleber | einmalig, gering |
