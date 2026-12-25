# 06 Fahrtenbuch-Logik

**Kurz:** Jede Fahrt entsteht automatisch beim Parken. Der Dienst schlägt Kategorie, Zweck und Kunde vor; der Fahrer bestätigt mit einem Tipp. Was nach 7 Tagen offen ist, steht im Export als „verspätet ergänzt“; Zuordnung und Text bleiben bis zum Monatsabschluss am 15. des Folgemonats änderbar, danach ist der Monat versiegelt.

![Zustände](../diagramme/03-fahrt-zustaende.png)

## Fahrterkennung

| Schritt | Regel |
|---|---|
| Beginn | `Gear` wechselt auf D, R oder N. Zeit = Zeit des Wechsels; Position, km-Stand und Ladestand = letzter bekannter Stand davor. „Kein Gang“ (Fahrzeug schläft) ist weder Beginn noch Ende. |
| Unterwegs | Position etwa alle 10 s, km-Stand bei Änderung, Energie aus `LifetimeEnergyUsed`, Ziel aus `DestinationName`/`DestinationLocation`, falls Navigation aktiv. |
| Ende | `Gear` auf P. Weil km-Stand und Position nur alle 10 s und die Energie nur alle 60 s kommen, zählen Werte bis 70 s nach P noch zur Fahrt; kommt gar nichts mehr, wird sie nach 5 Minuten abgeschlossen. |
| Parken fehlt in den Daten | Nach mehr als 15 Minuten Pause meldet sich das Fahrzeug geparkt zurück: höchstens 0,5 km weiter = Ende beim letzten Lebenszeichen, sonst dort Ende und Rest als Lückenfahrt. Beides ist als `ohne_parken` gekennzeichnet. |
| Distanz | km-Stand Ende minus Beginn, auf 0,1 km. |
| Kontrolle | km-Stand am Beginn muss dem Ende der Vorfahrt entsprechen (Toleranz 0,5 km), sonst Lückenfahrt. |
| Kurze Halte | Jeder Halt in P beendet die Fahrt. Halte unter 2 Minuten (Ampel in P, Rangieren) werden als Vorschlag zum Zusammenführen markiert, nie automatisch. |
| Doppelte Nachrichten | Idempotenz über Signal-Zeitstempel und VIN; das Fahrzeug sendet unbestätigte Daten erneut. Die Kennung jedes Ereignisses folgt aus VIN und Messzeit, dieselbe Fahrt lässt sich nie zweimal buchen. |
| Unmögliche Werte | km-Stand rückwärts oder schneller als 360 km/h: Wert verworfen, Hinweis. Messzeit mehr als 5 Minuten in der Zukunft: Nachricht abgelehnt. |
| Fremde VIN | nicht auf der Positivliste: abgelehnt, Alarm |
| Monat | Beginn und Ende gehören zum Monat des Beginns (österreichische Zeit), eine Lückenfahrt zum Monat, in dem sie bemerkt wurde. |
| Fahrer | Fahrer = Person, die beim Fahrtbeginn beim Fahrzeug angemeldet war ([Check-in](09-anmeldung-zugriffsschutz.md#fahrer-check-in)) und dann beruflich; sonst der Stammfahrer des Fahrzeugs und privat. |

Umgesetzt in `fb-fahrt` (seit 0.7.0). Ansehen: `cargo run -p fb-fahrt --example fahrten -- T-FAHRT-03`.

Fahrer und Kategorie bestimmt `fb-sicht` (seit 0.10.0). Eine Lückenfahrt gehört dem Stammfahrer, ihre Kategorie bleibt offen.

**Grenzen:** Gerechnet wird nach der Messzeit. Kommt eine Nachricht an, die älter ist als schon verarbeitete, wird sie nicht mehr eingeordnet, sondern nur gemeldet; ob echte Fahrzeuge die Reihenfolge immer einhalten, ist mit den ersten echten Daten zu prüfen. Bewegungen bis 0,5 km ohne Aufzeichnung ergeben keine Lückenfahrt; sie bleiben als Unterschied zwischen Ende und nächstem Beginn sichtbar. Adresse und Geozone ergänzt später `fb-geo`.

## Lücken

| Fall | Behandlung |
|---|---|
| Funkloch unter 40 Minuten | Fahrzeug puffert, keine Lücke |
| Funkloch länger, Tiefgarage, Ausland ohne Netz | Lückenfahrt mit km-Stand vorher/nachher und Zeitraum; Fahrer ergänzt Start, Ziel, Zweck |
| Server ausgefallen | wie Funkloch; zusätzlich Alarm ([17](17-fernueberwachung.md)) |
| Telemetrie-Konfiguration weg (Scope entzogen) | sofortiger Alarm, Lückenfahrten bis zur Wiederherstellung |
| Fahrzeug in Werkstatt | Fahrer markiert Zeitraum als „Werkstatt“; km-Differenz wird als Werkstattfahrt geführt |

**Kontrolle seit 0.14.0** (`fb-sicht`, Modul `luecke`): Passt der Kilometerstand am Beginn einer Fahrt nicht zum Ende der vorigen, zeigt die Fahrtenliste der Verwaltung den Unterschied ab 0,1 km, und das Fahrtenbuch des Fahrzeugs vermerkt ihn bei der Fahrt danach. Von Hand eingetragene Fahrten ohne Kilometerstand werden abgezogen. Das macht die kleinen Bewegungen sichtbar, die unter der Grenze für eine Lückenfahrt liegen.

**Fehlende Angaben:** Die Fahrtenliste nennt, wie vielen Fahrten Fahrer, Art oder Zweck fehlt, und die Frist, auch für andere offene Monate.

## Kategorie, Zweck, Kunde

Kategorien: **betrieblich**, **privat**, **Arbeitsweg** (Wohnung–Betrieb), optional **Werkstatt** und **Mischfahrt** (wird beim Export aufgeteilt).

Vorschlagsregeln, erste Treffer gewinnt; jede Quelle wird im Ereignis vermerkt:

1. Laufender Clockify-Timer mit Projekt → betrieblich, Kunde aus dem Projekt ([15](15-integrationen.md)).
2. Navigationsziel oder Ziel-Geozone ist ein Kunde → betrieblich, dieser Kunde.
3. Kalendertermin mit Ort in der Nähe des Ziels → betrieblich, Termin als Zweck.
4. Zuhause ↔ Firma → Arbeitsweg.
5. Wochenende oder Urlaub (Clockify-Abwesenheit) ohne Kundenbezug → privat.
6. Sonst offen.

**Umgesetzt seit 0.14.0** (`fb-sicht`, Modul `vorschlag`), mit dem, was das Fahrzeug und das Journal heute hergeben:

| Reihenfolge | Regel | Vorschlag |
|---|---|---|
| 1 | Die Person war schon am selben Ziel (höchstens 250 m entfernt, ohne Koordinaten bei gleichem Namen) und hat die Art damals selbst bestimmt. Ein Arbeitsweg zählt in beide Richtungen, braucht aber beide Orte. Waren die zwei zeitlich nächsten Fahrten verschieden, gibt es keinen Vorschlag. | Art, Zweck und Kunde von damals |
| 2 | Ziel oder Navigationsziel enthält den Namen eines Kunden, der schon im Fahrtenbuch steht (ab vier Zeichen) | betrieblich, dieser Kunde |
| 3 | Art noch offen, Samstag, Sonntag oder gesetzlicher Feiertag | privat |

- Vorgeschlagen wird bei Fahrten mit fehlenden Angaben und bei solchen, die nur mangels Anmeldung als privat gelten. „War privat“ bestätigt das und beendet den Vorschlag. Was jemand selbst bestimmt hat, stellt kein Vorschlag in Frage, auch nicht die Anmeldung als betrieblich.
- Regel 1 nutzt nur Fahrten derselben Person, und nur sie sieht ihre Vorschläge. Sonst verriete ein Vorschlag fremde Privatziele.
- Das Ereignis (`ZWECK_GESETZT` oder `KORREKTUR`) nennt im Feld `vorschlag` die Regel. Übernehmen lässt sich nur, was im selben Moment noch gilt.
- Clockify, Kalender, Geozonen und Urlaub (Regeln 1, 3, 4, 5 der Liste oben) folgen mit den jeweiligen Anbindungen.

Bestätigung: Liste offener Fahrten in App, Web oder Fahrzeug-Browser; „alle Vorschläge übernehmen“ ist erlaubt, zählt aber als Bestätigung durch die angemeldete Person. Erinnerung täglich um 18 Uhr per Push und optional Mail über M-Con.

## Korrekturen und Monatsabschluss

Festgelegt (O-14, O-27): Wie bei der Registrierkasse sind die Fahrdaten selbst ab der Erfassung fest. Bis zum **Monatsabschluss am 15. des Folgemonats** (Fahrten im Jänner bis 15. Februar) lassen sich nur Zuordnung und Beschreibung ändern:

| Änderung | erlaubt | Ereignis |
|---|---|---|
| Texte (Zweck, Kunde, Notiz) | ja | `KORREKTUR` |
| privat / beruflich | ja | `KORREKTUR` |
| Ziel (Name, Adresse) | ja | `ZIEL_GEAENDERT` |
| Fahrer einer Fahrt, Stammfahrer | nur Verwaltung (Fahrzeugseite) | `FAHRER_ZUGEORDNET`, `STAMMFAHRER_GESETZT` |
| neue Fahrt hinzufügen (z. B. Fahrt ohne Telemetrie) | ja, gekennzeichnet als „manuell“ | `FAHRT_HINZUGEFUEGT` |
| Fahrt als „ignorieren“ markieren (z. B. Rangieren, Werkstatt) und zurücknehmen | ja | `FAHRT_IGNORIERT` / `FAHRT_WIEDER_AUFGENOMMEN` |
| Fahrt löschen | **nein** | – |
| GPS-Koordinaten, Zeiten und km-Stände aus der Telemetrie | **nein**, nur kommentierbar | – |

- Jede Änderung ist ein neues Ereignis mit Person, Zeit und altem Wert; das Original bleibt im Journal und im Korrekturprotokoll des Exports sichtbar.
- „Ignoriert“ heißt: die Fahrt bleibt mit allen Daten erhalten, zählt aber nicht in Summen und Privatanteil; der Export listet sie gesondert. Lückenlose km-Stände prüft `fb-verify` weiterhin über alle Fahrten.
- Zweck nach mehr als 7 Tagen nachgetragen: Kennzeichen „verspätet ergänzt“ im Export.
- **Abschluss:** Die Verwaltung schließt den Monat bis zum 15. des Folgemonats ab (`MONAT_ABGESCHLOSSEN`); ist am 15. um 24 Uhr noch nicht abgeschlossen, schließt der Dienst selbst ab, offene Punkte stehen dann als „offen bei Abschluss“ im Export. Erinnerung an die Verwaltung am 10. und 14. Vorher zeigt der Dienst offene Punkte (Fahrten ohne Zweck, Widersprüche, Lückenfahrten). Mit dem Abschluss werden alle Fahrten des Monats versiegelt (eigenes Monatssiegel über die Tagessiegel, Zeitstempel) und exportiert.
- **Nach dem Abschluss** sind keine Änderungen mehr möglich, auch nicht durch die Verwaltung. Ein später entdeckter Fehler wird nur als Vermerk im nächsten offenen Monat erfasst, der auf die Fahrt verweist; der versiegelte Monat bleibt unverändert.

## Exporte

| Export | Inhalt | Format | Zeitpunkt |
|---|---|---|---|
| Fahrtenbuch Monat | je Fahrt: Datum, Uhrzeit Beginn/Ende, Start, Ziel, km-Stand Beginn/Ende, km, Kategorie, Zweck, Kunde, Fahrer, Kennzeichen von Korrekturen und verspäteter Ergänzung; Summen; Korrekturprotokoll | PDF/A-3b mit eingebettetem CSV, signiert | bis zum 10. des Folgemonats |
| Jahresübersicht | km gesamt, betrieblich, privat, Arbeitsweg, Privatanteil in %, Privat-km je Monat (500-km-Grenze), Lückenfahrten | PDF/A, CSV | Jänner |
| Ladeaufstellung | je Ladevorgang Ort, Art, kWh, Kosten, Beleg; Summen je Ort und Monat; Heimladen × BMF-Satz | PDF/A, CSV | monatlich |
| Belegpaket | alle Belege des Monats mit Liste | ZIP mit `manifest.json` und Signatur | monatlich |
| BMD-Übergabe | Ladekosten, Abos, Heimlade-Ersatz als Buchungszeilen mit PDF-Dateinamen | CSV (Windows-1252, Semikolon) + PDFs, Format wie ShopPlan BuErf | monatlich |
| Datenauskunft | alles zu einer Person | JSON + PDF | auf Anfrage ([11](11-datenschutz-dsgvo.md)) |

**Umgesetzt seit 0.11.0** ([fb-export](../crates/fb-export/README.md)): das Fahrtenbuch je Monat, für ein Fahrzeug oder eine Person, zum Herunterladen in der Weboberfläche. Vor dem Abschluss ist es als vorläufig gekennzeichnet. Nach dem Abschluss ist jeder Abruf bytegleich, solange sich Namen von Personen und Fahrzeugen nicht ändern, und sein Hash steht im Journal. Signatur, QR-Code und die Prüfung mit `fb-verify` sind noch offen.

Jeder Export trägt Versionskennung (`fahrtenbuch/1`), SHA-256, Signatur (Ed25519 + ML-DSA-65), den Journal-Stand und einen QR-Code mit Prüflink. Das Prüfprogramm `fb-verify` (Windows und Linux, ohne Netz) bestätigt, dass PDF, CSV, Journal und Siegel zusammenpassen.

## Privatfahrten

Für Privatfahrten zeigt der Export standardmäßig nur Ort und PLZ statt Straße. Solange `fb-geo` keine Orte liefert (0.11.0), stehen sie ganz ohne Ort und Zweck darin. Ob das für das Finanzamt genügt, klärt O-14 mit KMB; die volle Adresse bleibt im Journal und kann im Prüfungsfall ausgegeben werden.
