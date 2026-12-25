# 14 Apps und Oberflächen

**Kurz:** Die Web-Oberfläche ist ein statischer Client, den seda ausliefert; alle Daten holt er über `/api` von `fb-api` hinter sedat. Zuerst diese Web-Oberfläche, die als PWA auf iPhone, Android und Windows installiert wird; sie deckt Passkeys, Push und den Alltag ab. Native Apps folgen in Stufe 5 für das, was eine PWA nicht kann: Widgets, Sprachbefehle, Live-Aktivitäten beim Laden. Dazu kommt eine eigene Seite für den Fahrzeug-Browser, die nur im Stand bedienbar ist.

## Übersicht

| Oberfläche | Stufe | Zweck | Technik |
|---|---|---|---|
| Web-Client | S1 | alles: Fahrten, Zweck, Fahrer-Check-in, Belege, Exporte, Verwaltung | **statischer Client in seda** ([client/](../client/), HTML/CSS/JavaScript-Module ohne Bauwerkzeug und ohne Fremdpakete, **seit 0.10.0**), spricht nur mit `/api` hinter sedat |
| PWA | S3 | Alltag auf dem Handy, Push-Erinnerungen | dieselbe Web-Oberfläche mit Manifest, Service Worker, Web Push (iOS ab 16.4 bei installierter PWA) |
| Fahrzeug-Seite `/auto` | S3 | Zweck und Kunde direkt im Auto setzen | große Schaltflächen, dunkles Design, Gerätezeichen ([09](09-anmeldung-zugriffsschutz.md)) |
| iPhone-App | S5 | Widgets, Kurzbefehle, Live-Aktivität | SwiftUI, Rust-Kern über UniFFI |
| Android-App | S5 | Widgets, Schnellkachel, laufende Benachrichtigung | Jetpack Compose, Rust-Kern über UniFFI |
| Verwaltung | S1 | Stammdaten, Benutzer, Not-Aus | Web, Stufe 4 nur im VPN |

Die native Technik folgt der Entscheidung O-50 aus ShopPlan (SwiftUI und Jetpack Compose mit gemeinsamem Rust-Kern), damit beide App-Projekte denselben Aufbau haben.

## Hauptseiten

1. **Heute:** offene Fahrten mit Vorschlag, ein Tipp zum Bestätigen; laufender Ladevorgang; Hinweise (fehlender Beleg, Lückenfahrt).
2. **Fahrten (Fahrerseite):** eigene Fahrten mit Fahrzeug, Filter, Reise bilden, Texte, Ziel und privat/beruflich ändern, Fahrt hinzufügen oder „ignorieren“ bis zum Monatsabschluss; das Fahrzeug ist nicht änderbar.
3. **Laden:** Ladevorgänge mit Ort, kWh, Kosten, Beleg.
4. **Belege:** Prüfliste, Upload (auch Foto), Zuordnung.
5. **Auswertung:** Monat, Jahr, Privatanteil, Kosten je 100 km.
6. **Fahrzeug:** Zustand, erlaubte Befehle ([08](08-schreibzugriffe-befehle.md)).
7. **Meine Daten:** Export, Zugriffsprotokoll, Geräte und Passkeys.
8. **Verwaltung:** je Fahrzeug eine Fahrzeugseite (alle Fahrten, Fahrer und Stammfahrer änderbar bis zum Abschluss), Monatsabschluss, Fahrer, Geozonen, Kunden, Tarife, Integrationen.

## Seite im Fahrzeug

| Punkt | Festlegung |
|---|---|
| Adresse | `tfb.ppc.at/auto`, als Lesezeichen im Fahrzeug |
| Bedienung | nur in Parkstellung; der Server prüft den aktuellen Gang. Während der Fahrt nur „Gute Fahrt“ und nichts zum Tippen (KFG § 102 Abs. 3: Ablenkung vermeiden) |
| Inhalt | „Letzte Fahrt nach <Ort>: Zweck?“ mit drei Vorschlägen, Kunde suchen, Privat; Ladevorgang läuft; nächster Termin aus dem Kalender mit Knopf „ans Navi“ |
| Gestaltung | große Ziele (mindestens 64 px), hoher Kontrast, keine Animationen, Bildschirmbreite des Fahrzeugs |
| Sicherheit | Gerätezeichen nur für dieses Fahrzeug, keine Befehle außer „Ziel ans Navi“, keine vergangenen Positionen |
| Weiter am Handy | QR-Code öffnet dieselbe Fahrt in der App |

Der Fahrzeug-Browser ist Chromium-basiert und wird mit Software-Updates laufend geändert; Eltern- und Firmenkontrollen können ihn sperren. Die Seite ist deshalb eine Ergänzung, nie der einzige Weg.

## Native Apps: was sie zusätzlich können

| Funktion | iPhone | Android |
|---|---|---|
| Widget „offene Fahrten“ mit Bestätigen-Knopf | WidgetKit, interaktive Widgets | Glance-Widget |
| Sprachbefehl „Letzte Fahrt war für Kunde Huber“ | App Intents, Siri, Kurzbefehle | App Actions |
| Live-Aktivität beim Laden (Ladestand, Restzeit, Kosten) | Live Activities, Dynamic Island | laufende Benachrichtigung |
| Schnellzugriff | Steuerzentrale, Action Button | Schnelleinstellungs-Kachel |
| NFC-Aufkleber im Auto: Handy ranhalten → aktuelle Fahrt öffnen | Kurzbefehl-Automation bzw. App Clip | NFC-Intent |
| Beleg fotografieren | VisionKit, als PDF/A | ML Kit Dokumentscanner (lokal) |

Regeln: keine Analyse-SDKs, keine Werbe-ID, Push ohne Personendaten, Daten nur im Schlüsselbund bzw. Keystore, Kontolöschung in der App, Datenschutzangaben in den Stores, Domain-Verknüpfung für Passkeys über `apple-app-site-association` und `assetlinks.json`.

## Sprachen

Web-Client, Fahrzeug-Seite und Apps verwenden die Sprachliste aus [texte/sprachen.json](../texte/sprachen.json) und legen ihre Texte wie die Website in `texte/` ab, nie im Programmcode. Deutsch und Englisch sind Pflicht für jedes Release; fehlt ein Text in einer anderen Sprache, erscheint Englisch. Nach der Anmeldung gilt die Sprache aus dem Benutzerprofil, davor die Browsersprache. Exporte für Finanzamt und KMB bleiben deutsch. Details in [Kapitel 26](26-sprachen.md).

## Barrierefreiheit

WCAG 2.2 AA: Tastaturbedienung, Kontrast, Beschriftungen, keine Information nur über Farbe, Prüfung mit axe-core in der CI ([20](20-tests-qualitaet.md)).
