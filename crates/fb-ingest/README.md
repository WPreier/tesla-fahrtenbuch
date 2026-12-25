# fb-ingest

Empfangsdienst zwischen Teslas `fleet-telemetry` und der Datenbank. Je Nachricht eine Transaktion: Rohsignal, Zustand der Fahrterkennung ([fb-fahrt](../fb-fahrt/README.md)) und Buchungen ins Journal ([fb-ledger](../fb-ledger/)) werden gemeinsam gespeichert oder gar nicht. Warum ohne MQTT: [ADR-022](../../adr/README.md#adr-022-direkte-annahme-ohne-bus).

## Bestätigung

`fleet-telemetry` sendet jede Nachricht als `PUBLISH` und wartet auf die Antwort. `fb-ingest` antwortet erst nach dem `COMMIT`; ohne Antwort bestätigt auch Teslas Server nicht und das Fahrzeug sendet erneut. Eine Wiederholung wird an einem Prüfwert der Nachricht erkannt und nicht noch einmal gespeichert. Der Dienst darf deshalb jederzeit abstürzen oder neu starten.

Nötig ist in der Konfiguration von `fleet-telemetry` beides, `publish_vin_topics` und `reliable_ack_sources`; ohne das zweite bestätigt Teslas Server sofort. Vorlage: [deploy/fleet-telemetry/config.json](../../deploy/fleet-telemetry/config.json), sie wird vom Test benutzt.

## Einstellungen

| Variable | Bedeutung |
|---|---|
| `FB_DATABASE_URL` | nur Unix-Socket, Rolle `fb_ingest` |
| `FB_MANDANT` | Mandant im Journal, etwa `ppc` |
| `FB_INGEST_SOCKET` | Pfad des Sockets für `fleet-telemetry`; Rechte `0660` |
| `FB_INGEST_VINS` | erlaubte Fahrzeuge, mit Komma getrennt |
| `FB_HAUPTSCHLUESSEL` | Datei; ohne Angabe das systemd-Credential `hauptschluessel` |

Fehlt etwas, ist der Hauptschlüssel ein Beispielwert oder nicht der dieser Datenbank, oder läuft der Dienst schon, startet er nicht. Einrichtung: [Kapitel 21](../../docs/21-betrieb.md#empfang-der-fahrzeugdaten).

## Meldungen

Gleichartige Meldungen erscheinen höchstens alle zehn Minuten, mit der Zahl der ausgelassenen. Eine VIN steht nie ganz darin, ein Ort nie. (`fleet-telemetry` selbst schreibt bei Fehlern die VIN in sein Protokoll.)

| Meldung | Was tun |
|---|---|
| nicht gespeichert und nicht bestätigt | Datenbank prüfen; nichts verloren, solange der Puffer der Fahrzeuge reicht |
| ALARM fremdes Fahrzeug | VIN-Liste prüfen; die Nachricht wurde bestätigt und verworfen |
| ALARM unlesbar | Format von Tesla geändert? Das Original liegt in `roh.signal` |
| ALARM Messzeit in der Zukunft | Uhr des Servers prüfen |
| ALARM unmöglicher Kilometerstand | Wert wurde ausgelassen, die Fahrt läuft weiter |
| ALARM Buchung zurückgestellt | [Kapitel 05](../../docs/05-datenmodell-journal.md#zurückgestellte-buchungen) |

## Tests

```sh
export FB_TEST_DATABASE_URL="host=/pfad/zum/socket user=postgres"
export FLEET_TELEMETRY_BIN=/pfad/fleet-telemetry
cargo test -p fb-ingest
```

Der durchgehende Test startet Teslas Server und das Programm `fb-ingest`, sendet eine simulierte Fahrt über mTLS, beendet `fb-ingest` mittendrin und vergleicht am Ende das entschlüsselte Journal.
