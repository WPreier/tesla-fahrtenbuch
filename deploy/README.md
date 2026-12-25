# Inbetriebnahme Teil 1: Website, App-Schlüssel und Tesla-Antrag

**Kurz:** Vorarbeiten V-01, V-02 und V-07 aus [docs/22](../docs/22-umsetzungsplan.md). Am Ende ist die App bei Tesla beantragt, nach der Freigabe für die Region EU registriert, und `https://tfb.ppc.at` zeigt Startseite, Impressum, Datenschutzerklärung und den öffentlichen App-Schlüssel. Dafür braucht es noch keinen eigenen Dienst; alles ist statisch in seda hinter sedat.

| Datei | Inhalt |
|---|---|
| [dns/tfb.ppc.at.zone](dns/tfb.ppc.at.zone) | DNS-Einträge mit CAA |
| [seda/tfb.toml](seda/tfb.toml) | zwei statische Sites in seda (`tfb`, `tfbca`) |
| [sedat/tfb.toml](sedat/tfb.toml) | Routen und ACME-Namen in sedat, Durchleitung für später |
| [server/](server/) | Installation der Dienste, Verbindung mit seda und sedat, Paketbau ([Anleitung](../docs/installation.md)) |
| [../site/fahrtenbuch/](../site/fahrtenbuch/) | Startseite, Impressum, Datenschutzerklärung in 22 Sprachen, erzeugt aus [../texte/](../texte/) ([Kapitel 26](../docs/26-sprachen.md)) |
| [../site/ca/](../site/ca/) | öffentliche Seite der eigenen CA (wird in MW 3 befüllt) |

## Schritt 1: Platzhalter ausfüllen (10 Minuten)

Alle offenen Angaben stehen einmal in [texte/angaben.json](../texte/angaben.json) und gelten für alle Sprachen; die Seiten unter `site/` nicht von Hand ändern. Einzutragen sind: E-Mail, Telefon, UID, Gewerbewortlaut und GISA-Zahl, Fachgruppe, Gewerbebehörde (vorgeschlagen: BH Oberpullendorf, bitte prüfen), Datum der Datenschutzerklärung und Aufbewahrung der Server-Protokolle in Tagen. Danach die Seiten neu erzeugen; es darf keine eckige Klammer mehr sichtbar sein:

```sh
cargo run -p fb-site -- bauen
grep -rn 'AUSFUELLEN' site/fahrtenbuch | grep '\['
```

Bevor die Datenschutzerklärung online geht: sie entspricht dem Plan ([docs/11](../docs/11-datenschutz-dsgvo.md)); eine rechtliche Prüfung ersetzt sie nicht. Die Aufbewahrung der Server-Protokolle muss zur Einstellung von sedat (`audit_jsonl_max_age_secs`) und seda passen.

## Schritt 2: DNS (5 Minuten, dann warten)

Einträge aus [dns/tfb.ppc.at.zone](dns/tfb.ppc.at.zone) in die Zone `ppc.at` übernehmen, Platzhalter durch die öffentlichen Adressen von sedat bei Malama ersetzen. Prüfen:

```sh
dig +short tfb.ppc.at A; dig +short ca.tfb.ppc.at A; dig +short tm.tfb.ppc.at A; dig +short tfb.ppc.at CAA
```

## Schritt 3: App-Schlüssel erzeugen (auf dem Server des Command-Proxys bei Malama)

Der Schlüssel identifiziert die App bei Tesla und bei den Fahrzeugen; mit ihm signiert der Command-Proxy später Befehle und die Telemetrie-Konfiguration. Er wird auf dem Server erzeugt, auf dem der Proxy laufen wird, und verlässt ihn nur verschlüsselt als Sicherung für den Büro-Standort.

```sh
sudo install -d -m 0700 -o fb-proxy -g fb-proxy /etc/fb/tesla
sudo -u fb-proxy sh -c 'umask 077 && openssl ecparam -name prime256v1 -genkey -noout -out /etc/fb/tesla/private-key.pem'
sudo -u fb-proxy openssl ec -in /etc/fb/tesla/private-key.pem -pubout -out /etc/fb/tesla/public-key.pem
sudo -u fb-proxy openssl ec -pubin -in /etc/fb/tesla/public-key.pem -text -noout | grep 'ASN1 OID'   # muss prime256v1 zeigen
```

Den Benutzer `fb-proxy` vorher anlegen (`useradd --system --no-create-home fb-proxy`). Sicherung: `private-key.pem` mit `age` oder `gpg` verschlüsselt auf den WORM-Speicher bzw. USB-Stick im Safe; nie unverschlüsselt kopieren, nie ins Repository.

## Schritt 4: Sites in seda und Routen in sedat

Wer das ganze Fahrtenbuch einrichtet, folgt der [Installation](../docs/installation.md); hier fehlt dann nur noch der Tesla-Schlüssel unter `.well-known`.

```sh
sudo install -d /opt/tfb/site/.well-known/appspecific /opt/tfb/ca
sudo cp -r site/fahrtenbuch/. /opt/tfb/site/
sudo cp /etc/fb/tesla/public-key.pem /opt/tfb/site/.well-known/appspecific/com.tesla.3p.public-key.pem
sudo cp -r site/ca/. /opt/tfb/ca/
```

Dateien kopieren, keine Symlinks: seda lehnt Symlinks im Inhaltsverzeichnis ab. Dann [seda/tfb.toml](seda/tfb.toml) in die seda-Konfiguration und [sedat/tfb.toml](sedat/tfb.toml) in die sedat-Konfiguration übernehmen (ACME-Liste um `tfb.ppc.at` und `ca.tfb.ppc.at` ergänzen), beide neu laden und prüfen:

