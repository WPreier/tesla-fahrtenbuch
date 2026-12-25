# fb-fleet

Verbindung zum Tesla-Konto: Anmeldung mit OAuth, Fahrzeugliste, Supercharger-Sitzungen. Der einzige Dienst des Fahrtenbuchs, der ins Internet geht, und der einzige, der Teslas Zugangsdaten lesen kann ([ADR-024](../../adr/README.md#adr-024-tesla-zugang-in-einem-eigenen-dienst)).

> Bisher nur am Simulator erprobt. Für echte Fahrzeuge fehlt die Freigabe der App durch Tesla ([deploy/README.md](../../deploy/README.md)).

## Ablauf

1. Die Verwaltung klickt auf „Mit Tesla verbinden“ und bestätigt mit ihrem Passkey. `fb-api` merkt sich den Versuch (15 Minuten, einmal verwendbar, nur für diese Person) und nennt die Adresse bei Tesla.
2. Nach der Zustimmung schickt Tesla den Browser an `https://tfb.ppc.at/api/tesla/callback`. `fb-api` leitet in die Oberfläche weiter; dort ist die Person noch angemeldet und reicht den Code ein.
3. `fb-api` legt den Code verschlüsselt als Auftrag in die Datenbank. `fb-fleet` holt ihn, tauscht ihn bei Tesla gegen Token und löscht ihn.
4. Einmal am Tag gleicht `fb-fleet` ab: Fahrzeuge des Kontos und Supercharger-Sitzungen der letzten 45 Tage. Jede Sitzung wird als `SUPERCHARGER_SITZUNG` gebucht, nie doppelt.

## Regeln

- **Token:** Das Refresh-Token gilt bei Tesla nur einmal und drei Monate lang. Das neue wird gespeichert, bevor es weitergeht; stürzt der Dienst dazwischen ab, nimmt Tesla das alte noch 24 Stunden an. Das Zugriffstoken steht nur im Speicher.
- **Störungen** (Netz, 5xx, 429) trennen die Verbindung nicht. Wiederholt wird nach 5 Minuten, dann jeweils doppelt so spät, höchstens nach 6 Stunden. Verlangt Tesla eine neue Anmeldung, zeigt das die Oberfläche.
- **Ladungen** werden gebucht, wenn sie bezahlt sind, spätestens nach drei Tagen. Beträge werden ohne Gleitkomma gerechnet. Ist der Monat schon abgeschlossen, steht die Ladung im laufenden, mit ihrem echten Datum.
- **Meldungen** enthalten nie Texte von Tesla, VIN oder Zugangsdaten.
- Je Datenbank läuft nur ein `fb-fleet`.

## Einstellungen

| Variable | Bedeutung |
|---|---|
| `FB_DATABASE_URL` | nur Unix-Socket, Rolle `fb_fleet` |
| `FB_MANDANT`, `FB_API_ORIGIN` | wie bei `fb-api` |
| `FB_TESLA_CLIENT_ID` | Client ID der App; auch `fb-api` braucht sie |
| `FB_FLEET_VINS` | Fahrgestellnummern, mit Komma getrennt; nur ihre Ladungen werden gebucht |
| `FB_FLEET_GEHEIMNIS` | Datei mit dem Client Secret; ohne Angabe das systemd-Credential `tesla-geheimnis` |
| `FB_HAUPTSCHLUESSEL` | Datei; ohne Angabe das systemd-Credential `hauptschluessel` |
| `FB_FLEET_API`, `FB_FLEET_TOKEN`, `FB_FLEET_AUDIENCE` | nur für den Simulator; ohne Angabe Teslas Adressen für Europa |

`fb-api` kennt dazu `FB_TESLA_ANMELDUNG` (ohne Angabe `https://auth.tesla.com`).

Ausprobieren: `deploy/probe.sh` startet alles mit „Hedwig“; unter „Verwaltung“ auf „Mit Tesla verbinden“ klicken. Der Simulator stimmt ohne Nachfrage zu.

## Noch offen

Rechnungs-PDF, Telemetrie-Konfiguration der Fahrzeuge, Registrierung der App, Zähler für Teslas Kosten, Heimladen über den Wall Connector.

## Tests

`cargo test -p fb-fleet` mit `FB_TEST_DATABASE_URL` ([Kapitel 20](../../docs/20-tests-qualitaet.md)): verbinden, erneuern über mehrere Tage, Neustart, Störungen, abgelaufenes Token, abgeschlossener Monat, Rechte der Datenbankrollen.
