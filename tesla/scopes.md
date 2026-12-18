# OAuth-Scopes

| Scope | Nötig für | Anfordern |
|---|---|---|
| `openid`, `offline_access` | Anmeldung, Refresh-Token | ja |
| `user_data` | Kontoinformation (Name, E-Mail) | nein, solange nicht gebraucht |
| `vehicle_device_data` | Fahrzeugliste, `vehicle_data`, Telemetrie | ja |
| `vehicle_location` | Position in Telemetrie und `vehicle_data` | ja |
| `vehicle_charging_cmds` | Ladehistorie, Rechnungen, Ladebefehle | ja |
| `vehicle_cmds` | Klima, Sperren, Navigation | ab Stufe 3 |
| `energy_device_data` | Wall-Connector-Historie | nur mit Wall Connector |
| `energy_cmds` | Energiegeräte steuern | nein |

Grundsatz: nur anfordern, was die aktuelle Stufe braucht. Ein späterer zusätzlicher Scope erfordert eine neue Zustimmung des Nutzers in der Tesla-App bzw. beim Anmelden.
