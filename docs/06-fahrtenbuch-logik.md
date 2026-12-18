# 06 Fahrtenbuch-Logik

**Kurz:** Jede Fahrt entsteht automatisch beim Parken. Der Dienst schlägt Kategorie, Zweck und Kunde vor; der Fahrer bestätigt mit einem Tipp. Was nach 7 Tagen offen ist, steht im Export als „verspätet ergänzt“.

![Zustände](../diagramme/03-fahrt-zustaende.png)

## Fahrterkennung

| Schritt | Regel |
|---|---|
| Beginn | `Gear` wechselt von P oder „kein Gang“ auf D, R oder N. Beginnwerte = letzte bekannte Zeit, Position, km-Stand und Ladestand vor dem Wechsel. |
| Unterwegs | Position etwa alle 10 s, km-Stand bei Änderung, Energie aus `LifetimeEnergyUsed`, Ziel aus `DestinationName`/`DestinationLocation`, falls Navigation aktiv. |
| Ende | `Gear` auf P; oder keine Daten über 15 Minuten und danach Stillstand am selben Ort. |
| Distanz | km-Stand Ende minus Beginn, auf 0,1 km. |
| Kontrolle | km-Stand am Beginn muss dem Ende der Vorfahrt entsprechen (Toleranz 0,5 km), sonst Lückenfahrt. |
| Kurze Halte | Jeder Halt in P beendet die Fahrt. Halte unter 2 Minuten (Ampel in P, Rangieren) werden als Vorschlag zum Zusammenführen markiert, nie automatisch. |
| Doppelte Nachrichten | Idempotenz über Signal-Zeitstempel und VIN; das Fahrzeug sendet unbestätigte Daten erneut. |
| Fahrer | Fahrer = Person, die beim Fahrtbeginn beim Fahrzeug angemeldet war ([Check-in](09-anmeldung-zugriffsschutz.md#fahrer-check-in)); sonst „Fahrer offen“. |

## Lücken

| Fall | Behandlung |
|---|---|
| Funkloch unter 40 Minuten | Fahrzeug puffert, keine Lücke |
| Funkloch länger, Tiefgarage, Ausland ohne Netz | Lückenfahrt mit km-Stand vorher/nachher und Zeitraum; Fahrer ergänzt Start, Ziel, Zweck |
| Server ausgefallen | wie Funkloch; zusätzlich Alarm ([17](17-fernueberwachung.md)) |
| Telemetrie-Konfiguration weg (Scope entzogen) | sofortiger Alarm, Lückenfahrten bis zur Wiederherstellung |
| Fahrzeug in Werkstatt | Fahrer markiert Zeitraum als „Werkstatt“; km-Differenz wird als Werkstattfahrt geführt |

## Kategorie, Zweck, Kunde

Kategorien: **betrieblich**, **privat**, **Arbeitsweg** (Wohnung–Betrieb), optional **Werkstatt** und **Mischfahrt** (wird beim Export aufgeteilt).

Vorschlagsregeln, erste Treffer gewinnt; jede Quelle wird im Ereignis vermerkt:

1. Laufender Clockify-Timer mit Projekt → betrieblich, Kunde aus dem Projekt ([15](15-integrationen.md)).
2. Navigationsziel oder Ziel-Geozone ist ein Kunde → betrieblich, dieser Kunde.
3. Kalendertermin mit Ort in der Nähe des Ziels → betrieblich, Termin als Zweck.
4. Zuhause ↔ Firma → Arbeitsweg.
5. Wochenende oder Urlaub (Clockify-Abwesenheit) ohne Kundenbezug → privat.
6. Sonst offen.

Bestätigung: Liste offener Fahrten in App, Web oder Fahrzeug-Browser; „alle Vorschläge übernehmen“ ist erlaubt, zählt aber als Bestätigung durch die angemeldete Person. Erinnerung täglich um 18 Uhr per Push und optional Mail über M-Con.

## Korrekturen

- Jede Änderung an Zweck, Kategorie, Kunde, Reise oder Lückenfahrt ist ein Ereignis `KORREKTUR` mit Grund.
- Nach einem abgeschlossenen und exportierten Monat sind Korrekturen nur noch durch die Rolle Verwaltung möglich und erscheinen im Korrekturprotokoll des nächsten Exports.
- Kilometerstände und Zeiten aus der Telemetrie sind nicht korrigierbar, nur kommentierbar.

## Exporte

| Export | Inhalt | Format | Zeitpunkt |
|---|---|---|---|
| Fahrtenbuch Monat | je Fahrt: Datum, Uhrzeit Beginn/Ende, Start, Ziel, km-Stand Beginn/Ende, km, Kategorie, Zweck, Kunde, Fahrer, Kennzeichen von Korrekturen und verspäteter Ergänzung; Summen; Korrekturprotokoll | PDF/A-3b mit eingebettetem CSV, signiert | bis zum 10. des Folgemonats |
| Jahresübersicht | km gesamt, betrieblich, privat, Arbeitsweg, Privatanteil in %, Privat-km je Monat (500-km-Grenze), Lückenfahrten | PDF/A, CSV | Jänner |
| Ladeaufstellung | je Ladevorgang Ort, Art, kWh, Kosten, Beleg; Summen je Ort und Monat; Heimladen × BMF-Satz | PDF/A, CSV | monatlich |
| Belegpaket | alle Belege des Monats mit Liste | ZIP mit `manifest.json` und Signatur | monatlich |
| BMD-Übergabe | Ladekosten, Abos, Heimlade-Ersatz als Buchungszeilen mit PDF-Dateinamen | CSV (Windows-1252, Semikolon) + PDFs, Format wie ShopPlan BuErf | monatlich |
| Datenauskunft | alles zu einer Person | JSON + PDF | auf Anfrage ([11](11-datenschutz-dsgvo.md)) |

Jeder Export trägt Versionskennung (`fahrtenbuch/1`), SHA-256, Signatur (Ed25519 + ML-DSA-65), den Journal-Stand und einen QR-Code mit Prüflink. Das Prüfprogramm `fb-verify` (Windows und Linux, ohne Netz) bestätigt, dass PDF, CSV, Journal und Siegel zusammenpassen.

## Privatfahrten

Für Privatfahrten zeigt der Export standardmäßig nur Ort und PLZ statt Straße. Ob das für das Finanzamt genügt, klärt O-14 mit KMB; die volle Adresse bleibt im Journal und kann im Prüfungsfall ausgegeben werden.
