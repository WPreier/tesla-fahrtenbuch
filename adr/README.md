# Architekturentscheidungen

Jede Entscheidung mit Kontext, Entscheidung, Folgen. Status: **angenommen** (gilt für den Vorab-Plan), **vorgeschlagen** (wartet auf Bestätigung), **ersetzt**.

| Nr. | Titel | Status |
|---|---|---|
| [ADR-001](#adr-001-eigenbau-statt-fork) | Eigenbau statt Fork von TeslaMate | angenommen |
| [ADR-002](#adr-002-nur-offizielle-tesla-schnittstellen) | Nur offizielle Tesla-Schnittstellen | angenommen |
| [ADR-003](#adr-003-rust-und-wiederverwendung) | Rust und Wiederverwendung der `ppc-*`-Bibliotheken | **ersetzt** durch ADR-013 |
| [ADR-004](#adr-004-teslas-go-programme-und-lokaler-bus) | Teslas Go-Programme zuerst, lokaler MQTT-Bus | vorgeschlagen, Bus **ersetzt** durch ADR-022 |
| [ADR-005](#adr-005-journal-als-einzige-wahrheit) | Journal als einzige Wahrheit, Sichten neu berechenbar | angenommen |
| [ADR-006](#adr-006-adressen-und-karten-selbst) | Adressen und Karten ohne Fremddienst | vorgeschlagen |
| [ADR-007](#adr-007-löschen-über-jahresschlüssel) | Löschen über Jahresschlüssel | vorgeschlagen |
| [ADR-008](#adr-008-passkeys-zuerst) | Passkeys zuerst, TOTP als Rückfall | angenommen |
| [ADR-009](#adr-009-befehle-nach-rechtestufen) | Befehle nach Rechtestufen, Journal vor Senden | angenommen |
| [ADR-010](#adr-010-hybride-siegel-öffentlich-nur-tageswurzel) | Hybride Siegel, öffentlich nur Tageswurzel | angenommen, Ort geändert durch ADR-014 |
| [ADR-011](#adr-011-pwa-zuerst) | PWA zuerst, native Apps später | vorgeschlagen |
| [ADR-012](#adr-012-apache-20-ohne-agpl-code) | Apache-2.0 ohne AGPL-Code | angenommen |
| [ADR-013](#adr-013-kopieren-statt-einbinden) | Kopieren statt Einbinden | angenommen (0.2.0) |
| [ADR-014](#adr-014-siegel-und-transparenz-lokal) | Siegel und Transparenz lokal, ppc-sealservice nur für CRA | angenommen (0.2.0) |
| [ADR-015](#adr-015-web-client-in-seda-dienste-an-sedat) | Web-Client in seda, Dienste an sedat | angenommen (0.2.0) |
| [ADR-016](#adr-016-cra-von-anfang-an) | CRA von Anfang an | angenommen (0.2.0) |
| [ADR-017](#adr-017-zwei-standorte) | Zwei Standorte | angenommen (0.2.0) |
| [ADR-018](#adr-018-fahrer-check-in) | Fahrer-Check-in | angenommen (0.2.0), geändert 0.3.0 |
| [ADR-019](#adr-019-änderbar-bis-zum-monatsabschluss) | Änderbar bis zum Monatsabschluss | angenommen (0.3.0), geändert 0.4.0 |
| [ADR-020](#adr-020-eigene-offline-ca-für-die-telemetrie) | Eigene Offline-CA für die Telemetrie | angenommen (0.4.0) |
| [ADR-021](#adr-021-mehrsprachige-oberflächen) | Mehrsprachige Oberflächen | angenommen (0.5.1) |
| [ADR-022](#adr-022-direkte-annahme-ohne-bus) | Direkte Annahme ohne Bus | vorgeschlagen (0.8.0) |
| [ADR-023](#adr-023-exporte-mit-kleinem-eigenem-schriftsatz-statt-typst) | Exporte mit kleinem eigenem Schriftsatz statt Typst | vorgeschlagen (0.11.0) |
| [ADR-024](#adr-024-tesla-zugang-in-einem-eigenen-dienst) | Tesla-Zugang in einem eigenen Dienst | vorgeschlagen (0.13.0) |

## ADR-001 Eigenbau statt Fork

**Kontext:** TeslaMate ist ausgereift, steht aber seit Februar 2026 unter AGPL, nutzt die Owner API, hat keine Anmeldung und kein Fahrtenbuch-Modell. Die Markenrichtlinie verlangt bei Weitergabe eine Umbenennung.
**Entscheidung:** Neubau in Rust nach eigener Spezifikation; TeslaMate dient nur als fachliches Vorbild.
**Folgen:** mehr Anfangsaufwand, dafür passende Datenhaltung, Sicherheit und Lizenz; Parallelbetrieb mit TeslaMate als Abnahme.

## ADR-002 Nur offizielle Tesla-Schnittstellen

**Kontext:** Die Owner API wird seit Juni 2026 abgeriegelt; Tesla behält sich vor, Entwickler bei Nutzung nicht unterstützter Schnittstellen zu sperren.
**Entscheidung:** Fleet API, Fleet Telemetry und Vehicle-Command-Proxy.
**Folgen:** Pay-per-use-Kosten (unter dem Rabatt bei wenigen Fahrzeugen), eigener öffentlicher Telemetrie-Server, virtueller Schlüssel im Fahrzeug.

## ADR-003 Rust und Wiederverwendung

**Kontext:** Vorgabe ohne Python und PHP; PPCShop enthält Journal, Siegel, Signierdienst, Zeitstempel, WORM und PDF/A.
**Entscheidung:** Eigene Dienste in Rust 2024; `ppc-*`-Bibliotheken per Git-Abhängigkeit mit festem Tag.
**Folgen:** gemeinsame Pflege; Änderungen an `ppc-*` gehen als Pull-Request an PPCShop.
**Ersetzt (0.2.0):** Rust bleibt; die Bibliotheken werden nicht eingebunden, sondern kopiert (ADR-013).

## ADR-004 Teslas Go-Programme und lokaler Bus

**Kontext:** Der Telemetrie-Empfänger muss mit dem Protokoll Schritt halten; Tesla pflegt `fleet-telemetry` und `vehicle-command`.
**Entscheidung:** Beide Programme aus fixierten Commits selbst bauen; Weitergabe der Telemetrie über einen lokalen MQTT-Broker (nur Loopback, Passwort je Teilnehmer).
**Folgen:** zwei Go-Programme im Betrieb; Neubau bei jedem Go-Sicherheitsupdate. Alternative ZeroMQ über Unix-Socket bleibt möglich.
**Ersetzt (0.8.0):** Die Go-Programme bleiben; statt des MQTT-Brokers nimmt `fb-ingest` die Nachrichten selbst an (ADR-022).

## ADR-005 Journal als einzige Wahrheit

**Kontext:** Das Finanzamt verlangt Nachvollziehbarkeit aller Änderungen.
**Entscheidung:** Alle fachlichen Ereignisse ins nur anhängbare Journal; Fahrten, Ladevorgänge, Exporte sind Sichten.
**Folgen:** Korrekturen sind neue Ereignisse; jede Sicht kann neu aufgebaut und geprüft werden.

## ADR-006 Adressen und Karten selbst

**Kontext:** TeslaMate schickt Koordinaten an OpenStreetMap; Nominatim und Photon brauchen Python bzw. Java.
**Entscheidung:** `fb-geo` in Rust aus OSM-Auszügen (R-Baum), Karten als selbst erzeugte PMTiles über seda.
**Folgen:** monatlicher Import; Adressqualität abhängig von OSM-Hausnummern; keine Koordinaten an Dritte.

## ADR-007 Löschen über Jahresschlüssel

**Kontext:** Unveränderliches Journal und Löschpflicht nach Ablauf der Aufbewahrung widersprechen sich.
**Entscheidung:** Nutzlast je Jahr und Mandant verschlüsselt; Hash über das Chiffrat; Vernichtung des Jahresschlüssels löscht den Inhalt.
**Folgen:** Kette bleibt prüfbar; Schlüsselverwaltung wird kritisch (TPM, Sicherung auf zwei Sicherheitsschlüsseln).

## ADR-008 Passkeys zuerst

**Kontext:** Standortdaten und Fahrzeugbefehle verlangen starke Anmeldung.
**Entscheidung:** Passkeys (WebAuthn) als Standard, TOTP mit starkem Passwort als Rückfall, keine SMS; Fahrzeug-Browser über Kopplung.
**Folgen:** zwei Passkeys je Person nötig; Wiederherstellung über Verwaltung.

## ADR-009 Befehle nach Rechtestufen

**Kontext:** TeslaMateApi erlaubt nach Freigabe auch Entriegeln und Keyless Driving.
**Entscheidung:** Stufen erlaubt / zweite Bestätigung / gesperrt; jeder Befehl erst ins Journal, dann senden; Schlüsselrolle im Fahrzeug minimal.
**Folgen:** etwas umständlicher für seltene Befehle, dafür kein Öffnen ohne frische Bestätigung.

## ADR-010 Hybride Siegel, öffentlich nur Tageswurzel

**Kontext:** Siegel müssen langfristig prüfbar sein; Ereigniszahlen verraten Bewegungen.
**Entscheidung:** Ed25519 + ML-DSA-65 (beide gültig), qualifizierter Zeitstempel; an das öffentliche Transparenz-Log geht nur die Merkle-Wurzel des Tages.
**Folgen:** öffentliche Prüfbarkeit ohne Rückschluss auf Fahrten.

## ADR-011 PWA zuerst

**Kontext:** ShopPlan hat native Apps auf später verschoben; die meisten Funktionen gehen im Browser.
**Entscheidung:** PWA in Stufe 3; native Apps (SwiftUI, Jetpack Compose, Rust-Kern über UniFFI) in Stufe 5 für Widgets, Sprachbefehle, Live-Aktivitäten.
**Folgen:** früher nutzbar; App-Stores erst bei echtem Mehrwert.

## ADR-012 Apache-2.0 ohne AGPL-Code

**Kontext:** Das Repository ist unter Apache-2.0 angelegt; TeslaMate ist AGPL.
**Entscheidung:** Kein Code aus TeslaMate; Code aus TeslaMateApi (MIT) nur mit Hinweis; Tesla-Programme Apache-2.0.
**Folgen:** freie Nutzung durch Dritte, auch kommerziell; Hinweise in NOTICE.

## ADR-013 Kopieren statt Einbinden

**Kontext:** Vorgabe: so wenig Abhängigkeiten und Vernetzung wie möglich. Eingebundene Bibliotheken zwingen dazu, vor jedem Update die Verbindungen zu prüfen.
**Entscheidung:** Benötigter Code aus PPCShop und ppc-sealservice wird als eigene Crates `fb-*` kopiert; Vorlagen, die noch angepasst werden, liegen in `uebernahme/`. Keine Git- oder Pfad-Abhängigkeit zu anderen Repositories.
**Folgen:** jede App wird für sich aktualisiert; Sicherheitskorrekturen im Ursprung werden je Quartal und bei Meldungen von Hand nachgezogen ([crates/HERKUNFT.md](../crates/HERKUNFT.md)).

## ADR-014 Siegel und Transparenz lokal

**Kontext:** ppc-sealservice soll nur CRA-Unterlagen aufnehmen, keine lokalen Daten.
**Entscheidung:** Tagessiegel, Transparenz-Log (`fb-log`) und qualifizierter Zeitstempel laufen im eigenen `fb-siegeldienst`; der Checkpoint wird über seda veröffentlicht. ppc-sealservice versiegelt nur SBOM, VEX, Risikobewertung, Konformitätserklärung und Testberichte je Release.
**Folgen:** keine Verbindung zwischen Fahrtenbuchdaten und ppc-sealservice; eigener TSA-Vertrag nötig.

## ADR-015 Web-Client in seda, Dienste an sedat

**Kontext:** seda und sedat sollen genutzt, aber nicht eingebunden werden.
**Entscheidung:** Der Web-Client ist ein statischer Client in einer eigenen seda-Site; jeder aktive Dienst hängt als Upstream auf `127.0.0.1` hinter sedat. Konfiguration in `deploy/seda/` und `deploy/sedat/`.
**Folgen:** kein seda- oder sedat-Code im Repository; für die Telemetrie braucht sedat eine TLS-Durchleitung oder Client-Zertifikate (O-25).

## ADR-016 CRA von Anfang an

**Kontext:** Rechtlich gilt der CRA erst bei geschäftlichem Angebot; was noch kommt, ist offen.
**Entscheidung:** Alle Herstellerpflichten werden ab Modulwoche 1 erfüllt und je Release dokumentiert ([cra/](../cra/)).
**Folgen:** etwas Mehraufwand je Release; ein späteres Angebot braucht keinen Umbau.

## ADR-017 Zwei Standorte

**Kontext:** Server bei Malama und im Büro, beide von Wolfgang Preier betrieben.
**Entscheidung:** Malama ist Hauptstandort, das Büro hält Replica, WORM-Kopie und Sicherung; Umschalten per DNS.
**Folgen:** Umschaltprobe je Quartal; Fahrzeuge puffern die Umschaltzeit.

## ADR-018 Fahrer-Check-in

**Kontext:** 5 Fahrzeuge, jeder darf jedes fahren; das Fahrzeug liefert keinen verlässlichen Fahrer.
**Entscheidung (0.3.0):** Jedes Fahrzeug hat einen Stammfahrer; ohne andere Angabe fährt er, und die Fahrt gilt als privat. Mit NFC und PIN meldet sich jeder Fahrer an jedem Fahrzeug für eine Fahrt an, die dann als beruflich gilt. Die Fahrzeugseite (nur Verwaltung) zeigt und ändert die Zuordnung, die Fahrerseite zeigt das Fahrzeug nur an.
**Folgen:** keine Fahrt ohne Fahrer; vergessene Anmeldungen werden bis zum Monatsabschluss korrigiert (ADR-019); ersetzt die Fassung 0.2.0 mit „Fahrer offen“.

## ADR-019 Änderbar bis zum Monatsabschluss

**Kontext:** Fahrer tragen Zweck und Einstufung oft später nach; das Finanzamt verlangt geschlossene Form und erkennbare Änderungen.
**Entscheidung:** Texte, Ziele, privat/beruflich, neue Fahrten und „ignorieren“ sind bis zum Monatsabschluss am 15. des Folgemonats möglich (0.4.0; zuvor übernächster Monat), jeweils als neues Ereignis. Löschen und Ändern von Koordinaten, Zeiten und km-Ständen sind nie möglich. Der Abschluss versiegelt den Monat endgültig.
**Folgen:** Korrekturprotokoll im Export; `fb-verify` lehnt Ereignisse zu abgeschlossenen Monaten ab; Monatsabschluss automatisch am 15., falls die Verwaltung nicht vorher abschließt.

## ADR-020 Eigene Offline-CA für die Telemetrie

**Kontext:** Die Fahrzeuge vertrauen genau der Root im Feld `ca` ihrer Telemetrie-Konfiguration; öffentliche Zertifikate laufen ab 2027 nur noch 100 bzw. 64 Tage und erscheinen in Certificate-Transparency-Logs.
**Entscheidung:** Eigene CA `ca.tfb.ppc.at`, versteckt und ohne Netz im Büro, Root-Schlüssel auf Hardware-Schlüsseln; sie signiert die Serverzertifikate für `tm.tfb.ppc.at` je Standort. Öffentlich sind nur Root, Sperrliste und Richtlinie über seda. Programme `fb-ca` (offline) und `fb-zert` (Server) im Repository.
**Folgen:** Fahrzeugkonfiguration ändert sich nur bei neuer Root; jährliche Erneuerung per USB-Stick; ein Vorfall am Root-Schlüssel braucht eine neue Konfiguration für alle Fahrzeuge ([25](../docs/25-eigene-ca.md)).

## ADR-021 Mehrsprachige Oberflächen

**Kontext:** Alle Oberflächen sollen auf Deutsch und Englisch vorliegen und auf die übrigen großen EU-Sprachen vorbereitet sein. seda liefert nur Dateien aus, die Seiten kommen ohne JavaScript aus, und Python ist ausgeschlossen (N-09).
**Entscheidung (0.5.1):** Texte liegen je Sprache als JSON in `texte/`, getrennt vom Aufbau. `fb-site` (Rust) erzeugt daraus alle Seiten vorab; `fb-texte` liefert die Meldungen der Programme. Deutsch ist maßgeblich und behält seine Adressen, Englisch ist der Ersatz für fehlende Übersetzungen, immer für den ganzen Seiteninhalt.
**Folgen:** `site/` wird nicht mehr von Hand geändert; Betreiberangaben stehen nur noch in `texte/angaben.json`; jede Textänderung braucht einen Neubau, den ein Test erzwingt. Details in [Kapitel 26](../docs/26-sprachen.md).

## ADR-022 Direkte Annahme ohne Bus

**Kontext:** Beim Bau von `fb-ingest` wurden die Ausgänge von `fleet-telemetry` 0.10.2 im Quelltext geprüft.

| Ausgang | Befund |
|---|---|
| MQTT | sendet jedes Feld einzeln, nur mit dem Wert, **ohne Messzeit**. Nachgelieferte Daten aus einem Funkloch bekämen die Ankunftszeit; Fahrten wären falsch |
| ZeroMQ | sendet die ganze Nachricht, bestätigt sie dem Fahrzeug aber auch, wenn niemand zuhört; bei einem Neustart gehen Fahrten verloren |
| Redis | sendet die ganze Nachricht und bestätigt sie mit `reliable_ack_sources` erst nach der Antwort der Gegenseite |
| Kafka, Kinesis, Pub/Sub | eigener Cluster bzw. fremde Cloud |

**Entscheidung (0.8.0):** `fleet-telemetry` benutzt den Redis-Ausgang, die Gegenseite ist aber kein Redis, sondern `fb-ingest` selbst. Es versteht die zwei nötigen Befehle (`PING`, `PUBLISH`) auf einem Unix-Socket und antwortet erst, wenn Rohsignal, Zustand und Buchung in einer Transaktion gespeichert sind. Mosquitto entfällt.
**Folgen:** ein Fremdprogramm und ein Passwort weniger; Zwischenspeicher bei Störungen ist allein das Fahrzeug (Puffer siehe [Kapitel 03](../docs/03-tesla-schnittstellen.md)); fällt `fb-ingest` aus, startet auch `fleet-telemetry` nicht neu. Bei jeder neuen Version von `fleet-telemetry` muss der durchgehende Test bestehen; er läuft in der CI. Für Home Assistant (S5) bräuchte es später einen eigenen, gefilterten Ausgang.

## ADR-023 Exporte mit kleinem eigenem Schriftsatz statt Typst

**Kontext:** Geplant war Typst als Bibliothek wie in `ppc-docgen` (PPCShop). Beim Einbau kamen damit rund 200 zusätzliche Pakete ins Programm; OSV meldete dazu zwei Schwachstellen mit CVSS 7,5 (`quick-xml`) und sechs nicht mehr gepflegte Pakete. Für Listen und Summen braucht es davon fast nichts.
**Entscheidung (0.11.0):** `fb-export` setzt Absätze und Tabellen selbst (`satz.rs`) und schreibt das PDF mit `krilla`, derselben PDF-Bibliothek, die auch Typst verwendet. `krilla` lehnt ab, was PDF/A-3b verletzt. Schrift ist Source Sans 3 (SIL OFL 1.1), sie liegt im Repository.
**Folgen:** keine Ausnahmen in der Schwachstellenprüfung; kürzerer Bau; `rust-version` steigt auf 1.92. Kein Blocksatz, keine Silbentrennung; Zeichen außerhalb der Schrift (etwa Emojis) erscheinen im PDF als „?“, in der CSV unverändert. Für aufwendige Dokumente wäre neu zu entscheiden.

## ADR-024 Tesla-Zugang in einem eigenen Dienst

**Kontext:** Mit dem Refresh-Token lassen sich Standort und Ladehistorie aller Fahrzeuge abrufen. `fb-api` nimmt Anfragen aus dem Internet an und wäre der falsche Ort dafür. Nach der Zustimmung kommt der Browser außerdem von Teslas Seite zurück, ohne das Sitzungscookie (`SameSite=Strict`).
**Entscheidung (0.13.0):** Nur `fb-fleet` spricht mit Tesla und liest die Token; es nimmt selbst keine Verbindungen an. `fb-api` legt den Anmeldecode verschlüsselt als Auftrag in die Datenbank und darf ihn danach nicht mehr lesen. Der Rücksprung leitet nur in die Oberfläche weiter, die Code und Zeichen mit gültiger Sitzung einreicht.
**Folgen:** `fb-api` bleibt ohne Zugang zum Netz; kein weiterer Weg in sedat; der Code steht im Browser nur hinter `#`. Aufträge werden im Abstand von zwei Sekunden abgeholt.
