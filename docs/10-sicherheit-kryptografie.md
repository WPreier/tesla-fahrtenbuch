# 10 Sicherheit und Kryptografie

**Kurz:** Das wertvollste Gut sind Standortverläufe und die Möglichkeit, Fahrzeuge zu öffnen. Beides wird durch getrennte Dienste, kleine Schlüsselrollen im Fahrzeug, Passkeys und lückenlose Protokolle geschützt. Die Unverfälschbarkeit des Fahrtenbuchs sichern Hash-Kette, Tagessiegel mit klassischer und quantensicherer Signatur, qualifizierter Zeitstempel und WORM-Ablage. Ziel ist OWASP ASVS 5.0 Stufe 2.

## Bedrohungsmodell (Auszug, STRIDE)

| Nr. | Bedrohung | Folge | Maßnahmen |
|---|---|---|---|
| T1 | Tesla-Refresh-Token gestohlen | Standort, Befehle über fremde Wege | Token nur in `fb-fleet`, verschlüsselt mit Schlüssel aus TPM; Scopes minimal; Widerruf im Tesla-Konto; Alarm bei Nutzung von unbekannter IP (Tesla-Konto prüfen) |
| T2 | App-Schlüssel (`prime256v1`) gestohlen | Befehle signieren | Schlüssel nur beim Proxy, eigener Systembenutzer, 0400, Datenträger verschlüsselt; Schlüsselrolle im Fahrzeug minimal; Notfall: Schlüssel im Fahrzeug entfernen, neu koppeln |
| T3 | Gefälschte Telemetrie | falsche Fahrten | mTLS mit Tesla-Fahrzeugzertifikat, VIN-Positivliste, Plausibilitätsprüfung (km-Stand monoton, Geschwindigkeit plausibel) |
| T4 | Insider ändert Fahrten im Nachhinein | Steuerbetrug, Verlust der Anerkennung | Journal nur anhängen, Trigger, Siegel, öffentliches Transparenz-Log, Korrekturprotokoll im Export |
| T5 | Administrator mit Superuser-Rechten | Schutz-Schema entfernen | fällt beim nächsten Siegel auf; Siegel extern (WORM, Transparenz-Log, Zeitstempel) |
| T6 | Abfluss der Standortverläufe | DSGVO-Verstoß, Gefährdung | GPS-Spur nur 90 Tage, Verschlüsselung der Nutzlast, Rollen, Zugriffsprotokoll, kein Fremddienst |
| T7 | Missbrauch von Befehlen | Fahrzeug geöffnet | Rechtestufen, zweite Bestätigung, Not-Aus, Mitteilung an alle Fahrer |
| T8 | Kontoübernahme | alles | Passkeys, keine SMS, keine reinen Passwörter, Ratenbegrenzung in sedat |
| T9 | Lieferkette (Bibliothek, Image) | Hintertür | cargo-deny, OSV, SBOM, feste Versionen, eigene Builds, signierte Releases |
| T10 | Ransomware, Datenverlust | Fahrtenbuch weg | WORM, verschlüsselte Sicherung außer Haus, Wiederherstellungsprobe |
| T11 | Bösartiger Beleg (PDF) | Code-Ausführung | PDF-Prüfung, Virenscan, Verarbeitung in eigener Sandbox ohne Netz |
| T12 | Webhook-Fälschung (Clockify) | falsche Zweck-Vorschläge | Token in konstanter Zeit prüfen, Rückfrage an Clockify-API, nur Vorschlag statt Buchung |

Vollständiges Modell als eigenes Dokument in der Umsetzung (Muster: sedat `THREAT_MODEL.md`).

## Transport

