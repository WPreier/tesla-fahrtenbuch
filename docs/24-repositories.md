# 24 Verwendete Repositories

**Kurz:** So wenig Verbindungen wie möglich. Code aus eigenen Projekten wird **kopiert** und hier gepflegt; Programme wie seda und sedat werden nur **betrieben**; Dienste wie M-Con und tannbru werden über ihre **Schnittstelle** genutzt. Nur CRA-Dokumente gehen an ppc-sealservice. Stand: 18.12.2026.

| Repository | Art | Was | Wo hier |
|---|---|---|---|
| [PPCShop](https://github.com/WPreier/PPCShop) | **kopiert** (Commit `c2865aa`) | Journal, Siegel, Signierdienst, Zeitstempel, WORM, Prüfprogramm, Uhr, Netz; Vorlagen für Passkeys, Datenbank, PDF/A | `crates/fb-*`, `uebernahme/`, `migrationen/vorlage-ppcshop/` |
| [ppc-sealservice](https://github.com/WPreier/ppc-sealservice) | **kopiert** (Commit `6e3fa92`) | Transparenz-Log `seal-log`; Vorlage `seal-api` für den lokalen Siegeldienst; Muster für sedat- und seda-Konfiguration | `crates/fb-log`, `uebernahme/seal-api` |
| ppc-sealservice | **Dienst, nur CRA** | Versiegeln von SBOM, VEX, Konformitätserklärung, Testberichten je Release | [13](13-cra-produktrecht.md), [cra/](../cra/) |
| [seda](https://github.com/WPreier/seda) | **betrieben** | liefert den Web-Client und statische Dateien | `deploy/seda/` (Umsetzung) |
| [sedat](https://github.com/WPreier/sedat) | **betrieben** | Eingang und Anbindung aller aktiven Dienste | `deploy/sedat/` (Umsetzung); offene Frage O-25 |
| [M-Con](https://github.com/WPreier/M-Con) | **Schnittstelle** | Mailversand (Erinnerungen, Alarme, KMB-Paket) | `fb-integration` |
| [tannbru](https://github.com/WPreier/tannbru) | **Schnittstelle** | öffentliche Formulare (Lichtspiel-Anmeldung für Gäste) | [18](18-lichtspiel.md) |
| [SOVECA](https://github.com/WPreier/SOVECA) | **Werkzeug**, noch nicht fertig | SBOM, VEX, CRA-Dossier | CI, sobald einsatzbereit; bis dahin `cargo cyclonedx` und `cargo deny` |
| [CRADiPa](https://github.com/WPreier/CRADiPa) | **Werkzeug**, noch nicht fertig | CRA-Nachweise und Meldewege | [cra/](../cra/), sobald einsatzbereit |
| [ShopTest](https://github.com/WPreier/ShopTest) | **Vorbild** | Aufbau von Simulatoren mit simulierter Zeit | `tesla-sim` ([20](20-tests-qualitaet.md)) |
| [ShopPlan](https://github.com/WPreier/ShopPlan) | **Ideen** | Journal-Schutz, BuErf, Release-Klassen, Überwachung, Angriffsproben, App-Technik | Inhalte in die Kapitel übernommen |
| [secure-acme-dns](https://github.com/WPreier/secure-acme-dns) | über sedat | Zertifikatsbezug per DNS-01 | nur über sedat-Betrieb |

Nicht genutzt: PPCBuErf (BuErf-Format steht im Plan selbst, [12](12-finanzamt-steuer.md)), KMBHelp, PPCWeb, MalamaWeb, Re-Vier, Tesign, CurdCMS, private Planungs-Repositories.

## Pflege der Kopien

Einmal im Quartal und bei jeder Sicherheitsmeldung zu einem Ursprung werden die Unterschiede angesehen und Sicherheitskorrekturen von Hand übernommen ([crates/HERKUNFT.md](../crates/HERKUNFT.md#nachziehen-von-korrekturen)). Funktionale Änderungen nur, wenn das Fahrtenbuch sie braucht.

## Lizenzen

Alle kopierten Ursprünge stehen unter Apache-2.0 vom selben Urheber; Hinweise in [NOTICE](../NOTICE). Teslas `fleet-telemetry` und `vehicle-command` sind ebenfalls Apache-2.0.
