# 24 Verwendete Repositories

**Kurz:** Der größte Teil der Sicherheits- und Nachweistechnik existiert schon in PPCShop und ppc-sealservice. Das Fahrtenbuch bindet diese Teile mit fester Version ein, statt sie neu zu schreiben. Stand der geprüften Repositories: 18.12.2026.

| Repository | Was wir nutzen | Wie |
|---|---|---|
| [PPCShop](https://github.com/WPreier/PPCShop) | `ppc-journal` (Hash-Vertrag, RFC 8785, Merkle RFC 9162), `ppc-siegel` und `ppc-signer` (Ed25519 + ML-DSA-65), `ppc-zeitstempel` (RFC 3161, eIDAS), `ppc-worm` (S3 Object Lock), `ppc-verify`, `ppc-uhr` (Testuhr), `ppc-netz` (TLS mit X25519MLKEM768), `ppc-docgen` (PDF/A-3b mit Typst), Passkey-Teil aus `ppc-admin`, Migrationen aus `ppc-db` | Git-Abhängigkeit mit festem Tag; Erweiterungen als Pull-Request zurück |
| [ShopPlan](https://github.com/WPreier/ShopPlan) | Journal-Schutz in PostgreSQL (Kap. 06), BuErf-Spezifikation (Kap. 12), Release-Klassen (Kap. 36), Überwachung (Kap. 33), Angriffsproben (Kap. 32), App-Technik (Kap. 25), Rechtsquellen-Skripte | Muster und Verweise |
| [ppc-sealservice](https://github.com/WPreier/ppc-sealservice) | Transparenz-Log, qualifizierter Zeitstempel, Installationsanleitung als Vorbild | API v1 (`POST /v1/hashes`), Mandant „fahrtenbuch“ |
| [ppcshop-seal](https://github.com/WPreier/ppcshop-seal) | Vorbild für öffentliche Siegel | optional eigenes Repository für Tageswurzeln |
| [sedat](https://github.com/WPreier/sedat) | Eingang: TLS 1.3 mit hybridem Schlüsseltausch, ACME DNS-01, Ratenbegrenzung, Bans | Betrieb; offene Frage TLS-Passthrough (O-08) |
| [seda](https://github.com/WPreier/seda) | statische Seiten, `/.well-known/`-Schlüssel, PMTiles | Betrieb |
| [secure-acme-dns](https://github.com/WPreier/secure-acme-dns) | Zertifikatsbezug per DNS-01 mit getrenntem Aussteller | sobald produktionsreif |
| [M-Con](https://github.com/WPreier/M-Con) | Mailversand mit HMAC-API und Archiv | Erinnerungen, Alarme, KMB-Paket |
| [tannbru](https://github.com/WPreier/tannbru) | Formular-Bridge mit ALTCHA | Lichtspiel-Anmeldung für Gäste |
| [SOVECA](https://github.com/WPreier/SOVECA) | SBOM, VEX, CRA-Dossier, Selbstprüfung | CI ab Modulwoche 1 |
| [CRADiPa](https://github.com/WPreier/CRADiPa) | CRA-Nachweise und Meldewege | erst bei Betriebsart C |
| [ShopTest](https://github.com/WPreier/ShopTest) | Aufbau von Simulatoren (`sim-kern` mit Testuhr) | Vorbild für `tesla-sim` |
| [PPCBuErf](https://github.com/WPreier/PPCBuErf) | BMD-Übergabe | sobald das Repository Code enthält; bis dahin Spezifikation aus ShopPlan |
| [KMBHelp](https://github.com/WPreier/KMBHelp) | Muster für Sicherheitsbericht und `cra:evidence`; optional Vorgang für Monatsunterlagen | Idee |
| [MalamaWeb](https://github.com/WPreier/MalamaWeb) | Hosting-Partner, Versionierungsmuster | Betrieb bei Malama |

Nicht genutzt: PPCWeb, Re-Vier, Tesign (Websites ohne Bezug), CurdCMS (Windows-CMS), private Planungs-Repositories.

## Lizenzen

Alle genutzten eigenen Repositories stehen unter Apache-2.0, ebenso Teslas `fleet-telemetry` und `vehicle-command`. Damit bleibt das Fahrtenbuch einheitlich Apache-2.0.
