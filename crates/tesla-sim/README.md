# tesla-sim

Ersatz für Tesla in Entwicklung und Tests: Fahrzeuge, die Telemetrie senden, und eine Fleet API mit Anmeldung, Ladehistorie, Rechnungen und Befehlen. Alles läuft mit simulierter Zeit und liefert bei jedem Lauf dieselben Werte. Wird nicht ausgeliefert.

## Benutzen

```sh
tesla-sim szenarien                       # mitgelieferte Pflichtszenarien
tesla-sim signale T-FAHRT-01              # Nachrichten als JSON-Zeilen
tesla-sim api T-LADEN-01 127.0.0.1:8600 http://127.0.0.1:8080/anmeldung/tesla

# an Teslas echten Telemetrie-Server senden
tesla-sim zertifikate T-FAHRT-01 tm.sim.test /tmp/zert
tesla-sim senden T-FAHRT-01 127.0.0.1:4443 tm.sim.test /tmp/zert 60   # 1 Stunde in 1 Minute
```

In der Konfiguration von `fleet-telemetry` zeigen `tls.server_cert`, `tls.server_key` und `tls.ca_file` auf `server.pem`, `server.key` und `fahrzeug-ca.pem`. Eigene Szenarien sind JSON-Dateien nach dem Muster in [szenarien/](szenarien/).

Die Uhr der Fleet API steht, bis sie jemand vorstellt:

| Aufruf | Wirkung |
|---|---|
| `POST /sim/uhr` `{"vor_sekunden": 3600}` | Zeit vorstellen, nur vorwärts |
| `POST /sim/stoerung` `{"status": 503, "anzahl": 2, "pfad": "/api/1/vehicles"}` | die nächsten Anfragen schlagen fehl |
| `GET /sim/befehle` | angenommene Fahrzeugbefehle |

## Was belegt ist

| Verhalten | Grundlage |
|---|---|
| Umschlag, Protobuf, Zertifikate, Bestätigungen | Test gegen das echte `fleet-telemetry` 0.10.2: alle 30 Felder kommen mit richtigem Namen und Wert an |
| Senden nur nach Ablauf des Takts und bei Änderung, Puffer mit 5.000 Nachrichten, Meilen | [Fleet Telemetry](https://developer.tesla.com/docs/fleet-api/fleet-telemetry), [Available Data](https://developer.tesla.com/docs/fleet-api/fleet-telemetry/available-data) |
| Refresh-Token gilt einmal, 3 Monate, das zuletzt verwendete noch 24 Stunden | [Third-Party Tokens](https://developer.tesla.com/docs/fleet-api/authentication/third-party-tokens) |
| Fehler 408, 422, 429, Hülle der Antworten | [Conventions](https://developer.tesla.com/docs/fleet-api/getting-started/conventions) |

## Was angenommen ist

Diese Punkte beschreibt Tesla nicht oder nicht genau. **Mit den ersten echten Daten prüfen** und hier berichtigen:

1. Aufbau der Ladehistorie (`data`, `fees`, `invoices`) und Kennzeichen `NO_CHARGE` für Gratis-Sitzungen.
2. Aufbau der Wallbox-Historie und von `products`.
3. Eine Ladesitzung erscheint sofort nach dem Ende, samt Rechnung.
4. Ein Fahrzeug schläft nach 15 Minuten Stand; Tageslimits beginnen um Mitternacht UTC.
5. Ein Neustart leert den Puffer, danach kommen alle Werte neu.
6. Eine wiederholte Nachricht behält ihre Kennung (`txid`) und trägt `is_resend`.
7. Zugriffstoken gelten 8 Stunden, der Anmeldecode 2 Minuten.

## Was fehlt

- Signierte Befehle: Der Simulator prüft keine Signatur und ersetzt den Vehicle-Command-Proxy nicht. Befehle werden gezählt und vermerkt, ändern aber nichts am Fahrzeug.
- `fleet_telemetry_errors` ist immer leer. Rechnungen sind mit „SIMULATION“ gekennzeichnet.
- Gang R und N, Rekuperation, Höhenprofil und Temperaturverlauf.

## Tests

```sh
cargo test -p tesla-sim
FLEET_TELEMETRY_BIN=/pfad/fleet-telemetry cargo test -p tesla-sim   # auch gegen Teslas Server
```

Bauen des Servers: `go install github.com/teslamotors/fleet-telemetry/cmd@v0.10.2` (braucht `libzmq3-dev`).
