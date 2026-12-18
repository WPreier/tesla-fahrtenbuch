# 09 Anmeldung und Zugriffsschutz

**Kurz:** Anmeldung mit Passkey, TOTP nur als Rückfall, keine reinen Passwörter, keine SMS. Rollen trennen Fahrer, Verwaltung, Buchhaltung und Disposition. Der Fahrzeug-Browser wird einmalig mit dem Handy gekoppelt und darf danach nur offene Fahrten dieses Fahrzeugs im Stand bearbeiten. Jeder Blick auf Positionen wird protokolliert und ist für den Fahrer sichtbar.

## Anmeldeverfahren

| Verfahren | Einsatz | Regeln |
|---|---|---|
| **Passkey** (WebAuthn Level 3) | Standard für Web, PWA, Apps | auffindbare Anmeldedaten, User Verification Pflicht, mindestens zwei Passkeys je Person (Handy + Sicherheitsschlüssel oder Laptop), Bibliothek `webauthn-rs` bzw. Passkey-Teil aus `ppc-admin` |
| **TOTP** (RFC 6238) | Rückfall, wenn kein Passkey möglich | nur mit starkem Passwort (Argon2id), 5 Versuche je 15 Minuten, Hinweis zum Umstieg |
| **Geräte-Kopplung** | Fahrzeug-Browser | siehe unten |
| **API-Schlüssel** | Integrationen, Skripte | je Zweck, mit Ablaufdatum, nur Hash gespeichert, im Header, nie in der URL |
| **Webhook-Signatur** | eingehende Webhooks (M-Con-Muster: HMAC-SHA-256 mit Zeitstempel) | Clockify sendet nur ein statisches Token im Header `Clockify-Signature`: Vergleich in konstanter Zeit, zusätzlich IP-Allowlist und Ereignisprüfung per Rückfrage ([15](15-integrationen.md)) |
| **Verwaltung Stufe 4** | Benutzer, Rollen, Schlüssel, Not-Aus | Passkey und nur aus dem WireGuard-Netz |

Wiederherstellung: Verlust aller Passkeys → Verwaltung schickt eine neue Einladung (einmaliger Link, 24 Stunden, Bestätigung per Passkey einer zweiten Person bei der Verwaltung selbst).

## Sitzungen

- Cookie `__Host-fb`, `Secure`, `HttpOnly`, `SameSite=Strict`, 12 Stunden, gleitend höchstens 7 Tage auf vertrauten Geräten.
- CSRF-Schutz über Synchronizer-Token und Prüfung von `Origin`/`Sec-Fetch-Site`.
- Erneute Bestätigung für Befehle der Stufe „zweite Bestätigung“, Korrekturen nach Export, Datenexport, Rollenänderung.
- Sitzungsliste mit „überall abmelden“.
- Sicherheitsköpfe: strenge CSP ohne `unsafe-inline`, `frame-ancestors 'none'`, HSTS mit Preload, `Permissions-Policy`, `Cross-Origin-Opener-Policy`, `Referrer-Policy: no-referrer`.

## Rollen

| Rolle | Sieht | Darf |
|---|---|---|
| Fahrer | eigene Fahrten, eigene Ladevorgänge, eigene Zugriffsprotokolle | Zweck setzen, Belege hochladen, Befehle nach Stufe für zugewiesene Fahrzeuge |
| Verwaltung 1–4 | Firmenfahrzeuge, Exporte; Stufe 4 zusätzlich Benutzer und Schlüssel | Stammdaten, Korrekturen nach Export, Befehle, Not-Aus |
| Buchhaltung (z. B. KMB) | Exporte, Belege, keine Positionen | herunterladen |
| Disposition | Lagebild nach Sichtregeln ([16](16-lagebild.md)) | nichts schreiben |
| Prüfer (Betriebsprüfung) | zeitlich begrenzter Lesezugang zu Exporten eines Zeitraums | nichts schreiben |
| Gast | nur Lichtspiel-Einladung ([18](18-lichtspiel.md)) | Teilnahme bestätigen |

Rechte werden je Fahrzeug und Mandant vergeben. Privatfahrten sieht nur der Fahrer selbst; Verwaltung sieht davon nur Datum und km.

## Fahrzeug-Browser koppeln

Der Fahrzeug-Browser hat keinen Passkey-Speicher. Deshalb:

1. Im Fahrzeug `fahrtenbuch.<domain>/auto` öffnen; die Seite zeigt einen 8-stelligen Code und einen QR-Code.
2. Am Handy (angemeldet mit Passkey) den Code bestätigen und das Fahrzeug wählen.
3. Der Fahrzeug-Browser erhält ein Gerätezeichen, gebunden an Fahrzeug und Browser, 90 Tage gültig, jederzeit widerrufbar.
4. Rechte des Gerätezeichens: offene Fahrten der letzten 7 Tage dieses Fahrzeugs sehen, Zweck und Kunde setzen. Keine Positionen der Vergangenheit, keine Befehle, keine anderen Fahrzeuge.
5. Die Seite ist nur im Stand bedienbar: `fb-api` prüft den aktuellen Gang aus der Telemetrie; während der Fahrt zeigt sie nur einen ruhigen Hinweis.
6. Bei mehreren Fahrern: Auswahl „Wer fährt?“ mit 4-stelliger PIN je Fahrer.
7. Bei Fahrzeugverkauf oder Wechsel des Tesla-Kontos werden alle Gerätezeichen ungültig.

## Protokoll und Transparenz

- Jeder Zugriff auf Positionen, Fahrten anderer Personen und das Lagebild wird in `protokoll.zugriff` geschrieben.
- Fahrer sehen in der App „Wer hat meine Fahrten oder meinen Standort gesehen?“ (Person, Zeit, Zweck).
- Auffälligkeiten (viele Abrufe, Abrufe nachts, Abrufe von Privatfahrten) melden sich bei der Verwaltung und beim Betroffenen.

## Schnittstelle für KI-Assistenten (MCP, optional)

Ein MCP-Server `fb-mcp` (Muster `ppc-mcp` aus ShopPlan) erlaubt Fragen wie „Wie viele Kilometer bin ich im November für Kunde X gefahren?“. Nur lesend, OAuth 2.1 mit Passkey, keine Positionen, keine Privatfahrten, Antworten aus den Sichten, jeder Aufruf im Zugriffsprotokoll.
