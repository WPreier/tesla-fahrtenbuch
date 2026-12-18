# 17 Fernüberwachung

**Kurz:** Zwei Arten: Der **Dienst** überwacht sich selbst mit aktiven Proben von mehreren Standorten (Muster ShopPlan Kap. 33), und die **Fahrzeuge** melden auffällige Zustände. Alarme gehen per Push und Mail über M-Con; Fahrzeugalarme gibt es nur für Firmenfahrzeuge und nur zu Zuständen, nicht zu Personen.

## Dienst

| Probe | Grün | Rot |
|---|---|---|
| Telemetrie-Empfang | Nachrichten der letzten 24 h von jedem aktiven Fahrzeug | kein Fahrzeug sendet seit 2 h, obwohl eines fährt (Prüfung über `vehicle_data` einmal täglich) |
| Telemetrie-Konfiguration | `synced = true` für alle Fahrzeuge | Konfiguration fehlt (Scope entzogen, Schlüssel entfernt) |
| Tesla-Token | Erneuerung erfolgreich | Erneuerung scheitert |
| Tesla-Kosten | unter 80 % des Abrechnungslimits | darüber |
| Journal | Siegel des Vortags vorhanden, Prüfung grün | Siegel fehlt oder Prüfung rot |
| Zertifikate | über 21 Tage gültig | unter 7 Tagen |
| Sicherung | letzte Sicherung jünger als 26 h, Wiederherstellungsprobe des Monats grün | sonst |
| Belege | Postfach erreichbar | Abruf scheitert |
| Webseite | Anmeldeseite und API antworten | Fehler von zwei Standorten |

Standorte der Proben: Malama und Büro prüfen sich gegenseitig, dazu eine kleine VM bei einem dritten EU-Anbieter. Rot erst, wenn zwei Standorte den Fehler sehen. Zusätzlich: Replica-Verzug unter 60 s, letzte Umschaltprobe jünger als ein Quartal. Öffentliche Statusseite optional (Betriebsart C).

## Fahrzeuge

| Meldung | Auslöser | An |
|---|---|---|
| Ladekabel fehlt | Fahrzeug steht ab 22 Uhr in der Geozone Zuhause/Firma, Ladestand unter Ziel, nicht angesteckt | Fahrer |
| Laden unterbrochen | Ladezustand wechselt auf `Stopped`/`NoPower` vor Erreichen des Limits | Fahrer |
| Ladestand niedrig | unter 15 % und keine Fahrt zum Laden | Fahrer |
| Reifendruck | `Tpms*` unter Schwelle | Fahrer, Verwaltung |
| Unverschlossen | `Locked = false` länger als 10 Minuten nach Fahrtende | Fahrer |
| Fenster offen bei Regen | Fenster offen, Fahrzeug steht, Wetter aus eigener Quelle (optional) | Fahrer |
| Bewegung außerhalb der Arbeitszeit | Firmenfahrzeug fährt nachts ohne zugeordneten Fahrer, Wachmodus war an | Verwaltung (Diebstahlverdacht) |
| Software-Update bereit | `SoftwareUpdateVersion` neu | Fahrer |
| Service | Garantie- oder Servicedaten aus der Fleet API | Verwaltung |
| Fahrzeug meldet sich nicht | 48 h keine Daten, nicht in Werkstatt markiert | Verwaltung |

Regeln: Meldungen enthalten keine Position im Push-Text; Details erst nach Anmeldung. Jeder Fahrer kann Meldungen für sich abbestellen, außer Diebstahlverdacht. Aus einer Meldung heraus sind nur Befehle der passenden Stufe möglich (z. B. „Verriegeln“).

## Wachmodus-Ereignisse

Fleet Telemetry meldet den Zustand des Wachmodus, aber keine Videoclips. Clips bleiben im Fahrzeug bzw. auf dem USB-Stick; der Dienst zeigt nur „Wachmodus hat ausgelöst“, wenn Tesla dafür ein Signal liefert (O-21).
