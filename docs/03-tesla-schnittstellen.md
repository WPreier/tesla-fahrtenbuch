# 03 Tesla-Schnittstellen

**Festlegung (ADR-002):** Nur offizielle Schnittstellen. Fahrdaten kommen per **Fleet Telemetry** direkt vom Fahrzeug, Stammdaten, Ladehistorie und Rechnungen über die **Fleet API**, Befehle signiert über den **Vehicle-Command-Proxy**. Die Owner API wird nicht verwendet; Tesla unterstützt sie nicht und sperrt sie seit Juni 2026 schrittweise.

Stand der Angaben: 18.12.2026. Quellen am Ende.

## Überblick

| Schnittstelle | Zweck | Richtung | Kosten (Pay per Use) |
|---|---|---|---|
| Fleet Telemetry | Gang, Kilometerstand, Position, Ladestand, Ladezustand, kWh, Ladeleistung | Fahrzeug → unser Server | 150.000 Signale je 1 USD |
| Fleet API Daten | Fahrzeugliste, `vehicle_data`, Optionen, Garantie | wir → Tesla | 500 Abfragen je 1 USD |
| Fleet API Ladehistorie | Supercharger-Sitzungen mit Ort, Zeit, kWh, Gebühren | wir → Tesla | Datenabfrage |
| Fleet API Rechnung | PDF je Supercharger-Sitzung | wir → Tesla | Datenabfrage |
| Fleet API Energiegeräte | Ladehistorie einer Tesla Wall Connector | wir → Tesla | Datenabfrage |
| Fleet API Befehle | Laden, Klima, Sperren, Navigation | wir → Proxy → Tesla → Fahrzeug | 1.000 Befehle je 1 USD |
| Aufwecken | Fahrzeug aus dem Schlaf holen | wir → Tesla | 50 Weckrufe je 1 USD |

Jedes Tesla-Konto erhält monatlich 10 USD Rabatt; laut Tesla reicht das für Streaming, 100 Befehle und 2 Weckrufe täglich bei zwei Fahrzeugen. Das Abrechnungslimit steht standardmäßig auf 0 und wird nach Hinterlegen eines Zahlungsmittels gesetzt (Vorschlag: 20 USD, Warnung bei 80 %).

### Schätzung für 5 Fahrzeuge

| Posten | Annahme | Menge im Monat | Kosten |
|---|---|---|---|
| Telemetrie | 2 h Fahrt je Tag und Fahrzeug, rund 60.000 Signale je Fahrzeug | 300.000 Signale | 2,00 USD |
| Datenabfragen | `vehicle_data` 1× täglich je Fahrzeug, Ladehistorie und Rechnungen | rund 400 | 0,80 USD |
| Befehle | 10 je Tag für alle Fahrzeuge | 300 | 0,30 USD |
| Weckrufe | 1 je Tag für alle Fahrzeuge | 30 | 0,60 USD |
| **Summe** | | | **rund 3,70 USD**, unter dem Rabatt von 10 USD |

Der Dienst schreibt die tatsächlichen Zähler täglich mit und warnt, wenn der Monat über 8 USD laufen würde.

## Tageslimits je Fahrzeug

| Art | Limit |
|---|---|
| Datenabfragen | 200 |
| Befehle | 50 |
| Weckrufe | 15 |
| Ladebefehle | 5 |

Der Dienst zählt selbst mit und lehnt Anfragen vor dem Limit ab ([08](08-schreibzugriffe-befehle.md)).

## Endpunkte

