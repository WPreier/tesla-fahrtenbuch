# 04 Architektur

**Kurz:** Eigene Dienste in Rust auf einem Debian-13-Server, PostgreSQL mit nur anhängbarem Journal, Eingang über sedat und seda. Nur zwei Fremdprogramme laufen in Go, beide von Tesla gepflegt: der Telemetrie-Empfänger und der Command-Proxy. Jeder Dienst bekommt nur die Rechte, die er braucht; Geheimnisse liegen jeweils nur bei einem Dienst.

![Architektur](../diagramme/01-architektur.png)

## Bausteine

| Baustein | Sprache | Aufgabe | Hält Geheimnis | Netz |
|---|---|---|---|---|
| `fleet-telemetry` | Go (Tesla) | mTLS-Empfang der Fahrzeugdaten, Weitergabe an MQTT | Server-TLS-Schlüssel | öffentlich, nur Fahrzeuge |
| `vehicle-command`-Proxy | Go (Tesla) | Befehle und Telemetrie-Konfiguration signieren | App-Schlüssel `prime256v1` | nur intern, nur `fb-befehl` |
| Mosquitto | C | lokaler Bus zwischen Empfänger und `fb-ingest` | Passwort je Teilnehmer | nur Loopback |
| `fb-ingest` | Rust | Rohsignale speichern, Zustandsmaschine, Fahrt- und Ladeereignisse erzeugen | – | intern |
| `fb-ledger` | Rust | einziger Schreiber des Journals, Hash-Kette, Tagessiegel | – (Siegel über `fb-signer`) | intern |
| `fb-signer` | Rust (`ppc-signer`) | signiert nur Siegel und Exporte in erwarteter Form | Ed25519 + ML-DSA-65 | Unix-Socket |
| `fb-fleet` | Rust | OAuth, Token-Erneuerung, Fahrzeugliste, Ladehistorie, Rechnungs-PDFs | Tesla-Refresh-Tokens | ausgehend zu Tesla |
| `fb-befehl` | Rust | Fahrzeugbefehle nach Rechtestufen, Limits, erst Journal dann Senden | – | intern zum Proxy |
| `fb-belege` | Rust | IMAP-Import, Upload, PDF prüfen, WORM-Ablage, Zuordnung | IMAP-Zugang | ausgehend IMAP |
| `fb-geo` | Rust | Adressen aus eigenem OSM-Auszug, Geozonen | – | intern |
| `fb-api` | Rust | Web-API, Passkeys, Sitzungen, Rollen, Web Push | Sitzungsschlüssel | hinter sedat |
| `fb-export` | Rust (`ppc-docgen`) | PDF/A-3b, CSV, BMD-Paket, Prüfprogramm | – | intern |
| `fb-integration` | Rust | Clockify, Kalender, M-Con, Lagebild-Feed | API-Schlüssel Dritter | ausgehend |
| `fb-probe` | Rust | Überwachung, Statusseite ([17](17-fernueberwachung.md)) | – | intern und extern |
| PostgreSQL 17 | – | Journal, Sichten, Stammdaten | Rollenpasswörter | Unix-Socket |
| WORM-Ablage | S3 mit Object Lock (`ppc-worm`) | Belege, Siegel, Exporte | S3-Schlüssel | intern oder Malama |
| sedat + seda | Rust (eigene Projekte) | TLS mit hybridem Schlüsseltausch, Ratenbegrenzung, statische Seiten | Web-TLS-Schlüssel | öffentlich |

## Netzzonen

![Netz](../diagramme/02-netz.png)

| Zone | Inhalt | Erreichbar von |
|---|---|---|
| Öffentlich Web | sedat:443 (`fahrtenbuch.<domain>`) | Browser, Apps, Fahrzeug-Browser |
| Öffentlich Telemetrie | fleet-telemetry:443 auf eigener IP oder Port (`telemetrie.<domain>`), mTLS | nur Tesla-Fahrzeuge (Client-Zertifikat) |
| Intern | alle `fb-*`, Proxy, MQTT, PostgreSQL, WORM | nur Server selbst bzw. internes Netz |
| Verwaltung | SSH, Admin-Oberfläche Stufe 4 | nur über WireGuard mit Rosenpass (PQ) |

