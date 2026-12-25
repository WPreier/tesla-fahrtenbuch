# Changelog

Alle Änderungen am Plan. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [Semantic Versioning](https://semver.org/lang/de/) mit der Bedeutung aus [Kapitel 00](docs/00-uebersicht.md#versionierung).

## Versionen und Commits

Jede Fassung ist ein Commit auf `main`. Tags `vX.Y.Z` werden auf diese Commits gesetzt.

| Fassung | Commit | Inhalt |
|---|---|---|
| 0.16.1 | `8f488a8` | Testfahrzeug behält den Kilometerstand, Rückweg beschrieben |
| 0.16.0 | `f63d848` | Sprachauswahl in der App, Personen löschen |
| 0.15.0 | `33c6bbd` | Ladekosten und Kilometergeld |
| 0.14.0 | `d89f983` | Vorschläge und Hinweise auf fehlende Angaben |
| 0.13.0 | `3c2868d` | Anmeldung am Tesla-Konto, bisher am Simulator |
| 0.12.0 | `9db5dd0` | Installation auf dem Server |
| 0.11.0 | `f07ff7b` | Monats-Fahrtenbuch als PDF und CSV |
| 0.10.0 | `a71a8c7` | Weboberfläche mit Fahrer-Check-in |
| 0.9.0 | `68e4881` | Mock-Tesla-Dienst mit „Hedwig“ |
| 0.8.0 | `51db7f0` | Empfangsdienst für die Fahrzeugdaten |
| 0.7.1 | `c15f4c2` | Anleitung zur Fahrterkennung |
| 0.7.0 | `cff71ab` | Fahrterkennung mit Lückenfahrten |
| 0.6.1 | `3cc8af4` | Prüfung bei jeder Änderung beschrieben |
| 0.6.0 | `b13685e` | Datenbank, verschlüsseltes Journal, Tesla-Simulator, CI |
| 0.5.1 | `c5a38f7` | Oberflächen auf Englisch und in 20 weiteren EU-Sprachen |
| 0.5.0 | `5e0f0a1` | Inbetriebnahme Teil 1: Website, App-Schlüssel, Tesla-Antrag |
| 0.4.1 | `86651ef` | Sachbezug per Aufrollung |
| 0.4.0 | `206c1a5` | eigene Offline-CA, `tm.tfb.ppc.at`, Monatsabschluss am 15. |
| 0.3.0 | `be03932` | Stammfahrer, Änderungen bis zum Monatsabschluss, Domain |
| 0.2.1 | `f77a1ea` | Malama, Betriebsrat, Rechtsform, Auftrag an sedat |
| 0.2.0 | `5242a63` | Code kopiert statt eingebunden, CRA von Anfang an |
| 0.1.0 | `982aebf` | Vorab-Plan |

## [0.16.1] – 2026-12-25

- **„Hedwig“ behält den Kilometerstand** über Neustarts und Aktualisierungen. Bisher begann das Testfahrzeug wieder bei 107.107 km, der Empfangsdienst verwarf den kleineren Stand, und die nächsten Testfahrten zeigten zu wenig Kilometer. Echte Fahrzeuge betrifft das nicht.
- Anleitung für den **Rückweg auf die alte Fassung** aus der Sicherung ([Installation](docs/installation.md#zurück-auf-die-alte-fassung)). Aktualisierung und Rückweg mit Person, Passkey und Fahrten sind auf Debian 13 mit systemd und PostgreSQL 17 erprobt.

## [0.16.0] – 2026-12-25

- **Sprachauswahl in der App** mit allen 22 Sprachen, rechts oben und schon vor der Anmeldung. Ohne eigene Wahl gilt die Sprache des Geräts; die Wahl merkt sich der Browser. Datum, Zahlen und Beträge folgen der Sprache ([Kapitel 26](docs/26-sprachen.md#sprachauswahl-in-der-app)).
- Die 20 neuen Übersetzungen der App stammen von Claude und sind nicht von Muttersprachlern geprüft. Fahrtenbuch, Ladekosten und Kilometergeld als PDF und CSV bleiben deutsch.
- **Personen löschen**: gesperrte Personen, die nirgends im Fahrtenbuch oder im Zugriffsprotokoll vorkommen, lassen sich in der Verwaltung löschen, bestätigt mit dem Passkey. Alle anderen bleiben gesperrt ([Kapitel 09](docs/09-anmeldung-zugriffsschutz.md#personen-sperren-und-löschen)). Migration 0007.

## [0.15.0] – 2026-12-25

- **Ladekosten je Fahrzeug und Monat** ([Kapitel 07](docs/07-laden-belege-abos.md#kosten-je-kilometer)): neue Seite „Kosten“ mit Summe, kWh, Euro je 100 km und Anteil der Privatfahrten, als PDF/A-3b und CSV. Supercharger kommen aus dem Tesla-Konto, alle anderen Ladungen trägt man von Hand ein.
- **Kilometergeld je Person** ([Kapitel 12](docs/12-finanzamt-steuer.md#kilometergeld)): für Dienstfahrten mit einem Auto, das der Person privat gehört, mit amtlichem Satz und Jahresgrenze von 30.000 km. Für Fahrzeuge des Unternehmens gibt es keines; wem ein Auto gehört, steht in der Verwaltung.
- Ladungen lassen sich zurücknehmen, aber nicht löschen; Migration 0006 mit den Ereignissen `LADUNG_HINZUGEFUEGT` und `LADUNG_STORNIERT`.
- Monate, in denen nur geladen und nicht gefahren wurde, schließt der Dienst jetzt ebenfalls nach der Frist ab.
- Noch offen: Ladevorgänge aus der Telemetrie, Rechnungen als Beleg, Heimladen mit Zähler, Zuschlag für Mitfahrer.

## [0.14.0] – 2026-12-25

- **Vorschläge für Art, Zweck und Kunde**: wie bei der letzten eigenen Fahrt an dasselbe Ziel (Umkreis 250 m), Kunde aus dem Navigationsziel, offene Fahrten an freien Tagen als privat. Einzeln oder alle auf einmal zu übernehmen; das Journal vermerkt die Regel ([Kapitel 06](docs/06-fahrtenbuch-logik.md#kategorie-zweck-kunde)).
- Vorschläge stützen sich nur auf Fahrten derselben Person und sind nur für sie sichtbar.
- **Hinweise auf fehlende Angaben**: wie vielen Fahrten Fahrer, Art oder Zweck fehlt, bis wann sich das ergänzen lässt, auch in früheren offenen Monaten.
- **Lücken im Kilometerstand** ab 0,1 km sieht die Verwaltung zwischen den Fahrten; im Fahrtenbuch eines Fahrzeugs stehen sie als Hinweis bei der Fahrt danach.
- `fb-einladen --offen` und `--zurueckziehen` für Einladungen am Server. Ein vertippter Schalter wie `--api` wird nicht mehr als Name genommen (Rückmeldung aus der ersten Installation).
- Noch offen: Clockify, Kalender, Urlaub, Erinnerungen per Push oder Mail.

## [0.13.0] – 2026-12-25

- **Dienst `fb-fleet`** ([README](crates/fb-fleet/README.md), [ADR-024](adr/README.md#adr-024-tesla-zugang-in-einem-eigenen-dienst)): Anmeldung am Tesla-Konto mit OAuth, Token erneuern, tägliche Fahrzeugliste und Supercharger-Sitzungen ins Journal. Bisher nur am Simulator erprobt.
- Weboberfläche: Tesla-Konto verbinden, abgleichen und trennen unter „Verwaltung“; Fahrzeuge aus dem Konto übernehmen.
- Migration 0005: Schema `fleet` und Rolle `fb_fleet`. Die Zugangsdaten sind verschlüsselt und für `fb-api` nicht lesbar.
- `deploy/server/tesla-app.sh` hinterlegt Client ID und Client Secret; im Probebetrieb ist der Simulator schon eingerichtet.
- Noch offen: Rechnungs-PDF, Telemetrie-Konfiguration der Fahrzeuge, Anmeldung bei Tesla selbst.

## [0.12.0] – 2026-12-25

- **Installation auf dem Server** ([Anleitung](docs/installation.md)): fertiges Paket für Debian 13, ein Skript für Datenbank, Benutzer, Schlüssel und Dienste, wahlweise als Probebetrieb mit „Hedwig“ in eigener Datenbank oder echt. Vor jeder Aktualisierung wird die Datenbank gesichert.
- `deploy/server/verbinden.sh` ergänzt seda und sedat, zeigt jede Änderung vorher an und spielt bei einem Fehler den alten Stand zurück.
- Vorlage für sedat berichtigt: Der Pfad `/api` wurde abgeschnitten und das PROXY-Protokoll mitgeschickt, `fb-api` wäre so nicht erreichbar gewesen.
- `fb-ledger` liest den Hauptschlüssel jetzt auch mit den Rechten, die systemd vergibt; der Dienst wäre sonst nicht gestartet.
- Noch offen: Probe auf einem echten Debian 13 mit systemd.

## [0.11.0] – 2026-12-25

- **Monats-Fahrtenbuch** je Fahrzeug oder Person als PDF/A-3b mit eingebetteter CSV, zum Herunterladen in der Weboberfläche ([fb-export](crates/fb-export/README.md)).
- Vor dem Monatsabschluss als vorläufig gekennzeichnet; danach bei jedem Abruf bytegleich, mit Hash im Journal (Migration 0004).
- Privatfahrten stehen ohne Ort und Zweck darin.
- PDF mit `krilla` und eigenem Schriftsatz statt Typst ([ADR-023](adr/README.md#adr-023-exporte-mit-kleinem-eigenem-schriftsatz-statt-typst)); die beiden Ausnahmen in `deny.toml` entfallen. Rust ab 1.92.
- Die Prüfung auf GitHub läuft jetzt auch ohne Pull Request, bevor eine Fassung in `main` kommt.
- Noch offen: Signatur, QR-Code, Siegel, Jahresübersicht.

## [0.10.0] – 2026-12-25

- **Weboberfläche** ([client/](client/), Deutsch und Englisch): Fahrten je Monat mit Summen, Zweck und Art der Fahrt mit einem Tipp, Fahrt nachtragen oder ausnehmen, Änderungsverlauf, Verwaltung von Fahrzeugen, Personen und Stammfahrern, „Wer hat meine Fahrten gesehen?“.
- **Dienst `fb-api`** ([README](crates/fb-api/README.md)): Anmeldung mit Passkey ohne Passwort, Einladungen, Rollen Fahrer und Verwaltung, Fahrer-Check-in mit PIN (auch über einen NFC-Aufkleber), Monatsabschluss von Hand oder nach dem 15. von selbst.
- **`fb-sicht`** berechnet Fahrer, Art und Zweck jeder Fahrt aus dem Journal. Eine Anmeldung gilt für die nächste Fahrt, höchstens 12 Stunden; sonst zählt der Stammfahrer, privat.
- Fremde Privatfahrten sieht die Verwaltung nur mit Zeit, Kilometern und Fahrer.
- Migration 0003: Schemata `zugang` und `protokoll`, Rolle `fb_api`, die nur Eingaben von Personen buchen darf.
- `deploy/probe.sh` startet alles zusammen mit „Hedwig“ auf einem Rechner.
- Noch offen: Adressen statt Koordinaten, Fahrzeug-Seite, Erinnerungen, TOTP, Monatssiegel.

## [0.9.0] – 2026-12-25

- **Mock-Tesla-Dienst** (`tesla-sim mock`, [README](crates/tesla-sim/README.md#mock-dienst-mit-hedwig)): das Model Y „Hedwig“ in echter Zeit mit Bedienseite im Browser. Es fährt, lädt und parkt auf Knopfdruck, beantwortet die Fleet API und sendet auf Wunsch laufend Telemetrie an Teslas `fleet-telemetry`.
- Befehle für Schloss, Klima, Temperatur, Ladelimit, Ladeklappe, Wächter-Modus und Ladeende wirken jetzt am simulierten Fahrzeug.
- Szenarien kennen Modell, Adresse, Version, Ladelimit und Temperaturen.

## [0.8.0] – 2026-12-23

- **Empfangsdienst `fb-ingest`** ([README](crates/fb-ingest/README.md)), Teil von Modulwoche 3: nimmt die Nachrichten von Teslas `fleet-telemetry` an, speichert sie verschlüsselt und bucht erkannte Fahrten ins Journal. Das Fahrzeug bekommt die Bestätigung erst, wenn alles in einer Transaktion gespeichert ist; bei jeder Störung sendet es erneut.
- **Architektur geändert ([ADR-022](adr/README.md#adr-022-direkte-annahme-ohne-bus)):** kein MQTT-Broker. Teslas MQTT-Ausgang lässt die Messzeit weg, Fahrten aus einem Funkloch wären damit falsch. `fb-ingest` nimmt die Daten über einen Unix-Socket direkt an, Mosquitto entfällt.
- Migration 0002: Schema `roh` (Rohsignale mit Löschung nach 90 Tagen, Zustand, zurückgestellte Buchungen) und Rolle `fb_ingest`, die nur Fahrt-, Lücken- und Ladeereignisse buchen darf.
- Getestet mit Teslas Server und PostgreSQL: Datenbankausfall, Absturz mitten im Empfang, doppelte und unlesbare Nachrichten, fremde Fahrzeuge, abgeschlossener Monat (T-EMPF-01 bis 03).
- Units für systemd und Konfiguration für `fleet-telemetry` in `deploy/`; Einrichtung in [Kapitel 21](docs/21-betrieb.md#empfang-der-fahrzeugdaten).
- Noch offen: echte Fahrzeuge (Tesla-Freigabe), Ladevorgänge aus den Signalen, Werkzeug für zurückgestellte Buchungen.

## [0.7.1] – 2026-12-23

- Anleitung für [fb-fahrt](crates/fb-fahrt/README.md): Verwendung, Speichern des Zustands, einstellbare Werte und wovon sie abhängen.

## [0.7.0] – 2026-12-23

- **Fahrterkennung `fb-fahrt`** ([Kapitel 06](docs/06-fahrtenbuch-logik.md#fahrterkennung)), Kern aus Modulwoche 4: Beginn, Ende, Strecke, Energie und Navigationsziel jeder Fahrt, Lückenfahrten, Vorschlag zum Zusammenführen nach kurzem Halt, Positivliste der Fahrzeuge.
- T-FAHRT-01 bis 06 erfüllt, dazu Eigenschaftstests mit zufälligen Fahrten und Funklöchern: Kein Kilometer geht verloren, jede Fahrt hat ein Ende, Neustart und doppelte Nachrichten ändern nichts. Ein Test führt vom simulierten Fahrzeug bis ins verschlüsselte Journal und zu `fb-verify`.
- Kapitel 06 genauer: Nachlauf nach dem Parken, Parken im Funkloch, unmögliche Kilometerstände, Monat einer Fahrt.
- Noch offen: der Dienst `fb-ingest`, der die Nachrichten vom Telemetrie-Server holt und Rohsignale speichert.

## [0.6.1] – 2026-12-23

- Kapitel 20 beschreibt die Prüfung bei jeder Änderung und den Testlauf am eigenen Rechner. Der erste CI-Lauf von 0.6.0 war unter Linux und Windows ohne Fehler.

## [0.6.0] – 2026-12-23

Modulwoche 1 und der Simulator aus Modulwoche 2; beides braucht keinen Zugang zu Tesla.

- **Journal `fb/1`** ([Kapitel 05](docs/05-datenmodell-journal.md)): Inhalt je Mandant und Jahr verschlüsselt, Hash-Kette über das Chiffrat, Schlüssel nach der Frist vernichtbar. Neues Programm `fb-ledger` (migrieren, buchen, exportieren, Schlüssel vernichten), Migration 0001 mit Rückwärtsskript, Testvektoren in `testdaten/`.
- `fb-verify kette` prüft `fb/1` mit eigenem Code, auch auf Ereignisse zu abgeschlossenen Monaten.
- Neue Ereignisarten `VERMERK` und `SCHLUESSEL_VERNICHTET`. `fb_ledger` darf nur die Funktion `journal.buchen` aufrufen, nicht selbst einfügen.
- **`tesla-sim`** ([README](crates/tesla-sim/README.md)): Fleet API mit Anmeldung, Ladehistorie, Rechnungen, Befehlen, Limits und Störungen; Telemetrie-Sender mit mTLS für T-FAHRT-01 bis 06 und T-LADEN-01 bis 03. Geprüft gegen Teslas `fleet-telemetry` 0.10.2.
- **CI** bei jeder Änderung: Format, Clippy, Tests mit PostgreSQL und Teslas Telemetrie-Server, Bau unter Windows, `cargo deny`, OSV, SBOM.
- Berichtigt in Kapitel 03: Tesla liefert Kilometerstand, Reichweite und Geschwindigkeit in **Meilen**; `prefer_typed` gibt es nicht mehr; der Puffer im Fahrzeug zählt Nachrichten, nicht Minuten.
- Noch offen aus Modulwoche 1: versiegeltes CRA-Paket (braucht ppc-sealservice), Hauptschlüssel im TPM (braucht den Server).

## [0.5.1] – 2026-12-22

- **Mehrsprachige Oberflächen (ADR-021, Kapitel 26):** `tfb.ppc.at` und `ca.tfb.ppc.at` vollständig auf Deutsch und Englisch, dazu Startseite, Impressum und CA-Seite in 20 weiteren EU-Sprachen; die Datenschutzerklärung zeigt dort vorerst die englische Übersetzung. Sprachauswahl auf jeder Seite, `hreflang`-Verweise, deutsche Adressen unverändert.
- Neu: `fb-site` erzeugt `site/` aus `texte/`; `fb-texte` liefert die Meldungen von `fb-verify` und `fb-signer` auf Deutsch und Englisch (`FB_LANG=en`).
- Betreiberangaben für Impressum und Datenschutz stehen nur noch in `texte/angaben.json`.
- Englische Projektübersicht [README.en.md](README.en.md).
- `Cargo.lock` eingecheckt, damit jeder Bau dieselben Abhängigkeiten verwendet.
- Behoben: Die Tests von `fb-journal` und `fb-verify` ließen sich nicht übersetzen, weil der Pfad zu den Testvektoren noch auf PPCShop zeigte; breite Tabellen ragten am Handy über den Rand.

## [0.5.0] – 2026-12-18

- **Inbetriebnahme Teil 1** in `deploy/`: DNS-Einträge mit CAA (keine öffentliche CA für `tm.tfb.ppc.at`), Ausschnitte für seda und sedat, Erzeugung des App-Schlüssels, Texte für den Antrag auf developer.tesla.com, Abrechnungslimit, Registrierung für die Region EU.
- Statische Seiten in `site/`: `tfb.ppc.at` mit Startseite, Impressum und Datenschutzerklärung; `ca.tfb.ppc.at` als öffentliche Seite der eigenen CA.
- O-25 erledigt: SNI-Durchleitung ist in sedat 0.3.2 umgesetzt.

## [0.4.1] – 2026-12-18

- Lohnverrechnung: LV-Meldung am Monatsende, Änderungen bis zum Abschluss über individuelle Aufrollung, nicht automatisiert; Anzeige der Abweichung je Fahrer (O-16 teilweise erledigt).

## [0.4.0] – 2026-12-18

- **Eigene Offline-CA (ADR-020, O-09 erledigt):** `ca.tfb.ppc.at` im Büro ohne Netz, Root auf Hardware-Schlüsseln, signiert die Serverzertifikate für die Telemetrie je Standort; neue Programme `fb-ca` und `fb-zert`, neues Kapitel 25, Risiko T14, Tests T-CA.
- Telemetrie-Name gekürzt: `tm.tfb.ppc.at`.
- **Monatsabschluss am 15. des Folgemonats** (ADR-019 geändert): Fahrdaten fest ab Erfassung wie bei der Registrierkasse, Zuordnung und Text bis zum Abschluss änderbar; automatischer Abschluss am 15.

## [0.3.0] – 2026-12-18

- **Fahrerzuordnung neu (ADR-018):** Stammfahrer je Fahrzeug, ohne andere Angabe privat; NFC und PIN melden einen anderen Fahrer für eine Fahrt an (beruflich). Fahrzeugseite nur für die Verwaltung, Fahrerseite mit Fahrzeug nur zur Anzeige.
- **Änderbar bis zum Monatsabschluss (ADR-019):** Texte, Ziele, privat/beruflich, neue Fahrten, „ignorieren“ bis zum Abschluss im übernächsten Monat; Löschen und Koordinaten nie; danach versiegelt. Neue Ereignisse, Tests T-KORR, T-ABSCHLUSS.
- Erledigt: O-01 (Name, Hersteller, AUTHORS.md), O-05, O-10 (`tfb.ppc.at`), O-24, O-27. O-09: Nachweis, dass Tesla eine eigene CA annimmt; Entscheidung offen.

## [0.2.1] – 2026-12-18

- O-07, O-26 und O-29 erledigt: Malama IT GmbH ist eigene Gesellschaft (AVV), kein Betriebsrat (Einzelzustimmungen nach § 10 AVRAG liegen vor), Einzelunternehmen mit allen Fahrzeugen im Betriebsvermögen (Privatanteil des Inhabers, Sachbezug der Mitarbeiter).
- Privatfahrten werden aufgezeichnet (Sachbezug ab 2027); Sichtbarkeit in Kapitel 11 geregelt.
- Kapitel 4: Auftrag an sedat für die Telemetrie-Durchleitung (O-25, Weg A).

## [0.2.0] – 2026-12-18

Vorgaben vom 18.12.2026 eingearbeitet.

### Geändert

- **Kopieren statt Einbinden (ADR-013):** `fb-journal`, `fb-siegel`, `fb-signer`, `fb-zeitstempel`, `fb-worm`, `fb-verify`, `fb-uhr`, `fb-netz` aus PPCShop (`c2865aa`) und `fb-log` aus ppc-sealservice (`6e3fa92`) als eigene Crates kopiert; Vorlagen für Passkeys, Datenbank, PDF/A und Siegeldienst in `uebernahme/`; keine Abhängigkeit zu anderen Repositories.
- **seda und sedat nur betrieben (ADR-015):** Web-Client als statischer Client in seda, alle aktiven Dienste hinter sedat; offene Frage zur Telemetrie über sedat (O-25).
- **Siegel lokal (ADR-014):** Transparenz-Log und Zeitstempel im eigenen `fb-siegeldienst`; ppc-sealservice nur für CRA-Unterlagen.
- Ausgangslage: 5 Fahrzeuge im Eigentum von Wolfgang Preier, Mitarbeiter fahren alle Fahrzeuge, zwei Standorte (Malama und Büro, ADR-017); Kostenschätzung für 5 Fahrzeuge; Datenschutz für gemeinsam genutzte Fahrzeuge; Sachbezug je Fahrer.
- Umsetzungsplan auf 16 Modulwochen für S1–S4.

### Hinzugefügt

- **Fahrer-Check-in** per NFC, PIN auf der Fahrzeug-Seite oder App (ADR-018), Anforderungen F-23 bis F-26, N-12 bis N-14.
- **CRA von Anfang an (ADR-016):** Dossier in `cra/` mit Risikobewertung, Anhang-I-Matrix, Schwachstellen und ENISA-Meldung, Komponenten, Supportzeitraum, technischer Dokumentation, Konformitätserklärung und Nutzerinformationen.
- **Fahrtenschreiber-Export wie beim Lkw** (I-19) nach dem Vorbild von Anhang IC der DVO (EU) 2016/799.
- Workspace `Cargo.toml`, `deny.toml`, `clippy.toml`, SQL-Vorlagen, Testvektoren, Herkunftsnachweis.
- Rechtsquellen: Fahrtenschreiber-VO, DVO 2016/799, Arbeitszeitgesetz.
- Offene Punkte O-25 bis O-29.

## [0.1.0] – 2026-12-18

Erster Vorab-Plan.

### Hinzugefügt

- Übersicht, Anforderungen und Analyse von TeslaMate (Elixir, AGPL-3.0) und TeslaMateApi (Go, MIT) auf Stand 17./15.12.2026.
- Tesla-Schnittstellen: Fleet API, Fleet Telemetry, Vehicle-Command-Proxy, Ladehistorie und Rechnungs-PDFs, Kosten und Tageslimits.
- Architektur in Rust mit Journal, Tagessiegeln und WORM-Ablage aus PPCShop, Eingang über sedat und seda.
- Fahrtenbuch-Logik, Ladeerkennung, Belege und Abos, Exporte für Finanzamt und BMD.
- Rechtestufen für Fahrzeugbefehle.
- Anmeldung mit Passkeys, Rollen, Geräte-Bindung für die Seite im Fahrzeug-Browser.
- Sicherheit und Kryptografie: Bedrohungsmodell, TLS mit hybridem Schlüsseltausch, Zertifikate, Schlüsselverwaltung, Signaturen, Lieferkette.
- Datenschutz: Rollen, Rechtsgrundlagen, DSFA, Löschkonzept, Mitarbeiterfahrzeuge (ArbVG, AVRAG).
- Finanzamt: Fahrtenbuch-Anforderungen, Sachbezug 2027, Vorsteuer, Heimladen-Kostenersatz, Aufbewahrung.
- CRA und Produktrecht für drei Betriebsarten (selbst, Open Source, gehostet).
- Erweiterungen: App für iPhone und Android, Fahrzeug-Seite, Clockify, Lagebild, Fernüberwachung, Lichtspiel, Ideenkatalog.
- Tests mit Fleet-API-Simulator, Betrieb, Umsetzungsplan in Stufen, offene Punkte, ADR-001 bis ADR-012, Vorlagen, Rechtsquellen, Diagramme.
