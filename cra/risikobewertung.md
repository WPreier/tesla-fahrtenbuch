# Risikobewertung

Grundlage: Bedrohungsmodell in [Kapitel 10](../docs/10-sicherheit-kryptografie.md#bedrohungsmodell-auszug-stride). Bewertung je Bedrohung nach Eintritt (1–5) × Schaden (1–5); Restrisiko nach Maßnahmen. Stand 0.2.0.

## Zweck und Umgebung

- **Bestimmungsgemäße Verwendung:** elektronisches Fahrtenbuch, Ladenachweis und ausgewählte Fahrzeugbefehle für Tesla-Fahrzeuge eines Unternehmens; Betrieb auf eigenen Servern in der EU.
- **Vorhersehbare Fehlanwendung:** Überwachung von Mitarbeitern, Weitergabe von Bewegungsprofilen, Betrieb ohne sedat direkt im Internet, Nutzung mit gemeinsamem Konto aller Fahrer.
- **Annahmen:** Server gehärtet nach [21](../docs/21-betrieb.md); Verwaltung über VPN; Tesla-Konto mit MFA.

## Bewertung

| Nr. | Bedrohung | E | S | Risiko | Wichtigste Maßnahmen | Rest |
|---|---|---|---|---|---|---|
| T1 | Tesla-Token gestohlen | 2 | 5 | 10 | Token nur in `fb-fleet`, verschlüsselt, Scopes minimal | 4 |
| T2 | App-Schlüssel gestohlen | 2 | 5 | 10 | eigener Benutzer, Schlüsselrolle minimal, Not-Aus | 4 |
| T3 | gefälschte Telemetrie | 2 | 3 | 6 | mTLS, VIN-Positivliste, Plausibilität | 2 |
| T4 | nachträgliche Änderung von Fahrten | 3 | 4 | 12 | Journal, Siegel, Transparenz-Log | 3 |
| T5 | Superuser entfernt Schutz | 1 | 4 | 4 | Siegel, öffentlicher Checkpoint | 2 |
| T6 | Abfluss von Standortverläufen | 2 | 5 | 10 | 90 Tage Spur, Verschlüsselung, Rollen, Protokoll | 4 |
| T7 | Missbrauch von Befehlen | 2 | 5 | 10 | Stufen, frische Bestätigung, Mitteilung | 3 |
| T8 | Kontoübernahme | 2 | 5 | 10 | Passkeys, keine SMS, Ratenbegrenzung | 3 |
| T9 | Lieferkette, auch kopierter Code | 2 | 5 | 10 | SBOM, Nachziehen von Korrekturen, eigene Builds | 4 |
| T10 | Ransomware, Datenverlust | 2 | 5 | 10 | WORM, zwei Standorte, Wiederherstellungsprobe | 2 |
| T11 | bösartiger Beleg | 3 | 4 | 12 | Prüfung, Sandbox ohne Netz | 3 |
| T12 | gefälschter Webhook | 3 | 2 | 6 | Rückfrage, nur Vorschlag | 2 |
| T13 | Fahrer falsch zugeordnet (5 Fahrzeuge, alle fahren alle) | 4 | 3 | 12 | Stammfahrer, Check-in, Korrektur bis zum Monatsabschluss | 4 |
| T14 | Root-Schlüssel der eigenen CA kompromittiert, falsche Telemetrie-Gegenstelle | 2 | 5 | 10 | CA ohne Netz, Hardware-Schlüssel, Namensbeschränkung auf `tfb.ppc.at`, Ausstellungsjournal | 4 |

Restrisiken über 4 werden je Release neu bewertet.
