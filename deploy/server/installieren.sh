#!/bin/sh
# Installiert oder aktualisiert das Fahrtenbuch auf einem Debian-Server
# (docs/installation.md). Als root im entpackten Stand aufrufen:
#
#   deploy/server/installieren.sh probe   mit Testfahrzeug „Hedwig“, eigene Datenbank
#   deploy/server/installieren.sh echt    echter Betrieb, noch ohne Fahrzeugdaten
#
# Ändert nur, was zum Fahrtenbuch gehört: Benutzer und Dienste mit „fb“,
# /etc/fb, /opt/tfb und die eigene Datenbank. Andere Datenbanken, seda und
# sedat bleiben, wie sie sind. Wiederholen ist erlaubt.
set -eu
cd "$(dirname "$0")/../.."
umask 022

halt() { echo "ABBRUCH: $*" >&2; exit 1; }
art="${1:-}"
case "$art" in
    probe) db=fahrtenbuch_probe; mandant=probe ;;
    echt) db=fahrtenbuch; mandant=ppc ;;
    *) echo "Aufruf: $0 probe|echt" >&2; exit 2 ;;
esac
adresse="${FB_ADRESSE:-https://tfb.ppc.at}"
lauschen=127.0.0.1:8040

# ---- Prüfen, bevor etwas geändert wird ----

[ "$(id -u)" = 0 ] || halt "bitte als root starten"
for p in systemctl systemd-creds psql runuser curl ss; do
    command -v "$p" >/dev/null || halt "Programm fehlt: $p"
done
bin=bin # im Paket (deploy/server/paket.sh), sonst selbst gebaut
[ -d "$bin" ] || bin=target/release
for p in fb-ledger fb-ingest fb-api fb-fleet tesla-sim; do
    [ -x "$bin/$p" ] || halt "$bin/$p fehlt, zuerst bauen (docs/installation.md, „Selbst bauen“)"
done
soll="$(cat VERSION)"
[ "$("$bin/fb-api" --version)" = "fb-api $soll" ] || halt "$bin/fb-api ist nicht Version $soll, neu bauen"
belegt() { ss -Hltn "sport = :$1" | grep -q .; }
if ! systemctl is-active -q fb-api && belegt 8040; then halt "Port 8040 ist von einem anderen Programm belegt"; fi
if [ "$art" = probe ] && ! systemctl is-active -q fb-hedwig && belegt 8600; then
    halt "Port 8600 ist von einem anderen Programm belegt"
fi

als_pg() { (cd / && runuser -u postgres -- "$@"); }
port="$(als_pg psql -XtAc 'SHOW port')" || halt "PostgreSQL ist über den lokalen Socket nicht erreichbar"
sockel="$(als_pg psql -XtAc 'SHOW unix_socket_directories' | cut -d, -f1 | tr -d ' ')"
verbindung() { echo "host=$sockel port=$port user=$1 dbname=$db"; }

# ---- Benutzer ----

getent group fb-bus >/dev/null || groupadd --system fb-bus
getent passwd fb_api >/dev/null || useradd --system --user-group --no-create-home --shell /usr/sbin/nologin fb_api
getent passwd fb_ingest >/dev/null || useradd --system --gid fb-bus --no-create-home --shell /usr/sbin/nologin fb_ingest
getent passwd fb_fleet >/dev/null || useradd --system --user-group --no-create-home --shell /usr/sbin/nologin fb_fleet
install -d -m 0700 -o root -g root /etc/fb

# ---- Datenbank ----

if [ "$(als_pg psql -XtAc "SELECT count(*) FROM pg_database WHERE datname = '$db'")" = 1 ]; then
    # Vor jeder Aktualisierung eine Sicherung.
    install -d -m 0700 -o postgres -g postgres /var/backups/fahrtenbuch
    sicherung="/var/backups/fahrtenbuch/$db-$(date +%Y%m%d-%H%M%S).dump"
    als_pg pg_dump -Fc -f "$sicherung" "$db"
    echo "Datenbank gesichert: $sicherung"
