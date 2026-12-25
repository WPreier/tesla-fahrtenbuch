# tesla-fahrtenbuch

**Deutsch** · [English](README.en.md)

Ein elektronisches Fahrtenbuch für Tesla-Fahrzeuge, das die Daten über die offizielle **Tesla Fleet API** und **Fleet Telemetry** bezieht, jede Fahrt und jeden Ladevorgang unveränderlich aufzeichnet und daraus prüffähige Unterlagen für das österreichische Finanzamt und die Steuerberatung erzeugt. Open Source unter der [Apache License 2.0](LICENSE).

**Stand: Vorab-Plan, Fassung [0.15.0](VERSION) vom 25. Dezember 2026.** Fertig sind Website und Sprachen ([Kapitel 26](docs/26-sprachen.md)), Datenbank und verschlüsseltes Journal (`fb-ledger`, [Kapitel 05](docs/05-datenmodell-journal.md)), der Tesla-Simulator ([tesla-sim](crates/tesla-sim/README.md)), die Fahrterkennung ([fb-fahrt](crates/fb-fahrt/README.md), [Kapitel 06](docs/06-fahrtenbuch-logik.md)), der Empfangsdienst für die Fahrzeugdaten ([fb-ingest](crates/fb-ingest/README.md)), das Monats-Fahrtenbuch als PDF und CSV ([fb-export](crates/fb-export/README.md)), die Verbindung zum Tesla-Konto ([fb-fleet](crates/fb-fleet/README.md)) und die Weboberfläche mit Fahrer-Check-in ([fb-api](crates/fb-api/README.md), zum Ausprobieren `deploy/probe.sh`, [Installation auf dem Server](docs/installation.md)), bisher nur am Simulator erprobt; Freigabe durch Tesla, Siegel und eigene CA fehlen noch. Übernommener Code aus PPCShop und ppc-sealservice liegt als Kopie bereit ([crates/HERKUNFT.md](crates/HERKUNFT.md)). Jede Änderung am Plan bekommt eine neue Versionsnummer und einen Eintrag im [CHANGELOG](CHANGELOG.md).

**Produkt:** PPC Fahrtenbuch – für Tesla-Fahrzeuge, unter `tfb.ppc.at`. **Hersteller:** Ing. Wolfgang Preier (Einzelunternehmen PPC, Pilgersdorf); Co-Autor: Claude (Anthropic), siehe [AUTHORS.md](AUTHORS.md).

**Ausgangslage:** 5 Fahrzeuge im Betriebsvermögen des Einzelunternehmens Wolfgang Preier, Mitarbeiter fahren mit, jeder darf jedes Fahrzeug jederzeit fahren; Betrieb an zwei Standorten (Malama und Büro). **Grundsätze:** kopieren statt einbinden, Web-Client in seda, aktive Dienste hinter sedat, Nachweise lokal, CRA von Anfang an.

> Dieses Projekt steht in keiner Verbindung zu Tesla, Inc. „Tesla“ ist eine Marke von Tesla, Inc. und wird hier nur beschreibend verwendet (siehe [O-01](docs/23-offene-punkte.md)).

## Worum es geht

| Bereich | Kurz |
|---|---|
| Fahrtenbuch | Beginn und Ende jeder Fahrt mit Zeit, Ort, Adresse und Kilometerstand automatisch; Fahrer per Check-in (NFC, PIN, App); Zweck und Kunde mit Vorschlag aus Geozonen, Clockify oder Navigationsziel |
| Laden | Beginn und Ende, Ladeort, kWh, Ladeart, Kosten; Supercharger-Rechnungen automatisch als PDF |
| Belege | Abo- und Fremdlader-Rechnungen per Mail-Import oder Upload, unveränderlich abgelegt |
| Ausgabe | Fahrtenbuch je Monat und Jahr als signiertes PDF/A und CSV, Privatanteil, Ladeaufstellung, Belegpaket, Übergabe an BMD |
| Sicherheit | Passkeys, Rechtestufen für Fahrzeugbefehle, Journal mit Hash-Kette und Tagessiegeln (Ed25519 + ML-DSA-65), lokales Transparenz-Log, qualifizierter Zeitstempel, zwei eigene Standorte |
| Recht | Finanzamt (BAO, EStG, UStG), DSGVO und Arbeitsrecht bei Mitarbeiterfahrzeugen, CRA mit eigenem Dossier ([cra/](cra/)), Tesla-Fleet-API-Bedingungen |
| Erweiterungen | App für iPhone und Android, Seite im Fahrzeug-Browser, Clockify, Lagebild aller Fahrzeuge, Fernüberwachung, Fahrtenschreiber-Export wie beim Lkw, gemeinsames Lichtspiel und mehr |

