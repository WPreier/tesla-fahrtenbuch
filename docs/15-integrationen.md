# 15 Integrationen

**Kurz:** Integrationen liefern vor allem **Vorschläge** für den Fahrtzweck und sparen Tipparbeit. Keine Integration darf eine Fahrt ohne Bestätigung festschreiben, und jede läuft mit eigenem, eng begrenztem Schlüssel über `fb-integration`.

## Übersicht

| Integration | Richtung | Nutzen | Stufe |
|---|---|---|---|
| Clockify | ↔ | Kunde und Projekt aus laufendem Timer, optional Fahrzeit als Zeiteintrag | S4 |
| Kalender (Microsoft 365 oder CalDAV) | ← | Termin mit Ort → Zweck-Vorschlag und Ziel fürs Navi | S4 |
| Navigation im Fahrzeug | → | Kundenadresse ans Navi senden (`navigation_request`) | S3 |
| M-Con | → | Erinnerungen, Alarme, Monatspaket an KMB per Mail | S1 |
| BMD über BuErf | → | Ladekosten, Abos, Heimlade-Ersatz als Buchungen; Format im Plan selbst ([12](12-finanzamt-steuer.md)) | S2 |
| ppc-sealservice | → | **nur CRA-Unterlagen** je Release versiegeln ([13](13-cra-produktrecht.md)); Fahrtenbuchdaten bleiben lokal | S1 |
| tannbru | ← | öffentliche Formulare (Lichtspiel-Anmeldung) | S5 |
| Wallbox, Zähler, Wall Connector | ← | kWh fürs Heimladen | S2 |
| PV-Anlage | ← → | Überschussladen über Ladestrom-Befehl | S5 |
| S3XY Commander | ← | Knopf im Auto für „privat/betrieblich“ | S5, Klärung O-20 |
| Home Assistant / MQTT | → | gefilterte Zustände für das Smart Home | S5 |

## Clockify

| Thema | Festlegung |
|---|---|
| Zugang | API-Schlüssel (`X-Api-Key`) eines technischen Benutzers mit Leserechten; Datenregion EU |
| Abgleich | Kunden und Projekte nächtlich über die REST-API; Kundenadresse → Geozone über `fb-geo` |
| Webhooks | `NEW_TIMER_STARTED`, `TIMER_STOPPED`, `NEW_TIME_ENTRY`, `TIME_ENTRY_UPDATED`, `NEW_CLIENT`, `NEW_PROJECT` |
| Prüfung | Clockify schickt nur ein statisches Token im Header `Clockify-Signature`, keine HMAC-Signatur: Vergleich in konstanter Zeit, zusätzlich Rückfrage an die REST-API, ob der Zeiteintrag wirklich existiert |
| Ausfall | Clockify gibt nach 4 Wiederholungen auf; deshalb nächtlicher Abgleich der Zeiteinträge des Tages |
| Vorschlag | Fahrt während eines laufenden Timers → betrieblich, Kunde und Projekt des Timers |
| Optional | beim Fahrtende einen Zeiteintrag „Fahrt zu <Kunde>“ mit Tag `Fahrt` anlegen (eigene Schreibberechtigung, abschaltbar) |
| Datenschutz | nur Kunde, Projekt, Beginn, Ende; keine Beschreibungstexte speichern |

## Kalender und Navigation

- Lesen der Termine der nächsten 7 Tage mit Ort (Microsoft Graph mit Leserechten auf den Kalender oder CalDAV).
- Termin mit Ort nahe dem Fahrtziel (unter 500 m, ±2 Stunden) → Zweck = Terminbetreff (gekürzt), Kunde aus dem Termin.
- Vor einem Termin: Knopf „Ziel ans Navi“ in App und Fahrzeug-Seite; sendet die Adresse mit `navigation_request` (Befehl B-10).
- Das Fahrzeug meldet das Navigationsziel per Telemetrie (`DestinationName`) zurück; das stützt den Vorschlag.

## S3XY Commander

Der S3XY Commander von enhauto ist ein Zubehör mit eigenen Knöpfen und Zugriff auf den Fahrzeugbus; Apps wie Scan My Tesla verbinden sich über sein WLAN. Eine öffentliche Schnittstelle zu einem eigenen Server ist uns nicht bekannt (O-20). Wege, falls es eine gibt:

1. Knopf belegt mit „diese Fahrt privat“ bzw. „betrieblich“ → Ereignis an `fb-api` mit Gerätezeichen.
2. Ohne Schnittstelle: NFC-Aufkleber oder Widget am Handy ([14](14-apps-oberflaechen.md)).

Busdaten über den Commander werden nicht gebraucht; Fleet Telemetry liefert alles Nötige ohne Eingriff ins Fahrzeug.

## Heimladen und PV

- Tesla Wall Connector: Ladehistorie über die Fleet API (Wh).
- Andere Wallboxen: OCPP 1.6J/2.0.1 an einen kleinen OCPP-Server in Rust oder Modbus TCP am Zähler.
- PV-Überschuss: Regelkreis setzt den Ladestrom (B-03) innerhalb der Grenze von 5 Ladebefehlen je Tag; deshalb grob (z. B. 6, 10, 16 A) und mit Mindestabstand.

## Monatspaket an KMB

Am 5. des Folgemonats: Fahrtenbuch, Ladeaufstellung, Belegpaket und BMD-Übergabe als signiertes ZIP. Zustellung per Mail über M-Con mit Link zum Download (Link 30 Tage gültig, Passkey der Rolle Buchhaltung) .
