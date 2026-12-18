# Skizze: Datenschutz-Folgenabschätzung (Art. 35 DSGVO)

## 1. Beschreibung

Automatische Erfassung von Fahrten und Ladevorgängen der Firmenfahrzeuge über Tesla Fleet Telemetry; Fahrtenbuch, Ladenachweis, optionales Lagebild und Fernüberwachung. Architektur und Datenflüsse: Kapitel 4 des Plans.

## 2. Notwendigkeit und Verhältnismäßigkeit

| Frage | Antwort |
|---|---|
| Ist der Zweck legitim? | ja, steuerliche Nachweispflichten und Kostenersatz |
| Geht es milder? | manuelles Fahrtenbuch: fehleranfällig, vom Finanzamt häufiger verworfen; Standort nur bei Start und Ziel reicht für das Fahrtenbuch, die Spur dient nur der Plausibilisierung und ist auf 90 Tage begrenzt |
| Datenminimierung | nur nötige Telemetrie-Felder; Privatfahrten vergröbert |
| Speicherbegrenzung | Löschkonzept Kapitel 11 |

## 3. Risiken für Betroffene

| Risiko | Eintritt | Schwere | Maßnahme | Restrisiko |
|---|---|---|---|---|
| Bewegungsprofil wird missbraucht (Überwachung, Stalking) | mittel | hoch | Rollen, Zugriffsprotokoll, „Wer hat mich gesehen?“, Lagebild nur Arbeitszeit | gering |
| Abfluss durch Angriff | gering | hoch | Kapitel 10 | gering |
| Leistungskontrolle durch die Hintertür | mittel | mittel | keine Geschwindigkeitsauswertung, Betriebsvereinbarung | gering |
| Rückschluss auf Privatleben aus Privatfahrten | mittel | hoch | Verwaltung sieht nur km | gering |
| Fehlerhafte Daten führen zu Steuernachteil | gering | mittel | Lückenfahrten, Korrekturen, Prüfprogramm | gering |

## 4. Ergebnis

<Bewertung, Freigabe durch …, Datum, Überprüfung jährlich>
