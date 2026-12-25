# 09 Anmeldung und Zugriffsschutz

**Kurz:** Anmeldung mit Passkey, TOTP nur als Rückfall, keine reinen Passwörter, keine SMS. Rollen trennen Fahrer, Verwaltung, Buchhaltung und Disposition. Der Fahrzeug-Browser wird einmalig mit dem Handy gekoppelt und darf danach nur offene Fahrten dieses Fahrzeugs im Stand bearbeiten. Jeder Blick auf Positionen wird protokolliert und ist für den Fahrer sichtbar.

## Anmeldeverfahren

| Verfahren | Einsatz | Regeln |
|---|---|---|
| **Passkey** (WebAuthn Level 3) | Standard für Web, PWA, Apps | auffindbare Anmeldedaten, User Verification Pflicht, mindestens zwei Passkeys je Person (Handy + Sicherheitsschlüssel oder Laptop), eigener WebAuthn-Teil nach der Vorlage `uebernahme/ppc-admin` |
| **TOTP** (RFC 6238) | Rückfall, wenn kein Passkey möglich | nur mit starkem Passwort (Argon2id), 5 Versuche je 15 Minuten, Hinweis zum Umstieg |
| **Geräte-Kopplung** | Fahrzeug-Browser | siehe unten |
| **API-Schlüssel** | Integrationen, Skripte | je Zweck, mit Ablaufdatum, nur Hash gespeichert, im Header, nie in der URL |
| **Webhook-Signatur** | eingehende Webhooks (M-Con-Muster: HMAC-SHA-256 mit Zeitstempel) | Clockify sendet nur ein statisches Token im Header `Clockify-Signature`: Vergleich in konstanter Zeit, zusätzlich IP-Allowlist und Ereignisprüfung per Rückfrage ([15](15-integrationen.md)) |
| **Verwaltung Stufe 4** | Benutzer, Rollen, Schlüssel, Not-Aus | Passkey und nur aus dem WireGuard-Netz |

Wiederherstellung: Verlust aller Passkeys → Verwaltung schickt eine neue Einladung (einmaliger Link, 24 Stunden, Bestätigung per Passkey einer zweiten Person bei der Verwaltung selbst).

## Sitzungen

- Cookie `__Host-fb`, `Secure`, `HttpOnly`, `SameSite=Strict`, 12 Stunden, gleitend höchstens 7 Tage auf vertrauten Geräten.
- Umgesetzt in [fb-api](../crates/fb-api/README.md) (seit 0.10.0): Passkeys, Sitzungen, Rollen Fahrer und Verwaltung, Einladungen, PIN, Check-in in der Weboberfläche, Zugriffsprotokoll. Offen: TOTP, Fahrzeug-Browser, übrige Rollen.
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

Rechte werden je Fahrzeug und Mandant vergeben. Privatfahrten sieht nur der Fahrer selbst; Verwaltung sieht davon nur Zeit, km und Fahrer. Ändert sie so eine Fahrt auf betrieblich, werden die Angaben sichtbar; die Änderung steht mit Namen bei der Fahrt.

## Fahrer-Check-in

Bei 5 Fahrzeugen, die jeder jederzeit fahren darf, weiß das Fahrzeug nicht, wer am Steuer sitzt; die Fleet API liefert dazu keine verlässliche Angabe. Festgelegt (O-27):

- **Stammfahrer:** Jedes Fahrzeug ist einem Fahrer zugeordnet. Liegt keine andere Angabe vor, fährt jede Fahrt dieser Stammfahrer, und sie gilt als **privat**.
- **Anmeldung für eine Fahrt:** Mit NFC und PIN meldet sich jeder Fahrer an jedem Fahrzeug für die nächste Fahrt an. Eine so angemeldete Fahrt gilt als **beruflich**. Nach dem Parken fällt das Fahrzeug wieder an den Stammfahrer zurück. Eine Anmeldung ohne Fahrt verfällt nach 12 Stunden oder wenn sich die Person an einem anderen Fahrzeug anmeldet; bis 60 Sekunden nach dem Losfahren gilt sie noch für diese Fahrt.
- **Privatfahrten** werden genauso vollständig erfasst wie berufliche (Sachbezug ab 2027).

| Weg | Ablauf | Aufwand für den Fahrer |
|---|---|---|
| **NFC-Aufkleber** je Fahrzeug (Mittelkonsole oder B-Säule) + PIN | Handy dranhalten → Link mit signierter Fahrzeugkennung öffnet die PWA bzw. App → persönliche PIN | ein Antippen, 6 Ziffern |
| **Fahrzeug-Seite** `/auto` | „Wer fährt?“ → Name wählen → persönliche PIN | wenige Sekunden |
| **Verwaltung** | Zuordnung auf der Fahrzeugseite, z. B. bei vergessenem Handy | – |
| **Vorschlag aus Clockify** | laufender Timer einer Person, deren Projekt zum Fahrtziel passt | nur Vorschlag |

### Seiten und Rechte

