# fb-fahrt

Macht aus den Telemetrie-Nachrichten der Fahrzeuge Fahrten und Lückenfahrten. Eine reine Bibliothek: kein Netz, keine Datenbank, keine Uhr. Die Regeln stehen in [Kapitel 06](../../docs/06-fahrtenbuch-logik.md#fahrterkennung).

```sh
cargo run -p fb-fahrt --example fahrten -- T-FAHRT-03   # erkannte Fahrten eines Szenarios
```

## Verwenden

```rust
let mut flotte = Flotte::neu(["XP7Y…"]);          // Positivliste
let ergebnis = flotte.nachricht(jetzt, bytes, &mut buchungen);
flotte.uhr(jetzt, &mut buchungen);                // etwa jede Minute
```

- Nur Nachrichten übergeben, deren VIN `fleet-telemetry` aus dem Fahrzeugzertifikat eingesetzt hat.
- `Flotte` lässt sich mit `serde` speichern. Zustand und Buchungen gehören in **dieselbe** Transaktion. Geht der Zustand doch verloren, führt erneutes Einspielen zu denselben Kennungen und damit zu keiner zweiten Fahrt.
- `Ergebnis::FremdeVin` und `Ergebnis::Zukunft` sind Fälle für die Überwachung.

## Einstellungen

| Konstante | Wert | Abhängigkeit |
|---|---|---|
| `NACHLAUF` | 70 s | länger als der Takt von km-Stand, Energie und Ladestand in [telemetrie-felder.md](../../tesla/telemetrie-felder.md) |
| `NACHLAUF_UHR` | 5 min | Abschluss, wenn das Fahrzeug nichts mehr sendet |
| `PAUSE` | 15 min | ab hier wird geprüft, ob Daten fehlen |
| `TOLERANZ_M` | 500 m | darüber Lückenfahrt |
| `KURZER_HALT` | 2 min | Vorschlag zum Zusammenführen |

Wer einen Takt in der Telemetrie-Konfiguration über 60 s setzt, muss `NACHLAUF` anpassen.