| Verbindung | Verfahren |
|---|---|
| Browser, Apps → sedat | TLS 1.3, hybrider Schlüsseltausch `X25519MLKEM768` (rustls mit aws-lc-rs), HTTP/2, HSTS |
| Fahrzeug → fleet-telemetry | TLS 1.2/1.3 nach Tesla-Vorgabe mit Client-Zertifikat; quantensicher ist auf Fahrzeugseite nicht möglich |
| Dienste → Tesla, Clockify, IMAP | TLS 1.3 über `fb-netz`, Zertifikatsprüfung, feste Zeitgrenzen |
| Intern | Unix-Sockets mit Dateirechten; Netz intern nur über WireGuard |
| Verwaltung | WireGuard mit Rosenpass (quantensicherer Zusatzschlüssel) |

## Zertifikate

| Zertifikat | Aussteller | Verfahren | Laufzeit |
|---|---|---|---|
| Web `tfb.ppc.at` | Let's Encrypt | ACME DNS-01 über sedat bzw. secure-acme-dns | nach Let's Encrypt (Standard 2027: 64 Tage, 2028: 45 Tage), automatisch erneuert, ECDSA P-256; Umstieg auf Merkle Tree Certificates, sobald Let's Encrypt sie produktiv anbietet |
| Telemetrie `tm.tfb.ppc.at` | eigene Offline-CA `ca.tfb.ppc.at` im Büro (O-09, [25](25-eigene-ca.md)) | `fb-ca` signiert, `fb-zert` spielt ein; Root steht im Feld `ca` der Fahrzeugkonfiguration | Root 10 Jahre (P-384), Serverzertifikat 13 Monate (P-256), jährlich erneuert; `ca` ändert sich nur bei neuer Root |
| Tesla-Domain-Schlüssel | eigener EC-Schlüssel `prime256v1` | öffentlich unter `/.well-known/appspecific/com.tesla.3p.public-key.pem` | bis zum Widerruf |

Eigene CA für die Telemetrie vermeidet, dass der Name in Certificate-Transparency-Logs erscheint, macht unabhängig von Laufzeitänderungen öffentlicher CAs und beschränkt das Vertrauen der Fahrzeuge auf diese eine CA. Entscheidung O-09.