| Endpunkt | Scope | Nutzung |
|---|---|---|
| `GET /api/1/vehicles` | `vehicle_device_data` | Fahrzeuge des Kontos, VIN |
| `GET /api/1/vehicles/{vin}/vehicle_data` | `vehicle_device_data`, für Standort `vehicle_location` | Abgleich einmal täglich, nur wenn online |
| `GET /api/1/dx/charging/history` | `vehicle_charging_cmds` | Supercharger-Sitzungen, seitenweise, mit `startTime`/`endTime` |
| `GET /api/1/dx/charging/invoice/{id}` | `vehicle_charging_cmds` | Rechnungs-PDF; Gratis-Sitzungen haben keine |
| `GET /api/1/energy_sites/{id}/telemetry_history?kind=charge` | `energy_device_data` | Wall-Connector-Ladungen in Wh |
| `GET /api/1/dx/vehicles/subscriptions/eligibility` | `vehicle_device_data` | nur buchbare Abos, **keine** laufenden Abos und keine Abo-Rechnungen |
| `POST /api/1/vehicles/fleet_telemetry_config` | über Proxy | Telemetrie-Felder setzen |
| `GET /api/1/vehicles/{vin}/fleet_telemetry_config` | – | Prüfen, ob `synced = true` |
| `GET /api/1/partner_accounts/fleet_telemetry_errors` | Partner-Token | Fehlerdiagnose |

