# 25 Eigene CA für die Telemetrie

**Kurz:** Die Fahrzeuge senden ihre Telemetrie an `tm.tfb.ppc.at` und prüfen das Serverzertifikat gegen die Root, die in ihrer Telemetrie-Konfiguration steht (Feld `ca`). Diese Root gehört einer eigenen CA mit dem Namen `ca.tfb.ppc.at`. Die CA steht versteckt und ohne Netz im Büro, öffentlich sichtbar sind nur ihr Root-Zertifikat und ihre Sperrliste. Drei Programme im Repository erstellen, signieren und verteilen die Zertifikate (ADR-020, O-09).

## Was die CA ausstellt und was nicht

| Zertifikat | Von wem | Zweck |
|---|---|---|
| Root `ca.tfb.ppc.at` | selbstsigniert durch die eigene CA | Vertrauensanker; steht im Feld `ca` der Konfiguration aller 5 Fahrzeuge |
| Server `tm.tfb.ppc.at`, je Standort eines (Malama, Büro) | von der Root signiert | fleet-telemetry weist sich gegenüber den Fahrzeugen aus |
| Client-Zertifikat der Fahrzeuge | **Tesla**, nicht die eigene CA | Fahrzeug weist sich gegenüber fleet-telemetry aus; geprüft gegen Teslas Fahrzeug-CA (`prod_ca.crt` aus fleet-telemetry) |

