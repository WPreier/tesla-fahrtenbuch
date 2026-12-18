# 19 Weitere Ideen

**Kurz:** Ein Katalog, aus dem wir später auswählen. Bewertet nach Nutzen, Aufwand (Modulwochen) und Datenschutzrisiko. Ideen mit hohem Risiko und wenig Nutzen stehen am Ende unter „bewusst nicht“.

## Katalog

| Nr. | Idee | Nutzen | Aufwand | Risiko | Stufe |
|---|---|---|---|---|---|
| I-01 | **Dienstreise und Taggeld:** Reisen über 25 km und 3 Stunden erkennen, Taggeld-Vorschlag nach EStG, Reisekostenabrechnung als PDF | hoch | 1 | gering | S4 |
| I-02 | **Prüfung vor dem Export:** Regeln finden Auffälliges (betrieblich am Sonntag ohne Kunde, Umweg über 30 %, Lücken, fehlende Belege) – eine kleine „Betriebsprüfung vorab“ | hoch | 0,5 | gering | S2 |
| I-03 | **Dynamischer Stromtarif:** geplantes Laden in die günstigsten Stunden legen (Börsenpreise des Folgetags) | mittel | 0,5 | gering | S5 |
| I-04 | **PV-Überschussladen** | mittel | 1 | gering | S5 |
| I-05 | **Wartungs- und Fristenplaner:** §57a-Begutachtung („Pickerl“), Reifenwechsel, Vignette, Versicherung, Leasingende, Garantie | mittel | 0,5 | gering | S4 |
| I-06 | **Poolfahrzeuge buchen:** Kalender je Fahrzeug, Fahrer automatisch der Fahrt zugeordnet | hoch bei mehreren Fahrern | 1 | mittel | S5 |
| I-07 | **Laden beim Arbeitgeber für Mitarbeiter-Privatautos** abrechnen bzw. steuerfrei dokumentieren | mittel | 1 | gering | S5 |
| I-08 | **Jahresrückblick:** km, Ladeorte, Kosten je 100 km, gesparte CO₂ gegenüber Verbrenner, als schöne Seite | Freude | 0,5 | gering | S5 |
| I-09 | **Öffentliche Prüfseite:** QR-Code auf dem Export → Seite bestätigt Signatur und Siegel, ohne Inhalte zu zeigen | hoch | 0,5 | gering | S2 |
| I-10 | **Schadensdoku:** Fotos und Wachmodus-Hinweis zu einem Zeitpunkt bündeln, für Versicherung | mittel | 0,5 | gering | S5 |
| I-11 | **Kunden-Ankunftsnachricht:** Kunde bekommt auf Wunsch „Techniker ist in 10 Minuten da“ (nur ETA, keine Karte) | mittel | 1 | mittel | S5 |
| I-12 | **Mehrmarken-Adapter:** Schnittstelle für andere Hersteller (z. B. BMW CarData, VW) über dieselbe Fahrtenbuch-Logik | hoch für Betriebsart C | 2 je Marke | mittel | später |
| I-13 | **Ladeorte vergleichen:** Preis je kWh nach Anbieter aus den eigenen Belegen, Empfehlung für Strecken | mittel | 0,5 | gering | S5 |
| I-14 | **Sprach- oder Chatfragen über MCP:** „Wie viele km für Kunde X im November?“ | mittel | 1 | mittel | S5 |
| I-15 | **Ankunft in Geozone startet Clockify-Timer** „Büro“ oder „Kunde X“ (nur Vorschlag-Benachrichtigung) | mittel | 0,5 | mittel | S4 |
| I-16 | **Familienmodus:** Privatfahrzeug ohne Fahrtenbuch, nur Laden und Kosten | gering | 0,5 | gering | später |
| I-17 | **Exportfähigkeit für andere Steuerberater:** DATEV-Format zusätzlich zu BMD | mittel für Art C | 1 | gering | später |
| I-18 | **Gemeinsames Lichtspiel** ([18](18-lichtspiel.md)) | Freude, Marketing | 1 | gering | S5 |
| I-19 | **Fahrtenschreiber-Export wie beim Lkw** ([unten](#i-19-fahrtenschreiber-export-wie-beim-lkw)) | hoch (Arbeitszeit, Prüfung, Mehrfahrer) | 1,5 | mittel | S4 |

## I-19 Fahrtenschreiber-Export wie beim Lkw

**Kurz:** Ein Export je Fahrer und je Fahrzeug, der sich am Datenmodell des intelligenten Fahrtenschreibers orientiert (Durchführungsverordnung (EU) 2016/799, Anhang IC). Er ist **kein** amtlicher Fahrtenschreiber und keine gültige `.DDD`-Datei: Die echten Dateien sind mit Zertifikaten der europäischen Fahrtenschreiber-PKI signiert, die nur zugelassene Geräte und Karten besitzen. Für Pkw gibt es keine Fahrtenschreiberpflicht. Der Nutzen liegt in einem bekannten, geordneten Aufbau, den Prüfer und Werkzeuge verstehen, und darin, dass 5 Fahrzeuge mit wechselnden Fahrern je Person auswertbar werden.

### Was der Export enthält

| Teil | Vorbild im Fahrtenschreiber | Inhalt hier |
|---|---|---|
| Fahrerdatei | Download der Fahrerkarte | je Fahrer und Zeitraum: Tätigkeiten, benutzte Fahrzeuge, Orte, Grenzübertritte, Ereignisse |
| Fahrzeugdatei | Download der Fahrzeugeinheit | je Fahrzeug und Zeitraum: Fahrer-Anmeldungen (Check-ins), Kilometerstand je Tag, Fahrten, Lückenfahrten, Ereignisse |
| Tätigkeiten | Lenken, Arbeit, Bereitschaft, Ruhe | **Lenken** aus Fahrten; Arbeit, Bereitschaft und Ruhe optional aus Clockify; Lücken als „unbekannt“ |
| Orte | Ortseingabe bei Beginn und Ende des Arbeitstags, Position alle 3 Stunden Lenkzeit | Beginn und Ende jeder Fahrt, zusätzlich Position nach je 3 Stunden kumulierter Lenkzeit |
| Grenzübertritte | seit Smart Tachograph Version 2 automatisch | aus GPS gegen Ländergrenzen (OSM), mit Zeit und Kilometerstand |
| Kilometerstand je Tag | Tagesanfang und -ende | aus Telemetrie |
| Ereignisse und Störungen | Fahren ohne Karte, Stromunterbrechung, Zeitkonflikt | Fahrt ohne Fahrerzuordnung, Lückenfahrt, Telemetrie-Ausfall |
| Signatur | Signatur der Fahrzeugeinheit bzw. Karte | Siegel des Fahrtenbuchs (Ed25519 + ML-DSA-65) und Journal-Stand |

### Formate

1. **Lesbar:** PDF/A je Fahrer und Monat im bekannten Tagesdiagramm (24-Stunden-Band mit Tätigkeiten), wie es Auswerteprogramme für Lkw zeigen.
2. **Maschinenlesbar:** JSON und CSV mit Feldnamen nach dem Datenwörterbuch von Anhang IC (Anlage 1), versioniert als `fahrtenschreiber/1`.
3. **Optional:** XML-Darstellung für Auswerteprogramme, falls ein gängiges Programm einen dokumentierten Import für Fremddaten anbietet (Prüfung O-28).

### Wofür es nützt

- **Arbeitszeitaufzeichnung:** Lenkzeit von Dienstnehmern ist Arbeitszeit; der Export liefert die Lenkanteile für die Aufzeichnungen nach dem Arbeitszeitgesetz (§ 26 AZG), zusammen mit Clockify.
- **Mehrfahrer-Betrieb:** Bei 5 Fahrzeugen, die alle fahren dürfen, zeigt die Fahrerdatei auf einen Blick, wer wann welches Fahrzeug hatte; Grundlage für Sachbezug und Privat-km je Person.
- **Betriebsprüfung:** bekannte Struktur, Ereignisliste und Signatur erleichtern die Prüfung.
- **Mischflotte:** Falls später ein Transporter mit echtem Fahrtenschreiber dazukommt, passen beide Auswertungen zusammen.

### Grenzen und Datenschutz

- Keine Geschwindigkeitsprofile und keine Leistungsbewertung, auch wenn der Lkw-Fahrtenschreiber sie kennt.
- Die Fahrerdatei sieht nur der Fahrer selbst und die Verwaltung; für Privatfahrten nur Datum, Dauer und km.
- Grenzübertritte nur bei betrieblichen Fahrten und Arbeitswegen.

Quellen: [Durchführungsverordnung (EU) 2021/1228 zur Änderung von Anhang IC](https://eur-lex.europa.eu/eli/reg_impl/2021/1228/oj/deu), [WKO: Smart Tachograph 2](https://www.wko.at/handel/fahrzeughandel/tachografenpflicht-ab-2-5t.pdf).

## Bewusst nicht

| Idee | Grund |
|---|---|
| Fahrstil-Bewertung, Geschwindigkeitsauswertung je Fahrer | Leistungs- und Verhaltenskontrolle, arbeitsrechtlich heikel, kein Nutzen fürs Fahrtenbuch |
| Daten an Versicherungen für Telematik-Tarife | Weitergabe von Bewegungsprofilen |
| Keyless Driving aus der App | Diebstahlrisiko |
| Analyse- oder Werbe-SDKs in Apps | Datenschutz |
| Cloud-Dienste Dritter für Karten oder Adressen | Koordinaten verlassen das Haus |
| Automatisches Festschreiben von Zweck ohne Bestätigung | Finanzamt erwartet eine Angabe des Fahrers; Vorschlag ja, Buchung nein |