else
    als_pg createdb -T template0 -E UTF8 "$db"
fi
install -m 0755 "$bin/fb-ledger" /usr/local/bin/fb-ledger
als_pg env FB_DATABASE_URL="$(verbindung postgres)" /usr/local/bin/fb-ledger migrieren
# Andere Anwendungen im selben PostgreSQL kommen nicht in diese Datenbank.
als_pg psql -Xq -v ON_ERROR_STOP=1 -d "$db" -c "
    REVOKE ALL ON DATABASE $db FROM PUBLIC;
    GRANT CONNECT ON DATABASE $db TO fb_api, fb_ingest, fb_fleet, fb_ledger, fb_core, fb_verify"
for u in fb_api fb_ingest fb_fleet; do
    (cd / && runuser -u "$u" -- psql -XtAc 'SELECT 1' "$(verbindung "$u")" >/dev/null) ||
        halt "PostgreSQL lässt $u nicht über den Socket herein. In pg_hba.conf fehlt vor den anderen local-Zeilen: local $db $u peer"
done

# ---- Hauptschlüssel ----

if [ ! -f /etc/fb/hauptschluessel.cred ]; then
    [ ! -e /root/fahrtenbuch-hauptschluessel ] || halt "/root/fahrtenbuch-hauptschluessel gibt es schon, bitte erst klären"
    (umask 077 && /usr/local/bin/fb-ledger hauptschluessel /root/fahrtenbuch-hauptschluessel >/dev/null)
    chmod 600 /root/fahrtenbuch-hauptschluessel
    systemd-creds encrypt --with-key=auto --name=hauptschluessel \
        /root/fahrtenbuch-hauptschluessel /etc/fb/hauptschluessel.cred
    chmod 600 /etc/fb/hauptschluessel.cred
fi

# ---- Dienste ----

vin="$(sed -n 's/.*"vin": *"\([A-Z0-9]*\)".*/\1/p' crates/tesla-sim/szenarien/hedwig.json | head -1)"
umask 077
cat >/etc/fb/api.env <<X
FB_DATABASE_URL="$(verbindung fb_api)"
FB_MANDANT=$mandant
FB_API_ORIGIN=$adresse
FB_API_LISTEN=$lauschen
X
if [ "$art" = probe ]; then
    cat >/etc/fb/ingest.env <<X
FB_DATABASE_URL="$(verbindung fb_ingest)"
FB_MANDANT=$mandant
FB_INGEST_VINS=$vin
X
fi

# Tesla-Konto: im Probebetrieb der Simulator, sonst die App aus tesla-app.sh.
tesla=
if [ "$art" = probe ]; then
    tesla=tesla-sim-client
    printf 'tesla-sim-geheimnis' |
        systemd-creds encrypt --with-key=auto --name=tesla-geheimnis - /etc/fb/tesla-geheimnis.cred
    echo "FB_TESLA_ANMELDUNG=http://127.0.0.1:8600" >>/etc/fb/api.env
    # Bis 0.16.0 hat sich „Hedwig“ den Kilometerstand nicht gemerkt: vom laufenden Dienst holen.
    km="$(curl -s -m 5 http://127.0.0.1:8600/sim/zustand | sed -n 's/.*"km_stand_m": *\([0-9]*\).*/\1/p')" || km=
    {
        echo "TESLA_SIM_RUECKSPRUNG=$adresse/api/tesla/callback"
        echo "TESLA_SIM_KM_MINDESTENS=${km:-0}"
    } >/etc/fb/hedwig.env
elif [ -f /etc/fb/tesla-app ] && [ -f /etc/fb/tesla-app.cred ]; then
    tesla="$(cat /etc/fb/tesla-app)"
    cp /etc/fb/tesla-app.cred /etc/fb/tesla-geheimnis.cred
