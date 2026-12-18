# Anhang-I-Matrix

Je Anforderung: Umsetzung, Nachweis, Stand. Stand 0.2.0: alles geplant, nichts umgesetzt.

## Teil I: Eigenschaften

| Nr. | Anforderung (Kurzform) | Umsetzung | Nachweis | Kapitel |
|---|---|---|---|---|
| 2a | keine bekannten ausnutzbaren Schwachstellen | `cargo deny`, OSV, VEX vor jedem Release | SBOM, VEX, CI-Lauf | [10](../docs/10-sicherheit-kryptografie.md) |
| 2b | sichere Grundeinstellung, Rücksetzen möglich | Start verweigert bei fehlenden oder Beispiel-Geheimnissen; Befehle nur Stufe „erlaubt“; Werkseinstellung per Verwaltungsbefehl | Test T-CRA-01 | [08](../docs/08-schreibzugriffe-befehle.md), [21](../docs/21-betrieb.md) |
| 2c | Sicherheitsupdates, automatisch mit Abwahl | Debian-Sicherheitsupdates automatisch; Fahrtenbuch-Releases mit Benachrichtigung und Ein-Klick-Update, abschaltbar | Release-Ablauf | [21](../docs/21-betrieb.md) |
| 2d | Schutz vor unbefugtem Zugriff, Meldung von Versuchen | Passkeys, Rollen, Gerätezeichen, Ratenbegrenzung in sedat, Alarm bei Auffälligkeiten | T-SEC-*, Zugriffsprotokoll | [09](../docs/09-anmeldung-zugriffsschutz.md) |
| 2e | Vertraulichkeit (Ruhe und Übertragung) | TLS 1.3 mit hybridem Schlüsseltausch; Journal-Nutzlast je Jahr verschlüsselt; Tokens verschlüsselt | Konfiguration, Tests | [10](../docs/10-sicherheit-kryptografie.md) |
| 2f | Integrität von Daten, Befehlen, Programmen, Konfiguration; Meldung von Verfälschung | Journal mit Hash-Kette, Siegel, Transparenz-Log; signierte Befehle; signierte Releases | Prüfprogramm `fb-verify` | [05](../docs/05-datenmodell-journal.md) |
| 2g | Datenminimierung | nur nötige Telemetrie-Felder, Löschfristen | Feldliste, Löschkonzept | [11](../docs/11-datenschutz-dsgvo.md), [tesla/](../tesla/telemetrie-felder.md) |
| 2h | Verfügbarkeit, Widerstand gegen Überlastung | zwei Standorte, Puffer im Fahrzeug, Ratenbegrenzung | Wiederherstellungsprobe | [21](../docs/21-betrieb.md) |
| 2i | keine Beeinträchtigung anderer Geräte und Netze | Tageslimits gegenüber Tesla, keine automatischen Weckrufe | Zähler | [08](../docs/08-schreibzugriffe-befehle.md) |
| 2j | kleine Angriffsfläche | nur sedat öffentlich (plus Telemetrie), Dienste auf Loopback, Unix-Sockets | Port-Scan im Test | [04](../docs/04-architektur.md) |
| 2k | Folgen eines Vorfalls begrenzen | getrennte Dienste und Benutzer, systemd-Sandbox, Not-Aus | Härtungsprüfung | [10](../docs/10-sicherheit-kryptografie.md) |
| 2l | Sicherheitsprotokollierung mit Abwahl | Sicherheitsereignisse und Zugriffsprotokoll; Abwahl nur für Nicht-Pflichtprotokolle | Protokolle | [09](../docs/09-anmeldung-zugriffsschutz.md) |
| 2m | Daten sicher und dauerhaft entfernen, übertragen | Export „Meine Daten“; Schlüsselvernichtung nach Frist; Werkseinstellung löscht Gerätedaten | T-DSGVO-01, T-JOU-03 | [05](../docs/05-datenmodell-journal.md), [11](../docs/11-datenschutz-dsgvo.md) |

## Teil II: Umgang mit Schwachstellen

| Nr. | Anforderung | Umsetzung |
|---|---|---|
| 1 | Schwachstellen und Komponenten erfassen, SBOM | SBOM je Release; [komponenten.md](komponenten.md) |
| 2 | unverzüglich beheben, Sicherheitsupdates getrennt | Release-Klasse K1 ([21](../docs/21-betrieb.md#updates)) |
| 3 | regelmäßig testen und prüfen | Testebenen ([20](../docs/20-tests-qualitaet.md)), eigene Sicherheitsprüfung je Stufe |
| 4 | behobene Schwachstellen veröffentlichen | GitHub Security Advisory mit CVE, CSAF 2.0 |
| 5 | Richtlinie zur koordinierten Offenlegung | [SECURITY.md](../SECURITY.md) |
| 6 | Kontakt für Meldungen | preier@ppc.at, Private Vulnerability Reporting |
| 7 | sichere Verteilung von Updates | signierte Releases, reproduzierbare Builds, Herkunftsnachweis |
| 8 | Updates kostenlos mit Hinweisen | Release-Notizen, Benachrichtigung in App und Mail |
