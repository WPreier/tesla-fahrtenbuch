# 26 Sprachen

**Kurz:** Alle Oberflächen, die Benutzer sehen, sind auf 22 Sprachen vorbereitet. Deutsch ist die maßgebliche Sprache, Englisch die vollständige zweite. Texte stehen getrennt vom Aufbau in `texte/`; `fb-site` baut daraus die statischen Seiten, `fb-texte` liefert die Meldungen der Kommandozeilenprogramme ([ADR-021](../adr/README.md#adr-021-mehrsprachige-oberflächen)). English summary: [README.en.md](../README.en.md#languages).

## Welche Sprachen

Vorgabe: lebende Sprachen in der EU mit mehr als 1 Million Muttersprachlern, ohne Griechisch und Bulgarisch.

| Gruppe | Sprachen |
|---|---|
| Amtssprachen der EU über der Grenze | Deutsch, Englisch, Dänisch, Finnisch, Französisch, Italienisch, Kroatisch, Lettisch, Litauisch, Niederländisch, Polnisch, Portugiesisch, Rumänisch, Schwedisch, Slowakisch, Slowenisch, Spanisch, Tschechisch, Ungarisch |
| Amtssprache an der Grenze, aufgenommen | Estnisch (rund 1,17 Millionen weltweit, in Estland selbst unter 1 Million) |
| Regionale Amtssprachen, aufgenommen | Katalanisch, Galicisch |

| Nicht dabei | Grund |
|---|---|
| Griechisch, Bulgarisch | Vorgabe |
| Irisch, Maltesisch, Baskisch | unter 1 Million Muttersprachler |
| Neapolitanisch, Sizilianisch, Venetisch, Lombardisch, Piemontesisch, Sardisch, Bairisch, Niederdeutsch, Limburgisch, Romani | über oder an der Grenze, aber ohne einheitliche Schriftnorm für Programmtexte; die Sprecher lesen die jeweilige Landessprache |
| Türkisch, Russisch, Ukrainisch, Arabisch | viele Sprecher in der EU, aber keine Amtssprache der EU (Türkisch nur in der Republik Zypern); bei Bedarf wie unten ergänzen |

Zahlen: [Liste der Sprachen Europas nach Sprecherzahl](https://en.wikipedia.org/wiki/List_of_languages_by_number_of_speakers_in_Europe), [Volkszählung Estland 2021](https://stat.ee/en/news/243-mother-tongues-spoken-estonia) (67 % der Bevölkerung), abgerufen am 22.12.2026.

## Was übersetzt ist

| Oberfläche | Deutsch, Englisch | übrige 20 Sprachen |
|---|---|---|
| `tfb.ppc.at` Startseite, Impressum | vollständig | vollständig |
| `ca.tfb.ppc.at` | vollständig | vollständig |
| `tfb.ppc.at` Datenschutzerklärung | vollständig | Rahmen und Hinweis übersetzt, Inhalt auf Englisch mit Verweis auf die deutsche Fassung |
| Meldungen von `fb-verify`, `fb-signer` und `fb-ledger` | vollständig | Englisch |
| Web-Client ([client/](../client/), alle Sprachen seit 0.16.0) | vollständig | vollständig |
| Ladekosten und Kilometergeld als PDF und CSV | nur Deutsch, wie das Fahrtenbuch | – |
| Fahrtenbuch-Export ([fb-export](../crates/fb-export/README.md)) | nur Deutsch, weil er für österreichische Behörden bestimmt ist | – |
| Fahrzeug-Seite, Apps ([14](14-apps-oberflaechen.md)) | gibt es noch nicht; sie verwenden dieselbe Sprachliste und dieselbe Ablage | wie links |

Die Übersetzungen hat Claude erstellt. Sie sind **nicht von Muttersprachlern oder juristisch geprüft**. Deshalb steht auf jedem übersetzten Rechtstext, dass die deutsche Fassung maßgeblich ist, und deshalb ist die Datenschutzerklärung nur auf Deutsch und Englisch ausformuliert.

Deutsch bleiben: die Projektdokumentation in `docs/`, `adr/`, `cra/`, die Vorlagen in `vorlagen/`, Namen im Quelltext sowie alles, was andere Programme lesen (JSON-Felder, Befehlsnamen, Protokolldateien, Anmeldefehler des Signierdienstes) und `tesla-sim`, das nur in der Entwicklung läuft.

## Ablage

| Datei | Inhalt |
|---|---|
| [texte/sprachen.json](../texte/sprachen.json) | Sprachen und Reihenfolge der Sprachauswahl |
| `texte/site/<code>.json` | Texte der Webseiten, z. B. [de](../texte/site/de.json), [en](../texte/site/en.json) |
| `texte/cli/<code>.json` | Meldungen der Programme: [de](../texte/cli/de.json), [en](../texte/cli/en.json) |
| `texte/app/<code>.json` | Texte der Weboberfläche: [de](../texte/app/de.json), [en](../texte/app/en.json); eine neue Datei genügt für eine weitere Sprache, wenn sie in `sprachen.json` steht |
| [texte/vorlagen/](../texte/vorlagen/) | Aufbau der Seiten mit `{{schluessel}}` |
| [texte/angaben.json](../texte/angaben.json) | Betreiberangaben (E-Mail, UID, Gewerbe …), einmal für alle Sprachen |
| `site/` | **erzeugt**, nicht von Hand ändern |

In den Texten sind nur `` `code` `` und Verweise wie `[[repo]]` oder `[[de|Text]]` erlaubt; alles andere wird maskiert.

## Adressen und Verlinkung

Deutsch bleibt unter den bisherigen Adressen (`/`, `/impressum/`, `/datenschutz/`), weil sie im Antrag bei Tesla stehen ([deploy/](../deploy/README.md)). Jede andere Sprache liegt unter ihrem Kürzel, z. B. `/en/impressum/`. Jede Seite hat eine Sprachauswahl, die auf dieselbe Seite in allen Sprachen führt und ohne JavaScript und Cookies auskommt, dazu `hreflang`-Verweise für Suchmaschinen. Eine automatische Umleitung nach Browsersprache gibt es nicht, weil seda nur Dateien ausliefert.

## Sprachauswahl in der App

Die Auswahl steht rechts oben, auch vor der Anmeldung und auf der Seite einer Einladung. Beim ersten Aufruf nimmt die App die Sprache des Geräts, sonst Englisch. Eine eigene Wahl merkt sie sich im Browser dieses Geräts (`localStorage`, Schlüssel `fb-sprache`); an den Server geht sie nicht, und am nächsten Gerät wählt man neu.

`fb-site` schreibt die angebotenen Sprachen mit ihren Namen nach `texte/index.json`, in der Reihenfolge von `sprachen.json`. Datum, Zahlen und Beträge richten sich nach der gewählten Sprache; Chrome kennt kein Galicisch und zeigt Monatsnamen dort spanisch. Was jemand selbst einträgt, etwa Zweck oder Kunde, wird nicht übersetzt.

## Arbeiten mit den Texten

```sh
cargo run -p fb-site -- bauen     # site/ neu erzeugen
cargo run -p fb-site -- pruefen   # nur vergleichen, Rückgabewert 1 bei Abweichung
cargo run -p fb-site -- stand     # Übersetzungsstand je Sprache
cargo test -p fb-site -p fb-texte
```

- **Text ändern:** `texte/site/de.json` ändern, die anderen Sprachen nachziehen, `bauen`, beides einchecken.
- **Datenschutzerklärung übersetzen:** alle Schlüssel `ds.*` aus `en.json` in die Sprachdatei übernehmen und übersetzen. Sobald alle da sind, verschwindet der englische Ersatz von selbst.
- **Neue Sprache:** Zeile in `sprachen.json`, neue Dateien in `texte/site/` und `texte/app/`, `bauen`. Für die Programme eine Datei in `texte/cli/` und ein Eintrag in `crates/fb-texte/src/lib.rs`.

## Sprache der Programme

`fb-verify` und `fb-signer` richten sich nach `FB_LANG`, sonst nach `LC_ALL`, `LC_MESSAGES`, `LANG`. Ohne Angabe oder mit `C` bleibt es bei Deutsch; eine Sprache ohne eigene Texte bekommt Englisch.

```sh
FB_LANG=en fb-verify kette export.jsonl
```

Rückgabewerte sind in allen Sprachen gleich; Skripte werten nur sie aus, nie den Text.

## Tests

| Kennung | Prüfung |
|---|---|
| T-SPR-01 | `site/` entspricht `texte/` |
| T-SPR-02 | jede Sprache hat alle Pflichttexte, gleiche Verweise und Platzhalter |
| T-SPR-03 | jeder interne Verweis jeder Seite führt auf eine vorhandene Datei |
| T-SPR-04 | ein Übersetzungstext kann kein HTML einschleusen |
| T-SPR-05 | Weboberfläche: gleiche Schlüssel und Platzhalter in allen 22 Sprachen, alle in der Auswahl, jeder benutzte Text und jede Fehlermeldung vorhanden |