fi
if [ -n "$tesla" ]; then
    echo "FB_TESLA_CLIENT_ID=$tesla" >>/etc/fb/api.env
    cat >/etc/fb/fleet.env <<X
FB_DATABASE_URL="$(verbindung fb_fleet)"
FB_MANDANT=$mandant
FB_API_ORIGIN=$adresse
FB_TESLA_CLIENT_ID=$tesla
X
    if [ "$art" = probe ]; then
        cat >>/etc/fb/fleet.env <<X
FB_FLEET_VINS=$vin
FB_FLEET_API=http://127.0.0.1:8600
FB_FLEET_TOKEN=http://127.0.0.1:8600
FB_FLEET_AUDIENCE=https://fleet-api.prd.eu.vn.cloud.tesla.com
X
    else
        # Fahrgestellnummern der eigenen Fahrzeuge, mit Komma getrennt.
        echo "FB_FLEET_VINS=$(cat /etc/fb/fahrzeuge 2>/dev/null || true)" >>/etc/fb/fleet.env
    fi
fi
umask 022

for p in fb-ingest fb-api fb-fleet tesla-sim; do install -m 0755 "$bin/$p" "/usr/local/bin/$p"; done
install -m 0755 deploy/server/fb-einladen /usr/local/sbin/fb-einladen
install -m 0644 deploy/systemd/fb-api.service deploy/systemd/fb-ingest.service \
    deploy/systemd/fb-fleet.service deploy/systemd/fb-hedwig.service /etc/systemd/system/
systemctl daemon-reload
if [ "$art" = probe ]; then
    systemctl enable -q fb-ingest fb-hedwig
    systemctl restart fb-ingest fb-hedwig
else
    # Das Testfahrzeug darf nie in das echte Fahrtenbuch schreiben.
    systemctl disable -q --now fb-hedwig fb-ingest
    rm -f /etc/fb/ingest.env
fi
systemctl enable -q fb-api
systemctl restart fb-api
if [ -n "$tesla" ]; then
    systemctl enable -q fb-fleet
    systemctl restart fb-fleet
else
    systemctl disable -q --now fb-fleet
    rm -f /etc/fb/fleet.env /etc/fb/tesla-geheimnis.cred
fi

# ---- Oberfläche für seda ----

install -d /opt/tfb/site
cp -R site/fahrtenbuch/. /opt/tfb/site/

# ---- Prüfen ----

ok=
for _ in 1 2 3 4 5 6 7 8 9 10; do
    [ "$(curl -s -o /dev/null -w '%{http_code}' "http://$lauschen/api/ich")" = 401 ] && ok=1 && break
    sleep 1
done
[ -n "$ok" ] || halt "fb-api antwortet nicht, siehe: journalctl -u fb-api -n 50"

echo
echo "Fahrtenbuch $soll läuft ($art). Es fehlt noch:"
if [ -f /root/fahrtenbuch-hauptschluessel ]; then
    echo "  * /root/fahrtenbuch-hauptschluessel zweimal sicher verwahren und dann hier löschen."
    echo "    Ohne diesen Schlüssel ist nach einem Serverausfall alles unlesbar."
fi
if grep -rqs 'AUSFUELLEN[^<]*\[' /opt/tfb/site; then
    echo "  * Im Impressum stehen noch Platzhalter (texte/angaben.json, deploy/README.md Schritt 1)."
fi
echo "  * Mit seda und sedat verbinden: sh deploy/server/verbinden.sh"
echo "  * Ersten Zugang anlegen: fb-einladen \"Vorname Nachname\""

if [ -t 0 ] && command -v seda >/dev/null && command -v sedat >/dev/null; then
    echo
    printf 'Jetzt mit seda und sedat verbinden? Jede Änderung wird vorher angezeigt. [j/N] '
    read -r a || a=n
    if [ "$a" = j ] || [ "$a" = J ]; then exec sh deploy/server/verbinden.sh; fi
fi