```sh
curl -sI https://tfb.ppc.at/ | head -1
curl -s  https://tfb.ppc.at/.well-known/appspecific/com.tesla.3p.public-key.pem | openssl ec -pubin -noout && echo Schlüssel ok
curl -sI https://tfb.ppc.at/impressum/ | head -1; curl -sI https://tfb.ppc.at/datenschutz/ | head -1
curl -sI https://tfb.ppc.at/en/ | head -1
curl -sI https://ca.tfb.ppc.at/ | head -1
```

Der Schlüssel muss dauerhaft unter dieser Adresse erreichbar bleiben, sonst funktioniert das Koppeln in der Tesla-App nicht mehr. Kein Bot-Schutz und keine Ratenbegrenzung, die Tesla aussperren könnte, für diesen Pfad.

## Schritt 5: Antrag auf developer.tesla.com

Voraussetzung: Tesla-Konto des Unternehmens (O-05) mit bestätigter E-Mail und Zwei-Faktor-Anmeldung. Das Formular ist englisch; die Texte zum Einfügen:

| Feld | Eintrag |
|---|---|
| Legal business details | Penguin Power Communication, Ing. Wolfgang Preier (sole proprietorship), Sportplatzgasse 3, 7441 Pilgersdorf, Austria, VAT ID `<ATU…>` |
| Application name | `PPC Fahrtenbuch` (ohne „Tesla“ im Namen; ein vergebener Name wird abgelehnt) |
| Description | Electronic vehicle logbook for the company's own vehicles. Records start and end of every trip and charging session and prepares tax documentation for the Austrian tax authority. Used only by the company and its employees; no third-party users. |
| Purpose of usage | Business fleet logbook (Fahrtenbuch) for 5 company-owned vehicles: trip start/end with location and odometer, charging sessions, charging invoices, vehicle state. Data is stored on our own servers in Austria and used only for tax and accounting purposes. Commands are limited to charging and climate and require confirmation by a logged-in user. |
| Allowed Origin(s) | `https://tfb.ppc.at` |
| Allowed Redirect URI(s) | `https://tfb.ppc.at/api/tesla/callback` |
| Allowed Returned URL(s) | leer lassen |
| Scopes | `openid`, `offline_access`, `vehicle_device_data`, `vehicle_location`, `vehicle_charging_cmds`; `vehicle_cmds` erst ab Stufe 3 ([tesla/scopes.md](../tesla/scopes.md)) |
| Privacy policy / Website (falls gefragt) | `https://tfb.ppc.at/datenschutz/`, `https://tfb.ppc.at/` |

Nach dem Absenden: Client ID und Client Secret aus dem Entwicklerkonto in den Passwortmanager übernehmen, nie in Dateien im Repository oder in E-Mails.

## Schritt 6: Abrechnung (V-07)

Zahlungsmittel hinterlegen und das Abrechnungslimit setzen: 20 USD im Monat, Warnung bei 80 % ([docs/03](../docs/03-tesla-schnittstellen.md)). Erwartet werden etwa 3,70 USD im Monat für 5 Fahrzeuge, abgedeckt durch das Gratis-Kontingent von 10 USD.

## Schritt 7: Für die Region EU registrieren (nach der Freigabe)

Mit einem Partner-Token wird die Domain bei Tesla registriert. Das Client Secret wird nur in der laufenden Shell gehalten, nicht in der History:

```sh
read -r  CLIENT_ID
read -rs CLIENT_SECRET
AUD=https://fleet-api.prd.eu.vn.cloud.tesla.com
TOKEN=$(curl -s https://fleet-auth.prd.vn.cloud.tesla.com/oauth2/v3/token \
  -H 'Content-Type: application/x-www-form-urlencoded' \
  --data-urlencode grant_type=client_credentials \
  --data-urlencode client_id="$CLIENT_ID" \
  --data-urlencode client_secret="$CLIENT_SECRET" \
  --data-urlencode audience="$AUD" \
  --data-urlencode 'scope=openid vehicle_device_data vehicle_location vehicle_charging_cmds' | jq -r .access_token)
curl -s -X POST "$AUD/api/1/partner_accounts" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"domain":"tfb.ppc.at"}'
curl -s "$AUD/api/1/partner_accounts/public_key?domain=tfb.ppc.at" -H "Authorization: Bearer $TOKEN"
unset CLIENT_SECRET TOKEN
```

Die letzte Abfrage muss den eigenen öffentlichen Schlüssel zurückgeben. Tesla empfiehlt, sich in allen Regionen zu registrieren, damit Fahrzeuge außerhalb der Region funktionieren; für Fahrzeuge mit EU-Konto genügt EU. Später ersetzt `fb-fleet` diese Befehle.

## Danach

1. Den virtuellen Schlüssel in jedem Fahrzeug koppeln: `https://tesla.com/_ak/tfb.ppc.at?vin=<VIN>` am Handy öffnen und in der Tesla-App bestätigen (Schritt 6 in [docs/03](../docs/03-tesla-schnittstellen.md#einrichtung-einmalig)). Der Name `tfb.ppc.at` wird dabei angezeigt.
2. Weiter mit Modulwoche 1 ([docs/22](../docs/22-umsetzungsplan.md)); die eigene CA und `tm.tfb.ppc.at` folgen in Modulwoche 3.
