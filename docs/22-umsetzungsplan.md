# 22 Umsetzungsplan

**Kurz:** Fünf Stufen in Modulwochen nach dem bewährten Ablauf (KI-Entwicklung mit Cursor, Claude und ChatGPT, Einheits-, Modul- und Praxistests, eigene Sicherheitsprüfung). Nach 6 Modulwochen entsteht das erste prüffähige Fahrtenbuch und der Parallelbetrieb neben TeslaMate beginnt; nach 15 Modulwochen sind Fahrtenbuch, Laden, Bedienung und Integrationen fertig. Alles in Stufe 5 ist Auswahl.

![Stufenplan](../diagramme/04-stufenplan.png)

## Vorab (parallel, ohne Code)

| Kennung | Aufgabe | Wer |
|---|---|---|
| V-01 | Tesla-Entwicklerkonto, App beantragen (Zweck, Scopes, Domain, Datenschutzerklärung) | Wolfgang |
| V-02 | Domain und Namen festlegen (O-01), öffentlicher Schlüssel unter `/.well-known/` | Wolfgang |
| V-03 | Fragen an KMB (O-14 bis O-16) | Wolfgang, KMB |
| V-04 | Fahren Mitarbeiter? Dann Betriebsvereinbarung bzw. Zustimmung und DSFA vor Inbetriebnahme | Wolfgang |
| V-05 | Server und Standort festlegen (O-07) | Wolfgang, Malama |
| V-06 | Heimladen messen: Wallbox/Zähler klären (O-11) | Wolfgang |
| V-07 | Abrechnungslimit bei Tesla setzen | Wolfgang |
| V-08 | Postfach für Belege anlegen | Wolfgang |

## Stufe 1: Fahrtenbuch (6 Modulwochen)

| MW | Inhalt | Ergebnis |
|---|---|---|
| 1 | Workspace, Abhängigkeiten `ppc-*`, Datenbank, Journal mit Verschlüsselung je Jahr, Siegel, CI mit cargo-deny und SOVECA | Journal-Tests grün |
| 2 | `tesla-sim` (Fleet API und Telemetrie-Sender), OAuth und Token-Verwaltung in `fb-fleet` | Anmeldung am Simulator und an Tesla |
| 3 | fleet-telemetry und Proxy aufsetzen, Schlüssel koppeln, Konfiguration, `fb-ingest` speichert Rohsignale | **echte Daten laufen ein** |
| 4 | Zustandsmaschine Fahrten, Lückenfahrten, Wiedergabetests | Fahrten erkannt |
| 5 | `fb-geo`, Geozonen, Web-Oberfläche mit Passkey, Zweck setzen, Erinnerungen über M-Con | Alltag im Browser |
| 6 | Export Fahrtenbuch (PDF/A, CSV), Prüfprogramm, Tageswurzel an ppc-sealservice | **erstes Monats-Fahrtenbuch**, Gate G1: Parallelbetrieb startet |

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

Gate G3: eigene Sicherheitsprüfung (extern) bestanden.

## Stufe 4: Integrationen (3 Modulwochen)

| MW | Inhalt |
|---|---|
| 13 | Clockify (Abgleich, Webhooks, Vorschläge) |
| 14 | Kalender, Navigation, Fernüberwachung Dienst und Fahrzeuge |
| 15 | Dienstreise und Taggeld (I-01), Fristenplaner (I-05) |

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

## Kosten im Betrieb (Schätzung, 2 Fahrzeuge)

| Posten | Monat |
|---|---|
| Tesla Fleet API | 0 € bei Nutzung unter dem Rabatt von 10 USD |
| Server bei Malama oder eigener | nach Angebot bzw. Strom |
| Qualifizierte Zeitstempel | je nach Anbieter, 1 je Tag |
| Clockify | bestehend |
