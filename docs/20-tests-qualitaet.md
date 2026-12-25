# 20 Tests und Qualität

**Kurz:** Weil echte Fahrten teuer und langsam zu testen sind, bekommt das Projekt zuerst einen **Fleet-API- und Telemetrie-Simulator** `tesla-sim`, aufgebaut nach dem Vorbild von ShopTest (simulierte Zeit, Szenarien), aber als eigener Code in diesem Repository. Damit laufen Fahrten, Funklöcher, Ladevorgänge und Rechnungen als wiederholbare Szenarien mit Testuhr. Abgenommen wird mit vier Wochen Parallelbetrieb neben TeslaMate.

## Testebenen

| Ebene | Inhalt | Werkzeug |
|---|---|---|
| Einheit | Zustandsmaschine, Hash-Kette, Rechnungserkennung, Rechtestufen | `cargo test`, `proptest` |
| Eigenschaften | „km-Stand nie rückwärts“, „jede Fahrt hat ein Ende“, „Journal-Neuaufbau ergibt dieselben Sichten“ | `proptest` |
| Wiedergabe | echte Rohsignale einer Woche (anonymisiert) erneut einspielen, Ergebnis gegen Erwartung | eigener Player, Testuhr `fb-uhr` |
| Simulator | `tesla-sim`: Fleet API (OAuth, Ladehistorie, Rechnungen, Befehle mit Limits und Fehlern) und Telemetrie-Sender mit mTLS | [tesla-sim](../crates/tesla-sim/README.md) (seit 0.6.0), geprüft gegen Teslas `fleet-telemetry` |
| Datenbank | Trigger, Rollen, Event-Trigger, Migration vor/zurück | Wegwerf-Cluster über `FB_TEST_DATABASE_URL`, in der CI Pflicht |
| Oberfläche | Hauptabläufe, Fahrzeug-Seite, Barrierefreiheit | Regeln und Rechte in `fb-api` automatisch (seit 0.10.0); der Browser bisher von Hand mit Playwright und virtuellem Passkey, axe-core offen |
| Sicherheit | Anmeldung, Rechte, Befehlsstufen, CSRF, Header | eigene Angriffsproben, OWASP ZAP |
| Fuzzing | Protobuf-Decoder, PDF-Prüfung, CSV/BMD, IMAP, Clockify-Webhook | `cargo-fuzz` |
| Export | Inhalt, Summen, Schutz privater Fahrten, bytegleiche Wiederholung automatisch (seit 0.11.0); PDF/A bei jeder Erzeugung durch `krilla`, zusätzlich vor einem Release von Hand mit veraPDF | `crates/fb-export/tests` |
| Last | 10 Fahrzeuge × 1 Jahr Signale in 1 Stunde einspielen | `goose` |

## Prüfung bei jeder Änderung

Die CI ([pruefung.yml](../.github/workflows/pruefung.yml)) läuft bei jedem Pull Request, nach jeder Übernahme in `main` und jeden Montag:

| Lauf | Inhalt |
|---|---|
| Tests | Format, Clippy ohne Warnungen, alle Tests mit PostgreSQL und Teslas `fleet-telemetry`, Abgleich von `site/` mit den Texten |
| Bau unter Windows | der ganze Workspace lässt sich übersetzen; Tests laufen dort nicht |
| Lizenzen, Schwachstellen, SBOM | `cargo deny`, OSV, Stückliste als Artefakt `sbom` |

Übernommen wird nur, wenn alle drei grün sind. Am eigenen Rechner:

```sh
export FB_TEST_DATABASE_URL="host=/pfad/zum/socket user=postgres"   # Wegwerf-Cluster
export FLEET_TELEMETRY_BIN=/pfad/fleet-telemetry                    # siehe crates/tesla-sim/README.md
cargo test --workspace --locked
```

Ohne diese Variablen werden die betroffenen Tests übersprungen; ohne Datenbank gilt das nur außerhalb der CI.

## Pflichtszenarien

