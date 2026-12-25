# 21 Betrieb

**Kurz:** Zwei Debian-13-Server, einer bei Malama (Hauptstandort) und einer im Büro (zweiter Standort mit Replica und Sicherung). Installation nach dem Muster von ppc-sealservice, aber mit eigener Anleitung; monatliche Wiederherstellungs- und vierteljährliche Umschaltprobe. Updates nach Release-Klassen wie in ShopPlan Kap. 36.

## Server

| Punkt | Festlegung |
|---|---|
| System | Debian 13, nur Grundsystem, automatische Sicherheitsupdates |
| Größe | 4 Kerne, 16 GB RAM, 200 GB SSD reichen für 10 Fahrzeuge über 7 Jahre (Rohsignale nur 90 Tage) |
| Hardware-Schlüssel | TPM 2.0 für den Hauptschlüssel |
| Zeit | chrony mit mehreren NTS-Quellen (wichtig für Siegel und Countdown) |
| Standorte | Malama (Hauptstandort) und Büro (zweiter Standort); beide betreibt Wolfgang Preier. Malama IT GmbH ist eine eigene Gesellschaft; AVV zwischen dem Einzelunternehmen und Malama IT GmbH (V-05) |
| Eingang | sedat an beiden Standorten; Web-Client in seda; Telemetrie nach [04](04-architektur.md#telemetrie-und-sedat) |
| Verwaltung | WireGuard mit Rosenpass, SSH nur über VPN, Schlüssel statt Passwort |

## Zwei Standorte

| Teil | Malama | Büro |
|---|---|---|
| sedat, seda, Dienste | aktiv | bereit (gestoppt), gleiche Version |
| PostgreSQL | primär | Streaming-Replica über WireGuard |
| WORM-Ablage | Bucket A | Bucket B (Replikation, Object Lock) |
| Siegeldienst, Transparenz-Log | aktiv | Kopie der Kacheln und Checkpoints |
| Sicherung | pgBackRest-Ziel Büro | pgBackRest-Ziel Malama |
| Proben | prüfen das Büro | prüfen Malama |

Umschalten bei Ausfall von Malama: Replica hochstufen, Dienste starten, DNS auf das Büro (TTL 60 s), Journal gegen das letzte Siegel prüfen. Ziel unter 30 Minuten; die Fahrzeuge puffern rund 40 Minuten. Rückschalten geplant und mit neuer Replica. Probe einmal im Quartal.

## Installation

Schritt-für-Schritt-Anleitung entsteht in der Umsetzung als `docs/installation.md` (eigener Text, Aufbau wie bei ppc-sealservice): Benutzer, Firewall, Zeit, PostgreSQL, sedat, Dienste mit systemd, Tesla-Einrichtung ([03](03-tesla-schnittstellen.md#einrichtung-einmalig)), Abnahme.

Der Start eines Dienstes wird verweigert, wenn ein Geheimnis fehlt oder einen Beispielwert hat (sichere Grundeinstellung, [13](13-cra-produktrecht.md)).

### Hauptschlüssel und Journal

1. Auf dem Server im Arbeitsspeicher erzeugen: `fb-ledger hauptschluessel /dev/shm/hauptschluessel` (überschreibt nie eine vorhandene Datei).
2. **Zwei Sicherungskopien** auf die Sicherheitsschlüssel im Tresor legen und eine davon probeweise zurücklesen. Ohne Hauptschlüssel ist der Inhalt des Journals für immer verloren.
3. An das TPM binden: `systemd-creds encrypt --with-key=tpm2 --name=hauptschluessel /dev/shm/hauptschluessel /etc/fb/hauptschluessel.cred`, danach die Datei in `/dev/shm` löschen.
4. In der Unit: `LoadCredentialEncrypted=hauptschluessel:/etc/fb/hauptschluessel.cred`. `fb-ledger` liest ihn aus `$CREDENTIALS_DIRECTORY`.
5. Datenbank anlegen: `FB_DATABASE_URL="host=/run/postgresql dbname=fahrtenbuch" fb-ledger migrieren`. Verbindungen über das Netz lehnt das Programm ab.

Schritt 3 und 4 sind noch nicht auf echter Hardware geprüft.

### Empfang der Fahrzeugdaten

1. Gruppe und Benutzer: `groupadd --system fb-bus`, `useradd --system --gid fb-bus --no-create-home fb_ingest` (Name wie die Datenbankrolle, damit PostgreSQL ihn am Socket erkennt).
2. `/etc/fb/ingest.env` anlegen, Rechte `0600`, Eigentümer root:

   ```sh
   FB_DATABASE_URL="host=/run/postgresql user=fb_ingest dbname=fahrtenbuch"
   FB_MANDANT=ppc
   FB_INGEST_VINS=<VIN>,<VIN>
   ```

3. [deploy/fleet-telemetry/config.json](../deploy/fleet-telemetry/config.json) nach `/etc/fb/telemetrie/`, dazu Zertifikat und Schlüssel aus `fb-zert` ([25](25-eigene-ca.md)).
4. Die beiden Units aus [deploy/systemd/](../deploy/systemd/) einspielen und starten. `journalctl -u fb-ingest` zeigt „bereit“ mit der Zahl der Fahrzeuge.

Zeilen mit `ALARM` gehören in die Überwachung ([Bedeutung](../crates/fb-ingest/README.md#meldungen)). `fb-ingest` und `fb-ledger` dürfen jederzeit neu gestartet werden; die Fahrzeuge senden Unbestätigtes erneut. Die Units sind mit `systemd-analyze` geprüft, aber noch nicht auf dem Server gelaufen.

### Weboberfläche

1. `useradd --system --user-group --no-create-home fb_api`, `/etc/fb/api.env` mit Rechten `0600`:

   ```sh
   FB_DATABASE_URL="host=/run/postgresql user=fb_api dbname=fahrtenbuch"
   FB_MANDANT=ppc
   FB_API_ORIGIN=https://tfb.ppc.at
   ```

2. [fb-api.service](../deploy/systemd/fb-api.service) einspielen und starten, in sedat den Pfad `/api` freischalten ([Vorlage](../deploy/sedat/tfb.toml)) und dort die Ratenbegrenzung für `/api/anmelden` und `/api/einladung` streng stellen.
3. Den Inhalt von `site/fahrtenbuch/` samt `app/` nach seda kopieren.
4. Erster Zugang: `fb-api einladen "<Name>"` mit denselben Einstellungen als Benutzer `fb_api`.

Ausprobieren ohne Server: [deploy/probe.sh](../deploy/probe.sh).

## Sicherung

| Was | Wie | Wohin | Takt |
|---|---|---|---|
| PostgreSQL | pgBackRest mit WAL-Archiv, verschlüsselt | Malama-S3 und NAS im Büro | laufend, Vollsicherung wöchentlich |
| WORM-Ablage | Replikation in zweiten Bucket mit Object Lock | zweiter Standort | täglich |
| Konfiguration, öffentliche Schlüssel | Git (privates Repository, ohne Geheimnisse) | GitHub | bei Änderung |
| Hauptschlüssel | zwei Sicherheitsschlüssel im Tresor | offline | bei Wechsel |

Wiederherstellungsprobe monatlich auf einer leeren VM: Ziel unter 4 Stunden, Datenverlust höchstens 5 Minuten. Nach einem Software-Rückfall wird nie eine ältere Datenbanksicherung eingespielt (Regel aus ShopPlan Kap. 36).

## Updates

| Klasse | Beispiel | Takt | Pflichttests |
|---|---|---|---|
| K1 sicherheitskritisch | Lücke in Anmeldung, Go-Sicherheitsupdate für Tesla-Programme | sofort | Einheit, Sicherheit, Wiedergabe |
| K2 betriebsverhindernd | Fahrten werden nicht erkannt | sofort | Einheit, Wiedergabe |
| K3 Fehler | falsche Summe im Export | wöchentlich | Einheit, Export |
| K4 Funktion | neue Integration | monatlich | alle Ebenen |

Releases sind signiert; jede Version hat SBOM und Changelog. Rückfall auf die Vorversion ist jederzeit möglich, solange keine Formatversion erhöht wurde.

## Schlüsselwechsel

| Schlüssel | Anlass | Ablauf |
|---|---|---|
| Tesla-App-Schlüssel | Verdacht, Personalwechsel | neuen Schlüssel erzeugen, veröffentlichen, in jedem Fahrzeug neu koppeln, alten im Fahrzeug entfernen |
| Tesla-Token | Verdacht | Zugriff in der Tesla-App widerrufen, neu verbinden |
| Siegel-Schlüssel | jährlich | neuer Schlüssel, Übergangssiegel mit beiden, Veröffentlichung |
| TLS | automatisch | ACME bzw. eigene CA mit neuer Telemetrie-Konfiguration |

## Notfall

1. **Not-Aus:** alle Befehle sperren, Sitzungen beenden (Verwaltung Stufe 4).
2. **Eindämmen:** betroffenen Schlüssel oder Token widerrufen (siehe oben).
3. **Bewerten:** sind Standortdaten oder Belege abgeflossen?
4. **Melden:** Datenpanne an die Datenschutzbehörde binnen 72 Stunden (Art. 33 DSGVO); Betroffene informieren, wenn hohes Risiko (Art. 34); bei Betriebsart C zusätzlich CRA-Meldung über ENISA ([13](13-cra-produktrecht.md)).
5. **Wiederherstellen:** aus Sicherung; Journal gegen Siegel und Transparenz-Log prüfen.
6. **Nachbereiten:** Bericht, Maßnahmen, Changelog.

## Eigene CA im Büro

Der CA-Rechner steht ohne Netzwerk verschlossen im Büro; der Ersatz-Hardware-Schlüssel liegt im Safe. Einmal im Jahr werden die Serverzertifikate beider Standorte erneuert ([25](25-eigene-ca.md#abläufe)); `fb-zert pruefen` warnt rechtzeitig. Die seda-Site `ca.tfb.ppc.at` wird wie alle statischen Sites mitgesichert.
