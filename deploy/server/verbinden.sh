#!/bin/sh
# Hängt das Fahrtenbuch an die vorhandenen seda- und sedat-Installationen
# (docs/installation.md, Schritt 2). Als root:
#
#   sh deploy/server/verbinden.sh
#
# Zeigt jede Änderung zuerst an und fragt nach. Vorher entsteht eine Kopie der
# Datei daneben; klappt etwas nicht, wird sie wieder eingespielt. In sedat wird
# nur der Eintrag zu tfb.ppc.at angefasst, in seda nur die Site tfb ergänzt.
set -eu
cd "$(dirname "$0")/../.."
umask 077

halt() { echo "ABBRUCH: $*" >&2; exit 1; }
frage() { printf '%s [j/N] ' "$1"; read -r a || a=n; [ "$a" = j ] || [ "$a" = J ]; }
status() { curl -s -o /dev/null -w '%{http_code}' --noproxy '*' --max-time 5 "$@" || true; }

name=tfb.ppc.at
seda_toml="${SEDA_TOML:-/etc/seda/seda.toml}"
sedat_toml="${SEDAT_TOML:-/etc/sedat/sedat.toml}"
[ "$(id -u)" = 0 ] || halt "bitte als root starten"
for p in systemctl curl awk diff seda sedat; do
    command -v "$p" >/dev/null || halt "Programm fehlt: $p"
done
[ -f "$seda_toml" ] || halt "$seda_toml fehlt"
[ -f "$sedat_toml" ] || halt "$sedat_toml fehlt"
[ -f /opt/tfb/site/app/index.html ] || halt "zuerst deploy/server/installieren.sh ausführen"
[ "$(status http://127.0.0.1:8040/api/ich)" = 401 ] || halt "fb-api läuft nicht"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
zeit="$(date +%Y%m%d-%H%M%S)"

# pruefen <programm> <datei>: prüft eine Kopie mit eigenem state_dir, damit der
# laufende Dienst nichts davon bemerkt.
pruefen() {
    mkdir -p "$tmp/state"
    sed "s|^[[:space:]]*state_dir[[:space:]]*=.*|state_dir = \"$tmp/state\"|" "$2" >"$tmp/pruefen.toml"
    grep -q "^state_dir = \"$tmp/state\"" "$tmp/pruefen.toml" || halt "$2 nennt kein state_dir, bitte von Hand übernehmen"
    "$1" --config "$tmp/pruefen.toml" --validate
}

# uebernehmen <datei> <neu>: Rechte und Eigentümer der Datei bleiben.
uebernehmen() {
    cp -p "$1" "$1.vor-fahrtenbuch-$zeit"
    cat "$2" >"$1"
}

# ---- seda: eine Site dazu, braucht einen Neustart ----

if grep -Eq '^[[:space:]]*\[sites\.tfb\]' "$seda_toml"; then
    echo "seda: Die Site tfb gibt es schon."
    # Neue Dateien der Oberfläche übernimmt seda beim Neuladen.
    systemctl reload seda
else
    cp "$seda_toml" "$tmp/seda.toml"
    { echo; awk '/^# Später/ { exit } /^\[sites\.tfb\]/ { an = 1 } an && NF' deploy/seda/tfb.toml; } >>"$tmp/seda.toml"
    pruefen seda "$tmp/seda.toml" || halt "seda lehnt die Ergänzung ab, nichts geändert"
    echo; diff -u "$seda_toml" "$tmp/seda.toml" || true; echo
    frage "seda so ändern und neu starten? Die anderen Seiten sind dabei ein, zwei Sekunden weg." ||
        halt "nichts geändert"
    uebernehmen "$seda_toml" "$tmp/seda.toml"
    systemctl restart seda || true
    sleep 2
    if ! systemctl is-active -q seda || [ "$(status http://127.0.0.1:8007/app/)" != 200 ]; then
        cat "$seda_toml.vor-fahrtenbuch-$zeit" >"$seda_toml"
        systemctl restart seda
        halt "seda liefert die Seite nicht, alter Stand läuft wieder. Siehe: journalctl -u seda -n 50"
    fi
    echo "seda: erledigt."
fi

# ---- sedat: Wege unter tfb.ppc.at, ohne Neustart ----

