# tesla-fahrtenbuch

[Deutsch](README.md) · **English**

An electronic vehicle logbook (German: *Fahrtenbuch*) for Tesla vehicles. It obtains its data through the official **Tesla Fleet API** and **Fleet Telemetry**, records every trip and every charging session immutably, and produces auditable documents for the Austrian tax office and the tax adviser. Open source under the [Apache License 2.0](LICENSE).

**Status: preliminary plan, version [0.16.0](VERSION) of 25 December 2026.** The website, the language support, the verification and signing programs, the database with its encrypted journal, a Tesla simulator, trip detection, the service that receives and stores vehicle data, the monthly logbook as PDF and CSV ([fb-export](crates/fb-export/README.md)), the connection to the Tesla account ([fb-fleet](crates/fb-fleet/README.md)), and the web interface with driver check-in ([fb-api](crates/fb-api/README.md), try it with `deploy/probe.sh`, server installation in [docs/installation.md](docs/installation.md)) exist, so far tested with the simulator only; Tesla's approval, the seals and the certificate authority have not been built yet. The German documentation is authoritative; the chapters linked below are in German.

**Product:** PPC Fahrtenbuch – for Tesla vehicles, at `tfb.ppc.at`. **Manufacturer:** Ing. Wolfgang Preier (sole proprietorship PPC, Pilgersdorf, Austria); co-author: Claude (Anthropic), see [AUTHORS.md](AUTHORS.md).

> This project is not affiliated with Tesla, Inc. “Tesla” is a trademark of Tesla, Inc. and is used here for descriptive purposes only.

## What it does

| Area | In brief |
|---|---|
| Logbook | Start and end of every trip with time, place, address and odometer reading, recorded automatically; driver check-in (NFC, PIN, app); purpose and customer suggested from geozones, Clockify or the navigation destination |
| Charging | Start and end, location, kWh, type of charging, cost; Supercharger invoices fetched automatically as PDF |
| Receipts | Subscription and third-party charging invoices by email import or upload, stored immutably |
| Output | Monthly and annual logbook as signed PDF/A and CSV, private-use share, charging statement, receipt package, hand-over to BMD accounting |
| Security | Passkeys, permission levels for vehicle commands, journal with hash chain and daily seals (Ed25519 + ML-DSA-65), local transparency log, qualified timestamps, two own sites |
| Law | Austrian tax law (BAO, EStG, UStG), GDPR and employment law, Cyber Resilience Act with its own file ([cra/](cra/)), Tesla Fleet API terms |
| Extensions | iPhone and Android apps, page for the in-car browser, Clockify, fleet overview, remote monitoring and more |

These are the planned functions; see the [implementation plan](docs/22-umsetzungsplan.md) for the order in which they will be built.

## Languages

Everything users see is prepared for 22 languages: German and English in full; Catalan, Croatian, Czech, Danish, Dutch, Estonian, Finnish, French, Galician, Hungarian, Italian, Latvian, Lithuanian, Polish, Portuguese, Romanian, Slovak, Slovene, Spanish and Swedish for the website and the web app (language menu at the top right), with the privacy policy shown in English for now. The translations were written by Claude and have not been reviewed by native speakers or lawyers; the German version of legal texts is authoritative. Details: [chapter 26](docs/26-sprachen.md).

| Task | Command |
|---|---|
| Rebuild the website from `texte/` | `cargo run -p fb-site -- bauen` |
| Check that `site/` is up to date | `cargo run -p fb-site -- pruefen` |
| Show the translation status | `cargo run -p fb-site -- stand` |
| Verify a journal export, messages in English | `FB_LANG=en cargo run -p fb-verify -- kette export.jsonl` |

Command names stay German: `vektoren` = test vectors, `kette` = chain, `siegel` = seal, `schluessel-erzeugen` = create key, `siegeln` = sign a seal, `dienst` = service, `geheimnis` = secret.

## Documentation (in German)

| No. | Chapter | No. | Chapter |
|---|---|---|---|
| 00 | [Overview](docs/00-uebersicht.md) | 14 | [Apps and user interfaces](docs/14-apps-oberflaechen.md) |
| 01 | [Requirements](docs/01-anforderungen.md) | 15 | [Integrations](docs/15-integrationen.md) |
| 02 | [Analysis of TeslaMate](docs/02-analyse-teslamate.md) | 16 | [Fleet overview](docs/16-lagebild.md) |
| 03 | [Tesla interfaces](docs/03-tesla-schnittstellen.md) | 17 | [Remote monitoring](docs/17-fernueberwachung.md) |
| 04 | [Architecture](docs/04-architektur.md) | 18 | [Joint light show](docs/18-lichtspiel.md) |
| 05 | [Data model and journal](docs/05-datenmodell-journal.md) | 19 | [Further ideas](docs/19-weitere-ideen.md) |
| 06 | [Logbook logic](docs/06-fahrtenbuch-logik.md) | 20 | [Tests and quality](docs/20-tests-qualitaet.md) |
| 07 | [Charging, receipts, subscriptions](docs/07-laden-belege-abos.md) | 21 | [Operations](docs/21-betrieb.md) |
| 08 | [Write access and commands](docs/08-schreibzugriffe-befehle.md) | 22 | [Implementation plan](docs/22-umsetzungsplan.md) |
| 09 | [Sign-in and access control](docs/09-anmeldung-zugriffsschutz.md) | 23 | [Open points](docs/23-offene-punkte.md) |
| 10 | [Security and cryptography](docs/10-sicherheit-kryptografie.md) | 24 | [Repositories used](docs/24-repositories.md) |
| 11 | [Data protection (GDPR)](docs/11-datenschutz-dsgvo.md) | 25 | [Own CA for telemetry](docs/25-eigene-ca.md) |
| 12 | [Tax office and tax](docs/12-finanzamt-steuer.md) | 26 | [Languages](docs/26-sprachen.md) |
| 13 | [CRA and product law](docs/13-cra-produktrecht.md) | | [Architecture decisions](adr/README.md) |

Deployment: [deploy/](deploy/README.md). Changes: [CHANGELOG.md](CHANGELOG.md). Security reports: [SECURITY.md](SECURITY.md).

## Manufacturer

Ing. Wolfgang Preier, Penguin Power Communication, Sportplatzgasse 3, 7441 Pilgersdorf, Austria · <https://ppc.at> · preier@ppc.at.
