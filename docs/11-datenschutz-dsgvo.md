# 11 Datenschutz (DSGVO, DSG, Arbeitsrecht)

**Kurz:** Standortverläufe sind keine „besonderen Kategorien“ nach Art. 9 DSGVO, aber hoch sensibel. Der Dienst sammelt nur, was Fahrtenbuch und Ladenachweis brauchen, hält GPS-Spuren nur 90 Tage, zeigt Privatfahrten niemandem außer dem Fahrer und protokolliert jeden Blick auf Positionen. Fahren Mitarbeiter, braucht es vorher eine Betriebsvereinbarung bzw. Zustimmung und eine Datenschutz-Folgenabschätzung.

Dieses Kapitel ist keine Rechtsberatung; Entwürfe für die nötigen Dokumente liegen in [vorlagen/](../vorlagen/).

## Rollen

| Betriebsart | Verantwortlicher | Auftragsverarbeiter | Eigenständig Verantwortliche |
|---|---|---|---|
| **A Eigenbetrieb (jetzt):** 5 eigene Fahrzeuge, Mitarbeiter fahren | Wolfgang Preier (Einzelunternehmen) als Arbeitgeber und Fahrzeughalter | Malama IT GmbH als Hosting-Standort (AVV nach Art. 28; Wolfgang Preier zeichnet auf beiden Seiten) | Tesla (eigene Fahrzeugdaten), Clockify (eigene Zeitdaten) |
| C gehosteter Dienst | jeder Kunde für seine Fahrzeuge | Betreiber des Dienstes (AVV, Unterauftragsverarbeiter offenlegen) | wie oben |

## Datenarten und Rechtsgrundlagen

| Daten | Zweck | Rechtsgrundlage |
|---|---|---|
| Fahrten mit Start, Ziel, km, Zeit | Nachweis betrieblicher Nutzung, Privatanteil, Sachbezug | Art. 6 Abs. 1 lit. c (Pflichten des Arbeitgebers bei Sachbezug und Aufzeichnung, §§ 124–132 BAO) bzw. lit. f (Steuervorteil des Unternehmers); bei Dienstnehmern zusätzlich die Dienstwagenvereinbarung (lit. b) |
| Zweck, Kunde | Fahrtenbuch | wie oben; Kundendaten minimal (Firmenname, Ort) |
| Ladevorgänge, Ladeorte | Ladenachweis, Kostenersatz, Vorsteuer | lit. c bzw. f |
| Belege | Buchhaltung | lit. c (§ 132 BAO, § 11 UStG) |
| GPS-Spur | Plausibilisierung, Fehlersuche | lit. f, 90 Tage |
| Lagebild | Disposition | lit. f mit Interessenabwägung **und** Betriebsvereinbarung bzw. Zustimmung; Widerspruchsrecht (Art. 21) |
| Fernüberwachung des Fahrzeugs | Diebstahl, Schäden | lit. f, nur Firmenfahrzeuge, nur Zustandsdaten |
| Lichtspiel, Spaßfunktionen | freiwillig | Einwilligung (lit. a), jederzeit widerrufbar |
| Zugriffsprotokoll | Sicherheit, Transparenz | lit. f und Art. 32 |

## Mitarbeiterfahrzeuge (Arbeitsrecht)

Die Erfassung von Standort und Fahrten von Beschäftigten ist eine Kontrollmaßnahme und ein System zur Verarbeitung personenbezogener Daten:

