#!/bin/sh
# Baut das Installationspaket für den Server (Linux x86_64, ab glibc 2.38, also
# auch Debian 13) aus dem eingecheckten Stand:
#   deploy/server/paket.sh [Zielordner]
set -eu
cd "$(dirname "$0")/../.."
ziel="$(realpath "${1:-target}")"
[ -z "$(git status --porcelain)" ] || { echo "Es gibt nicht eingecheckte Änderungen." >&2; exit 1; }
v="$(cat VERSION)"
name="fahrtenbuch-$v"
cargo build --release --locked -p fb-ledger -p fb-ingest -p fb-api -p fb-fleet -p tesla-sim
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
git archive --prefix="$name/" HEAD VERSION LICENSE README.md deploy docs/installation.md \
    site/fahrtenbuch crates/tesla-sim/szenarien/hedwig.json | tar -x -C "$tmp"
git rev-parse HEAD >"$tmp/$name/COMMIT"
mkdir "$tmp/$name/bin"
for p in fb-ledger fb-ingest fb-api fb-fleet tesla-sim; do install -m 0755 "target/release/$p" "$tmp/$name/bin/"; done
(cd "$tmp/$name" && find . -type f ! -name SHA256SUMS | sort | xargs -d '\n' sha256sum >"$tmp/summen" && mv "$tmp/summen" SHA256SUMS)
datei="$ziel/$name-linux-x86_64.tar.gz"
tar -C "$tmp" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$(git log -1 --format=%ct)" -c "$name" | gzip -n >"$datei"
(cd "$ziel" && sha256sum "$(basename "$datei")" | tee "$(basename "$datei").sha256")