awk '/^# Später/ { exit } /^\[\[routes\.hosts\.paths\]\]/ { an = 1 }
    an && /^$/ { leer = leer "\n"; next }
    an { printf "%s%s\n", leer, $0; leer = "" }' deploy/sedat/tfb.toml >"$tmp/wege"
anzahl="$(grep -Ec "^[[:space:]]*host[[:space:]]*=[[:space:]]*\"$name\"" "$sedat_toml" || true)"
case "$anzahl" in
0)
    cp "$sedat_toml" "$tmp/sedat.toml"
    { printf '\n[[routes.hosts]]\nhost = "%s"\n\n' "$name"; cat "$tmp/wege"; } >>"$tmp/sedat.toml"
    ;;
1)
    # Im Block von tfb.ppc.at bleiben die Angaben zum Namen, seine Wege werden ersetzt.
    awk -v name="$name" -v wege="$tmp/wege" '
        function ausgeben(   i, z, n, letzte) {
            if (!im) return
            if (!treffer) { for (i = 1; i <= zahl; i++) print block[i]; }
            else {
                n = pfad ? pfad - 1 : zahl
                for (i = 1; i <= n; i++) print block[i]
                if (!pfad) print ""
                while ((getline z < wege) > 0) print z
                # Leerzeilen und Kommentare am Ende gehören zum nächsten Abschnitt.
                letzte = zahl
                while (letzte > n && block[letzte] ~ /^[ \t]*(#.*)?$/) letzte--
                for (i = letzte + 1; i <= zahl; i++) print block[i]
            }
            im = 0
        }
        /^[ \t]*\[\[?[A-Za-z0-9_.-]+\]\]?[ \t]*(#.*)?$/ {
            if ($0 ~ /^[ \t]*\[\[routes\.hosts\]\]/) { ausgeben(); im = 1; treffer = 0; zahl = 0; pfad = 0 }
            else if ($0 ~ /^[ \t]*\[\[?routes\.hosts\./) { if (im && !pfad) pfad = zahl + 1 }
            else ausgeben()
        }
        im {
            block[++zahl] = $0
            if (!pfad && $0 ~ /^[ \t]*host[ \t]*=/ && index($0, "\"" name "\"")) treffer = 1
            next
        }
        { print }
        END { ausgeben() }
    ' "$sedat_toml" >"$tmp/sedat.toml"
    ;;
*) halt "$name kommt in $sedat_toml mehrfach vor, bitte von Hand übernehmen: deploy/sedat/tfb.toml" ;;
esac

if cmp -s "$sedat_toml" "$tmp/sedat.toml"; then
    echo "sedat: Die Wege stimmen schon."
else
    pruefen sedat "$tmp/sedat.toml" || halt "sedat lehnt die Änderung ab, nichts geändert"
    echo; diff -u "$sedat_toml" "$tmp/sedat.toml" || true; echo
    frage "sedat so ändern und neu laden? Die anderen Seiten laufen weiter." || halt "sedat nicht geändert"
    uebernehmen "$sedat_toml" "$tmp/sedat.toml"
    systemctl kill -s HUP --kill-whom=main sedat
    sleep 3
    antwort="$(status -k --resolve "$name:443:127.0.0.1" "https://$name/api/ich")"
    if [ "$antwort" != 401 ] &&
        frage "Neu laden hat nicht gereicht (Antwort $antwort). sedat neu starten? Alle Seiten sind dabei kurz weg."; then
        systemctl restart sedat || true
        sleep 5
        antwort="$(status -k --resolve "$name:443:127.0.0.1" "https://$name/api/ich")"
        neustart=1
    fi
    if [ "$antwort" != 401 ]; then
        cat "$sedat_toml.vor-fahrtenbuch-$zeit" >"$sedat_toml"
        if [ -n "${neustart:-}" ]; then systemctl restart sedat; else systemctl kill -s HUP --kill-whom=main sedat; fi
        halt "https://$name/api/ich meldet $antwort statt 401, alter Stand ist wieder geladen. Siehe: journalctl -u sedat -n 50"
    fi
    echo "sedat: erledigt."
fi

echo
if [ "$(status --resolve "$name:443:127.0.0.1" "https://$name/app/")" = 200 ]; then
    echo "https://$name/app/ ist erreichbar. Zugang anlegen: fb-einladen \"Vorname Nachname\""
else
    echo "https://$name/app/ antwortet noch nicht mit gültigem Zertifikat, bitte im Browser prüfen."
fi
