# 13 CRA und Produktrecht

**Kurz:** Für den Eigenbetrieb und für ein nicht monetarisiertes Open-Source-Projekt gilt der Cyber Resilience Act (CRA) nicht. Sobald Apps, Installationspakete oder ein Dienst mit Apps im Rahmen einer Geschäftstätigkeit angeboten werden, ist PPC Hersteller. Der Plan erfüllt die Anforderungen aus Anhang I deshalb von Anfang an, damit dieser Schritt nur Dokumentation und Meldeweg kostet, keinen Umbau.

## Anwendbarkeit

| Betriebsart | CRA | Begründung |
|---|---|---|
| A Eigenbetrieb | nein | nicht in Verkehr gebracht |
| B Open Source auf GitHub, ohne Monetarisierung | nein | freie Software außerhalb einer Geschäftstätigkeit; Spenden ändern daran nichts |
| B, aber mit bezahltem Support, Installation oder Wartung durch PPC | prüfen, voraussichtlich ja | Monetarisierung macht die Bereitstellung geschäftlich |
| C gehosteter Dienst nur im Browser | eher nein | reine Fernverarbeitung ohne Produkt ist kein Produkt mit digitalen Elementen |
| C mit App im Store oder Installationspaket | ja | App ist Produkt; der Server ist ihre Datenfernverarbeitungslösung |

Kategorie: Standard (nicht in Anhang III/IV) → Konformitätsbewertung durch den Hersteller selbst (Modul A).

## Fristen

| Datum | Pflicht |
|---|---|
| seit 11.9.2026 | Meldung aktiv ausgenutzter Schwachstellen und schwerwiegender Vorfälle an CSIRT und ENISA: 24 h Frühwarnung, 72 h Meldung, 14 Tage bzw. 1 Monat Abschlussbericht |
| ab 11.12.2027 | alle Herstellerpflichten: Anhang I, technische Dokumentation (Anhang VII), EU-Konformitätserklärung, CE-Kennzeichnung, Nutzerinformationen (Anhang II), Supportzeitraum |

## Anhang I im Plan

| Anforderung | Umsetzung | Kapitel |
|---|---|---|
| keine bekannten ausnutzbaren Schwachstellen | OSV, cargo-deny, SBOM, VEX vor jedem Release | [10](10-sicherheit-kryptografie.md) |
| sichere Grundeinstellung | Start verweigert ohne gesetzte Geheimnisse, keine offenen Ports, Befehle standardmäßig nur Stufe „erlaubt“ | [08](08-schreibzugriffe-befehle.md), [21](21-betrieb.md) |
| Sicherheitsupdates | Release-Klassen, automatische Benachrichtigung, Updates getrennt von Funktionen | [21](21-betrieb.md) |
| Zugriffsschutz | Passkeys, Rollen, Gerätezeichen | [09](09-anmeldung-zugriffsschutz.md) |
| Vertraulichkeit | TLS 1.3 mit hybridem Schlüsseltausch, verschlüsselte Nutzlast | [10](10-sicherheit-kryptografie.md) |
| Integrität | Journal, Siegel, signierte Releases | [05](05-datenmodell-journal.md) |
| Datenminimierung | nur nötige Telemetrie-Felder, Löschfristen | [11](11-datenschutz-dsgvo.md) |
| Verfügbarkeit | Puffer im Fahrzeug, Sicherung, Wiederherstellungsprobe | [21](21-betrieb.md) |
| kleine Angriffsfläche | zwei offene Ports, getrennte Dienste, Sandboxen | [04](04-architektur.md) |
| Protokollierung | Journal, Zugriffsprotokoll, Sicherheitsereignisse | [09](09-anmeldung-zugriffsschutz.md) |
| sichere Löschung | Schlüsselvernichtung, Export der eigenen Daten | [05](05-datenmodell-journal.md) |
| Schwachstellenbehandlung | SECURITY.md, CVD, Advisories mit CSAF, SBOM | unten |

## Schwachstellen

1. Meldung über [SECURITY.md](../SECURITY.md) oder GitHub Private Vulnerability Reporting.
2. Bewertung mit CVSS 4.0, VEX-Aussage zu betroffenen Versionen.
3. Behebung nach Release-Klasse; Advisory mit CVE (über GitHub als CNA) und CSAF 2.0.
4. Ist die Lücke aktiv ausgenutzt und der Dienst ein Produkt (oben): Meldung über die Single Reporting Platform der ENISA in den Fristen.
5. Nutzer werden über App, Mail und die öffentliche Transparenz-Seite informiert.

## Werkzeuge aus den eigenen Repositories

| Repository | Beitrag |
|---|---|
| [SOVECA](https://github.com/WPreier/SOVECA) | SBOM (CycloneDX), VEX-Erreichbarkeitsprüfung, CRA-Dossier, Selbstprüfung in der CI |
| [CRADiPa](https://github.com/WPreier/CRADiPa) | CRA-Meldewege und Nachweise, falls der Dienst als Produkt angeboten wird |
| [ppc-sealservice](https://github.com/WPreier/ppc-sealservice) | Versiegeln von SBOM, Testberichten und Konformitätserklärung |
| [KMBHelp](https://github.com/WPreier/KMBHelp) | Vorbild für `cra:evidence` und Sicherheitsbericht |

## Weiteres Produktrecht und Verträge

| Thema | Bedeutung |
|---|---|
| Produkthaftung (neue Produkthaftungsrichtlinie, PHG ab 9.12.2026) | Software ist Produkt; freie Software außerhalb einer Geschäftstätigkeit ausgenommen; bei Betriebsart C Haftung für Fehler, die zu Datenverlust führen |
| KI-Verordnung | Zweck-Vorschläge per Regel sind keine KI; wird später ein Sprachmodell genutzt (z. B. MCP-Fragen), gilt ab 2.8.2026 die Kennzeichnungspflicht nach Art. 50 |
| Tesla Fleet API Agreement | nur benötigte Datenkategorien anfordern, Datenschutzerklärung, keine Weitergabe; Verstoß kann zum Sperren des Entwicklerzugangs führen |
| App-Stores | Datenschutzangaben, Login mit Passkey, Kontolöschung in der App (Apple-Vorgabe) |
| Marke „Tesla“ | nur beschreibend („für Tesla-Fahrzeuge“), kein Logo, Hinweis auf fehlende Verbindung; Produktname ohne „Tesla“ empfohlen (O-01) |
| Impressum und Offenlegung | § 5 ECG und § 25 MedienG für die öffentliche Website |
| Verbraucherrecht | nur bei Verkauf an Verbraucher (FAGG, KSchG, VGG mit Updatepflicht) – in ShopPlan bereits ausgearbeitet |
| Lizenzen | Apache-2.0 für eigenen Code; Tesla-Programme Apache-2.0; keine AGPL-Teile (TeslaMate nicht übernommen) |
