# 02 Analyse TeslaMate und TeslaMateApi

**Ergebnis:** TeslaMate erkennt Fahrten und Ladevorgänge zuverlässig, ist aber kein Fahrtenbuch (kein Zweck, alles änderbar, keine Belege, Owner API). TeslaMateApi ist eine dünne REST-Schicht mit offenen Lese-Endpunkten. Übernommen wird die **Logik**, nicht der Code.

Stand der Analyse: TeslaMate Commit `3a9727b` (17.12.2026), TeslaMateApi Commit `af2e6f9` (15.12.2026). Sicherheitsprüfung beider Pakete vom 18.12.2026 im Chatverlauf; Ergebnis kurz unter [Schwächen](#schwächen-die-wir-vermeiden).

## TeslaMate

| Punkt | Befund |
|---|---|
| Sprache, Lizenz | Elixir/Phoenix, PostgreSQL, Grafana, MQTT; seit 13.2.2026 AGPL-3.0-or-later (davor MIT) |
| Datenquelle | inoffizielle Owner API (`vehicle_data` abfragen) und alter Streaming-Dienst; Fleet API nur über fremden Proxy |
| Zustandsmaschine | online, driving, charging, asleep, offline, suspended, updating (`vehicles/vehicle.ex`, rund 2.600 Zeilen) |
| Fahrtbeginn/-ende | Gang D, R oder N → Fahrt; P oder kein Gang → Ende; bis 15 Minuten Ausfall während der Fahrt toleriert |
| Laden | Ladezustand „Starting“ oder „Charging“ → Ladevorgang; kWh geladen und kWh aus dem Netz getrennt; Laden im Funkloch aus Reichweitengewinn erschlossen |
| Abfragetakt | fahrend 10 s plus Stream, ladend 15 s, online 20 s, schlafend 30 s ohne Aufwecken |
| Daten | `drives`, `charging_processes`, `charges`, `positions`, `geofences` (mit Preisen), `addresses` (Nominatim/OSM), `states`, `updates`, verschlüsselte Tokens |
| Kosten | Geozonenpreis je kWh oder Minute plus Sitzungsgebühr; keine Rechnungen |
| Ausgabe | Grafana-Dashboards, MQTT, Weboberfläche ohne Anmeldung |

### Was für ein Fahrtenbuch fehlt

- Zweck, Kategorie und Kunde je Fahrt
- Unveränderlichkeit (TeslaMate kann Fahrten sogar zusammenführen und reparieren)
- Rechnungen (Supercharger, Fremdlader, Abos)
- Export im Format, das Finanzamt und Steuerberatung brauchen
- Zukunftssicherheit: Tesla unterstützt die Owner API nicht und riegelt sie seit Juni 2026 schrittweise ab

## TeslaMateApi

| Punkt | Befund |
|---|---|
| Sprache, Lizenz | Go (gin), MIT, rund 5.750 Zeilen |
| Lesen | Fahrzeuge, Status (MQTT), Fahrten, Ladevorgänge, Akkuzustand, Updates, Einstellungen – direkt aus der TeslaMate-Datenbank |
| Befehle | Positivliste in 18 Gruppen (Logging, Wecken, Hupe/Licht, Keyless Driving, HomeLink, Geschwindigkeitslimit, Parkservice, Wachmodus, Türen, Kofferraum, Fenster, Schiebedach, Laden, Klima, Medien, Teilen, Software-Update, Sonstige) |
| Weg der Befehle | Token aus TeslaMate entschlüsselt, Befehl als einfacher REST-Aufruf an die Owner API; neuere Fahrzeuge verlangen signierte Befehle, dort scheitert das |

## Schwächen, die wir vermeiden

| Schwäche | Wo | Gegenmaßnahme im Neubau |
|---|---|---|
| keine Anmeldung, Netz als Vertrauensgrenze | TeslaMate | Passkey für jede Sitzung ([09](09-anmeldung-zugriffsschutz.md)) |
| Lese-Endpunkte inkl. Standort offen | TeslaMateApi | jeder Endpunkt mit Rolle und Prüfung |
| AES-Schlüssel der Tokens im Debug-Log | TeslaMateApi | Geheimnisse nie loggen, Prüfung im CI ([10](10-sicherheit-kryptografie.md)) |
| Token in URL, Vergleich nicht in konstanter Zeit | TeslaMateApi | Header-only, `subtle::ConstantTimeEq` |
| Beispielkonfiguration mit Platzhalter-Passwörtern und offenen Ports | TeslaMate | Start verweigert bei Standardwerten |
| Koordinaten an OpenStreetMap | TeslaMate | eigenes Nominatim ([04](04-architektur.md)) |
| Grafana mit verzögerten Sicherheitsupdates | TeslaMate | keine Grafana-Abhängigkeit |
| Release-Image mit veralteter Go-Standardbibliothek | TeslaMateApi | Images bei jeder Sicherheitsmeldung neu bauen ([21](21-betrieb.md)) |

## Was wir übernehmen

1. Fahrterkennung über den Gang und die 15-Minuten-Toleranz.
2. Distanz aus dem Kilometerstand.
3. Ladeerkennung über den detaillierten Ladezustand, Trennung kWh ins Auto und kWh aus dem Netz.
4. Geozonen mit Name, Radius und Preis.
5. Kein Aufwecken nur zum Datenholen.
6. Die Abfragen von TeslaMateApi (Fahrten und Ladevorgänge mit Datumsfilter, aktueller Ladevorgang, Status) als Liste für die eigene API.
7. Die Befehlsgruppen als Ausgangspunkt für die Rechtestufen.

TeslaMate steht unter AGPL: der Neubau wird nach dieser Beschreibung neu geschrieben. TeslaMateApi steht unter MIT: Übersetzungen sind erlaubt, der Hinweis steht dann in [NOTICE](../NOTICE).