**Nimmt Tesla eine eigene CA an?** Ja, nach allem, was öffentlich dokumentiert ist: Das Fahrzeug vertraut genau der Kette, die im Feld `ca` der Konfiguration steht; ein öffentlicher Vertrauensanker wird nicht verlangt. Voraussetzung ist eine Kette **CA → Serverzertifikat**; ein einzelnes selbstsigniertes Serverzertifikat lehnt das Fahrzeug ab. Belege: README von [tesla-python-fleet-telemetry](https://github.com/Teslemetry/tesla-python-fleet-telemetry) (Teslemetry), Betreiber mehrerer Telemetrie-Server mit eigener CA in [fleet-telemetry#99](https://github.com/teslamotors/fleet-telemetry/issues/99), Empfehlung zum Selbstsignieren im [Leitfaden von P. Demers](https://dev.to/patrickdemers6/fleet-telemetry-streaming-data-from-your-tesla-2i97). Nachweis im eigenen Betrieb: `check_server_cert.sh` und Abruf von `fleet_telemetry_config` (`synced: true`) am ersten Fahrzeug in MW 3; schlägt das fehl, Rückfall auf Let's Encrypt mit den ISRG-Roots im Feld `ca`. Aufbau, Programme und Abläufe der eigenen CA: [25](25-eigene-ca.md).

## Schlüsselverwaltung

| Schlüssel | Zweck | Ort | Wechsel |
|---|---|---|---|
| Tesla-App-Schlüssel | Befehle und Telemetrie-Konfiguration signieren | Proxy-Benutzer, Datei 0400; Konfigurationsänderungen von einem Offline-Rechner | bei Verdacht; erfordert neue Kopplung |
| Siegel Ed25519 + ML-DSA-65 | Tagessiegel, Exporte | `fb-signer` (Kopie von `ppc-signer`), je Zweck eigener Schlüssel | jährlich, öffentliche Schlüssel veröffentlicht |
| Journal-Datenschlüssel | Nutzlast je Jahr (XChaCha20-Poly1305) | in der Datenbank, verschlüsselt mit Hauptschlüssel | jährlich neu, Vernichtung nach Frist |
| Hauptschlüssel | Datenschlüssel und Tokens schützen | TPM 2.0 versiegelt; Sicherungskopie auf zwei Sicherheitsschlüsseln im Tresor | bei Hardwarewechsel |
| Sitzungsschlüssel | Cookies signieren | `fb-api`, im Speicher, aus Hauptschlüssel abgeleitet | monatlich |
| Sicherungsschlüssel | pgBackRest, WORM-Kopie | Offline, zwei Personen | jährlich |

## Signaturen und Zeitstempel

- **Siegel:** täglich, Format v1 aus `fb-siegel`, beide Signaturen (Ed25519 und ML-DSA-65 nach FIPS 204) müssen gültig sein.
- **Zeitstempel:** qualifizierter Zeitstempel nach RFC 3161 bei einem eIDAS-Vertrauensdiensteanbieter (z. B. A-Trust) über `fb-zeitstempel`, lokal im `fb-siegeldienst`.
- **Transparenz:** nur die tägliche Merkle-Wurzel geht ins **lokale** Transparenz-Log (`fb-log`); der signierte Checkpoint ist über seda öffentlich ([05](05-datenmodell-journal.md#siegel-und-datenschutz)). ppc-sealservice wird nur für CRA-Unterlagen genutzt.
- **Exporte:** abgesetzte Signatur (Ed25519 + ML-DSA-65) und QR-Code; optional zusätzlich PAdES-Signatur mit qualifiziertem elektronischem Siegel, wenn KMB oder das Finanzamt das wünscht (O-15).

## Lieferkette

- `cargo deny` (Lizenzen, Quellen, Advisories), OSV-Scan, `cargo vet` für neue Abhängigkeiten.
- SBOM (CycloneDX 1.6) und VEX je Release, zunächst mit `cargo cyclonedx`; SOVECA und CRADiPa übernehmen, sobald sie fertig sind ([13](13-cra-produktrecht.md)).
- Kopierter Code (`fb-*`) wird wie Fremdcode behandelt: eigene Tests, Abgleich mit dem Ursprung je Quartal und bei Sicherheitsmeldungen ([crates/HERKUNFT.md](../crates/HERKUNFT.md)).
- Reproduzierbare Builds (musl, feste Toolchain), SLSA-Herkunftsnachweis, signierte Releases.
- Teslas Go-Programme werden aus fixierten Commits mit aktueller Go-Version selbst gebaut; bei jeder Go-Sicherheitsmeldung neu.
- Keine Container-Images aus fremden Registries im Betrieb; Debian-Pakete mit automatischen Sicherheitsupdates.

## Härtung

- Je Dienst eigener Systembenutzer, systemd-Sandbox (`ProtectSystem=strict`, `NoNewPrivileges`, `PrivateTmp`, `MemoryDenyWriteExecute`, `SystemCallFilter=@system-service`, `RestrictAddressFamilies`), Landlock wo möglich.
- nftables: offen nur 443 (Web) und der Telemetrie-Port; SSH nur über WireGuard.
- Logs ohne Geheimnisse und ohne Koordinaten; Prüfung im CI mit Testmustern (ein Debug-Modus, der Schlüssel ausgibt, ist ein Build-Fehler).
- Belegverarbeitung in eigenem Prozess ohne Netz, mit Speicher- und Zeitgrenze.

## Prüfung

- Eigene Angriffsproben nach ShopPlan Kap. 32, Fuzzing (Protobuf-Decoder, PDF-Prüfung, IMAP, CSV-Import) mit `cargo-fuzz`, DAST mit OWASP ZAP gegen die Testumgebung, ASVS-Checkliste.
- Externe Sicherheitsprüfung führt Wolfgang Preier selbst durch.
- Bedrohung T13 (falsche Fahrerzuordnung) und die Risikobewertung je Release: [cra/risikobewertung.md](../cra/risikobewertung.md).
