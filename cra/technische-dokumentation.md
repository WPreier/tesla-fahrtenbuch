# Technische Dokumentation (Gliederung nach Anhang VII)

| Z | Inhalt nach Anhang VII | Wo |
|---|---|---|
| 1 | allgemeine Beschreibung: Zweck, Versionen, Fotos/Abbildungen, Nutzerinformationen | [docs/00](../docs/00-uebersicht.md), [nutzerinformation.md](nutzerinformation.md) |
| 2a | Entwurf, Entwicklung, Herstellung, Architektur, Zusammenspiel der Komponenten | [docs/04](../docs/04-architektur.md), [docs/05](../docs/05-datenmodell-journal.md) |
| 2b | Schwachstellenbehandlung: SBOM, CVD-Richtlinie, Kontakt, Update-Verteilung | [schwachstellen.md](schwachstellen.md), [SECURITY.md](../SECURITY.md), SBOM je Release |
| 2c | Herstellungs- und Überwachungsprozess, Validierung | [docs/20](../docs/20-tests-qualitaet.md), [docs/21](../docs/21-betrieb.md) |
| 3 | Bewertung der Cybersicherheitsrisiken | [risikobewertung.md](risikobewertung.md) |
| 4 | Begründung des Supportzeitraums | [supportzeitraum.md](supportzeitraum.md) |
| 5 | angewandte Normen und Spezifikationen | OWASP ASVS 5.0 Stufe 2; RFC 8785, 9162, 3161; FIPS 204; harmonisierte Normen zum CRA, sobald veröffentlicht |
| 6 | Prüfberichte | je Release unter `cra/berichte/<version>/` |
| 7 | EU-Konformitätserklärung | [konformitaetserklaerung-entwurf.md](konformitaetserklaerung-entwurf.md) |
| 8 | SBOM (auf Verlangen der Marktüberwachung) | je Release; schon jetzt CycloneDX aus jedem CI-Lauf (Artefakt `sbom`) |
