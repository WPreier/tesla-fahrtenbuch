# CRA-Unterlagen

Dossier nach der Cyberresilienz-Verordnung (EU) 2024/2847 für das Fahrtenbuch. Geführt ab Planfassung 0.2.0, als wäre das Produkt bereits am Markt ([Kapitel 13](../docs/13-cra-produktrecht.md)).

| Unterlage | CRA | Stand |
|---|---|---|
| [Risikobewertung](risikobewertung.md) | Art. 13 Abs. 2, Anhang VII Z 3 | Entwurf |
| [Anhang-I-Matrix](anhang-i-matrix.md) | Anhang I Teil I und II | Entwurf |
| [Schwachstellen und Meldungen](schwachstellen.md) | Anhang I Teil II, Art. 14 | Entwurf |
| [Komponenten und Sorgfalt](komponenten.md) | Art. 13 Abs. 5, Anhang I Teil II Z 1 | Entwurf |
| [Supportzeitraum](supportzeitraum.md) | Art. 13 Abs. 8 | Entwurf |
| [Technische Dokumentation](technische-dokumentation.md) | Anhang VII | Gliederung |
| [EU-Konformitätserklärung](konformitaetserklaerung-entwurf.md) | Anhang V | Entwurf |
| [Nutzerinformationen](nutzerinformation.md) | Anhang II | Entwurf |

## Je Release

1. SBOM (CycloneDX 1.6) und VEX erzeugen, mit `cargo deny` und OSV prüfen.
2. Risikobewertung und Matrix aktualisieren, Testbericht ablegen.
3. Konformitätserklärung mit Version und Datum erzeugen (ab Inverkehrbringen).
4. SHA-256 aller Unterlagen bei **ppc-sealservice** einreichen (nur hier, nicht für Fahrtenbuchdaten).
5. Unterlagen 10 Jahre aufbewahren (WORM mit Object Lock).

SOVECA und CRADiPa übernehmen Schritte 1 bis 3, sobald sie fertig sind.
