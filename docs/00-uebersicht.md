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

## Betriebsarten

| Art | Wer betreibt | Folgen |
|---|---|---|
| **A Eigenbetrieb** | du für deine eigenen Fahrzeuge | kein CRA, DSGVO nur soweit Mitarbeiter oder Dritte betroffen |
| **B Open Source** | jeder, der den Code von GitHub nimmt | Repository öffentlich, ohne Gewinnabsicht kein CRA-Hersteller ([13](13-cra-produktrecht.md)) |
| **C Gehosteter Dienst** | Malama oder PPC für Kunden | Auftragsverarbeitung (Art. 28 DSGVO), CRA-Herstellerpflichten, Supportzeitraum, Impressum, AGB |

Der Plan baut alles so, dass Art C ohne Umbau möglich ist: Mandanten, Konformitätsdokumente und Meldeweg sind von Anfang an vorgesehen, werden aber erst bei Bedarf eingeschaltet.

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
| **Datenbankschema** | fortlaufende Migrationen mit Rückwärtsskript | wie `ppc-db` in PPCShop |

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
