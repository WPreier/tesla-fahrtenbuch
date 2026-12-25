#!/bin/sh
# Hinterlegt die Zugangsdaten der Tesla-App (Client ID und Client Secret von
# developer.tesla.com) für den echten Betrieb. Als root:
#   sh deploy/server/tesla-app.sh
# Das Secret wird nur verschlüsselt gespeichert und nicht angezeigt.
set -eu
umask 077
[ "$(id -u)" = 0 ] || { echo "Bitte als root starten." >&2; exit 1; }
[ -d /etc/fb ] || { echo "Zuerst deploy/server/installieren.sh ausführen." >&2; exit 1; }
printf 'Client ID: '
read -r id
case "$id" in
    '' | *[!A-Za-z0-9-]*) echo "Das ist keine Client ID." >&2; exit 1 ;;
esac
printf 'Client Secret (wird nicht angezeigt): '
[ ! -t 0 ] || { trap 'stty echo' EXIT; stty -echo; }
read -r geheimnis
echo
[ -n "$geheimnis" ] || { echo "Kein Client Secret eingegeben." >&2; exit 1; }
printf '%s' "$geheimnis" | systemd-creds encrypt --with-key=auto --name=tesla-geheimnis - /etc/fb/tesla-app.cred
printf '%s\n' "$id" >/etc/fb/tesla-app
echo "Gespeichert. Jetzt noch einmal: sh deploy/server/installieren.sh echt"
