# Rechtsquellen

Die Liste [quellen.tsv](quellen.tsv) enthält alle Gesetze, auf die sich der Plan stützt. Die Skripte laden die geltenden Fassungen in deutscher Sprache von EUR-Lex und RIS nach `recht/texte/` (nicht im Repository) und halten SHA-256 und Abrufdatum in `MANIFEST.tsv` fest. Die Skripte stammen aus ShopPlan.

```bash
./recht/herunterladen.sh                                            # Linux
powershell -ExecutionPolicy Bypass -File .\recht\herunterladen.ps1  # Windows
```

Bei „prüfen“ ist die RIS-Gesetzesnummer vor der Verwendung zu kontrollieren.

## Zuordnung zu den Kapiteln

| Quelle | Bestimmungen | Kapitel |
|---|---|---|
| DSGVO | Art. 2, 5, 6, 13, 15–21, 25, 28, 30, 32–35 | [11](../docs/11-datenschutz-dsgvo.md) |
| DSG | Ergänzungen, Datenschutzbehörde | [11](../docs/11-datenschutz-dsgvo.md) |
| ArbVG, AVRAG | §§ 96, 96a ArbVG; § 10 AVRAG | [11](../docs/11-datenschutz-dsgvo.md) |
| TKG 2021 | § 165 Cookies | [11](../docs/11-datenschutz-dsgvo.md) |
| BAO | §§ 124–132 Aufzeichnung und Aufbewahrung | [12](../docs/12-finanzamt-steuer.md) |
| EStG, Sachbezugswerteverordnung | Privatanteil, Sachbezug, § 4c Ladestrom | [12](../docs/12-finanzamt-steuer.md) |
| UStG | § 11 Rechnungen, § 12 Vorsteuer, Eigenverbrauch | [12](../docs/12-finanzamt-steuer.md) |
| CRA | Art. 13, 14, 24, Anhänge I, II, VII | [13](../docs/13-cra-produktrecht.md) |
| Produkthaftungs-RL, PHG | Software als Produkt | [13](../docs/13-cra-produktrecht.md) |
| KI-Verordnung | Art. 50 Transparenz | [13](../docs/13-cra-produktrecht.md) |
| eIDAS | qualifizierte Zeitstempel und Siegel | [10](../docs/10-sicherheit-kryptografie.md) |
| ECG, MedienG | Impressum, Offenlegung | [13](../docs/13-cra-produktrecht.md) |
| NIS-2, NISG 2026 | nicht anwendbar (Betriebsgröße, Sektor); zur Kontrolle gelistet | [13](../docs/13-cra-produktrecht.md) |
| KFG | § 102 Abs. 3 Ablenkung beim Lenken: Bedienung nur im Stand | [14](../docs/14-apps-oberflaechen.md) |

Die Sachbezugswerteverordnung (§ 4c) und die DSFA-Verordnung der Datenschutzbehörde sind Verordnungen und im RIS unter „Bundesrecht konsolidiert“ zu suchen; ihre Nummern ergänzen wir nach Prüfung.

## Weitere Unterlagen

- [Tesla Fleet API Agreement und Dokumentation](https://developer.tesla.com/docs/fleet-api)
- [BMF-Erlass Strompreis 2026](https://findok.bmf.gv.at/findok/resources/pdf/330b9944-61ce-43ac-bfb3-f2146607be9d/83928.1.1.pdf)
- [OWASP ASVS 5.0](https://owasp.org/www-project-application-security-verification-standard/)
- Weitere Quellen je Kapitel am Kapitelende.
