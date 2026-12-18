# 18 Gemeinsames Lichtspiel

**Kurz:** Teslas „Light Show“ lässt Lichter, Spiegel und Türen eines Fahrzeugs zu Musik spielen. Mehrere Fahrzeuge laufen synchron, wenn alle dieselbe Show zum selben Zeitpunkt planen. Die Fleet API kann eine Show **nicht** starten. Der Dienst übernimmt deshalb alles drumherum: Einladung, Verteilung der Dateien je Fahrzeug, Aufstellung auf dem Platz, gemeinsamer Countdown und eine Checkliste für den Start am Fahrzeug.

## Was Tesla vorgibt

- Eigene Shows entstehen in xLights; je Show eine `.fseq`-Datei und eine passende `.wav`- oder `.mp3`-Datei im Ordner `LightShow` eines USB-Sticks (exFAT, FAT32, ext3/4; nicht NTFS).
- Mehrere Shows auf einem Stick sind ab Fahrzeugsoftware 2023.44.25 möglich; gestartet oder geplant wird im Fahrzeug unter Toybox → Light Show.
- Seit dem Update vom Dezember 2024 lassen sich koordinierte Shows für bis zu acht Fahrzeuge gestalten; jede Variante ist eine eigene Datei für ein bestimmtes Fahrzeug. Starten, Planen und Stoppen geht auch über die Tesla-App.
- Unterstützt: Model S und X ab 2021, Model 3, Model Y, Cybertruck.

## Ablauf im Dienst

1. **Show anlegen:** Name, Datum, Uhrzeit, Ort, Varianten (1 bis 8), Dateien hochladen (geprüft mit eigenem Validator in Rust: Kanalzahl, Länge, Format).
2. **Einladen:** Fahrer und Gäste per Link; Gäste brauchen kein Konto, nur Name und Fahrzeugmodell (Einwilligung, Löschung 7 Tage nach der Show).
3. **Zuteilen:** jede Teilnahme bekommt Variante und Platz; Platzplan als Skizze (Reihe, Ausrichtung).
4. **Dateien holen:** Download-Paket je Teilnahme mit genau der richtigen Variante und Anleitung für den USB-Stick.
5. **Bereit melden:** Teilnehmer bestätigen „Stick steckt, Show geplant für 19:30:00“.
6. **Countdown:** gemeinsame Seite mit Sekunden-Countdown, auch im Fahrzeug-Browser; Uhrzeit aus dem Server (NTP-genau), Abweichung des Geräts wird angezeigt.
7. **Danach:** Fotos und Video optional teilen, Daten nach 7 Tagen löschen.

## Ideen dazu

- **Firmenfeier oder Kundenevent:** Show mit Firmenfarben und eigener Musik (Rechte an der Musik klären).
- **Weihnachtsgruß:** kurze Show für alle Firmenfahrzeuge am letzten Arbeitstag.
- **Boombox:** eigene Töne für den Außenlautsprecher sind ebenfalls per USB möglich; Fleet-API-Befehl `remote_boombox` bleibt gesperrt ([08](08-schreibzugriffe-befehle.md)).

## Recht und Sicherheit

- Nur auf Privatgrund oder genehmigten Flächen; Lichtspiele im öffentlichen Verkehr sind nicht vorgesehen.
- Musik: nur lizenzfreie oder lizenzierte Stücke; öffentliche Aufführung ggf. AKM-pflichtig.
- Dateien von Gästen werden geprüft und nur als Daten behandelt, nie ausgeführt.