Ob sedat die Telemetrie per TLS-Durchleitung (SNI) weiterreichen kann, ist offen (O-08); sonst eigener Port.

## Datenflüsse

1. **Fahrdaten:** Fahrzeug → fleet-telemetry (mTLS) → MQTT → `fb-ingest` → Rohsignal + Journal-Ereignis über `fb-ledger` → Sichten.
2. **Supercharger:** `fb-fleet` holt täglich Ladehistorie und PDFs → `fb-belege` legt PDF in WORM ab → Journal-Ereignis → Zuordnung zum Ladevorgang.
3. **Fremdbelege:** Mail-Postfach → `fb-belege` (IMAP) → PDF prüfen → WORM → Journal.
4. **Bedienung:** Browser/App/Fahrzeug-Browser → sedat → `fb-api` → Journal-Ereignis (Zweck, Korrektur) bzw. `fb-befehl` → Proxy → Fleet API → Fahrzeug.
5. **Ausgabe:** `fb-export` liest Sichten und Journal → PDF/A, CSV, BMD → WORM, Download, KMB.
6. **Nachweis:** `fb-ledger` bildet täglich ein Siegel → `fb-signer` → WORM, Transparenz-Log von ppc-sealservice, qualifizierter Zeitstempel.

## Sprachen und Bibliotheken

| Bereich | Wahl | Grund |
|---|---|---|
| Dienste | Rust 2024, `tokio`, `axum`, `sqlx`, `prost` (Protobuf), `rumqttc`, `rustls` mit `aws-lc-rs` | gleicher Stapel wie PPCShop |
| Gemeinsame Teile | `ppc-journal`, `ppc-siegel`, `ppc-signer`, `ppc-zeitstempel`, `ppc-worm`, `ppc-verify`, `ppc-uhr`, `ppc-netz`, `ppc-docgen`, Passkey-Teil aus `ppc-admin` | per Git-Abhängigkeit mit fester Version ([24](24-repositories.md)) |
| Passkeys | `webauthn-rs` | gepflegt, auditierte Kryptografie |
| PDF | Typst über `ppc-docgen`, PDF/A-3b | Archivformat mit eingebettetem CSV |
| Browser | HTML, CSS, JavaScript/TypeScript ohne Framework-Zwang; Karte mit MapLibre GL JS und PMTiles | erlaubt laut Vorgabe |
| Apps später | SwiftUI und Jetpack Compose mit Rust-Kern über UniFFI | Entscheidung O-50 aus ShopPlan ([14](14-apps-oberflaechen.md)) |
| Kein | Python, PHP, Grafana, Analyse-SDKs, fremde Kartenkacheln | Vorgabe und Datenschutz |

## Adressen ohne Fremddienst (ADR-006)

`fb-geo` liest monatlich OSM-Auszüge (Österreich, Ungarn, Slowakei, Tschechien, Slowenien, Bayern; Geofabrik) mit `osmpbf`, sammelt Adresspunkte und Gebäude mit Adresse in einen R-Baum (`rstar`) und beantwortet „nächste Adresse zu Koordinate“ lokal. Nominatim (Python) und Photon (Java) scheiden wegen der Sprachvorgabe aus. Die Karte im Browser nutzt selbst erzeugte PMTiles, die seda statisch ausliefert.

## Warum kein eigener Telemetrie-Empfänger am Anfang (ADR-004)

Teslas Empfänger ändert sich mit dem Protokoll; Tesla pflegt ihn, wir bauen ihn mit aktuellem Go selbst. Ein Rust-Empfänger ist möglich (Protobuf über WebSocket mit mTLS) und als Stufe-5-Option vorgesehen, sobald das Protokoll ein Jahr lang stabil war.
