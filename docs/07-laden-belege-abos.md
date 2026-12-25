# 07 Laden, Belege und Abos

**Kurz:** Ladevorgänge erkennt das Fahrzeug selbst; Kosten und Rechnungen kommen je nach Ladeort aus der Tesla-Ladehistorie, aus Mail-Importen oder aus dem eigenen Zähler. Jede Rechnung wird einem Ladevorgang oder Abo-Zeitraum zugeordnet und unveränderlich abgelegt.

## Ladeerkennung

| Schritt | Regel |
|---|---|
| Beginn | `DetailedChargeState` wechselt auf `Starting` oder `Charging` |
| Ende | Wechsel auf `Complete`, `Stopped`, `Disconnected` oder `NoPower` und 5 Minuten keine Ladeleistung |
| Energie ins Fahrzeug | Differenz von `ACChargingEnergyIn` bzw. `DCChargingEnergyIn` |
| Energie aus dem Netz | Wall Connector, eigener Zähler oder Rechnung; sonst geschätzt mit Ladeverlust 10 % (AC) bzw. 5 % (DC), als Schätzung gekennzeichnet |
| Ladeart | AC oder DC über `FastChargerPresent`, `FastChargerType` (Supercharger, CCS), `ChargingCableType` |
| Unterbrechungen | Pause unter 15 Minuten am selben Ort = derselbe Ladevorgang |

## Ladeorte

| Ort | Erkennung | Kostenquelle | Beleg |
|---|---|---|---|
| Zuhause | Geozone „Zuhause“ bzw. `LocatedAtHome` | Wall Connector oder Zähler × Tarif bzw. BMF-Satz | Monatsaufstellung mit Zählerständen |
| Firma | Geozone „Firma“ bzw. `LocatedAtWork` | eigener Zähler × Tarif | interne Aufstellung |
| Supercharger | `FastChargerType` + Ladehistorie | `charging/history` | Rechnungs-PDF über `charging/invoice` |
| Fremd-DC/AC | Rest | Rechnung des Anbieters | Mail-Import oder Upload |
| Kunde, Hotel, gratis | Geozone mit Preis 0 | – | Vermerk |

### Heimladen messen

| Weg | Genauigkeit | Aufwand | Empfehlung |
|---|---|---|---|
| Tesla Wall Connector über Fleet API (`telemetry_history?kind=charge`, Wh) | gut, nicht geeicht | gering | wenn vorhanden |
| Eigener geeichter Zähler (MID) mit Modbus TCP oder lokaler HTTP-Schnittstelle | geeicht | mittel | beste Grundlage für Kostenersatz |
| Wallbox mit OCPP 1.6/2.0.1 an eigenem kleinen OCPP-Server in Rust | gut | mittel | wenn mehrere Wallboxen |
| Nur Fahrzeugwerte plus Verlustzuschlag | Schätzung | keiner | Rückfall, als Schätzung gekennzeichnet |

Für den sachbezugsfreien Kostenersatz an Dienstnehmer verlangt das BMF einen Nachweis, welche kWh diesem Fahrzeug zuzuordnen sind ([12](12-finanzamt-steuer.md)). Die Verknüpfung Ladevorgang (Fahrzeug) ↔ Zählerwerte (Wallbox) im selben Zeitraum liefert genau diesen Nachweis.

## Supercharger

1. `fb-fleet` holt täglich `GET /api/1/dx/charging/history` der letzten 45 Tage (Seiten bis leer), **seit 0.13.0**, bisher am Simulator ([fb-fleet](../crates/fb-fleet/README.md)).
2. Je Sitzung: Ereignis `SUPERCHARGER_SITZUNG`; noch offen: danach Rechnungs-PDF über `GET /api/1/dx/charging/invoice/{contentId}`.
3. Zuordnung zum Ladevorgang über VIN, Zeitfenster ±30 Minuten und Ort ±300 m.
4. Gratis-Sitzungen haben keine Rechnung; Vermerk statt Fehler.

## Fremdrechnungen und Abos

| Quelle | Weg |
|---|---|
| Ladekarten und Lade-Apps (z. B. Ionity, Smatrics, EnBW, Wien Energie) | Weiterleitung oder Kopie an ein eigenes Postfach `belege@…`; `fb-belege` holt per IMAP, erkennt Absender, liest Betrag, Datum, kWh, Ort aus PDF-Text bzw. ZUGFeRD/Factur-X/ebInterface, falls eingebettet |
| Tesla-Abos (Premium Connectivity, FSD-Abo, Supercharger-Mitgliedschaft) | keine Schnittstelle; PDF aus dem Tesla-Konto per Upload oder Mail; Abo-Stammdaten mit Zeitraum und Betrag, Erinnerung, wenn ein Monatsbeleg fehlt |
| Versicherung, Leasing, Service | optional, gleiche Ablage |
| Papier | Ausnahme: Foto in der App, wird sofort als PDF/A abgelegt |

Jeder Beleg: SHA-256, Aussteller, Nummer, Datum, Netto, USt-Satz, USt-Betrag, Brutto, Währung, Bezug. Doppelte Belege werden am Hash und an Aussteller + Nummer erkannt. Unklare Belege landen in einer Prüfliste.

Mail-Postfach: eigenes Postfach nur für Belege, App-Passwort bzw. OAuth, Abruf nur lesen und verschieben. Anhänge mit aktiven Inhalten werden abgelehnt.

## Kosten je Kilometer

**Umgesetzt seit 0.15.0:** die Seite „Kosten“ und das Dokument „Ladekosten“ je Monat (`ladekosten/1`, PDF/A-3b mit CSV, nur für die Verwaltung).

| Zahl | Rechnung |
|---|---|
| Kosten, kWh | Summe der Ladungen ohne zurückgenommene; Beträge wie auf der Rechnung, also mit USt; andere Währungen stehen daneben und zählen nicht mit |
| Gefahren | alle Fahrten des Fahrzeugs im Monat, auch ausgenommene |
| je 100 km | Kosten durch gefahrene Kilometer, ab 10 km |
| davon Privatfahrten | Kosten × Anteil der als privat geführten Kilometer |

- Supercharger-Sitzungen stammen aus `SUPERCHARGER_SITZUNG`. Alle anderen Ladungen trägt der Fahrer oder die Verwaltung ein (`LADUNG_HINZUGEFUEGT`: Fahrzeug, Beginn, Art, Ort, Wh, Cent). Falsch Eingetragenes wird mit Grund zurückgenommen (`LADUNG_STORNIERT`) und bleibt sichtbar.
- Fahrer sehen nur ihre eigenen Einträge, weil Ladeorte verraten, wo jemand war.
- Die Zahlen sind nur so vollständig wie die Einträge. Ladevorgänge aus der Telemetrie, die auf fehlende Einträge hinweisen könnten, bucht `fb-ingest` noch nicht.

Geplant: Aus Ladekosten, Abos und optional Leasing, Versicherung, Service ergibt sich eine Monats- und Jahresübersicht in € je 100 km, getrennt nach betrieblich und privat. Grundlage für den Privatanteil des Einzelunternehmers ([12](12-finanzamt-steuer.md)).
