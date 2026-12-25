# fb-export

Erzeugt das Monats-Fahrtenbuch als PDF/A-3b und CSV, Format `fahrtenbuch/1`. Regeln: [Kapitel 06](../../docs/06-fahrtenbuch-logik.md#exporte) und [Kapitel 12](../../docs/12-finanzamt-steuer.md).

## Herunterladen

In der Weboberfläche unter „Fahrten“, unterhalb der Liste. Jede Person bekommt ihre eigenen Fahrten; die Verwaltung wählt oben ein Fahrzeug oder eine Person. Wessen Fahrten jemand herunterlädt, steht im Zugriffsprotokoll dieser Person.

## Inhalt

- Kopf mit Fahrzeug oder Fahrer, Status und Summen je Art der Fahrt
- jede Fahrt mit Datum, Zeit, Start, Ziel, Kilometerständen, Kilometern, Art, Zweck, Kunde, Fahrer und Hinweisen
- ausgenommene Fahrten getrennt, sie zählen nicht
- Änderungen mit altem und neuem Wert, Person und Zeitpunkt; das erste Ausfüllen eines leeren Feldes zählt nicht als Änderung
- Nummer und Hash des letzten berücksichtigten Ereignisses im Journal

**Privatfahrten** stehen mit Zeit, Kilometern und Fahrer darin, ohne Ort, Zweck und Kunde.

Die **CSV** ist zusätzlich im PDF eingebettet: UTF-8, Strichpunkt, Dezimalkomma, Kilometer auf den Meter genau. Texte, die ein Tabellenprogramm als Formel lesen würde, bekommen ein Hochkomma davor.

## Vorläufig oder endgültig

Vor dem Monatsabschluss steht „vorläufig“ im Dokument und im Dateinamen. Danach entsteht aus demselben Journal immer dieselbe Datei, Byte für Byte; ihr SHA-256 wird als `EXPORT_ERSTELLT` gebucht. Wird später eine Person oder ein Fahrzeug umbenannt, entsteht eine neue Datei mit eigenem Eintrag.

## Kosten

Seit 0.15.0 (Modul `kosten`), nach denselben Regeln und mit denselben Dateiarten, auf der Seite „Kosten“:

- **Ladekosten** aller Fahrzeuge, Format `ladekosten/1`, für die Verwaltung ([Kapitel 07](../../docs/07-laden-belege-abos.md#kosten-je-kilometer))
- **Kilometergeld** einer Person für Dienstfahrten mit dem eigenen Auto, Format `kilometergeld/1`, mit Platz für zwei Unterschriften ([Kapitel 12](../../docs/12-finanzamt-steuer.md#kilometergeld))

## Noch offen

Signatur, QR-Code, Prüfung mit `fb-verify`, Ablage im WORM-Speicher, Jahresübersicht, BMD-Übergabe.

## Tests

`cargo test -p fb-export`. Mit `FB_EXPORT_AUS=<Ordner>` bleiben die Dateien liegen, etwa für `verapdf -f 3b`.
