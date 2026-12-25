# Herkunft des übernommenen Codes

**Grundsatz (ADR-013):** Code aus anderen eigenen Projekten wird **kopiert, nicht eingebunden**. Es gibt keine Git- oder Pfad-Abhängigkeit zu einem anderen Repository. Jede Kopie wird ab dem Übernahmetag hier eigenständig gepflegt; Fehlerbehebungen im Ursprung werden bei Bedarf von Hand nachgezogen (siehe unten).

Alle Ursprünge stehen unter Apache-2.0 mit demselben Urheber (Wolfgang Preier, PPC); der Lizenzhinweis bleibt in [NOTICE](../NOTICE).

## Kopiert und umbenannt (Teil des Workspace)

| Crate hier | Ursprung | Stand | Zweck im Fahrtenbuch |
|---|---|---|---|
| `fb-journal` | PPCShop `crates/ppc-journal` | Commit `c2865aa`, 17.12.2026, Version 0.8.7 | Hash-Vertrag v1, RFC 8785, Kette, Merkle-Baum |
| `fb-siegel` | PPCShop `crates/ppc-siegel` | wie oben | Siegelformat v1, Ed25519 + ML-DSA-65 |
| `fb-signer` | PPCShop `crates/ppc-signer` | wie oben | Signierdienst, je Zweck eigener Schlüssel |
| `fb-zeitstempel` | PPCShop `crates/ppc-zeitstempel` | wie oben | qualifizierter Zeitstempel RFC 3161 |
| `fb-worm` | PPCShop `crates/ppc-worm` | wie oben | S3 mit Object Lock; Metadatenfeld in `x-amz-meta-fb-sha256` umbenannt |
| `fb-verify` | PPCShop `crates/ppc-verify` | wie oben | unabhängiges Prüfprogramm |
| `fb-uhr` | PPCShop `crates/ppc-uhr` | wie oben | System- und Testuhr |
| `fb-netz` | PPCShop `crates/ppc-netz` | wie oben | TLS 1.3 mit X25519MLKEM768 für ausgehende Verbindungen |
| `fb-log` | ppc-sealservice `crates/seal-log` | Commit `6e3fa92`, 18.12.2026, Version 0.3.0 | **lokales** Transparenz-Log (RFC 9162, C2SP tlog-tiles und tlog-checkpoint) für die Tageswurzeln des Fahrtenbuchs |

Änderungen bei der Übernahme: Paketnamen `ppc-*` → `fb-*`, Rust-Pfade `ppc_*` → `fb_*`, `seal-log` → `fb-log`, Beschreibung um die Herkunft ergänzt. Sonst unverändert. Seit 0.5.1 kommen die Meldungen von `fb-verify`, `fb-siegel` und `fb-signer` aus `fb-texte` (deutscher Wortlaut unverändert, [Kapitel 26](../docs/26-sprachen.md)), und die Tests von `fb-journal` und `fb-verify` lesen die Vektoren aus `testdaten/`. Eigene Crates ohne Ursprung: `fb-site`, `fb-texte`, `fb-fahrt`, `fb-ingest`, `fb-sicht`, `fb-export`, `tesla-sim`. In `fb-api` stammen `webauthn.rs`, `cbor.rs` und `b64.rs` unverändert aus `ppc-admin` (Commit `c2865aa`). `fb-ledger` ist aus Teilen von `ppc-db` entstanden (Commit `c2865aa`). Testvektoren des Journals liegen in [testdaten/journal-vektoren-v1.json](../testdaten/journal-vektoren-v1.json).

**Bauen:** Seit 0.6.0 baut und testet die CI den ganzen Workspace bei jeder Änderung, mit `cargo deny`, OSV und SBOM ([pruefung.yml](../.github/workflows/pruefung.yml)).

## Vorlagen zum Anpassen (nicht im Workspace)

Unter [uebernahme/](../uebernahme/) liegen Dateien, die in ihrem Ursprung an Shop-Teile gebunden sind und erst beim Einbau angepasst werden:

| Ordner | Ursprung | Dateien | Wird zu |
|---|---|---|---|
| `ppc-db` | PPCShop `crates/ppc-db/src` | `siegel.rs`, `protokoll.rs` | Tagessiegel und Exporte (MW 6); `migration.rs`, `verbindung.rs` und `journal.rs` sind seit 0.6.0 angepasst in `fb-ledger` eingebaut |
| `ppc-docgen` | PPCShop `crates/ppc-docgen/src` | `ablage.rs` | WORM-Ablage der Exporte (MW 6); `pdf.rs` mit Typst entfiel mit 0.11.0 (ADR-023) |
| `seal-api` | ppc-sealservice `crates/seal-api/src` | `anmeldung.rs`, `dienst.rs`, `konfig.rs`, `signatur.rs`, `speicher.rs` | lokaler Siegeldienst `fb-siegeldienst` (MW 6) |

SQL-Vorlagen für Journal, Siegel und Zeitstempel: [migrationen/vorlage-ppcshop/](../migrationen/vorlage-ppcshop/).

## Nachziehen von Korrekturen

Einmal im Quartal und bei jeder Sicherheitsmeldung zu einem Ursprung: Unterschiede zum Ursprung ansehen (`git diff` gegen den Commit oben), Sicherheitskorrekturen von Hand übernehmen, hier mit neuem Stand eintragen. Funktionale Änderungen im Ursprung werden nur übernommen, wenn das Fahrtenbuch sie braucht.
