# fb-api

Schnittstelle der Weboberfläche: Anmeldung mit Passkey, Rollen, Fahrer-Check-in, Fahrten, Monatsabschluss. Die Oberfläche selbst ist ein statischer Client in [client/](../../client/), den im Betrieb seda ausliefert. Regeln: [Kapitel 06](../../docs/06-fahrtenbuch-logik.md) und [Kapitel 09](../../docs/09-anmeldung-zugriffsschutz.md).

## Ausprobieren

```sh
deploy/probe.sh
```

Das startet auf dem eigenen Rechner Datenbank, Mock-Fahrzeug „Hedwig“, Empfangsdienst und Oberfläche. Nötig sind Linux (unter Windows in WSL), Rust und das Paket `postgresql`. Dann:

1. Den ausgegebenen Einladungslink öffnen und einen Passkey anlegen, unter „Meine Daten“ eine PIN setzen.
2. Unter „Verwaltung“ das Fahrzeug anlegen: VIN `XP7YGTEST00107107`, Name Hedwig.
3. Unter „Einsteigen“ anmelden und Hedwig auf http://127.0.0.1:8600 losfahren lassen.
4. „Hier parken“ drücken. Etwa fünf Minuten später ist die Fahrt abgeschlossen und wartet unter „Fahrten“ auf ihren Zweck.

Die Uhr läuft dabei nur in Echtzeit, denn der Empfangsdienst lehnt Messwerte aus der Zukunft ab. `deploy/probe.sh loeschen` entfernt alle Probedaten.

## Einstellungen

| Variable | Bedeutung |
|---|---|
| `FB_DATABASE_URL` | nur Unix-Socket, Rolle `fb_api` |
| `FB_MANDANT` | Mandant im Journal, derselbe wie bei `fb-ingest` |
| `FB_API_ORIGIN` | Adresse der Oberfläche, `https://tfb.ppc.at`; Passkeys gelten nur dort |
| `FB_API_LISTEN` | nur lokale Adresse, ohne Angabe `127.0.0.1:8040` |
| `FB_HAUPTSCHLUESSEL` | Datei; ohne Angabe das systemd-Credential `hauptschluessel` |
| `FB_API_SITE` | Ordner der Oberfläche, nur mit `FB_API_ORIGIN=http://localhost:<Port>` |

Der erste Zugang entsteht am Server: `fb-api einladen "<Name>"` gibt einen Link aus, der 24 Stunden und nur einmal gilt. Weitere Personen lädt die Verwaltung in der Oberfläche ein. Wer alle Passkeys verliert, bekommt auf demselben Weg eine neue Einladung.

## Wie es arbeitet

- **Journal als einzige Quelle:** Jede Eingabe wird als Ereignis gebucht. Gelesen wird die Sicht aus [fb-sicht](../fb-sicht/), die der Dienst beim Start aus dem ganzen Journal aufbaut und vor jeder Anfrage nachführt. Auch Namen und VIN stehen nur dort, also verschlüsselt.
- **Rechte in der Datenbank:** Die Rolle `fb_api` darf Fahrdaten lesen, aber keine Ereignisse buchen, die nur das Fahrzeug melden kann.
- **Schreiben** verlangt die richtige Herkunft (`Origin`) und ein Zeichen je Sitzung. Heikle Schritte (PIN, Passkey, Personen, Abschluss) bestätigt die Person noch einmal mit ihrem Passkey.
- **Regelmäßiger Lauf** jede Minute: Abgelaufenes löschen, Monate nach dem 15. des Folgemonats abschließen.

## Noch offen

- Fahrzeug-Seite mit Kopplung (S3), TOTP als Rückfall, Erinnerungen, Zugang der Verwaltung nur über WireGuard.
- Orte erscheinen als Koordinaten oder Navigationsziel, bis `fb-geo` Adressen liefert. Start und Ziel lassen sich eintragen.
- Das Fahrtenbuch zum Herunterladen macht [fb-export](../fb-export/README.md); Signatur und QR-Code fehlen noch.
- Das Monatssiegel folgt mit `fb-siegeldienst`; der Abschluss sperrt schon jetzt jede Änderung.
- Texte der Oberfläche gibt es auf Deutsch und Englisch, andere Sprachen bekommen Englisch ([Kapitel 26](../../docs/26-sprachen.md)).

## Tests

`cargo test -p fb-api` mit `FB_TEST_DATABASE_URL` ([Kapitel 20](../../docs/20-tests-qualitaet.md)). Der durchgehende Test geht von der Einladung über Passkey, PIN, Check-in und eine simulierte Fahrt bis zum Abschluss, unter der eigenen Datenbankrolle.
