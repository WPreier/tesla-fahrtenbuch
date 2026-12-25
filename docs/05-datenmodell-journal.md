# 05 Datenmodell und Journal

**Kurz:** Alles Steuerrelevante ist ein Ereignis im Journal (nur anhängen, Hash-Kette, Tagessiegel). Fahrten, Ladevorgänge und Fahrtenbuch sind Sichten, die jederzeit aus dem Journal neu berechnet und dagegen geprüft werden. Personenbezogene Inhalte im Journal sind je Jahr verschlüsselt, damit sie nach Ablauf der Aufbewahrung gelöscht werden können, ohne die Kette zu brechen.

## Schemata

| Schema | Tabelle | Inhalt | Ändern | Löschen |
|---|---|---|---|---|
| `journal` | `ereignis` | jedes fachliche Ereignis, `prev_hash`, `hash` | nie | nie (Inhalt per Schlüssellöschung, siehe unten) |
| `journal` | `siegel` | Tagessiegel | nie | nie |
| `journal` | `jahresschluessel` | verschlüsselte Datenschlüssel je Jahr und Mandant | nie | Schlüssel nach Frist vernichten |
| `roh` | `signal` | Telemetrie-Nachricht im Original, verschlüsselt, Monatspartition | nie | nach 90 Tagen |
| `roh` | `zustand` | Zustand der Fahrterkennung, verschlüsselt, eine Zeile | mit jeder Nachricht | – |
| `roh` | `zurueckgestellt` | Buchungen, die das Journal abgelehnt hat ([unten](#zurückgestellte-buchungen)), verschlüsselt | nie | nach Klärung durch die Verwaltung (Werkzeug folgt) |
| `fahrt` | `fahrt`, `reise` | Sicht aus dem Journal | Neuaufbau | mit dem Journal |
| `fahrt` | `position` | GPS-Spur je Fahrt | nie | nach 90 Tagen |
| `laden` | `ladevorgang`, `messpunkt` | Sicht bzw. Messwerte | Neuaufbau / nie | Messpunkte nach 2 Jahren |
| `beleg` | `dokument`, `zuordnung` | PDF-Metadaten, SHA-256, WORM-Pfad | nie | mit Aufbewahrungsfrist |
| `stamm` | `fahrzeug`, `fahrer`, `geozone`, `kunde`, `tarif`, `abo`, `mandant` | Stammdaten mit gültig von/bis | neue Fassung | nach Frist |
| `zugang` | `person`, `passkey`, `sitzung`, `einladung` | Anmeldung, ohne Namen; Zeichen und PIN nur als Hash (seit 0.10.0) | ja | Passkeys und Sitzungen beim Sperren |
| `fahrer` | `checkin` | wer hat wann welches Fahrzeug übernommen (Quelle: NFC, Fahrzeug-Seite, App, Verwaltung) | nie (nur über Journal) | 7 Jahre |
| `protokoll` | `zugriff` | wer hat wann welche Fahrt, Position oder Lagebild gesehen | nie | nach 2 Jahren |

Die Sichten `fahrt` und `stamm` sind seit 0.10.0 keine Tabellen: `fb-sicht` berechnet sie im Speicher aus dem Journal, damit Namen, VIN und Orte nirgends unverschlüsselt liegen. Bei fünf Fahrzeugen sind das wenige tausend Fahrten im Jahr. **Folge:** Mit dem Jahresschlüssel verschwinden auch die Stammdaten dieses Jahres; vor dem Vernichten müssen die noch gültigen neu gebucht werden.

## Ereignisarten (Journal v1)

| Ereignis | Auslöser | Wichtige Felder |
|---|---|---|
| `FAHRT_BEGONNEN` | `fb-ingest` | VIN, Zeit, Position, km-Stand, Ladestand, Quelle-Signal-IDs |
| `FAHRT_BEENDET` | `fb-ingest` | Bezug, Zeit, Position, Adresse, Geozone, km-Stand, Energie |
| `FAHRER_ANGEMELDET` / `FAHRER_ABGEMELDET` | Fahrer, Verwaltung | Fahrzeug, Person, Quelle, Zeit |
| `STAMMFAHRER_GESETZT` | Verwaltung | Fahrzeug, Person, gültig ab |
| `FAHRER_ZUGEORDNET` | Regel, Verwaltung | Fahrt, Person, Quelle (Stammfahrer, Check-in, Clockify, Nachtrag) |
| `FAHRT_HINZUGEFUEGT` | Fahrer, Verwaltung | Fahrzeug, Fahrer, Zeit, Start, Ziel, km, Kennzeichen „manuell“ |
| `FAHRT_IGNORIERT` / `FAHRT_WIEDER_AUFGENOMMEN` | Fahrer, Verwaltung | Fahrt, Grund |
| `ZIEL_GEAENDERT` | Fahrer, Verwaltung | Fahrt, Name/Adresse alt und neu (Koordinaten unverändert) |
| `LUECKE_ERKANNT` | `fb-ingest` | km-Stand vorher/nachher, Zeitraum |
| `ZWECK_GESETZT` | Fahrer, Regel | Fahrt, Kategorie, Zweck, Kunde, Regel eines übernommenen Vorschlags (seit 0.14.0) |
| `REISE_GEBILDET` | Fahrer | Fahrten, Zweck |
| `KORREKTUR` | Fahrer, Verwaltung | Bezug, alt, neu, Grund |
| `LADEN_BEGONNEN` / `LADEN_BEENDET` | `fb-ingest` | Ort, Ladeart, kWh, Ladestand, Leistung |
| `SUPERCHARGER_SITZUNG` | `fb-fleet` | VIN, Tesla-Sitzungs-ID, Beginn, Ende, Ort, Wh, Betrag in Cent, Posten, Kennungen der Rechnungen (seit 0.13.0) |
| `LADUNG_HINZUGEFUEGT` / `LADUNG_STORNIERT` | Fahrer, Verwaltung | VIN, Beginn, Art, Ort, Wh, Cent / Grund (seit 0.15.0) |
| `BELEG_ERFASST` | `fb-belege` | Art, Aussteller, Nummer, Betrag, USt, SHA-256 |
| `BELEG_ZUGEORDNET` | Regel, Fahrer | Beleg, Ladevorgang bzw. Abo-Zeitraum |
| `BEFEHL_ANGEFORDERT` / `BEFEHL_ERGEBNIS` | `fb-befehl` | Person, Befehl, Parameter, Stufe, Ergebnis |
| `TELEMETRIE_KONFIGURIERT` | Verwaltung | Felder, Takt, Signatur |
| `MONAT_ABGESCHLOSSEN` | Verwaltung | Monat, Anzahl Ereignisse, Monatssiegel, Zeitstempel |
| `EXPORT_ERSTELLT` | `fb-api` mit `fb-export` | Format, Monat, Fahrzeug oder Person, SHA-256 von PDF und CSV, Journal-Stand; nur für abgeschlossene Monate, jede Datei einmal (seit 0.11.0) |
| `STAMMDATEN_GEAENDERT` | Verwaltung | Tabelle, alt, neu |
| `ZUGANG_GEAENDERT` | Verwaltung | Benutzer, Rolle, Passkey hinzugefügt/entfernt |
| `VERMERK` | Verwaltung | Bezug, Text; die einzige Art, die sich auf einen abgeschlossenen Monat beziehen darf |
| `SCHLUESSEL_VERNICHTET` | Verwaltung nach Fristende | Mandant, Jahr, Grund |

## Hash-Vertrag

Grundlage ist `fb-journal` (Kopie von `ppc-journal`, [HERKUNFT](../crates/HERKUNFT.md)): kanonisches JSON nach RFC 8785, Kette und Merkle-Baum nach RFC 9162. Für das Fahrtenbuch wird der Vertrag als eigene Version `fb/1` erweitert: `hash = SHA-256(prev_hash ‖ kanon(kopf) ‖ SHA-256(nutzlast_chiffrat))`, damit der Hash das Chiffrat abdeckt ([Löschen](#löschen-trotz-unveränderlichkeit-adr-007)). Testvektoren: [fb/1](../testdaten/journal-vektoren-fb1.json), dazu die des [Ursprungs](../testdaten/journal-vektoren-v1.json).

| Teil | Festlegung in `fb/1` |
|---|---|
| Kopf | `belege`, `bezug`, `event_id`, `mandant`, `monat`, `schema`, `seq`, `typ`, `v`, `zeit_us`. **Keine Personendaten:** Person, Fahrzeug und Ort stehen nur im verschlüsselten Inhalt |
| Chiffrat | 24 Byte Nonce ‖ XChaCha20-Poly1305 ‖ Prüfwert; als Zusatzdaten sind `bezug`, `event_id`, `mandant`, `monat`, `schema`, `typ` und `v` gebunden, damit kein Inhalt unter einen anderen Kopf geschoben werden kann |
| Datenschlüssel | je Mandant und Jahr (aus `monat`), mit dem Hauptschlüssel verschlüsselt in `journal.jahresschluessel` |
| Zahlen | nur ganze Zahlen (Meter, Wattstunden, Cent); Gleitkomma wird abgelehnt |

Das unabhängige Prüfprogramm ist `fb-verify`. Es prüft heute Kette, doppelte Ereignisse, Bezüge und dass nichts zu einem abgeschlossenen Monat dazukommt; mit der Fahrterkennung kommen die übrigen Fahrtenbuch-Regeln dazu (lückenloser km-Stand, keine Fahrt ohne Ende, jede Fahrt mit Fahrer, kein Ereignis zu einem abgeschlossenen Monat, Koordinaten nie geändert).

## Schutz in der Datenbank

Wie in ShopPlan Kap. 06 auf PostgreSQL getestet:

- Rollen: `fb_ledger` (darf nur die Funktion `journal.buchen` aufrufen, kein direktes INSERT), `fb_ingest` (dieselbe Funktion, aber nur für Fahrt-, Lücken- und Ladeereignisse; dazu Schema `roh`), `fb_api` (dieselbe Funktion, aber nur für Eingaben von Personen; dazu Schemata `zugang` und `protokoll`), `fb_core` (lesen), `fb_verify` (lesen), `fb_migrate` (Eigentümer, ohne Login).
- Trigger verhindern UPDATE, DELETE und TRUNCATE auch für Superuser.
- Event-Trigger blockieren DDL und DROP im Schema `journal`, außer mit gesetztem Migrations-Schalter.
- Bekannte Grenze: Ein Superuser kann das Schutz-Schema selbst entfernen. Das fällt über das nächste Siegel und das öffentliche Transparenz-Log auf.

## Zurückgestellte Buchungen

Meldet ein Fahrzeug eine Fahrt zu einem Monat, der schon abgeschlossen ist (es war dann über zwei Wochen ohne Netz), lehnt das Journal sie ab. `fb-ingest` legt sie nach `roh.zurueckgestellt`, meldet einen Alarm und arbeitet weiter; sonst hielte diese eine Nachricht alle folgenden Fahrten auf. Die Verwaltung klärt den Fall mit einem `VERMERK`.

## Löschen trotz Unveränderlichkeit (ADR-007)

Das Journal darf nie geändert werden, personenbezogene Daten müssen nach Ablauf der Aufbewahrung aber weg (Art. 5 Abs. 1 lit. e und Art. 17 DSGVO).

1. Die Nutzlast jedes Ereignisses wird mit dem Datenschlüssel seines Jahres und Mandanten verschlüsselt (XChaCha20-Poly1305).
2. Der Hash deckt das Chiffrat ab, nicht den Klartext. Die Kette bleibt also prüfbar, auch wenn der Klartext nicht mehr lesbar ist.
3. Die Datenschlüssel liegen verschlüsselt unter einem Hauptschlüssel im TPM bzw. HSM.
4. Nach Ende der Frist (7 Jahre ab Ende des Kalenderjahres, länger bei offenem Verfahren) wird der Jahresschlüssel vernichtet; das ist selbst ein Journal-Ereignis.
   Die Datenbank lehnt das vor Ablauf der 7 Jahre ab.
   **Sicherungen beachten:** Ein vernichteter Schlüssel steckt noch in älteren Sicherungen und bis zum nächsten `VACUUM` in den Datenbankdateien. Endgültig gelöscht ist erst, wenn auch die letzte Sicherung mit diesem Schlüssel abgelaufen ist; die Aufbewahrung von pgBackRest muss deshalb begrenzt sein.
5. Exporte im WORM-Speicher haben dieselbe Frist als Object-Lock-Dauer und laufen danach ab.

## Siegel und Datenschutz

Siegel und Transparenz-Log laufen **lokal** im `fb-siegeldienst` (Vorlage `seal-api`, Log `fb-log`, beides kopiert aus ppc-sealservice). ppc-sealservice selbst wird für Fahrtenbuchdaten nicht genutzt, nur für CRA-Unterlagen ([ADR-014](../adr/README.md#adr-014-siegel-und-transparenz-lokal)).

1. Täglich um 00:05 bildet `fb-ledger` die Merkle-Wurzel des Vortags; `fb-signer` signiert das Siegel (Ed25519 + ML-DSA-65).
2. `fb-siegeldienst` trägt **nur die Wurzel** ins lokale Transparenz-Log ein (C2SP tlog-tiles) und holt einen qualifizierten Zeitstempel (`fb-zeitstempel`).
3. Der signierte Checkpoint liegt öffentlich über seda unter `/log/`. Ein Siegel verrät über die Zahl der Ereignisse, ob Fahrzeuge gefahren sind; deshalb enthält das öffentliche Log je Tag genau einen Eintrag, nie Zahlen oder Zeiten einzelner Ereignisse.
4. Das vollständige Siegel, der Zeitstempel und der Checkpoint liegen in der WORM-Ablage beider Standorte.

## Belege

Dateien liegen unter ihrem SHA-256 in der WORM-Ablage mit Object Lock im Compliance-Modus (`fb-worm`), Frist 7 Jahre. Die Datenbank hält Metadaten und Hash. Vor der Ablage: PDF-Prüfung (Größe, Struktur, keine aktiven Inhalte, kein JavaScript), Virenscan mit ClamAV.
