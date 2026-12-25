#!/bin/sh
# Alles zum Ausprobieren auf einem Rechner: Datenbank, Mock-Fahrzeug „Hedwig“,
# Empfangsdienst und Weboberfläche. Nur Linux (unter Windows in WSL) und nie
# für echte Daten. Braucht Rust und PostgreSQL (Paket postgresql).
#
#   deploy/probe.sh            starten, Beenden mit Strg+C
#   deploy/probe.sh loeschen   alle Probedaten löschen
set -eu
cd "$(dirname "$0")/.."
ort="${FB_PROBE:-$HOME/.fahrtenbuch-probe}"

if [ "${1:-}" = loeschen ]; then
    # Nur, was dieses Skript angelegt hat.
    if [ ! -f "$ort/fahrtenbuch-probe" ]; then echo "Keine Probedaten in $ort" >&2; exit 1; fi
    rm -r "$ort"
    echo "Probedaten gelöscht: $ort"
    exit 0
fi
if [ "$(id -u)" = 0 ]; then echo "Bitte nicht als root starten." >&2; exit 1; fi

pg="$(ls -d /usr/lib/postgresql/*/bin 2>/dev/null | sort -V | tail -1)"
[ -n "$pg" ] || pg="$(pg_config --bindir)"

cargo build --release -p fb-ledger -p fb-ingest -p fb-api -p fb-fleet -p tesla-sim
bin="${CARGO_TARGET_DIR:-target}/release"

mkdir -p "$ort"
chmod 700 "$ort"
touch "$ort/fahrtenbuch-probe"
[ -d "$ort/db" ] || "$pg/initdb" -D "$ort/db" -U postgres -A trust >"$ort/db.log"
kinder=""
beenden() {
    trap - INT TERM EXIT
    # shellcheck disable=SC2086
    [ -z "$kinder" ] || kill $kinder 2>/dev/null || true
    "$pg/pg_ctl" -D "$ort/db" -m fast stop >/dev/null || true
}
trap beenden INT TERM EXIT
"$pg/pg_ctl" -D "$ort/db" -o "-c listen_addresses='' -k $ort" -l "$ort/db.log" -w start >/dev/null
"$pg/psql" -h "$ort" -U postgres -tAc "SELECT 1 FROM pg_database WHERE datname='fahrtenbuch'" | grep -q 1 ||
    "$pg/createdb" -h "$ort" -U postgres fahrtenbuch

[ -f "$ort/hauptschluessel" ] || "$bin/fb-ledger" hauptschluessel "$ort/hauptschluessel" >/dev/null
export FB_HAUPTSCHLUESSEL="$ort/hauptschluessel" FB_MANDANT=probe
adresse() { echo "host=$ort user=$1 dbname=fahrtenbuch"; }
FB_DATABASE_URL="$(adresse postgres)" "$bin/fb-ledger" migrieren

vin="$(sed -n 's/.*"vin": *"\([A-Z0-9]*\)".*/\1/p' crates/tesla-sim/szenarien/hedwig.json | head -1)"
FB_DATABASE_URL="$(adresse fb_ingest)" FB_INGEST_SOCKET="$ort/bus.sock" FB_INGEST_VINS="$vin" \
    "$bin/fb-ingest" & kinder="$kinder $!"
export TESLA_SIM_RUECKSPRUNG=http://localhost:8040/api/tesla/callback
"$bin/tesla-sim" mock HEDWIG 127.0.0.1:8600 "$ort/bus.sock" >"$ort/hedwig.log" & kinder="$kinder $!"

export FB_API_ORIGIN=http://localhost:8040 FB_API_SITE=site/fahrtenbuch
export FB_TESLA_CLIENT_ID=tesla-sim-client FB_TESLA_ANMELDUNG=http://127.0.0.1:8600
printf 'tesla-sim-geheimnis' >"$ort/tesla-geheimnis"
FB_DATABASE_URL="$(adresse fb_fleet)" FB_FLEET_GEHEIMNIS="$ort/tesla-geheimnis" FB_FLEET_VINS="$vin" \
    FB_FLEET_API=http://127.0.0.1:8600 FB_FLEET_TOKEN=http://127.0.0.1:8600 \
    FB_FLEET_AUDIENCE=https://fleet-api.prd.eu.vn.cloud.tesla.com "$bin/fb-fleet" & kinder="$kinder $!"
FB_DATABASE_URL="$(adresse fb_api)"; export FB_DATABASE_URL
if [ ! -f "$ort/eingeladen" ]; then
    "$bin/fb-api" einladen "${FB_PROBE_NAME:-$(id -un)}"
    touch "$ort/eingeladen"
fi
"$bin/fb-api" & kinder="$kinder $!"
echo "Hedwig fahren lassen: http://127.0.0.1:8600"
wait