- **Mit Betriebsrat:** Betriebsvereinbarung nach § 96 Abs. 1 Z 3 bzw. § 96a Abs. 1 Z 1 ArbVG vor Inbetriebnahme. Entwurf: [vorlagen/betriebsvereinbarung-entwurf.md](../vorlagen/betriebsvereinbarung-entwurf.md).
- **Ohne Betriebsrat:** schriftliche Zustimmung jedes Beschäftigten (§ 10 AVRAG), jederzeit mit Frist kündbar; Entwurf in [vorlagen/fahrerinformation.md](../vorlagen/fahrerinformation.md).
- **Grundsätze:** keine Leistungs- oder Verhaltensbewertung (Geschwindigkeit, Fahrstil), keine Ortung außerhalb der Arbeitszeit, Privatfahrten nur als km, Einsicht in alle eigenen Daten und in das Zugriffsprotokoll.
- **Gemeinsam genutzte Fahrzeuge:** Weil jeder jedes Fahrzeug fahren darf, trennt der Dienst strikt nach Person, nicht nach Fahrzeug. Wer ein Fahrzeug übernimmt, sieht nicht, wohin der Vorfahrer gefahren ist; sichtbar sind nur Ladestand, Kilometerstand und Zustand. Der Fahrzeug-Verlauf als Ganzes steht nur auf der Fahrzeugseite der Verwaltung, jeder Zugriff darauf wird protokolliert; jeder Fahrer sieht auf seiner Fahrerseite nur die eigenen Fahrten ([09](09-anmeldung-zugriffsschutz.md#seiten-und-rechte)).
- **Fahrer-Check-in** ist eine Verarbeitung zur Zuordnung von Fahrten; ihr Zweck ist auf Fahrtenbuch, Sachbezug und Schadenszuordnung begrenzt ([09](09-anmeldung-zugriffsschutz.md#fahrer-check-in)).
- **Betriebsrat:** besteht keiner (O-26 erledigt). Alle Fahrer haben schriftlich nach § 10 AVRAG zugestimmt; die Zustimmungen werden mit Datum und Fassung der Fahrerinformation abgelegt, eine neue Fassung braucht eine neue Zustimmung.
- **Privatfahrten** werden wie dienstliche Fahrten aufgezeichnet, weil der Sachbezug ab 2027 von den Privat-km abhängt. Für Mitarbeiter sichtbar sind ihre eigenen Fahrten vollständig; in Auswertungen für die Verwaltung erscheinen Privatfahrten nur als km je Fahrer und Monat, Orte nur bei begründeter Einsicht mit Protokoll.

## Datenschutz-Folgenabschätzung

Eine systematische Erfassung von Standortdaten Beschäftigter erfordert nach unserer Einschätzung eine DSFA nach Art. 35 DSGVO; die Verordnung der Datenschutzbehörde über Verarbeitungen, für die eine DSFA durchzuführen ist (DSFA-V), ist vor Inbetriebnahme zu prüfen. Skizze: [vorlagen/dsfa-skizze.md](../vorlagen/dsfa-skizze.md). Da Mitarbeiter fahren, ist die DSFA vor Inbetriebnahme durchzuführen.

## Datenschutz durch Technik (Art. 25)

| Maßnahme | Wo |
|---|---|
| Nur nötige Telemetrie-Felder, Position nur während der Fahrt im 10-s-Takt | [03](03-tesla-schnittstellen.md) |
| GPS-Spur 90 Tage, danach nur Start und Ziel | [05](05-datenmodell-journal.md) |
| Privatfahrten: Verwaltung sieht nur Datum und km; Export mit Ort/PLZ | [06](06-fahrtenbuch-logik.md) |
| Nutzlast im Journal je Jahr verschlüsselt, Löschung durch Schlüsselvernichtung | [05](05-datenmodell-journal.md) |
| Keine Fremddienste für Adressen, Karten, Analyse, keine Tracking-Cookies | [04](04-architektur.md) |
| Zugriffsprotokoll und „Wer hat mich gesehen?“ | [09](09-anmeldung-zugriffsschutz.md) |
| Lagebild nur während der Arbeitszeit oder bei laufendem Clockify-Timer | [16](16-lagebild.md) |
| Öffentliches Transparenz-Log enthält nur einen Hash je Tag | [05](05-datenmodell-journal.md) |

## Löschkonzept

| Daten | Frist | Verfahren |
|---|---|---|
| Rohsignale | 90 Tage | Monatspartition löschen |
| GPS-Spur | 90 Tage | Partition löschen |
| Ladeleistung im Zeitverlauf | 2 Jahre | Partition löschen |
| Fahrten, Ladevorgänge, Zweck, Belege, Exporte | 7 Jahre ab Ende des Kalenderjahres (§ 132 BAO), länger bei offenem Abgaben- oder Gerichtsverfahren | Jahresschlüssel vernichten, WORM-Frist läuft ab |
| Zugriffsprotokoll | 2 Jahre | Partition löschen |
| Benutzer und Passkeys | Austritt + 30 Tage | sperren löscht Passkeys und Sitzungen sofort; ganz löschen geht nur ohne Fahrten und Zugriffe ([09](09-anmeldung-zugriffsschutz.md#personen-sperren-und-löschen)), sonst bleibt der Name bis zum Ende der Aufbewahrung |
| Mail-Postfach Belege | nach Import und Prüfung 30 Tage | löschen |

## Rechte der Betroffenen

| Recht | Umsetzung |
|---|---|
| Auskunft (Art. 15), Übertragbarkeit (Art. 20) | Knopf „Meine Daten“: JSON und PDF |
| Berichtigung (Art. 16) | Korrektur-Ereignis; Original bleibt (Aufbewahrungspflicht) |
| Löschung (Art. 17) | eingeschränkt durch Aufbewahrungspflicht (Art. 17 Abs. 3 lit. b); Lagebild-, Spur- und Spaßdaten sofort |
| Widerspruch (Art. 21) | Lagebild für die eigene Person abschalten, solange keine zwingenden Gründe überwiegen |
| Information (Art. 13) | [vorlagen/datenschutzinformation.md](../vorlagen/datenschutzinformation.md) |

## Weitere Pflichten

- **Verzeichnis der Verarbeitungstätigkeiten (Art. 30):** Eintrag in [vorlagen/verarbeitungsverzeichnis.md](../vorlagen/verarbeitungsverzeichnis.md).
- **Datenpanne (Art. 33, 34):** Meldung an die Datenschutzbehörde binnen 72 Stunden; Ablauf in [21](21-betrieb.md#notfall).
- **Auftragsverarbeitung:** AVV zwischen Wolfgang Preier (Einzelunternehmen) und Malama IT GmbH (zeichnet Wolfgang Preier als Geschäftsführer), ggf. mit dem Mail-Anbieter; im Hosting-Fall Muster-AVV für Kunden.
- **Drittländer:** Der Dienst selbst überträgt nichts in Drittländer. Tesla und Clockify sind eigene Anbieter; für Clockify Datenregion EU wählen und Vertrag, Unterauftragsverarbeiter und Übermittlungsgrundlage prüfen (O-17).
- **Cookies (§ 165 TKG 2021):** nur technisch notwendige Cookies, daher kein Einwilligungsbanner.
- **Tesla-Bedingungen:** Drittanbieter-Apps dürfen nur die Datenkategorien anfordern, die sie brauchen; Nutzer sehen und widerrufen den Zugriff in der Tesla-App.