Region für Österreich: `https://fleet-api.prd.eu.vn.cloud.tesla.com`. Token-Austausch über `fleet-auth.prd.vn.cloud.tesla.com`, Zustimmung im Browser auf `auth.tesla.com`. Das Refresh-Token gilt einmal und drei Monate, das zuletzt verwendete noch 24 Stunden ([Quelle](https://developer.tesla.com/docs/fleet-api/authentication/third-party-tokens), geprüft am 25.12.2026).

## Einrichtung (einmalig)

1. Tesla-Konto des Unternehmens (O-05) mit MFA, Entwicklerkonto auf developer.tesla.com, App beantragen (Zweck, Datenkategorien, Domain, Redirect-URI, Datenschutzerklärung).
2. EC-Schlüsselpaar `prime256v1` erzeugen; der private Schlüssel bleibt offline bzw. im HSM ([10](10-sicherheit-kryptografie.md)).
3. Öffentlichen Schlüssel veröffentlichen unter `https://tfb.ppc.at/.well-known/appspecific/com.tesla.3p.public-key.pem` (über seda).
4. Partner-Token erzeugen, App für die Region EU registrieren.
5. Fleet-Telemetry-Server mit eigenem Namen aufsetzen, Zertifikatskette mit `check_server_cert.sh` prüfen.
6. Virtuellen Schlüssel im Fahrzeug koppeln über `https://tesla.com/_ak/tfb.ppc.at` (in der Tesla-App bestätigen).
7. Vehicle-Command-Proxy mit dem privaten Schlüssel starten.
8. Telemetrie-Konfiguration über den Proxy senden, warten bis `synced = true`.
9. Abrechnungslimit setzen.

## Fleet Telemetry

| Thema | Festlegung |
|---|---|
| Voraussetzungen | Firmware ab 2024.26 (S/X mit Intel Atom ab 2025.20), virtueller Schlüssel gekoppelt, Server öffentlich erreichbar |
| Verbindung | Fahrzeug baut mTLS auf; der Server prüft das Fahrzeugzertifikat und die VIN gegen eine Positivliste |
| Felder | Liste in [tesla/telemetrie-felder.md](../tesla/telemetrie-felder.md); nur was gebraucht wird (Tesla-Vorgabe: Datenminimierung) |
| Takt | Position 10 s während der Fahrt, sonst bei Änderung; Werte werden nur bei Änderung gesendet |
| Zustellung | `delivery_policy = latest`: Fahrzeug sendet unbestätigte Daten erneut, puffert 5.000 Nachrichten. Mit unserer Konfiguration sind das im Simulator rund 370 Nachrichten je Fahrstunde, der Puffer reicht also rechnerisch über 13 Stunden; bis zur Messung am echten Fahrzeug wird weiter mit 40 Minuten geplant. Bei einem Neustart kann er verloren gehen (Annahme) |
| Einheiten | `Odometer` und `EstBatteryRange` in **Meilen**, `VehicleSpeed` in Meilen je Stunde, auch in Europa; Reifendruck in bar, Energie in kWh. Umrechnung: 1 Meile = 1,609344 km |
| Ungültige Werte | `DestinationName` und `DestinationLocation` ohne Navigationsziel sowie `ChargingCableType` ohne Kabel kommen als „ungültig“, nicht leer |
| Ladeenergie | `DCChargingEnergyIn` misst an der Batterie, bei AC und DC; `ACChargingEnergyIn` am Ladegerät, nur bei AC |
| VIN | Der Server überschreibt die VIN im Inhalt mit der aus dem Fahrzeugzertifikat; eine gefälschte VIN kommt also nie durch (geprüft, T-FAHRT-06). Die Positivliste bleibt Aufgabe von `fb-ingest` |
| Typen | Alle Werte kommen typisiert; die frühere Option `prefer_typed` gibt es nicht mehr |
| Gleichzeitig | bis zu fünf Drittanbieter-Apps je Fahrzeug |
| Standort | braucht Scope `vehicle_location`; bei geteiltem Zugriff mit `hide_private` liefert Tesla 403 |
| Server-Software | Teslas `fleet-telemetry` (Go, Apache-2.0), weiter über den Redis-Ausgang und einen Unix-Socket an `fb-ingest`; bestätigt wird dem Fahrzeug erst nach dem Speichern ([ADR-022](../adr/README.md#adr-022-direkte-annahme-ohne-bus)) |

Tesla verlangt im Repository von fleet-telemetry: Konfigurations-Schlüssel offline oder im HSM halten, eingehende Daten bereinigen, mit gefälschten Daten rechnen, VINs per Positivliste filtern und nur die nötigen Daten in nötiger Frequenz sammeln. Der Anbieter trägt die volle Verantwortung für Datenschutzrisiken, sobald die Daten das Fahrzeug verlassen.

## Vehicle-Command-Proxy

- Teslas `vehicle-command` (Go, Apache-2.0), läuft nur auf dem internen Netz.
- Signiert Befehle mit dem App-Schlüssel; ohne Proxy lehnen neuere Fahrzeuge Befehle ab.
- Das Werkzeug kennt Schlüsselrollen `owner`, `driver`, `fm`, `vehicle_monitor`, `charging_manager`. Ziel: App-Schlüssel nur mit eingeschränkter Rolle koppeln ([08](08-schreibzugriffe-befehle.md), O-06).
- Befehl `navigation_request` sendet Ziele an das Navigationssystem ([15](15-integrationen.md)).

## Was es nicht gibt

| Wunsch | Stand | Ersatz |
|---|---|---|
| Abo-Rechnungen (Premium Connectivity, FSD) | keine Schnittstelle | Mail-Import oder Upload ([07](07-laden-belege-abos.md)) |
| Fremdlader-Rechnungen | keine Schnittstelle | Mail-Import |
| Light Show starten | kein Fleet-API-Befehl | Planung und Countdown, Start im Fahrzeug ([18](18-lichtspiel.md)) |
| Fahrerprofil je Fahrt | nicht zuverlässig | Fahrer bestätigt Fahrt ([09](09-anmeldung-zugriffsschutz.md)) |

## Quellen

- [Fleet API Übersicht und Limits](https://developer.tesla.com/docs/fleet-api)
- [Preise](https://developer.tesla.com/) · [Billing and Limits](https://developer.tesla.com/docs/fleet-api/billing-and-limits)
- [Fleet Telemetry](https://developer.tesla.com/docs/fleet-api/fleet-telemetry) · [Repository fleet-telemetry](https://github.com/teslamotors/fleet-telemetry)
- [Charging Endpoints](https://developer.tesla.com/docs/fleet-api/endpoints/charging-endpoints) · [Vehicle Endpoints](https://developer.tesla.com/docs/fleet-api/endpoints/vehicle-endpoints) · [Energy Endpoints](https://developer.tesla.com/docs/fleet-api/endpoints/energy)
- [Authentication und Scopes](https://developer.tesla.com/docs/fleet-api/authentication/overview)
- [vehicle-command](https://github.com/teslamotors/vehicle-command)
- [Tesla: Zugriff von Drittanbieter-Apps verwalten](https://www.tesla.com/de_de/support/access-third-party-apps)