## Leseweg

1. [00 Übersicht](docs/00-uebersicht.md): Ziel, Umfang, Stufen, Versionierung
2. [12 Finanzamt](docs/12-finanzamt-steuer.md) und [11 Datenschutz](docs/11-datenschutz-dsgvo.md): was rechtlich gefordert ist
3. [04 Architektur](docs/04-architektur.md) und [10 Sicherheit](docs/10-sicherheit-kryptografie.md): wie es gebaut wird
4. [22 Umsetzungsplan](docs/22-umsetzungsplan.md) und [23 Offene Punkte](docs/23-offene-punkte.md): was als Nächstes zu tun ist

## Kapitel

| Nr. | Kapitel | Inhalt |
|---|---|---|
| 00 | [Übersicht](docs/00-uebersicht.md) | Ziel, Abgrenzung, Stufen, Versionierung, Begriffe |
| 01 | [Anforderungen](docs/01-anforderungen.md) | fachliche und nichtfunktionale Anforderungen mit Kennung |
| 02 | [Analyse TeslaMate und TeslaMateApi](docs/02-analyse-teslamate.md) | was die Vorbilder können, was fehlt, was übernommen wird |
| 03 | [Tesla-Schnittstellen](docs/03-tesla-schnittstellen.md) | Fleet API, Fleet Telemetry, Command-Proxy, Kosten, Grenzen, Registrierung |
| 04 | [Architektur](docs/04-architektur.md) | Bausteine, Netz, Datenflüsse, Sprachen |
| 05 | [Datenmodell und Journal](docs/05-datenmodell-journal.md) | Schemata, Journal, Siegel, Korrekturen |
| 06 | [Fahrtenbuch-Logik](docs/06-fahrtenbuch-logik.md) | Fahrterkennung, Lücken, Zweck, Exporte |
| 07 | [Laden, Belege, Abos](docs/07-laden-belege-abos.md) | Ladeerkennung, Ladeorte, Kosten, Rechnungen |
| 08 | [Schreibzugriffe und Befehle](docs/08-schreibzugriffe-befehle.md) | Rechtestufen für Fahrzeugbefehle |
| 09 | [Anmeldung und Zugriffsschutz](docs/09-anmeldung-zugriffsschutz.md) | Passkeys, TOTP, Rollen, Geräte, Fahrzeug-Seite |
| 10 | [Sicherheit und Kryptografie](docs/10-sicherheit-kryptografie.md) | Bedrohungsmodell, TLS, PQC, Zertifikate, Schlüssel, Signaturen, Lieferkette |
| 11 | [Datenschutz (DSGVO)](docs/11-datenschutz-dsgvo.md) | Rollen, Rechtsgrundlagen, DSFA, Löschkonzept, Mitarbeiter |
| 12 | [Finanzamt und Steuer](docs/12-finanzamt-steuer.md) | Fahrtenbuch-Anforderungen, Sachbezug, Vorsteuer, Heimladen, Aufbewahrung |
| 13 | [CRA und Produktrecht](docs/13-cra-produktrecht.md) | Anwendbarkeit, Herstellerpflichten, SBOM, Schwachstellen, Marken, Tesla-Bedingungen |
| 14 | [Apps und Oberflächen](docs/14-apps-oberflaechen.md) | Web, PWA, iPhone, Android, Fahrzeug-Browser, Widgets, NFC |
| 15 | [Integrationen](docs/15-integrationen.md) | Clockify, BMD, M-Con, Navigation, Kalender, S3XY Commander, Wall Connector, PV |
| 16 | [Lagebild](docs/16-lagebild.md) | zentrale Anzeige aller Fahrzeuge mit Datenschutz |
| 17 | [Fernüberwachung](docs/17-fernueberwachung.md) | System- und Fahrzeugüberwachung, Alarme, Statusseite |
| 18 | [Gemeinsames Lichtspiel](docs/18-lichtspiel.md) | koordinierte Light Shows mehrerer Fahrzeuge |
| 19 | [Weitere Ideen](docs/19-weitere-ideen.md) | Ideenkatalog mit Nutzen, Aufwand, Risiko; Fahrtenschreiber-Export wie beim Lkw |
| 20 | [Tests und Qualität](docs/20-tests-qualitaet.md) | Testebenen, Fleet-API-Simulator, Abnahme |
| 21 | [Betrieb](docs/21-betrieb.md) | Server, Sicherung, Updates, Schlüsselwechsel, Notfall |
| 22 | [Umsetzungsplan](docs/22-umsetzungsplan.md) | Stufen, Modulwochen, Abnahmekriterien |
| 23 | [Offene Punkte](docs/23-offene-punkte.md) | Entscheidungen und Klärungen |
| 24 | [Verwendete Repositories](docs/24-repositories.md) | was kopiert, was betrieben, was über Schnittstellen genutzt wird |
| 25 | [Eigene CA für die Telemetrie](docs/25-eigene-ca.md) | `ca.tfb.ppc.at`, Programme `fb-ca` und `fb-zert`, Abläufe |
| 26 | [Sprachen](docs/26-sprachen.md) | 22 Sprachen für Website und Programme, Ablage der Texte, neue Sprache ergänzen |

