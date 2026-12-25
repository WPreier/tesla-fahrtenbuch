# Komponenten und Sorgfalt (Art. 13 Abs. 5)

Jede eingebaute Komponente wird vor der Übernahme und je Release bewertet: Herkunft, Lizenz, Pflege, bekannte Schwachstellen, Ersatz.

| Komponente | Art | Herkunft | Lizenz | Pflege | Bewertung |
|---|---|---|---|---|---|
| `fb-journal`, `fb-siegel`, `fb-signer`, `fb-zeitstempel`, `fb-worm`, `fb-verify`, `fb-uhr`, `fb-netz` | kopierter Eigencode | PPCShop `c2865aa` | Apache-2.0 | hier, Abgleich je Quartal | eigene Tests übernehmen, SBOM |
| `fb-log` | kopierter Eigencode | ppc-sealservice `6e3fa92` | Apache-2.0 | hier | wie oben |
| `fb-ledger` | Eigencode, teils aus PPCShop `ppc-db` | dieses Repository, `c2865aa` | Apache-2.0 | hier | Tests gegen PostgreSQL in der CI; Verschlüsselung mit `chacha20poly1305` (RustCrypto) |
| `fb-fahrt` | Eigencode | dieses Repository | Apache-2.0 | hier | Szenarien T-FAHRT, Eigenschaftstests; liest unzuverlässige Daten mit `prost` |
| `fb-ingest` | Eigencode | dieses Repository | Apache-2.0 | hier | durchgehender Test mit Teslas Server und PostgreSQL; nimmt nur von `fleet-telemetry` über einen Unix-Socket an |
| `fb-sicht` | Eigencode | dieses Repository | Apache-2.0 | hier | Einheitstests der Regeln für Fahrer und Kategorie |
| `fb-api` | Eigencode, WebAuthn-Teil aus PPCShop `ppc-admin` | dieses Repository, `c2865aa` | Apache-2.0 | hier | durchgehender Test mit PostgreSQL unter eigener Rolle; PIN mit `argon2` (RustCrypto), HTTP mit `tiny_http` nur lokal |
| `fb-export` | Eigencode | dieses Repository | Apache-2.0 | hier | feste Dateien im Test, PDF/A-3b mit veraPDF geprüft; PDF mit `krilla`, Schriftmaße mit `skrifa` |
| Source Sans 3 | Adobe, `vorlagen/schriften` | Release-Zweig von adobe-fonts/source-sans | SIL OFL 1.1 | hier | im Export eingebettet, Lizenztext liegt bei |
| `client/` | Eigencode, JavaScript ohne Fremdpakete | dieses Repository | Apache-2.0 | hier | Texte nur als Text eingesetzt, strenge CSP |
| `tesla-sim` | Eigencode, **nur für Tests, wird nicht ausgeliefert** | dieses Repository | Apache-2.0 | hier | `flatbuffers`, `tungstenite`, `rcgen` nur dort |
| `fb-ca`, `fb-zert` | Eigencode | dieses Repository | Apache-2.0 | hier | Tests T-CA-01..05; `rcgen` als Drittkomponente in der SBOM |
| `fleet-telemetry` | Fremdprogramm | Tesla, GitHub | Apache-2.0 | aktiv (Tesla) | aus fixiertem Commit mit aktuellem Go bauen, OSV für Go-Module |
| `vehicle-command` | Fremdprogramm | Tesla, GitHub | Apache-2.0 | aktiv (Tesla) | wie oben |
| PostgreSQL 17 | Fremdprogramm | Debian/PGDG | PostgreSQL | aktiv | Sicherheitsupdates automatisch |
| sedat, seda | Eigenprogramme, betrieben | eigene Repositories | Apache-2.0 | eigene Releases | eigene CRA-Unterlagen dort |
| Rust-Abhängigkeiten von crates.io | Bibliotheken | crates.io | geprüft mit `cargo deny` | je Crate | SBOM, OSV, `cargo vet` bei neuen |
| MapLibre GL JS | Browser-Bibliothek | npm, selbst ausgeliefert über seda | BSD-3-Clause | aktiv | feste Version, Subresource Integrity |
| ClamAV | Fremdprogramm | Debian | GPL-2.0 (eigener Prozess) | Debian | nur als getrennter Dienst |
