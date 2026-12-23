# 00 Übersicht

**Ziel:** Ein selbst betriebener Dienst erfasst Fahrten und Ladevorgänge von Tesla-Fahrzeugen über die offiziellen Tesla-Schnittstellen, führt daraus ein Fahrtenbuch, das das österreichische Finanzamt anerkennen kann, und hält alle Ladebelege und Abo-Rechnungen geordnet und unveränderlich vor.

## Abgrenzung

| Gehört dazu | Gehört nicht dazu |
|---|---|
| Fahrten, Ladevorgänge, Ladeorte, Kilometerstand, Ladestand | Fahrverhalten bewerten (Beschleunigung, Geschwindigkeit je Fahrer) |
| Zweck, Kunde, Kategorie je Fahrt | Überwachung von Mitarbeitern außerhalb der Arbeitszeit |
| Supercharger-Rechnungen automatisch, Abo- und Fremdrechnungen per Import | Buchhaltung selbst (bleibt bei KMB in BMD) |
| Export für Finanzamt, KMB und BMD | Grafana-Dashboards wie in TeslaMate |
| Ausgewählte Fahrzeugbefehle mit Rechtestufen | Keyless Driving, Teilen des Fahrzeugs, Fahrer einladen |
| Erweiterungen wie Lagebild, Clockify, Lichtspiel | Werbung, Tracking, Weitergabe an Dritte |

## Ausgangslage

| Punkt | Stand (18.12.2026) |
|---|---|
| Fahrzeuge | 5 Tesla, alle im Betriebsvermögen des Einzelunternehmens Wolfgang Preier |
| Fahrer | Wolfgang Preier und Mitarbeiter; **jeder darf jedes Fahrzeug jederzeit fahren** |
| Vertraulichkeit und Datenschutz | gelten vollständig, für alle Fahrer gleich |
| Server | zwei Standorte: Malama IT GmbH (GF Wolfgang Preier, AVV) und Büro |
| Mitarbeiter | kein Betriebsrat; Zustimmung aller Fahrer nach § 10 AVRAG liegt vor; Privatfahrten werden aufgezeichnet (Sachbezug ab 2027) |