| Seite | Wer | Sieht | Darf ändern (bis zum Monatsabschluss) |
|---|---|---|---|
| **Fahrzeugseite** (eine je Fahrzeug) | nur Verwaltung | alle Fahrten des Fahrzeugs mit Fahrer, Stammfahrer | Fahrer einer Fahrt, Stammfahrer, Texte, Ziele, privat/beruflich, Fahrt hinzufügen, „ignorieren“ |
| **Fahrerseite** (eine je Fahrer) | der Fahrer selbst, Verwaltung | eigene Fahrten, jeweils mit Fahrzeug | Texte, Ziele, privat/beruflich, Fahrt hinzufügen, „ignorieren“; das **Fahrzeug** einer Fahrt nicht |

### Regeln

- Wer ein Fahrzeug übernimmt, sieht nicht, wohin der Vorfahrer gefahren ist; die Fahrzeugseite mit dem ganzen Verlauf ist der Verwaltung vorbehalten, jeder Zugriff wird protokolliert.
- Jede Zuordnung und jede Änderung ist ein eigenes Journal-Ereignis (`FAHRER_ZUGEORDNET`, `STAMMFAHRER_GESETZT`, `KORREKTUR`) mit Person und Zeit; das Original bleibt sichtbar. Was bis wann änderbar ist, regelt [06](06-fahrtenbuch-logik.md#korrekturen-und-monatsabschluss).
- Ein neuer Stammfahrer gilt ab der nächsten Fahrt; schon erfasste Fahrten ändern sich nicht.
- Hat ein Fahrer zur selben Zeit eine Fahrt mit einem anderen Fahrzeug, meldet `fb-verify` den Widerspruch, und die Fahrt geht an die Verwaltung.
- Der NFC-Aufkleber enthält nur eine signierte Fahrzeugkennung, keine Zugangsdaten; ein kopierter Aufkleber nützt ohne PIN und angemeldetes Handy nichts.
- Die PIN ist je Person, wird nur als Argon2id-Hash gespeichert und nach 5 Fehlversuchen für 15 Minuten gesperrt.

## Fahrzeug-Browser koppeln

Der Fahrzeug-Browser hat keinen Passkey-Speicher. Deshalb:

1. Im Fahrzeug `tfb.ppc.at/auto` öffnen; die Seite zeigt einen 8-stelligen Code und einen QR-Code.
2. Am Handy (angemeldet mit Passkey) den Code bestätigen und das Fahrzeug wählen.
3. Der Fahrzeug-Browser erhält ein Gerätezeichen, gebunden an Fahrzeug und Browser, 90 Tage gültig, jederzeit widerrufbar.
4. Rechte des Gerätezeichens: nur die laufende bzw. zuletzt beendete Fahrt dieses Fahrzeugs sehen und für den angemeldeten Fahrer Zweck und Kunde setzen. Keine Positionen der Vergangenheit, keine Befehle, keine anderen Fahrzeuge.
5. Die Seite ist nur im Stand bedienbar: `fb-api` prüft den aktuellen Gang aus der Telemetrie; während der Fahrt zeigt sie nur einen ruhigen Hinweis.
6. Fahrer-Check-in auf der Seite mit persönlicher PIN ([oben](#fahrer-check-in)).
7. Bei Fahrzeugverkauf oder Wechsel des Tesla-Kontos werden alle Gerätezeichen ungültig.

## Personen sperren und löschen

| Schritt | Wo | Wirkung |
|---|---|---|
| **Sperren** | Verwaltung, bei der Person „Bearbeiten“, Zugang auf „gesperrt“ | Passkeys, Sitzungen und offene Einladungen sind sofort weg; die Fahrten bleiben unverändert |
| **Löschen** | Verwaltung, Knopf „Löschen“ bei einer gesperrten Person | die Person verschwindet aus der Verwaltung und aus allen Auswahllisten |

Beides bestätigt man mit dem eigenen Passkey, Löschen zusätzlich mit einem zweiten Klick.

Löschen geht nur, solange die Person nirgends vorkommt: weder als Fahrer, Stammfahrer oder Besitzer eines Autos noch mit einer Änderung oder Ladung noch im Zugriffsprotokoll. Gedacht ist es für versehentlich angelegte Personen. Alle anderen bleiben gesperrt stehen, weil das Fahrtenbuch sonst nicht mehr sagen könnte, wer gefahren ist. Hat jemand nur im Zugriffsprotokoll gestanden, geht es nach zwei Jahren.

Das Journal behält in jedem Fall die verschlüsselten Einträge „angelegt“ und „gelöscht“ samt Namen, bis der Jahresschlüssel vernichtet wird ([05](05-datenmodell-journal.md)); daran ändert auch das Löschen nichts.

## Protokoll und Transparenz

- Jeder Zugriff auf Positionen, Fahrten anderer Personen und das Lagebild wird in `protokoll.zugriff` geschrieben.
- Fahrer sehen in der App „Wer hat meine Fahrten oder meinen Standort gesehen?“ (Person, Zeit, Zweck).
- Auffälligkeiten (viele Abrufe, Abrufe nachts, Abrufe von Privatfahrten) melden sich bei der Verwaltung und beim Betroffenen.

## Schnittstelle für KI-Assistenten (MCP, optional)

Ein MCP-Server `fb-mcp` (Idee aus ShopPlan, eigene Umsetzung) erlaubt Fragen wie „Wie viele Kilometer bin ich im November für Kunde X gefahren?“. Nur lesend, OAuth 2.1 mit Passkey, keine Positionen, keine Privatfahrten, Antworten aus den Sichten, jeder Aufruf im Zugriffsprotokoll.
