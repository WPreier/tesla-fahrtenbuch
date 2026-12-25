# 04 Architektur

**Kurz:** Eigene Dienste in Rust auf zwei Servern (Malama und Büro), PostgreSQL mit nur anhängbarem Journal. Die Weboberfläche ist ein statischer Client, den **seda** ausliefert; jeder aktive Dienst hängt hinter **sedat**. seda und sedat werden nur betrieben und konfiguriert, nichts davon wird in den Code eingebunden. Code aus anderen eigenen Projekten ist **kopiert** ([crates/HERKUNFT.md](../crates/HERKUNFT.md)), es gibt keine Abhängigkeit zu einem anderen Repository. Nur zwei Fremdprogramme laufen in Go, beide von Tesla gepflegt.

![Architektur](../diagramme/01-architektur.png)

## Grundsätze

| Grundsatz | Bedeutung | ADR |
|---|---|---|
| Kopieren statt Einbinden | Bibliotheken aus PPCShop und ppc-sealservice liegen als eigene Crates `fb-*` im Repository; Updates je App getrennt | [ADR-013](../adr/README.md#adr-013-kopieren-statt-einbinden) |
| seda liefert den Client | HTML, CSS, JavaScript, Karten-Kacheln, `/.well-known/` als statische Dateien | [ADR-015](../adr/README.md#adr-015-web-client-in-seda-dienste-an-sedat) |
| sedat bindet die Dienste an | TLS, Pfad-Routing, Ratenbegrenzung, Sicherheitsköpfe für jeden aktiven Dienst | ADR-015 |
| Nachweise lokal | Journal, Siegel und Transparenz-Log laufen im eigenen System; ppc-sealservice nur für CRA-Dokumente | [ADR-014](../adr/README.md#adr-014-siegel-und-transparenz-lokal) |
| Mail und Formulare | M-Con und tannbru über ihre Schnittstellen | – |

## Bausteine

| Baustein | Sprache | Aufgabe | Hält Geheimnis | Erreichbar |
|---|---|---|---|---|
| seda | Rust (eigenes Projekt, betrieben) | Web-Client, Kacheln, öffentlicher Tesla-Schlüssel, öffentlicher Checkpoint | – | nur über sedat |
| sedat | Rust (eigenes Projekt, betrieben) | Eingang :443, TLS 1.3 mit `X25519MLKEM768`, Routing, Ratenbegrenzung | Web-TLS-Schlüssel | öffentlich |
| `fleet-telemetry` | Go (Tesla) | Empfang der Fahrzeugdaten mit mTLS | Telemetrie-TLS-Schlüssel | öffentlich, nur Fahrzeuge ([unten](#telemetrie-und-sedat)) |
| `vehicle-command`-Proxy | Go (Tesla) | Befehle und Telemetrie-Konfiguration signieren | App-Schlüssel `prime256v1` | nur `fb-befehl` |
| `fb-ingest` | Rust, **seit 0.8.0** | nimmt Nachrichten von `fleet-telemetry` an, speichert Rohsignale, bucht Fahrten (Zustandsmaschine `fb-fahrt`); Ladeereignisse folgen in MW 7 ([README](../crates/fb-ingest/README.md)) | Hauptschlüssel | Unix-Socket, nur `fleet-telemetry` |
| `fb-sicht` | Rust, **seit 0.10.0** | Bibliothek: berechnet Fahrzeuge, Personen und Fahrten aus dem Journal, für `fb-api` und `fb-export` | – | – |
| `fb-ledger` | Rust (aus `fb-journal` und `ppc-db`), **fertig seit 0.6.0** | einziger Schreibweg ins Journal, als Programm und als Bibliothek in `fb-ingest` | Hauptschlüssel | intern |
| `fb-signer` | Rust (Kopie `ppc-signer`) | signiert Siegel und Exporte in erwarteter Form | Ed25519 + ML-DSA-65 | Unix-Socket |
| `fb-ca` | Rust, offline | Root `ca.tfb.ppc.at`, signiert Serverzertifikate für `tm.tfb.ppc.at`, Sperrliste, Ausstellungsjournal ([25](25-eigene-ca.md)) | Hardware-Schlüssel | nie, eigener Rechner ohne Netz im Büro |
| `fb-zert` | Rust | Schlüssel und Antrag, Zertifikat prüfen und einspielen, Ablauf überwachen, Root und Sperrliste nach seda | – | lokal je Telemetrie-Server |
| `fb-siegeldienst` | Rust (Vorlage `uebernahme/seal-api`, `fb-log`) | Tagessiegel, lokales Transparenz-Log, qualifizierter Zeitstempel (`fb-zeitstempel`) | TSA-Zugang | intern; Checkpoint öffentlich über seda |
| `fb-fleet` | Rust, **seit 0.13.0** ([README](../crates/fb-fleet/README.md)) | OAuth, Fahrzeugliste, Ladehistorie; später Rechnungs-PDFs | Tesla-Refresh-Tokens | ausgehend zu Tesla |
| `fb-befehl` | Rust | Fahrzeugbefehle nach Rechtestufen | – | intern zum Proxy |
| `fb-belege` | Rust | IMAP-Import, Upload, PDF-Prüfung, WORM-Ablage (`fb-worm`) | IMAP-Zugang | ausgehend IMAP |
| `fb-geo` | Rust | Adressen aus eigenem OSM-Auszug, Geozonen | – | intern |
| `fb-api` | Rust, **seit 0.10.0** ([README](../crates/fb-api/README.md)) | API, Sitzungen, Rollen, Fahrer-Check-in, Web Push | Sitzungsschlüssel | hinter sedat (`/api`) |
| `fb-export` | Rust, **seit 0.11.0** ([README](../crates/fb-export/README.md)) | Bibliothek in `fb-api`: Monats-Fahrtenbuch als PDF/A-3b und CSV; später BMD, Fahrtenschreiber-Export | – | intern |
| `fb-integration` | Rust | Clockify, Kalender, M-Con | API-Schlüssel Dritter | ausgehend |
| `fb-probe` | Rust | Überwachung beider Standorte | – | intern und extern |
| PostgreSQL 17 | – | Journal, Sichten, Stammdaten | Rollenpasswörter | Unix-Socket |
| WORM-Ablage | S3 mit Object Lock | Belege, Siegel, Exporte | S3-Schlüssel | intern |

## Wege durch sedat

| Host / Pfad | Ziel | Bemerkung |
|---|---|---|
| `tfb.ppc.at/` | seda, Site `fahrtenbuch` | Web-Client, PWA, Fahrzeug-Seite `/auto/` |
| `tfb.ppc.at/.well-known/appspecific/` | seda | öffentlicher Tesla-Schlüssel |
| `tfb.ppc.at/kacheln/` | seda | PMTiles für Karten |
| `tfb.ppc.at/log/` | seda | öffentlicher Checkpoint (nur Tageswurzel) |
| `tfb.ppc.at/api/` | `fb-api` (127.0.0.1) | Anmeldung, Daten, Befehle; strenge Ratenbegrenzung |
| `tfb.ppc.at/api/ereignisse` | `fb-api` | Server-Sent Events (Lagebild, Ladefortschritt) |
| `tfb.ppc.at/hook/clockify` | `fb-integration` | Webhook, eigene Ratenbegrenzung |
| `tm.tfb.ppc.at` | fleet-telemetry | siehe nächster Abschnitt |

Die Konfiguration entsteht als `deploy/sedat/fahrtenbuch.toml` und `deploy/seda/fahrtenbuch.toml` nach dem Muster in ppc-sealservice (`[[routes.hosts]]` mit `[[routes.hosts.paths]]`, Upstream nur `127.0.0.1`, Gesundheitsprüfung, Sicherheitsköpfe).

## Telemetrie und sedat

Die Fahrzeuge bauen eine WebSocket-Verbindung mit **Client-Zertifikat** auf; der Empfänger muss dieses Zertifikat prüfen. sedat 0.3.1 kann mTLS bisher nur zum Upstream, nicht vom Client, und WebSocket ist in der Dokumentation nicht beschrieben. Drei Wege (O-25):

| Weg | Was sedat können muss | Bewertung |
|---|---|---|
| **A** TLS-Durchleitung nach SNI für `tm.tfb.ppc.at` | Weiterreichen ohne Entschlüsseln | einfach, fleet-telemetry bleibt unverändert; **Empfehlung** |
| **B** Client-Zertifikat prüfen (Tesla-CA), Fahrzeug-Kennung als Kopfzeile weitergeben, WebSocket durchreichen | mTLS vom Client, WebSocket | dann eigener Empfänger in Rust statt fleet-telemetry (O-23) |
| **C** Ausnahme: fleet-telemetry auf eigener IP oder eigenem Port ohne sedat | nichts | Übergang, bis A oder B in sedat fertig ist |

**Umgesetzt in sedat 0.3.2 (Roadmap P18), Stand 0.5.0.** Ursprünglicher Auftrag (Weg A): sedat 0.3.1 terminiert TLS in `src/tls/mod.rs` und behandelt `Upgrade` als Hop-by-Hop-Kopf (`src/proxy/forward.rs`), WebSocket geht also heute nicht durch. Gebraucht wird:

1. Neue Konfiguration `[[passthrough]]` mit exaktem SNI-Namen und Upstream `127.0.0.1:<port>`; ClientHello vor rustls lesen, SNI auswerten, bei Treffer die rohe TCP-Verbindung samt gelesener Bytes an den Upstream weiterreichen.
2. Kein ACME, keine Sicherheitsköpfe, keine HTTP-Regeln für diesen Namen; Ratenbegrenzung, Allow-/Denylist, IP-Sperren, Verbindungs- und Leerlaufgrenzen und Audit (Verbindung auf, zu, Bytes) gelten weiter.
3. `require_pq_kex` kann für durchgeleitete Namen nicht gelten, weil sedat dort nicht terminiert; die Fahrzeuge sprechen voraussichtlich klassisches TLS mit fleet-telemetry. Die Prüfung muss das melden statt die Konfiguration abzulehnen.
4. Ausgehendes PROXY-Protokoll je Eintrag abschaltbar (fleet-telemetry versteht es nicht).
5. Fehlt SNI oder ist der ClientHello kaputt, gilt der bisherige Weg; kein Rückfall von Terminierung auf Durchleitung.

Das Telemetrie-Zertifikat bleibt damit bei fleet-telemetry (eigene Offline-CA, O-09). Wechselt die Kette, muss die Fahrzeugkonfiguration (`ca`) neu an alle 5 Fahrzeuge gehen.

## Zwei Standorte

| Standort | Rolle |
|---|---|
| Malama | Hauptstandort: öffentlicher Eingang, alle Dienste, Datenbank primär |
| Büro | zweiter Standort: Datenbank als Streaming-Replica, WORM-Kopie, Sicherung, Proben; Übernahme bei Ausfall |

Umschalten per DNS (kurze TTL) und Hochstufen der Replica; die Fahrzeuge puffern rund 40 Minuten. Das Journal wird nach dem Umschalten gegen das letzte Siegel geprüft ([21](21-betrieb.md)).

## Datenflüsse

1. **Fahrdaten:** Fahrzeug → fleet-telemetry (mTLS) → Unix-Socket → `fb-ingest` → Rohsignal, Zustand und Journal-Ereignis in **einer** Transaktion → Bestätigung ans Fahrzeug; daraus die Sichten.
2. **Supercharger:** `fb-fleet` holt täglich Ladehistorie und PDFs → `fb-belege` → WORM → Journal → Zuordnung.
3. **Fremdbelege:** Mail-Postfach → `fb-belege` → WORM → Journal.
4. **Bedienung:** Browser/App/Fahrzeug-Browser → sedat → seda (Client) bzw. `fb-api` → Journal bzw. `fb-befehl` → Proxy → Fleet API → Fahrzeug.
5. **Ausgabe:** `fb-export` → PDF/A, CSV, BMD, Fahrtenschreiber-Export → WORM, Download, KMB.
6. **Nachweis:** `fb-siegeldienst` bildet täglich das Siegel, trägt die Tageswurzel ins lokale Transparenz-Log ein, holt einen qualifizierten Zeitstempel und legt alles in WORM ab. Der Checkpoint ist über seda öffentlich prüfbar.
7. **CRA-Dokumente:** SBOM, VEX, Konformitätserklärung und Testberichte je Release werden bei ppc-sealservice versiegelt ([13](13-cra-produktrecht.md)).

## Sprachen und Bibliotheken

| Bereich | Wahl |
|---|---|
| Dienste | Rust 2024, `tokio`, `axum`, `sqlx` bzw. `postgres`, `prost`, `rustls` mit `aws-lc-rs` |
| Kopierte Crates | `fb-journal`, `fb-siegel`, `fb-signer`, `fb-zeitstempel`, `fb-worm`, `fb-verify`, `fb-uhr`, `fb-netz`, `fb-log` |
| Passkeys | eigener WebAuthn-Teil in `fb-api` (keine fremde Bibliothek nötig) |
| PDF | PDF/A-3b mit `krilla` und eigenem Schriftsatz ([ADR-023](../adr/README.md#adr-023-exporte-mit-kleinem-eigenem-schriftsatz-statt-typst)) |
| Client | HTML, CSS und JavaScript-Module ohne Framework und Bauwerkzeug, als Dateien für seda; Karte mit MapLibre GL JS und PMTiles |
| Apps später | SwiftUI und Jetpack Compose mit Rust-Kern über UniFFI |
| Kein | Python, PHP, Grafana, Analyse-SDKs, fremde Kartenkacheln, Abhängigkeiten zu anderen eigenen Repositories |

## Adressen ohne Fremddienst (ADR-006)

`fb-geo` liest monatlich OSM-Auszüge (Österreich und Nachbarländer, Geofabrik) mit `osmpbf`, sammelt Adresspunkte in einen R-Baum (`rstar`) und beantwortet „nächste Adresse zu Koordinate“ lokal. Karten-Kacheln entstehen als PMTiles und liegen bei seda.

## Warum Teslas Empfänger zuerst (ADR-004)

Teslas Empfänger hält mit dem Protokoll Schritt. Ein eigener Rust-Empfänger wird mit Weg B sinnvoll ([oben](#telemetrie-und-sedat)) und nach einem Jahr stabilen Protokolls neu bewertet.
