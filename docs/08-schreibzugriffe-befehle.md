# 08 Schreibzugriffe und Fahrzeugbefehle

**Kurz:** Erlaubt sind Befehle, die Laden und Klima steuern oder das Fahrzeug sicherer machen. Was das Fahrzeug öffnet oder Schutz abschaltet, braucht eine frische zweite Bestätigung. Fahren, Teilen und das Aussetzen der Aufzeichnung sind gesperrt. Jeder Befehl wird **erst ins Journal geschrieben und dann gesendet**.

## Rechtestufen

| Kennung | Befehl (Fleet API) | Stufe | Begründung |
|---|---|---|---|
| B-01 | `set_charge_limit` | erlaubt | Laden steuern |
| B-02 | `charge_start`, `charge_stop` | erlaubt | Laden steuern |
| B-03 | `set_charging_amps` | erlaubt | Netzlast, PV-Überschuss |
| B-04 | `set_scheduled_charging`, `set_scheduled_departure` | erlaubt | Tarifzeiten |
| B-05 | `charge_port_door_close` | erlaubt | macht sicherer |
| B-06 | `auto_conditioning_start`/`_stop`, `set_temps`, `set_preconditioning_max` | erlaubt | Komfort, Akku vorwärmen |
| B-07 | Sitz- und Lenkradheizung | erlaubt | Komfort |
| B-08 | `set_sentry_mode` **ein** | erlaubt | macht sicherer |
| B-09 | `door_lock` | erlaubt | macht sicherer |
| B-10 | `navigation_request` (Ziel senden) | erlaubt | Kunde aus Clockify/Kalender ans Navi |
| B-11 | `wake_up` | erlaubt mit Limit (3 je Tag, nie automatisch) | kostet, zählt gegen 15 je Tag |
| B-20 | `door_unlock` | zweite Bestätigung | öffnet |
| B-21 | `actuate_trunk` (Kofferraum, Frunk) | zweite Bestätigung | öffnet |
| B-22 | `charge_port_door_open` | zweite Bestätigung | öffnet Ladeklappe, Kabel entnehmbar |
| B-23 | `window_control` (lüften/schließen) | zweite Bestätigung, Schließen erlaubt | Lüften öffnet |
| B-24 | `set_sentry_mode` **aus** | zweite Bestätigung | schaltet Schutz ab |
| B-25 | `schedule_software_update` | zweite Bestätigung | Fahrzeug während Update nicht nutzbar |
| B-26 | `honk_horn`, `flash_lights` | zweite Bestätigung | Fahrzeug finden, Belästigung vermeiden |
| B-27 | `set_cabin_overheat_protection`, `set_climate_keeper_mode` (Hund/Camp) | zweite Bestätigung | Folgen für Tiere und Akku |
| B-40 | `remote_start_drive` (Keyless Driving) | **gesperrt** | Diebstahlrisiko |
| B-41 | `speed_limit_*`, `reset_valet_pin`, `set_valet_mode` | **gesperrt** | PIN-Schutz umgehen |
| B-42 | `share`, Fahrer einladen, Schlüssel verwalten | **gesperrt** | gibt Dritten Zugang |
| B-43 | `trigger_homelink` | **gesperrt** | öffnet Garagentor |
| B-44 | `sun_roof_control`, Medien, `remote_boombox` | **gesperrt** | kein Nutzen |
| B-45 | verwaltete Ladeorte, `update_charge_on_solar_feature` | **gesperrt** (Stufe 5 prüfen) | ändert Fahrzeugeinstellungen dauerhaft |
| B-50 | Aufzeichnung aussetzen, Telemetrie entfernen | **gesperrt für alle außer Verwaltung mit Begründung** | absichtliche Lücke macht das Fahrtenbuch angreifbar |

## Zweite Bestätigung

- Frische Passkey-Bestätigung (User Verification), höchstens 5 Minuten alt.
- Nur aus App oder Web, nicht aus dem Fahrzeug-Browser.
- Nur wenn die anfragende Person derzeit bei diesem Fahrzeug angemeldet ist (Fahrer-Check-in) oder zur Verwaltung gehört.
- Optional zusätzlich: Gerät im Heimnetz oder VPN, und Fahrzeug nicht in Bewegung.
- Mitteilung an den angemeldeten Fahrer und die Verwaltung („Fahrzeug wurde um 14:32 entriegelt“).

## Technische Regeln

1. `fb-befehl` ist der einzige Dienst mit Zugang zum Proxy.
2. Ablauf: Prüfen (Rolle, Stufe, Limit) → Ereignis `BEFEHL_ANGEFORDERT` → Senden → `BEFEHL_ERGEBNIS`. Scheitert das Journal, wird nicht gesendet.
3. Tageslimits von Tesla werden vorab gezählt (50 Befehle, 5 Ladebefehle, 15 Weckrufe); eigene Grenzen liegen darunter.
4. Wiederholung nur bei Befehlen, die sicher wiederholbar sind (Tesla warnt vor ungeprüftem Wiederholen).
5. Schlüsselrolle im Fahrzeug so klein wie möglich: Ziel ist `charging_manager` für Befehle bzw. `vehicle_monitor` nur für Telemetrie; reicht das nicht, zwei getrennte App-Schlüssel (O-06).
6. Ein Not-Aus in der Verwaltung sperrt alle Befehle sofort; ebenso automatisch nach 5 abgelehnten zweiten Bestätigungen in 10 Minuten.

## Schreibzugriffe auf die eigenen Daten

| Aktion | Wer | Form |
|---|---|---|
| Zweck, Kategorie, Kunde setzen | Fahrer der Fahrt, Verwaltung | `ZWECK_GESETZT` |
| Reisen bilden | Fahrer, Verwaltung | `REISE_GEBILDET` |
| Korrektur nach Export | nur Verwaltung, mit Grund | `KORREKTUR` |
| Beleg hochladen, zuordnen | Fahrer, Verwaltung, Buchhaltung | `BELEG_ERFASST`, `BELEG_ZUGEORDNET` |
| Geozonen, Kunden, Tarife | Verwaltung | `STAMMDATEN_GEAENDERT` |
| Benutzer, Rollen, Passkeys | Verwaltung Stufe 4 aus dem VPN | `ZUGANG_GEAENDERT` |

Löschen gibt es nicht. Was falsch ist, wird korrigiert oder als ungültig markiert.
