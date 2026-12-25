# 12 Finanzamt und Steuer (Österreich)

**Kurz:** In Österreich ist ein Fahrtenbuch nicht vorgeschrieben, aber der einzige verlässliche Nachweis für den betrieblichen Nutzungsanteil, den Privatanteil, die Privat-km für den Sachbezug und den Heimlade-Kostenersatz. Anerkannt wird es nur, wenn es lückenlos, zeitnah und nachträglich nicht unbemerkt änderbar ist. Genau dafür sind Journal, Siegel und Korrekturprotokoll gebaut. Alle Werte mit KMB abstimmen (O-14 bis O-16).

Stand der Werte: 18.12.2026.

## Ausgangslage

5 Fahrzeuge im Betriebsvermögen des Einzelunternehmens Wolfgang Preier, gefahren von ihm und von Mitarbeitern; jeder darf jedes Fahrzeug jederzeit fahren. Steuerlich heißt das:

- Für den Inhaber gibt es keinen Sachbezug, sondern einen **Privatanteil** (Einzelunternehmen, O-29). Der Privatanteil des Unternehmers (Wolfgang Preier) und die Privatnutzung durch Mitarbeiter sind **getrennt** nachzuweisen; das Fahrtenbuch führt deshalb jede Fahrt mit Fahrer ([09](09-anmeldung-zugriffsschutz.md#fahrer-check-in)).
- Ab 2027 entsteht bei privater Nutzung durch Mitarbeiter ein Sachbezug. Wie er bei einem Fahrzeugpool mit wechselnden Fahrern berechnet und aufgeteilt wird, klärt KMB (O-16); der Dienst liefert je Fahrer und Monat Privat-km, genutzte Fahrzeuge, Anschaffungskosten der Fahrzeuge und Tage mit Privatnutzung.
- **Lohnverrechnung (festgelegt 0.4.1):** Die LV-Meldung erfolgt am Monatsende mit dem Stand des Fahrtenbuchs zu diesem Zeitpunkt. Ändert sich bis zum Monatsabschluss am 15. des Folgemonats noch etwas, wird das individuell über eine Aufrollung gelöst. Der Dienst automatisiert das nicht; er zeigt nach dem Abschluss je Fahrer die Abweichung der Privat-km zwischen Monatsende und Abschluss an.
- Fahrten zwischen Wohnung und Arbeitsstätte von Mitarbeitern werden als eigene Kategorie geführt.

## Wofür das Fahrtenbuch gebraucht wird

| Fall | Wirkung | Werte 2026/2027 |
|---|---|---|
| Einzelunternehmer, E-Auto im Betrieb | Privatanteil von AfA, Leasing, Laufkosten ausscheiden; gleicher Anteil als Eigenverbrauch in der USt | nach Fahrtenbuch |
| Zuordnung zum Unternehmen | Unternehmensvermögen ab 10 % betrieblicher Nutzung, Betriebsvermögen ab über 50 % | – |
| Vorsteuer E-Auto | voll bis 40.000 € brutto Anschaffung, anteilig (Luxustangente) bis 80.000 €, darüber keine | – |
| Dienstnehmer, Geschäftsführer mit E-Firmenauto | Sachbezug | 2026: 0; ab 2027 0,375 % der Anschaffungskosten, max. 180 € im Monat; ab 2028 0,625 %, max. 300 € |
| Halber Sachbezug | Privatfahrten höchstens 500 km im Monat | Anwendung auf E-Autos ab 2027 mit KMB klären (O-16) |
| Heimladen des Firmenautos | Kostenersatz sachbezugsfrei, nur mit Nachweis der zuordenbaren kWh | 32,806 Cent/kWh (2026), 32,7 Cent/kWh (2027) |
| Privatauto für Dienstfahrten | Kilometergeld | 0,50 €/km, max. 30.000 km im Jahr |
| Dienstreisen | Reisekosten, Taggeld | Sätze mit KMB abstimmen (Kandidat für [19](19-weitere-ideen.md)) |

## Kilometergeld

**Umgesetzt seit 0.15.0** (`fb-sicht`, Modul `kilometergeld`; Dokument `kilometergeld/1`). Kilometergeld ersetzt die Kosten, die jemand mit dem **eigenen** Auto auf Dienstfahrten trägt. Für die Fahrzeuge im Betriebsvermögen gibt es daher keines, auch nicht für den Inhaber.

- Die Verwaltung trägt beim Fahrzeug ein, wem es privat gehört. Ohne Eintrag gehört es dem Unternehmen.
- Gezählt werden betriebliche Fahrten dieser Person mit diesem Auto, sobald alle Angaben da sind. Arbeitsweg, Privatfahrten und ausgenommene Fahrten zählen nicht.
- Satz: 0,50 € je km (Pkw, seit 1.1.2025), steuerfrei bis 30.000 km im Kalenderjahr. Kilometer darüber sind ausgewiesen, aber nicht gerechnet. Gerundet wird einmal, auf die Summe des Monats.
- In abgeschlossenen Monaten gilt der Halter vom Zeitpunkt des Abschlusses.
- Nicht enthalten: Zuschlag für mitfahrende Personen (0,15 € je km), Motorrad und Fahrrad.
- Der Satz steht im Programm (`SAETZE`) und ist bei einer Änderung anzupassen.

Sätze geprüft am 25.12.2026: [WKO](https://www.wko.at/lohnverrechnung/fahrtkostenverguetung-kilometergeld) (Stand 1.1.2026), [ÖAMTC](https://www.oeamtc.at/thema/steuern-abgaben/kilometergeld-18183242). Eine Änderung für 2027 war dort nicht angeführt. Ob und wie viel ausbezahlt wird, legt das Unternehmen fest; mit KMB abstimmen.

## Inhalt je Fahrt

Pflicht: Datum, Ausgangs- und Zielpunkt, Zweck (nicht bei Privatfahrten), Kilometerstand Beginn und Ende, gefahrene Kilometer. Zusätzlich vorgesehen: Uhrzeit, Kunde bzw. Gesprächspartner, Fahrer, Begründung bei Umwegen, Kennzeichen für Korrektur und verspätete Ergänzung.

## Form eines elektronischen Fahrtenbuchs

Österreich hat keine eigene Richtlinie und keine Zertifizierung von Apps; geprüft wird im Einzelfall. Prüfer orientieren sich an der deutschen Rechtsprechung (BFH) und den allgemeinen Ordnungsvorschriften der BAO:

| Anforderung | Umsetzung |
|---|---|
| lückenlos, alle Fahrten | Telemetrie erfasst jede Fahrt; Lückenfahrten statt stiller Lücken ([06](06-fahrtenbuch-logik.md)) |
| zeitnah | Fahrdaten fest ab Erfassung; Fahrt automatisch bei Fahrtende; Zweck mit Erinnerung, nach 7 Tagen Kennzeichen „verspätet ergänzt“ |
| geschlossene Form | Monatsabschluss am 15. des Folgemonats mit Siegel (wie der Monatsbeleg der Registrierkasse), danach keine Änderung mehr; Export je Monat |
| nachträgliche Änderungen ausgeschlossen oder dokumentiert | Journal nur anhängen, Korrekturen mit Grund, Korrekturprotokoll im Export |
| Änderungen erkennbar (§ 131 BAO) | Original und Korrektur bleiben sichtbar |
| vollständige, geordnete, inhaltsgleiche Wiedergabe (§ 132 BAO) | PDF/A-3b mit eingebettetem CSV, Prüfprogramm, Formatversion |
| Aufbewahrung 7 Jahre (§ 132 BAO) | WORM mit Object Lock, Siegel, Zeitstempel |
| Datenzugriff bei Prüfung | Prüfer-Rolle mit Lesezugang oder Exportpaket auf Datenträger |

## Ladekosten und Belege

- Supercharger: Rechnung je Sitzung als PDF automatisch ([07](07-laden-belege-abos.md)).
- Fremdlader und Abos: Rechnung per Mail-Import oder Upload.
- Heimladen: Monatsaufstellung mit kWh je Fahrzeug aus Wallbox oder Zähler; Bewertung mit BMF-Satz (Dienstnehmer) oder eigenem Tarif (Unternehmer).
- Vorsteuer: nur aus Rechnungen mit den Pflichtangaben nach § 11 UStG; Kleinbetragsrechnungen bis 400 € werden erkannt.

## Übergabe an KMB und BMD

Monatlich ein Paket nach der BuErf-Spezifikation (Format aus ShopPlan Kap. 12 übernommen und hier gepflegt): Buchungszeilen für Ladekosten, Abos und Heimlade-Ersatz mit PDF-Dateinamen, Belegpaket, Fahrtenbuch-PDF, Jahresübersicht mit Privatanteil. Konten und Steuercodes legt KMB fest (O-15).

## Quellen

- [WKO: Elektromobilität aus steuerlicher Sicht](https://www.wko.at/steuern/elektromobilitaet-steuerliche-sicht)
- [WKO: Vorsteuerabzug bei Pkw und Kombi](https://www.wko.at/steuern/vorsteuerabzug-bei-pkw-und-kombi)
- [EY: Steuererleichterungen für E-Autos in Betrieben](https://www.ey.com/de_at/insights/tax/elektroautos-steuererleichterungen-betriebe)
- [BMF: Strompreis 2026 für Kostenersatz](https://findok.bmf.gv.at/findok/resources/pdf/330b9944-61ce-43ac-bfb3-f2146607be9d/83928.1.1.pdf)
- [Kostenersatz 2027](https://www.ayvens.com/de-at/ueber-uns/blog/mobilitaet-und-fuhrpark/kostenersatz2027/)
- [Sachbezug E-Autos ab 2027](https://www.finanz.at/kfz/elektroauto-steuern/)
- [Fahrtenbuch Pflichtangaben](https://www.finanz.at/business/fahrtenbuch/) · [Kilometergeld](https://www.everbill.com/fahrtenbuch-muster/)
- [Elektronische Fahrtenbücher (BFH, BMF DE)](https://www.haufe.de/personal/entgelt/elektronisches-fahrtenbuch-vollstaendig-und-zeitnah-fuehren_78_492612.html)
- BAO §§ 124–132, UStG § 11 und § 12 Abs. 2 Z 2a, Sachbezugswerteverordnung § 4c: im RIS, siehe [recht/](../recht/README.md)
