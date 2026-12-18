#!/usr/bin/env bash
# Lädt alle in quellen.tsv gelisteten Rechtstexte in deutscher Sprache herunter.
#   EU: EUR-Lex, Amtsblattfassung als PDF (CELEX)
#   AT: RIS, Bundesrecht konsolidiert, geltende Fassung als HTML (Gesetzesnummer)
# Ergebnis: recht/texte/<Kürzel>.<pdf|html> und recht/texte/MANIFEST.tsv mit SHA-256.
# Aufruf: ./recht/herunterladen.sh            (aus dem Repository-Wurzelverzeichnis)
#         ./recht/herunterladen.sh --erneut  lädt auch bereits vorhandene Dateien neu
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
SRC="$ROOT/quellen.tsv"
OUT="$ROOT/texte"
MANIFEST="$OUT/MANIFEST.tsv"
STAND="$(date +%Y-%m-%d)"
ERNEUT=0; [[ "${1:-}" == "--erneut" ]] && ERNEUT=1
UA="tesla-fahrtenbuch-Rechtstexte/1.0 (+https://github.com/WPreier/tesla-fahrtenbuch)"

mkdir -p "$OUT"
TMPMAN="$MANIFEST.part"   # Manifest erst am Ende ersetzen (Sync-Clients sperren sonst)
printf 'kuerzel\tdatei\tsha256\tbytes\thttp\tstand\turl\n' > "$TMPMAN"

fehler=0
while IFS=$'\t' read -r kuerzel typ kennung titel status; do
  [[ -z "${kuerzel}" || "${kuerzel:0:1}" == "#" ]] && continue
  case "$typ" in
    EU) url="https://eur-lex.europa.eu/legal-content/DE/TXT/PDF/?uri=CELEX:${kennung}"; ext="pdf" ;;
    AT) url="https://www.ris.bka.gv.at/GeltendeFassung.wxe?Abfrage=Bundesnormen&Gesetzesnummer=${kennung}&FassungVom=${STAND}"; ext="html" ;;
    *)  echo "Unbekannter Typ $typ bei $kuerzel" >&2; continue ;;
  esac
  ziel="$OUT/${kuerzel}.${ext}"
  if [[ $ERNEUT -eq 0 && -s "$ziel" ]]; then
    printf '%s\t%s\t%s\t%s\tvorhanden\t%s\t%s\n' "$kuerzel" "$(basename "$ziel")" "$(sha256sum "$ziel" | cut -d' ' -f1)" "$(stat -c %s "$ziel")" "$STAND" "$url" >> "$TMPMAN"
    echo "OK     $kuerzel  vorhanden  ($titel)"; continue
  fi
  code="$(curl -sS -L -A "$UA" --max-time 120 -o "$ziel.tmp" -w '%{http_code}' "$url" || echo 000)"
  if [[ "$code" == "200" && -s "$ziel.tmp" ]]; then
    mv "$ziel.tmp" "$ziel"
    hash="$(sha256sum "$ziel" | cut -d' ' -f1)"
    bytes="$(stat -c %s "$ziel")"
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$kuerzel" "$(basename "$ziel")" "$hash" "$bytes" "$code" "$STAND" "$url" >> "$TMPMAN"
    echo "OK     $kuerzel  ($titel)"
  else
    rm -f "$ziel.tmp"
    printf '%s\t-\t-\t0\t%s\t%s\t%s\n' "$kuerzel" "$code" "$STAND" "$url" >> "$TMPMAN"
    echo "FEHLER $kuerzel  HTTP $code  $url" >&2
    fehler=$((fehler+1))
  fi
  sleep 1   # EUR-Lex und RIS schonen
done < "$SRC"
mv -f "$TMPMAN" "$MANIFEST"

echo
echo "Fertig. Manifest: $MANIFEST   Fehler: $fehler"
[[ $fehler -eq 0 ]] || echo "Bei Fehlern die Kennung in quellen.tsv prüfen (Spalte Status = prüfen) und erneut starten; vorhandene Dateien werden übersprungen." >&2
