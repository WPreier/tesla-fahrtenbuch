# Telemetrie-Felder

Nur diese Felder werden konfiguriert (Datenminimierung). Namen und Nummern aus `protos/vehicle_data.proto` von [fleet-telemetry](https://github.com/teslamotors/fleet-telemetry) (Stand 30.11.2026). Takt = `interval_seconds`, das Fahrzeug sendet nur bei Änderung.

| Feld | Nr. | Zweck | Takt |
|---|---|---|---|
| `Gear` | 10 | Fahrtbeginn und -ende | 1 s |
| `Odometer` | 5 | Kilometerstand | 10 s |
| `Location` | 21 | Position (Scope `vehicle_location`) | 10 s |
| `VehicleSpeed` | 4 | Plausibilität (nicht ausgewertet je Fahrer) | 10 s |
| `Soc` | 8 | Ladestand | 60 s |
| `EstBatteryRange` | 40 | Reichweite | 60 s |
| `LifetimeEnergyUsed` | 102 | Energie je Fahrt | 60 s |
| `DestinationName` | 163 | Zweck-Vorschlag aus Navigation | 10 s |
| `DestinationLocation` | 112 | Zweck-Vorschlag aus Navigation | 10 s |
| `DetailedChargeState` | 179 | Ladebeginn und -ende | 1 s |
| `ACChargingEnergyIn` | 36 | kWh AC | 30 s |
| `DCChargingEnergyIn` | 34 | kWh DC | 30 s |
| `ACChargingPower` | 37 | Leistung AC | 30 s |
| `DCChargingPower` | 35 | Leistung DC | 30 s |
| `FastChargerPresent` | 39 | AC/DC | bei Änderung |
| `FastChargerType` | 193 | Supercharger, CCS | bei Änderung |
| `ChargingCableType` | 185 | Kabel | bei Änderung |
| `ChargeLimitSoc` | 38 | Ladeziel | bei Änderung |
| `ChargePortDoorOpen` | 183 | Fernüberwachung | bei Änderung |
| `Locked` | 59 | Fernüberwachung | bei Änderung |
| `SentryMode` | 65 | Fernüberwachung | bei Änderung |
| `OutsideTemp` | 86 | Verbrauch erklären | 300 s |
| `LocatedAtHome` | 229 | Ladeort | bei Änderung |
| `LocatedAtWork` | 230 | Ladeort | bei Änderung |
| `SoftwareUpdateVersion` | 220 | Hinweis Update | bei Änderung |
| `Version` | 68 | Firmware | bei Änderung |
| `TpmsPressureFl`, `Fr`, `Rl`, `Rr` | 69–72 | Reifendruck (Fernüberwachung) | 3600 s |

Nicht konfiguriert: Innenraumkamera, Fahrerprofile, Sitzbelegung, Medien, Routenlinie (`RouteLine`), Gaspedal und Lenkwinkel.

Kostenabschätzung: Tesla nennt für eine ähnliche Konfiguration rund 15 Signale je Fahrminute; bei 2 Stunden Fahrt am Tag sind das unter 60.000 Signale im Monat je Fahrzeug, also weit unter dem Rabatt.
