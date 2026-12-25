# Installation auf dem Server

**Kurz:** Paket hochladen, ein Skript als root starten, Einladung öffnen. Dauert etwa 15 Minuten. Danach läuft das Fahrtenbuch unter `https://tfb.ppc.at/app/`, zuerst als **Probebetrieb** mit dem Testfahrzeug „Hedwig“ in einer eigenen Datenbank. Echte Fahrzeugdaten gibt es erst nach der Freigabe durch Tesla.

Voraussetzungen: Debian 13 auf x86_64, PostgreSQL ab 16 mit Zugang über den lokalen Socket, seda und sedat, ein gültiges Zertifikat für `tfb.ppc.at` in sedat. Rust braucht der Server nicht.

> Erprobt ist der Ablauf mit den echten Programmen seda 0.2.12, sedat 0.3.4 und PostgreSQL 16 in einer Testumgebung ohne systemd. Auf Debian 13 mit systemd lief er noch nicht.

## Schritt 1: Paket auspacken und installieren

Das Paket `fahrtenbuch-<Version>-linux-x86_64.tar.gz` samt `.sha256` auf den Server kopieren, dann dort:

```sh
sha256sum -c fahrtenbuch-*-linux-x86_64.tar.gz.sha256
tar -xzf fahrtenbuch-*-linux-x86_64.tar.gz
cd fahrtenbuch-*/
sudo sh deploy/server/installieren.sh probe
```

Das [Skript](../deploy/server/installieren.sh) prüft zuerst alles und ändert dann nur, was zum Fahrtenbuch gehört:

| Was | Wo |
|---|---|
| Programme | `/usr/local/bin/fb-api`, `fb-ingest`, `fb-ledger`, `fb-fleet`, `tesla-sim`, `/usr/local/sbin/fb-einladen` |
| Dienste | `fb-api` (127.0.0.1:8040), `fb-ingest` (Unix-Socket), `fb-fleet` (Tesla-Konto, nimmt nichts an), im Probebetrieb `fb-hedwig` (127.0.0.1:8600) |
| Benutzer | `fb_api`, `fb_ingest`, `fb_fleet`, Gruppe `fb-bus` |
| Datenbank | `fahrtenbuch_probe` oder `fahrtenbuch` mit eigenen Rollen; andere Datenbanken bleiben unberührt |
| Einstellungen | `/etc/fb/`, nur für root lesbar |
| Oberfläche | `/opt/tfb/site` |

## Schritt 2: Mit seda und sedat verbinden

Am Ende fragt das Skript, ob es verbinden soll (später: `sudo sh deploy/server/verbinden.sh`). Es zeigt jede Änderung an und wartet auf „j“:

- **seda** bekommt die Site `tfb` auf 127.0.0.1:8007 und startet neu; andere Seiten sind dabei ein, zwei Sekunden weg.
- **sedat** lädt neu, ohne Unterbrechung. Unter `tfb.ppc.at` geht `/` an seda und `/api` an `fb-api`. Bestehende Wege unter `tfb.ppc.at` werden ersetzt, andere Namen nicht angefasst.

Von beiden Dateien bleibt eine Kopie mit der Endung `.vor-fahrtenbuch-<Zeit>`. Antwortet das Fahrtenbuch danach nicht, spielt das Skript den alten Stand selbst zurück. Zum Übernehmen von Hand: [seda](../deploy/seda/tfb.toml), [sedat](../deploy/sedat/tfb.toml).

## Schritt 3: Schlüssel sichern

`/root/fahrtenbuch-hauptschluessel` entschlüsselt alle Daten. Zweimal getrennt verwahren (Passwortmanager und Safe), dann am Server löschen. Der Dienst braucht die Datei nicht, er verwendet die an diesen Server gebundene Fassung in `/etc/fb`. Ohne Kopie sind die Daten nach einem Serverausfall verloren.

## Schritt 4: Anmelden

```sh
sudo fb-einladen "Vorname Nachname"          # Verwaltung
sudo fb-einladen "Vorname Nachname" fahrer   # Fahrer
sudo fb-einladen --offen                     # offene Einladungen zeigen
sudo fb-einladen --zurueckziehen "Vorname Nachname"
```

