# 01 Anforderungen

Jede Anforderung hat eine Kennung, eine Stufe ([00](00-uebersicht.md#stufen)) und eine Quelle. „Muss“ gilt für die genannte Stufe; Erweiterungen sind „Kann“.

## Fachlich

| Kennung | Anforderung | Stufe | Muss/Kann | Quelle |
|---|---|---|---|---|
| F-01 | Jede Fahrt wird automatisch mit Beginn und Ende (Zeit, Position, Adresse, Geozone, Kilometerstand, Ladestand) erfasst. | S1 | Muss | Vorgabe, Finanzamt |
| F-02 | Die Distanz kommt aus dem Kilometerstand des Fahrzeugs, nicht aus GPS. | S1 | Muss | Finanzamt |
| F-03 | Der Kilometerstand ist lückenlos; Sprünge erzeugen eine Lückenfahrt, die ergänzt werden muss. | S1 | Muss | Finanzamt |
| F-04 | Zu jeder Fahrt gibt es Kategorie (betrieblich, privat, Arbeitsweg), Zweck und Kunde; Privatfahrten ohne Zweck. | S1 | Muss | Finanzamt |
| F-05 | Zweck-Vorschläge aus Geozonen, Navigationsziel, Kalender und Clockify. | S1/S4 | Muss/Kann | Vorgabe |
| F-06 | Offene Fahrten werden täglich erinnert; nach 7 Tagen als „verspätet ergänzt“ gekennzeichnet. | S1 | Muss | Finanzamt (zeitnah) |
| F-07 | Fahrten lassen sich zu Reisen zusammenfassen, ohne die Einzelfahrten zu verändern. | S1 | Muss | Praxis |
| F-08 | Korrekturen nur als neues Ereignis mit Grund, Person und Zeit; das Original bleibt sichtbar. | S1 | Muss | Finanzamt |
| F-09 | Jeder Ladevorgang wird mit Beginn, Ende, Ort, Ladeart, kWh ins Fahrzeug und Ladestand erfasst. | S2 | Muss | Vorgabe |
| F-10 | Supercharger-Sitzungen und Rechnungs-PDFs werden täglich abgeholt und dem Ladevorgang zugeordnet. | S2 | Muss | Vorgabe |
| F-11 | Abo- und Fremdlader-Rechnungen kommen per Mail-Import oder Upload und werden zugeordnet. | S2 | Muss | Vorgabe |
| F-12 | Heimladen wird je Monat in kWh ausgewiesen, mit dem BMF-Satz bzw. eigenem Tarif bewertet. | S2 | Muss | Sachbezugswerte-VO |
| F-13 | Export Fahrtenbuch je Monat und Jahr (PDF/A-3b mit eingebettetem CSV), Ladeaufstellung, Belegpaket, BMD-Übergabe. | S1/S2 | Muss | Finanzamt, KMB |
| F-14 | Fahrzeugbefehle nur nach den Rechtestufen in [08](08-schreibzugriffe-befehle.md). | S3 | Muss | Sicherheit |
| F-15 | Eingabe von Zweck und Kunde im Fahrzeug-Browser, nur im Stand. | S3 | Kann | Vorgabe |
| F-16 | PWA und später native Apps für iPhone und Android mit Passkey. | S3/S5 | Muss/Kann | Vorgabe |
| F-17 | Clockify: Projekte und Kunden übernehmen, laufende Timer für Zweck-Vorschläge nutzen, optional Fahrzeit als Zeiteintrag. | S4 | Kann | Vorgabe |
| F-18 | Lagebild: wo welche Firmenfahrzeuge stehen oder fahren, mit Sichtregeln. | S5 | Kann | Vorgabe |
| F-19 | Fernüberwachung von Diensten und Fahrzeugzuständen mit Alarmen. | S4 | Kann | Vorgabe |
| F-20 | Gemeinsames Lichtspiel mehrerer Fahrzeuge koordinieren. | S5 | Kann | Vorgabe |
| F-21 | 5 Fahrzeuge, mehrere Fahrer, jeder darf jedes Fahrzeug fahren; jeder Fahrer sieht nur seine Fahrten, die Verwaltung alle betrieblichen Fahrten. | S1 | Muss | Ausgangslage, Datenschutz |
| F-22 | Datenauskunft und Datenexport für Betroffene (Art. 15 und 20 DSGVO) per Knopfdruck. | S1 | Muss | DSGVO |
| F-23 | Jede Fahrt ist einer Person zugeordnet (Fahrer-Check-in); nicht zugeordnete Fahrten sind sichtbar und müssen geklärt werden. | S1 | Muss | Ausgangslage, Sachbezug |
| F-24 | Privat-km und Sachbezugsgrundlage je Fahrer und Monat. | S1 | Muss | Sachbezugswerte-VO |
| F-25 | Fahrtenschreiber-Export je Fahrer und Fahrzeug nach dem Vorbild von Anhang IC ([19](19-weitere-ideen.md#i-19-fahrtenschreiber-export-wie-beim-lkw)). | S4 | Muss | Vorgabe |
| F-26 | CRA-Unterlagen je Release (SBOM, VEX, Risikobewertung, Matrix) und Versiegelung bei ppc-sealservice. | S1 | Muss | Vorgabe, CRA |

## Nichtfunktional

| Kennung | Anforderung | Messgröße |
|---|---|---|
| N-01 | Unveränderlichkeit: UPDATE und DELETE im Journal scheitern auch für Administratoren | Test T-JOU-01 |
| N-02 | Nachweisbarkeit: jeder Export prüfbar gegen Journal und öffentliches Siegel | Prüfprogramm |
| N-03 | Vollständigkeit: kein Verlust bei Funkloch bis 40 Minuten; danach, solange der Puffer reicht ([03](03-tesla-schnittstellen.md#fleet-telemetry)), sonst Lückenfahrt | Wiedergabetest |
| N-04 | Kosten: Tesla-Gebühren je Fahrzeug unter dem monatlichen Rabatt | Monatsbericht |
| N-05 | Verfügbarkeit des Empfangs: 99 % im Monat; Ausfälle puffert das Fahrzeug | Probe |
| N-06 | Datenhaltung in der EU, eigene Server oder Malama | Betrieb |
| N-07 | Keine Fremddienste für Adressen, Karten, Analyse | Prüfung der Abhängigkeiten |
| N-08 | Oberflächen auf Deutsch (maßgeblich) und Englisch, vorbereitet für 20 weitere EU-Sprachen ([26](26-sprachen.md)); barrierearm nach WCAG 2.2 AA | Tests T-SPR, Prüfung mit axe-core |
| N-09 | Rust für eigene Dienste, JavaScript nur im Browser, kein Python und kein PHP | Code-Review |
| N-10 | Wiederherstellung aus Sicherung in unter 4 Stunden, Datenverlust höchstens 5 Minuten | Wiederherstellungsprobe |
| N-11 | Aufbewahrung 7 Jahre lesbar und prüfbar, auch nach Wechsel der Software | Archivformat PDF/A, CSV, JSON |
| N-12 | Keine Abhängigkeit zu anderen Repositories; übernommener Code liegt als Kopie vor | `Cargo.toml` ohne Git- oder Fremdpfade, [crates/HERKUNFT.md](../crates/HERKUNFT.md) |
| N-13 | Betrieb an zwei Standorten (Malama, Büro), Umschalten unter 30 Minuten | Umschaltprobe je Quartal |
| N-14 | Web-Client nur statisch über seda, aktive Dienste nur hinter sedat | Konfigurationsprüfung |
