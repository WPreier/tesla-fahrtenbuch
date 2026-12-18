# 13 CRA und Produktrecht

**Kurz:** Der Cyber Resilience Act (CRA) wird **von Anfang an voll eingebaut**, als wäre das Fahrtenbuch schon ein Produkt am Markt. Rechtlich zwingend wird er erst, wenn Apps, Installationspakete oder ein Dienst mit Apps geschäftlich angeboten werden; bis dahin kostet die Vorarbeit wenig, später spart sie einen Umbau. Die Unterlagen liegen in [cra/](../cra/), versiegelt werden sie je Release bei ppc-sealservice.

## Anwendbarkeit heute und später

| Lage | CRA rechtlich | Umgang im Plan |
|---|---|---|
| Eigenbetrieb für die eigenen 5 Fahrzeuge | nein (nicht in Verkehr gebracht) | alle Pflichten trotzdem erfüllen |
| Open Source auf GitHub ohne Monetarisierung | nein | wie oben |
| bezahlter Support, Installation oder Hosting durch PPC bzw. Malama | voraussichtlich ja | Unterlagen sind dann schon da |
| App im Store oder Installationspaket | ja; der Server ist ihre Datenfernverarbeitung | wie oben |

Kategorie: Standard (nicht in Anhang III/IV) → Konformitätsbewertung durch den Hersteller selbst (Modul A, Anhang VIII). Hersteller: Wolfgang Preier, PPC.

## Fristen

| Datum | Pflicht |
|---|---|
| seit 11.9.2026 | Meldung aktiv ausgenutzter Schwachstellen und schwerwiegender Vorfälle über die Single Reporting Platform der ENISA: 24 h Frühwarnung, 72 h Meldung, Abschlussbericht 14 Tage nach Behebung bzw. 1 Monat nach Vorfallmeldung |
| ab 11.12.2027 | alle Herstellerpflichten: Anhang I, technische Dokumentation (Anhang VII), EU-Konformitätserklärung (Anhang V), CE-Kennzeichnung, Nutzerinformationen (Anhang II), Supportzeitraum, Aufbewahrung der Unterlagen 10 Jahre |

## Was eingebaut wird

| Pflicht | Umsetzung | Unterlage |
|---|---|---|
| Risikobewertung (Art. 13 Abs. 2) | Bedrohungsmodell, je Release aktualisiert | [cra/risikobewertung.md](../cra/risikobewertung.md) |
| Anhang I Teil I (Eigenschaften) | Matrix je Anforderung mit Nachweis | [cra/anhang-i-matrix.md](../cra/anhang-i-matrix.md) |
| Anhang I Teil II (Schwachstellen) | SBOM, CVD, Advisories, kostenlose Sicherheitsupdates | [cra/schwachstellen.md](../cra/schwachstellen.md), [SECURITY.md](../SECURITY.md) |
| Sorgfalt bei Fremdkomponenten (Art. 13 Abs. 5) | Kopierte `fb-*`-Crates, Teslas Go-Programme, crates.io-Abhängigkeiten, Mosquitto, PostgreSQL bewertet | [cra/komponenten.md](../cra/komponenten.md) |
| Supportzeitraum (Art. 13 Abs. 8) | mindestens 5 Jahre ab Inverkehrbringen, öffentlich genannt | [cra/supportzeitraum.md](../cra/supportzeitraum.md) |
| Meldepflichten (Art. 14) | Ablauf mit Rollen und Fristen, Übung einmal im Jahr | [cra/schwachstellen.md](../cra/schwachstellen.md#meldung-an-enisa) |
| Technische Dokumentation (Anhang VII) | Gliederung mit Verweisen auf die Kapitel | [cra/technische-dokumentation.md](../cra/technische-dokumentation.md) |
| EU-Konformitätserklärung (Anhang V) | Entwurf | [cra/konformitaetserklaerung-entwurf.md](../cra/konformitaetserklaerung-entwurf.md) |
| Nutzerinformationen (Anhang II) | Entwurf | [cra/nutzerinformation.md](../cra/nutzerinformation.md) |
| Nachweis der Unterlagen | Hash jeder Unterlage je Release bei ppc-sealservice, Ablage 10 Jahre | [cra/README.md](../cra/README.md) |

Werkzeuge: SOVECA (SBOM, VEX, Dossier) und CRADiPa (Nachweise, Meldewege) sind noch nicht fertig. Bis dahin erzeugt die CI die SBOM mit `cargo cyclonedx`, prüft mit `cargo deny` und OSV, und die Unterlagen werden von Hand gepflegt. Sobald SOVECA und CRADiPa einsatzbereit sind, übernehmen sie diese Schritte über ihre Schnittstellen.

## Weiteres Produktrecht und Verträge

| Thema | Bedeutung |
|---|---|
| Produkthaftung (neue Richtlinie, PHG ab 9.12.2026) | Software ist Produkt; bei geschäftlichem Angebot Haftung auch für Datenverlust; freie Software außerhalb einer Geschäftstätigkeit ausgenommen |
| KI-Verordnung | Zweck-Vorschläge per Regel sind keine KI; bei Sprachmodell-Fragen (MCP) Kennzeichnung nach Art. 50 seit 2.8.2026 |
| Tesla Fleet API Agreement | nur nötige Datenkategorien, Datenschutzerklärung, keine Weitergabe; Verstoß kann den Entwicklerzugang kosten |
| App-Stores | Datenschutzangaben, Kontolöschung in der App |
| Marke „Tesla“ | nur beschreibend, kein Logo, Hinweis auf fehlende Verbindung (O-01) |
| Impressum und Offenlegung | § 5 ECG und § 25 MedienG für die öffentliche Website |
| Verbraucherrecht | nur bei Verkauf an Verbraucher (FAGG, KSchG, VGG mit Updatepflicht) |
| Lizenzen | Apache-2.0; kopierte Teile Apache-2.0 vom selben Urheber; kein AGPL-Code |