Die Anführungszeichen gehören dazu. Zurückziehen geht auch mit dem Link statt des Namens, etwa wenn er in falsche Hände geraten ist; wer noch keinen Passkey hatte, ist danach gesperrt. Ganz weg bekommt man die Person in der App: Verwaltung, bei der gesperrten Person „Löschen“, ein zweites Mal klicken und mit dem Passkey bestätigen ([Kapitel 09](09-anmeldung-zugriffsschutz.md#personen-sperren-und-löschen)).

Den Link am eigenen Handy oder PC öffnen und einen Passkey anlegen. Er gilt 24 Stunden und nur einmal, also nicht weitergeben. In der Verwaltung dann das Fahrzeug eintragen; die Fahrgestellnummer von „Hedwig“ steht in `sudo cat /etc/fb/ingest.env`.

## „Hedwig“ fahren lassen

Die Bedienseite ist absichtlich nicht über das Internet erreichbar, nur über SSH:

```sh
ssh -L 8600:127.0.0.1:8600 <Benutzer>@<Server>
```

Solange die Verbindung offen ist, am eigenen Rechner `http://127.0.0.1:8600` öffnen und eine Fahrt starten, dann „Hier parken“. Etwa fünf Minuten nach dem Abstellen steht sie in der App unter „Alle Fahrten“; so lange wartet die Fahrterkennung, ob es nur ein kurzer Halt war.

Mit offener Verbindung lässt sich unter „Verwaltung“ auch „Mit Tesla verbinden“ ausprobieren: Der Simulator stimmt ohne Nachfrage zu.

## Echtes Tesla-Konto verbinden

Erst nach der Freigabe durch Tesla ([deploy/README.md](../deploy/README.md)) und nur im echten Betrieb:

1. Fahrgestellnummern der eigenen Fahrzeuge, mit Komma getrennt, in `/etc/fb/fahrzeuge` schreiben. Nur ihre Ladungen werden gebucht.
2. `sudo sh deploy/server/tesla-app.sh` fragt Client ID und Client Secret ab und speichert sie verschlüsselt.
3. `sudo sh deploy/server/installieren.sh echt` noch einmal starten.
4. In der Oberfläche unter „Verwaltung“ auf „Mit Tesla verbinden“ klicken.

## Aktualisieren, Umschalten, Entfernen

- **Aktualisieren:** neues Paket auspacken, dasselbe Skript mit derselben Betriebsart starten. Vorher sichert es die Datenbank nach `/var/backups/fahrtenbuch`. Danach `verbinden.sh`, damit seda die neue Oberfläche lädt.
- **Zurück auf die alte Fassung**, falls nach dem Aktualisieren etwas nicht stimmt: Block unten. Einträge seit der Aktualisierung fehlen dann im alten Stand, bleiben aber in der umbenannten Datenbank erhalten.
- **Auf echten Betrieb umschalten:** `installieren.sh echt`. Das Fahrtenbuch beginnt leer in der Datenbank `fahrtenbuch`, „Hedwig“ wird abgeschaltet; Zugänge neu einladen. Vorher Impressum und Datenschutzerklärung ausfüllen ([deploy/README.md, Schritt 1](../deploy/README.md#schritt-1-platzhalter-ausfüllen-10-minuten)). Fahrten lassen sich ab dann nachtragen; automatisch kommen sie erst mit dem Tesla-Zugang.
- **Anhalten:** `sudo systemctl disable --now fb-api fb-ingest fb-fleet fb-hedwig`.
- **Probedaten entfernen:** nach dem Anhalten `sudo -u postgres dropdb fahrtenbuch_probe`. Nie die Datenbank `fahrtenbuch` löschen: sie ist aufbewahrungspflichtig ([Kapitel 12](12-finanzamt-steuer.md)).

### Zurück auf die alte Fassung

Im Ordner des **alten** Pakets, hier für den Probebetrieb. Die erste Zeile zeigt die Sicherungen; einzusetzen ist die vom Zeitpunkt der Aktualisierung.

```sh
sudo ls -l /var/backups/fahrtenbuch
sudo systemctl disable --now fb-api fb-ingest fb-fleet fb-hedwig
sudo -u postgres psql -c 'ALTER DATABASE fahrtenbuch_probe RENAME TO fahrtenbuch_probe_neu'
sudo -u postgres createdb -T template0 -E UTF8 fahrtenbuch_probe
sudo -u postgres pg_restore --exit-on-error -d fahrtenbuch_probe /var/backups/fahrtenbuch/fahrtenbuch_probe-<Zeit>.dump
sudo sh deploy/server/installieren.sh probe
```

Danach neu anmelden, der Passkey bleibt derselbe. Erprobt am 25. Dezember 2026 von 0.12.0 auf 0.16.1 und zurück, auf Debian 13 mit PostgreSQL 17.

Regelmäßige Sicherung und Überwachung: [Kapitel 21](21-betrieb.md).

## Wenn etwas nicht klappt

| Meldung | Abhilfe |
|---|---|
| „PostgreSQL lässt … nicht über den Socket herein“ | die angezeigte Zeile in `pg_hba.conf` vor die anderen `local`-Zeilen setzen, `systemctl reload postgresql` |
| „Port 8040 ist … belegt“ | `ss -ltnp 'sport = :8040'` zeigt das andere Programm |
| „fb-api antwortet nicht“ | `journalctl -u fb-api -n 50` |
| 503 im Browser | seda läuft nicht oder die Site `tfb` fehlt: `verbinden.sh` |

## Selbst bauen

Mit Rust ab 1.92 im Git-Stand: `deploy/server/paket.sh` baut und packt alles nach `target/`. Ohne Paket geht `cargo build --release --locked -p fb-ledger -p fb-ingest -p fb-api -p fb-fleet -p tesla-sim`, danach dieselben Schritte im Quellordner.
