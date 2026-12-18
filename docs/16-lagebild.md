# 16 Lagebild: wo welche Fahrzeuge stehen oder fahren

**Kurz:** Eine zentrale Karte zeigt allen Berechtigten, wo die Firmenfahrzeuge stehen, fahren oder laden. Sie ist nach dem Grundsatz „so genau wie nötig, so kurz wie möglich“ gebaut: nur Firmenfahrzeuge, nur während der Arbeitszeit, für Kollegen vergröbert, jeder Blick protokolliert und für den Fahrer sichtbar.

## Ansichten

| Ansicht | Für | Zeigt |
|---|---|---|
| Karte | Disposition | Position genau, Zustand (fährt, steht, lädt), Ladestand, voraussichtliche Ankunft beim Navigationsziel |
| Karte vergröbert | Kollegen | Gemeinde oder „unterwegs Richtung Oberwart“, Zustand |
| Liste | alle Berechtigten | Fahrzeug, Fahrer, Zustand, Ort, Ladestand, frei/belegt |
| Fahrzeug-Seite | Fahrer | nur das eigene Fahrzeug |
| Großbildschirm | Büro | Kachelansicht ohne Namen, nur Fahrzeug und Gemeinde |

## Sichtregeln

| Regel | Wirkung |
|---|---|
| nur Firmenfahrzeuge | Privatfahrzeuge erscheinen nie |
| Arbeitszeit | Position nur im Zeitfenster der Betriebsvereinbarung **oder** bei laufendem Clockify-Timer |
| Privatfahrt | Fahrer markiert „privat“ → Fahrzeug verschwindet aus dem Lagebild bis zum nächsten Halt |
| Pause | Fahrer kann sich für 60 Minuten ausblenden |
| Genauigkeit | Disposition exakt; Kollegen auf Gemeinde gerundet (Raster 2 km) |
| Verlauf | keine Spur im Lagebild, nur aktuelle Lage |
| Protokoll | jeder Aufruf mit Person und Zeit; Fahrer sehen „wer hat mich gesehen“ |

## Technik

- Lagestrom aus `fb-ingest` als Server-Sent Events über `fb-api`; Berechtigungen werden je Nachricht geprüft.
- Karte mit MapLibre GL JS und eigenen PMTiles (Österreich und Nachbarländer), statisch über seda; keine fremden Kacheln.
- Ankunftszeit aus Navigationsdaten des Fahrzeugs, nicht aus einem Routing-Dienst.

## Nützliche Zusätze

- „Wer ist am nächsten?“ für eine Kundenadresse (Luftlinie, nur Disposition).
- Ladeempfehlung: Fahrzeug mit niedrigem Ladestand und nächster Supercharger auf dem Weg.
- Hinweis an die Disposition, wenn ein Fahrzeug beim Kunden länger als geplant steht (nur bei laufendem Clockify-Projekt).
