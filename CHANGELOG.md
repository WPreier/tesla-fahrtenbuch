# Changelog

Alle Änderungen am Plan. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [Semantic Versioning](https://semver.org/lang/de/) mit der Bedeutung aus [Kapitel 00](docs/00-uebersicht.md#versionierung).

## [0.1.0] – 2026-12-18

Erster Vorab-Plan.

### Hinzugefügt

- Übersicht, Anforderungen und Analyse von TeslaMate (Elixir, AGPL-3.0) und TeslaMateApi (Go, MIT) auf Stand 17./15.12.2026.
- Tesla-Schnittstellen: Fleet API, Fleet Telemetry, Vehicle-Command-Proxy, Ladehistorie und Rechnungs-PDFs, Kosten und Tageslimits.
- Architektur in Rust mit Journal, Tagessiegeln und WORM-Ablage aus PPCShop, Eingang über sedat und seda.
- Fahrtenbuch-Logik, Ladeerkennung, Belege und Abos, Exporte für Finanzamt und BMD.
- Rechtestufen für Fahrzeugbefehle.
- Anmeldung mit Passkeys, Rollen, Geräte-Bindung für die Seite im Fahrzeug-Browser.
- Sicherheit und Kryptografie: Bedrohungsmodell, TLS mit hybridem Schlüsseltausch, Zertifikate, Schlüsselverwaltung, Signaturen, Lieferkette.
- Datenschutz: Rollen, Rechtsgrundlagen, DSFA, Löschkonzept, Mitarbeiterfahrzeuge (ArbVG, AVRAG).
- Finanzamt: Fahrtenbuch-Anforderungen, Sachbezug 2027, Vorsteuer, Heimladen-Kostenersatz, Aufbewahrung.
- CRA und Produktrecht für drei Betriebsarten (selbst, Open Source, gehostet).
- Erweiterungen: App für iPhone und Android, Fahrzeug-Seite, Clockify, Lagebild, Fernüberwachung, Lichtspiel, Ideenkatalog.
- Tests mit Fleet-API-Simulator, Betrieb, Umsetzungsplan in Stufen, offene Punkte, ADR-001 bis ADR-012, Vorlagen, Rechtsquellen, Diagramme.