Die Fahrzeuge bekommen von der eigenen CA nichts außer dem Root-Zertifikat in ihrer Konfiguration. Ein einzelnes selbstsigniertes Serverzertifikat würde das Fahrzeug ablehnen; deshalb immer die Kette Root → Serverzertifikat ([10](10-sicherheit-kryptografie.md#zertifikate)).

## Aufbau

| Teil | Ort | Erreichbar |
|---|---|---|
| CA-Rechner mit `fb-ca` | Büro, eigener Rechner ohne Netzwerk (Linux), verschlossen | nie; Daten nur per USB-Stick |
| Root-Schlüssel | auf zwei Hardware-Schlüsseln (PKCS#11, z. B. YubiKey 5 oder Nitrokey HSM), einer im Büro, einer im Safe; ersatzweise verschlüsselte Datei (Argon2id, XChaCha20-Poly1305) mit Papier-Sicherung | nur am CA-Rechner |
| `ca.tfb.ppc.at` | statische Site in seda hinter sedat | öffentlich: Root-Zertifikat, Sperrliste, Fingerabdrücke, Zertifikatsrichtlinie |
| `fb-zert` | auf jedem Telemetrie-Server (Malama, Büro) | lokal |
| privater Schlüssel des Serverzertifikats | erzeugt auf dem jeweiligen Telemetrie-Server, verlässt ihn nie | nur fleet-telemetry |

`ca.tfb.ppc.at` ist also nur der Name und die öffentliche Auslage der CA; die CA selbst ist aus dem Netz nie erreichbar. Das Web-Zertifikat für die Auslage kommt wie bei allen Webnamen über sedat von Let's Encrypt.

## Algorithmen und Laufzeiten

| | Root | Serverzertifikat |
|---|---|---|
| Schlüssel | ECDSA P-384 | ECDSA P-256 |
| Laufzeit | 10 Jahre | 13 Monate, Erneuerung jährlich |
| Erweiterungen | `basicConstraints CA:TRUE, pathlen:0`, `keyUsage keyCertSign, cRLSign`, `nameConstraints permitted DNS:tfb.ppc.at` | `subjectAltName DNS:tm.tfb.ppc.at`, `extKeyUsage serverAuth`, `keyUsage digitalSignature`, CRL-Verweis auf `ca.tfb.ppc.at` |

Post-Quanten-Verfahren sind hier nicht möglich, weil die TLS-Implementierung im Fahrzeug sie nicht kennt. Ob das Fahrzeug P-384 in der Root annimmt, wird in MW 3 geprüft; Rückfall wäre P-256 oder RSA-3072. Die Namensbeschränkung sorgt dafür, dass die Root selbst bei Missbrauch nur Namen unter `tfb.ppc.at` signieren kann.

## Die Programme

Alle drei sind Rust, liegen in diesem Repository und nutzen nur Bausteine des Workspace (`aws-lc-rs`, `x509-cert`, `der`, `fb-journal`) plus `rcgen` zum Erzeugen von Zertifikaten.

### `fb-ca` – Erstellung und Signatur (offline, Büro)

| Befehl | Wirkung |
|---|---|
| `fb-ca init` | erzeugt den Root-Schlüssel im Hardware-Schlüssel, stellt das Root-Zertifikat aus, legt das Ausstellungsjournal an; zweiter Hardware-Schlüssel als Sicherung |
| `fb-ca sign <antrag>` | prüft den Antrag (nur `tm.tfb.ppc.at`, nur P-256, Antrag mit gültiger Selbstsignatur), stellt das Serverzertifikat aus, schreibt ein Ausgabepaket |
| `fb-ca revoke <seriennummer> <grund>` | sperrt ein Zertifikat |
| `fb-ca crl` | stellt die Sperrliste neu aus (Laufzeit 1 Jahr, neu bei jeder Sperre und jeder Signatur) |
| `fb-ca status` | Liste aller Zertifikate mit Ablauf, Prüfung des Journals |

Jede Aktion ist ein Eintrag im Ausstellungsjournal (Hash-Kette aus `fb-journal`). Das Journal geht als Teil des Ausgabepakets mit auf den Stick und wird vom Siegeldienst versiegelt und in WORM abgelegt; so ist jede Ausstellung nachvollziehbar, auch für die CRA-Unterlagen.

### `fb-zert` – Antrag, Einspielen, Überwachung (Telemetrie-Server)

| Befehl | Wirkung |
|---|---|
| `fb-zert antrag` | erzeugt Schlüssel (Datei 0600, nur für den Dienstbenutzer von fleet-telemetry) und Zertifikatsantrag auf den Stick |
| `fb-zert einspielen <paket>` | prüft Signatur des Pakets und Kette gegen den hinterlegten Root-Fingerabdruck, Name, Laufzeit und passenden Schlüssel; tauscht das Zertifikat atomar, startet fleet-telemetry neu, macht einen TLS-Selbsttest wie Teslas `check_server_cert.sh` |
| `fb-zert pruefen` | täglich: Ablauf des eigenen Zertifikats und der Sperrliste, Warnung über M-Con 60, 30 und 14 Tage vorher |

### Ausgabe

| Schritt | Programm |
|---|---|
| Root-Zertifikat, Sperrliste, Fingerabdrücke und Richtlinie in die seda-Site von `ca.tfb.ppc.at` schreiben | `fb-zert veroeffentlichen <paket>`; füllt die Stellen `<!--FB-ZERT:…-->` in **jeder** Sprachfassung (`index.html` und `*/index.html`, [26](26-sprachen.md)) |
| Root in die Telemetrie-Konfiguration der Fahrzeuge eintragen und auf `synced: true` warten | `fb-fleet telemetrie-konfiguration` (nur beim ersten Mal, bei neuer Root oder neuem Fahrzeug) |
| Ereignis `TELEMETRIE_KONFIGURIERT` mit Root-Fingerabdruck ins Journal | `fb-fleet` |

## Abläufe

**Einrichtung (einmal, MW 3):** `fb-ca init` am CA-Rechner, `fb-zert antrag` auf beiden Telemetrie-Servern, Anträge per Stick zur CA, `fb-ca sign` zweimal, Pakete zurück, `fb-zert einspielen` und `veroeffentlichen`, dann Konfiguration an das erste Fahrzeug; nach erfolgreichem Test an alle 5.

**Jährliche Erneuerung:** Wie die Einrichtung ohne `init` und ohne neue Fahrzeugkonfiguration; die Root bleibt gleich, die Fahrzeuge merken nichts. Dauer etwa 15 Minuten je Standort.

**Kompromittierter Serverschlüssel:** neues Schlüsselpaar und Zertifikat, altes sperren. Ob das Fahrzeug die Sperrliste abruft, ist nicht dokumentiert; deshalb gilt der Fall als sicher erledigt erst, wenn das alte Zertifikat abgelaufen ist. Bei hohem Risiko: neue Root und neue Konfiguration an alle Fahrzeuge (ein API-Aufruf je Fahrzeug).

**Kompromittierter oder verlorener Root-Schlüssel:** neue Root aus dem Ersatz-Hardware-Schlüssel bzw. neu erzeugen, neue Serverzertifikate, neue Konfiguration an alle 5 Fahrzeuge, Vorfall nach [cra/schwachstellen.md](../cra/schwachstellen.md) bewerten.

**Root-Wechsel nach 9 Jahren:** neue Root ausstellen, ein Jahr Überlappung, Konfiguration der Fahrzeuge auf die neue Root umstellen.

## Tests

| Kennung | Fall | Erwartung |
|---|---|---|
| T-CA-01 | Antrag für einen fremden Namen oder anderen Schlüsseltyp | `fb-ca sign` lehnt ab, Journaleintrag |
| T-CA-02 | Paket mit verändertem Zertifikat oder falscher Root | `fb-zert einspielen` lehnt ab, altes Zertifikat bleibt aktiv |
| T-CA-03 | Zertifikat läuft in 30 Tagen ab | Warnung über M-Con |
| T-CA-04 | `tesla-sim` als Fahrzeug mit nur der Root im Feld `ca` | Verbindung kommt zustande; ohne Root oder mit fremder Root nicht |
| T-CA-05 | Ausstellungsjournal manipuliert | `fb-ca status` und `fb-verify` melden den Bruch |