Weitere Verzeichnisse:

| Verzeichnis | Inhalt |
|---|---|
| [adr/](adr/) | Architekturentscheidungen (ADR-001 bis ADR-021) |
| [cra/](cra/) | CRA-Dossier: Risikobewertung, Anhang-I-Matrix, Schwachstellen und Meldungen, Komponenten, Supportzeitraum, technische Dokumentation, Konformitätserklärung, Nutzerinformationen |
| [crates/](crates/) | kopierte Rust-Crates `fb-*` mit [Herkunft](crates/HERKUNFT.md); eigene Crates `fb-site` und `fb-texte` |
| [uebernahme/](uebernahme/) | kopierte Vorlagen, die beim Einbau angepasst werden |
| [migrationen/](migrationen/) | SQL-Vorlagen aus PPCShop |
| [testdaten/](testdaten/) | Testvektoren des Journals |
| [recht/](recht/) | Rechtsquellen mit Fundstellen und Prüfstand |
| [vorlagen/](vorlagen/) | Entwürfe: Datenschutzinformation, Fahrerinformation, Verarbeitungsverzeichnis, DSFA, Betriebsvereinbarung |
| [tesla/](tesla/) | Telemetrie-Felder, OAuth-Scopes, Beispielkonfiguration |
| [deploy/](deploy/README.md) | Installation auf dem Server, Inbetriebnahme: DNS, seda- und sedat-Ausschnitte, App-Schlüssel, Tesla-Antrag |
| [texte/](texte/) | Texte aller Sprachen, Vorlagen und Betreiberangaben für die Website ([Kapitel 26](docs/26-sprachen.md)) |
| [site/](site/) | statische Seiten für seda, aus `texte/` erzeugt: `tfb.ppc.at` (Start, Impressum, Datenschutz) und `ca.tfb.ppc.at` |
| [diagramme/](diagramme/) | Diagramme als Graphviz-Quelle und PNG |

## Verwandte Repositories

Keine Abhängigkeiten: Code aus [PPCShop](https://github.com/WPreier/PPCShop) und [ppc-sealservice](https://github.com/WPreier/ppc-sealservice) ist **kopiert**; [seda](https://github.com/WPreier/seda) und [sedat](https://github.com/WPreier/sedat) werden nur **betrieben**; [M-Con](https://github.com/WPreier/M-Con) und [tannbru](https://github.com/WPreier/tannbru) werden über ihre **Schnittstellen** genutzt; ppc-sealservice versiegelt nur **CRA-Unterlagen**; [SOVECA](https://github.com/WPreier/SOVECA) und [CRADiPa](https://github.com/WPreier/CRADiPa) kommen dazu, sobald sie fertig sind; [ShopTest](https://github.com/WPreier/ShopTest) ist Vorbild für den Simulator. Details in [Kapitel 24](docs/24-repositories.md).

## Hersteller und Mitwirkende

Ing. Wolfgang Preier, Penguin Power Communication, Sportplatzgasse 3, 7441 Pilgersdorf, Österreich · <https://ppc.at> · preier@ppc.at. Planung mit Claude (Anthropic) als Co-Autor. Sicherheitsmeldungen: [SECURITY.md](SECURITY.md).