Daraus folgt: Die **Zuordnung jeder Fahrt zu einer Person** ist eine Kernfunktion (Fahrer-Check-in, [09](09-anmeldung-zugriffsschutz.md#fahrer-check-in)), der Arbeitnehmerdatenschutz gilt von Anfang an ([11](11-datenschutz-dsgvo.md)), und der Sachbezug wird je Fahrer berechnet ([12](12-finanzamt-steuer.md)).

## Grundsätze

| Grundsatz | Kurz |
|---|---|
| Kopieren statt Einbinden | Code aus eigenen Projekten liegt als Kopie hier; keine Abhängigkeit zu anderen Repositories ([ADR-013](../adr/README.md#adr-013-kopieren-statt-einbinden)) |
| seda und sedat nur betreiben | der Web-Client liegt in seda, jeder aktive Dienst hängt hinter sedat ([ADR-015](../adr/README.md#adr-015-web-client-in-seda-dienste-an-sedat)) |
| Nachweise lokal | Siegel und Transparenz-Log im eigenen System; ppc-sealservice nur für CRA-Unterlagen ([ADR-014](../adr/README.md#adr-014-siegel-und-transparenz-lokal)) |
| CRA von Anfang an | Unterlagen und Abläufe, als wäre das Produkt am Markt ([ADR-016](../adr/README.md#adr-016-cra-von-anfang-an), [cra/](../cra/)) |

## Betriebsarten

| Art | Wer betreibt | Folgen |
|---|---|---|
| **A Eigenbetrieb** (jetzt) | Wolfgang Preier für die eigenen 5 Fahrzeuge und seine Mitarbeiter | DSGVO und Arbeitsrecht voll; CRA rechtlich nicht, aber eingebaut |
| **B Open Source** | jeder, der den Code von GitHub nimmt | Repository öffentlich, Apache-2.0 |
| **C Gehosteter Dienst** | Malama oder PPC für Kunden | Auftragsverarbeitung (Art. 28 DSGVO), CRA-Herstellerpflichten rechtlich, Impressum, AGB |

Art C ist ohne Umbau möglich: Mandanten, CRA-Unterlagen und Meldeweg sind von Anfang an vorhanden.

## Stufen

| Stufe | Inhalt | Ergebnis |
|---|---|---|
| **S1 Fahrtenbuch** | Telemetrie, Fahrterkennung, Zweck, Journal, Export | prüffähiges Monats-Fahrtenbuch |
| **S2 Laden und Belege** | Ladeerkennung, Supercharger-Rechnungen, Mail-Import, BMD | vollständige Ladeaufstellung |
| **S3 Bedienung** | Passkeys, PWA, Seite im Fahrzeug, Befehle der Stufe „erlaubt“ | Alltag ohne Laptop |
| **S4 Integrationen** | Clockify, Kalender, Navigation, Fernüberwachung | weniger Handarbeit |
| **S5 Gemeinsam** | Lagebild, Mehr-Fahrer, Lichtspiel, native Apps | Mehrwert für alle Beteiligten |

Details und Modulwochen in [22](22-umsetzungsplan.md).

## Versionierung

| Gegenstand | Schema | Regel |
|---|---|---|
| **Plan** (dieses Repository, Datei `VERSION`) | `MAJOR.MINOR.PATCH` | PATCH = Korrekturen und Klarstellungen; MINOR = neue Kapitel, Entscheidungen, Anforderungen; MAJOR = freigegebener Plan. **1.0.0** = Freigabe zur Umsetzung. |
| **Software** (später, je Programm) | SemVer, Tag `vX.Y.Z` | MINOR = neue Funktion, PATCH = Fehlerbehebung; Release-Klassen wie in ShopPlan Kap. 36 (berührter Bereich bestimmt die Pflichttests) |
| **Formate** | eigene Versionsnummer im Datensatz | Journal-Ereignis `v1`, Siegel `v1`, Export `fahrtenbuch/1`, API `/v1/` – nie stillschweigend ändern, neue Version parallel |
| **Datenbankschema** | fortlaufende Migrationen mit Rückwärtsskript | `migrationen/`, ausgeführt von `fb-ledger migrieren` |

Jede Änderung: neue Nummer in `VERSION`, Eintrag im [CHANGELOG](../CHANGELOG.md), Commit mit dieser Nummer. Entscheidungen bekommen eine ADR in [adr/](../adr/), offene Fragen eine Kennung `O-xx` in [23](23-offene-punkte.md).

## Kennungen

| Präfix | Bedeutung | Kapitel |
|---|---|---|
| F-xx | fachliche Anforderung | [01](01-anforderungen.md) |
| N-xx | nichtfunktionale Anforderung | [01](01-anforderungen.md) |
| R-xx | rechtliche Anforderung | [11](11-datenschutz-dsgvo.md), [12](12-finanzamt-steuer.md), [13](13-cra-produktrecht.md) |
| S-xx | Sicherheitsmaßnahme | [10](10-sicherheit-kryptografie.md) |
| B-xx | Fahrzeugbefehl | [08](08-schreibzugriffe-befehle.md) |
| T-xx | Testfall | [20](20-tests-qualitaet.md) |
| O-xx | offener Punkt | [23](23-offene-punkte.md) |
| ADR-xxx | Architekturentscheidung | [adr/](../adr/) |

## Begriffe

| Begriff | Bedeutung |
|---|---|
| Fahrt | Strecke von einem Halt in Parkstellung (P) bis zum nächsten |
| Reise | mehrere Fahrten mit gemeinsamem Zweck, für den Export zusammengefasst |
| Lückenfahrt | Kilometer, die ohne Aufzeichnung gefahren wurden (Kilometerstand springt) |
| Journal | nur anhängbare Ereignisliste mit Hash-Kette; einzige Quelle der Wahrheit |
| Siegel | täglich signierter Stand des Journals (Ed25519 + ML-DSA-65) |
| Geozone | benannter Ort mit Radius (Zuhause, Büro, Kunde X, Supercharger Y) |
| Telemetrie | Datenstrom, den das Fahrzeug selbst an unseren Server schickt (Fleet Telemetry) |
| Command-Proxy | Teslas Programm, das Befehle mit unserem Schlüssel signiert |
