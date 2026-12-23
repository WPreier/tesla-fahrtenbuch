# Übernommene Vorlagen

Unveränderte Kopien einzelner Dateien aus PPCShop (Commit `c2865aa`) und ppc-sealservice (Commit `6e3fa92`). Sie sind **nicht** Teil des Workspace und werden beim Einbau in die jeweilige `fb-*`-Crate angepasst; danach wird die Vorlage hier gelöscht und der Einbau in [crates/HERKUNFT.md](../crates/HERKUNFT.md) vermerkt.

| Ordner | Ziel | Modulwoche |
|---|---|---|
| `ppc-db` (Rest: Siegel, Exporte) | `fb-ledger` | 6 |
| `ppc-admin` | Passkeys und Stufen in `fb-api` | 5 |
| `ppc-docgen` | PDF/A-Export in `fb-export` | 6 |
| `seal-api` | `fb-siegeldienst` | 6 |

Lizenz: Apache-2.0, gleicher Urheber ([NOTICE](../NOTICE)).