| Kennung | Szenario | Erwartung |
|---|---|---|
| T-FAHRT-01 | normale Fahrt D → P | eine Fahrt, km aus km-Stand |
| T-FAHRT-02 | Funkloch 30 Minuten während der Fahrt | keine Lücke, Puffer wird nachgeliefert |
| T-FAHRT-03 | Tiefgarage 3 Stunden | Lückenfahrt mit km vorher/nachher |
| T-FAHRT-04 | Ampel in P für 40 s | zwei Fahrten, Vorschlag zum Zusammenführen |
| T-FAHRT-05 | doppelte Nachrichten | keine doppelte Fahrt |
| T-FAHRT-06 | gefälschte VIN | abgelehnt, Alarm |
| T-EMPF-01 | Datenbank fällt aus | keine Bestätigung ans Fahrzeug, danach vollständig |
| T-EMPF-02 | `fb-ingest` stürzt mitten im Empfang ab | nichts verloren, nichts doppelt |
| T-EMPF-03 | Fahrt zu einem abgeschlossenen Monat | zurückgestellt, Alarm, folgende Nachrichten laufen weiter |
| T-LADEN-01 | Supercharger mit Rechnung | Ladevorgang, Sitzung, PDF zugeordnet |
| T-LADEN-02 | Gratis-Sitzung | Vermerk, kein Fehler |
| T-LADEN-03 | Heimladen mit Wallbox-Daten | kWh aus Netz, Bewertung mit BMF-Satz |
| T-BELEG-01 | Mail mit PDF eines Fremdanbieters | Beleg erfasst, Prüfliste bei Unsicherheit |
| T-BELEG-02 | PDF mit JavaScript | abgelehnt |
| T-JOU-01 | UPDATE/DELETE im Journal als Superuser | scheitert |
| T-JOU-02 | Siegel fehlt | Alarm, Prüfprogramm rot |
| T-JOU-03 | Jahresschlüssel vernichtet | Kette prüfbar, Inhalt nicht lesbar |
| T-BEF-01 | Entriegeln ohne frische Bestätigung | abgelehnt |
| T-BEF-02 | sechster Ladebefehl am Tag | vom Dienst abgelehnt |
| T-BEF-03 | Journal nicht erreichbar | Befehl wird nicht gesendet |
| T-AUTO-01 | Fahrzeug-Seite während der Fahrt | keine Eingabe möglich |
| T-LAGE-01 | Lagebild außerhalb der Arbeitszeit | keine Position |
| T-DSGVO-01 | Datenauskunft | vollständig, nur eigene Daten |
| T-EXP-01 | Monatsexport | PDF/A gültig, Summen stimmen (seit 0.11.0); Signatur gültig (offen) |
| T-FAHRER-01 | Fahrer A meldet sich per NFC an, fährt, Fahrer B übernimmt dasselbe Fahrzeug | zwei Fahrten, richtig zugeordnet; B sieht A's Fahrt nicht |
| T-FAHRER-02 | Fahrt ohne Check-in | Stammfahrer, privat; Fahrer sieht sie auf seiner Fahrerseite |
| T-FAHRER-03 | Fahrer hat zur selben Zeit Fahrten mit zwei Fahrzeugen | `fb-verify` meldet Widerspruch, Fahrt an die Verwaltung |
| T-FAHRER-04 | Fahrer versucht auf der Fahrerseite das Fahrzeug einer Fahrt zu ändern | abgelehnt, protokolliert |
| T-KORR-01 | Ziel, Text, privat/beruflich ändern, Fahrt hinzufügen, „ignorieren“ vor dem Abschluss | je ein Ereignis, Original sichtbar, Summen ohne ignorierte Fahrten |
| T-KORR-02 | Koordinaten ändern oder Fahrt löschen | abgelehnt, auch für die Verwaltung |
| T-ABSCHLUSS-01 | Änderung an einem abgeschlossenen Monat | abgelehnt; `fb-verify` erkennt eingeschleustes Ereignis im Journal |
| T-ABSCHLUSS-02 | Verwaltung schließt bis 15. nicht ab | Dienst schließt am 15. um 24 Uhr selbst ab, offene Punkte gekennzeichnet |
| T-CA-01 bis T-CA-05 | eigene CA | siehe [25](25-eigene-ca.md#tests) |
| T-SPR-01 bis T-SPR-04 | Texte und Seiten in allen Sprachen | siehe [26](26-sprachen.md#tests) |
| T-TACHO-01 | Fahrtenschreiber-Export eines Monats mit Grenzübertritt | Tätigkeiten, Orte, Grenzübertritt mit Zeit und km, Signatur gültig |
| T-UMSCHALT-01 | Ausfall Malama während einer Fahrt | Umschaltung unter 30 Minuten, keine verlorene Fahrt, Journal gegen Siegel grün |
| T-CRA-01 | Start mit Beispiel-Geheimnis in der Konfiguration | Dienst startet nicht |
| T-CRA-02 | Release-Bau | SBOM, VEX, Matrix vorhanden; Hashes bei ppc-sealservice eingereicht |

## Abnahme (Parallelbetrieb)

- Jede von TeslaMate erkannte Fahrt existiert auch hier; Abweichung beim km-Stand höchstens 0,1 km.
- Jede Supercharger-Sitzung hat ihre Rechnung.
- km-Stand lückenlos vom Monatsanfang bis Monatsende.
- Prüfprogramm grün; manuelles UPDATE im Journal scheitert.
- Tesla-Kosten unter dem monatlichen Rabatt.
- KMB bestätigt, dass Export und BMD-Paket verwendbar sind.
