//! Gegenstelle für den Redis-Ausgang von `fleet-telemetry`.
//!
//! Teslas Server sendet jede Nachricht als `PUBLISH <Namensraum>_V_{<VIN>}`
//! mit dem unveränderten Protobuf und bestätigt sie dem Fahrzeug erst nach
//! unserer Antwort. Mehr als `PING` und `PUBLISH` braucht er nicht; alles
//! andere wird mit einem Fehler beantwortet, womit sein Client zurechtkommt.

use std::io::{self, BufRead, ErrorKind, Read, Write};

/// Größer ist keine Nachricht eines Fahrzeugs.
const MAX_BYTES: usize = 1 << 20;
const MAX_TEILE: usize = 16;

fn unzulaessig() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "kein gültiger Befehl")
}

/// Liest `<art><Zahl>\r\n`; `None` am Ende der Verbindung.
fn zahl(r: &mut impl BufRead, art: u8, max: usize) -> io::Result<Option<usize>> {
    let mut zeile = Vec::new();
    r.take(16).read_until(b'\n', &mut zeile)?;
    if zeile.is_empty() {
        return Ok(None);
    }
    zeile
        .strip_prefix(&[art])
        .and_then(|z| z.strip_suffix(b"\r\n"))
        .filter(|z| z.iter().all(u8::is_ascii_digit))
        .and_then(|z| std::str::from_utf8(z).ok()?.parse().ok())
        .filter(|n| *n <= max)
        .map(Some)
        .ok_or_else(unzulaessig)
}

/// Liest einen Befehl. `None`, wenn die Gegenseite die Verbindung beendet hat.
pub fn befehl(r: &mut impl BufRead) -> io::Result<Option<Vec<Vec<u8>>>> {
    let Some(anzahl) = zahl(r, b'*', MAX_TEILE)? else {
        return Ok(None);
    };
    let mut teile = Vec::with_capacity(anzahl);
    for _ in 0..anzahl {
        let laenge = zahl(r, b'$', MAX_BYTES)?.ok_or_else(unzulaessig)?;
        // Speicher erst belegen, wenn die Daten wirklich kommen.
        let mut teil = Vec::new();
        r.take(laenge as u64 + 2).read_to_end(&mut teil)?;
        if teil.len() != laenge + 2 || !teil.ends_with(b"\r\n") {
            return Err(unzulaessig());
        }
        teil.truncate(laenge);
        teile.push(teil);
    }
    Ok(Some(teile))
}

/// VIN aus dem Kanal `<Namensraum>_V_{<VIN>}`. Den Kanal bildet der Server aus
/// dem Zertifikat des Fahrzeugs.
fn vin(kanal: &[u8]) -> Option<&str> {
    let (_, vin) = std::str::from_utf8(kanal)
        .ok()?
        .strip_suffix('}')?
        .rsplit_once("_V_{")?;
    Some(vin)
}

/// Was mit einem `PUBLISH` geschehen soll.
pub trait Annahme {
    /// `true` nur, wenn die Nachricht dauerhaft gespeichert oder endgültig
    /// verworfen ist.
    fn nachricht(&self, vin: &str, protobuf: &[u8]) -> bool;
    /// Kanal, auf dem keine Fahrzeugdaten kommen dürfen.
    fn fremder_kanal(&self);
}

/// Bedient eine Verbindung bis zu ihrem Ende.
pub fn bedienen(r: &mut impl BufRead, w: &mut impl Write, a: &impl Annahme) -> io::Result<()> {
    while let Some(teile) = befehl(r)? {
        let name = teile.first().map(|n| n.to_ascii_uppercase());
        let antwort: &[u8] = match (name.as_deref(), teile.get(1..).unwrap_or_default()) {
            (Some(b"PING"), []) => b"+PONG\r\n",
            (Some(b"PUBLISH"), [kanal, protobuf]) => match vin(kanal) {
                Some(v) if a.nachricht(v, protobuf) => b":1\r\n",
                Some(_) => b"-ERR nicht gespeichert\r\n",
                None => {
                    a.fremder_kanal();
                    b"-ERR unbekannter Kanal\r\n"
                }
            },
            _ => b"-ERR unknown command\r\n",
        };
        w.write_all(antwort)?;
        w.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    type Empfangen = Vec<(String, Vec<u8>)>;

    #[derive(Default)]
    struct Liste(RefCell<Empfangen>);

    impl Annahme for Liste {
        fn nachricht(&self, vin: &str, protobuf: &[u8]) -> bool {
            self.0.borrow_mut().push((vin.into(), protobuf.into()));
            protobuf != b"defekt"
        }
        fn fremder_kanal(&self) {}
    }

    fn senden(teile: &[&[u8]]) -> Vec<u8> {
        let mut b = format!("*{}\r\n", teile.len()).into_bytes();
        for t in teile {
            b.extend(format!("${}\r\n", t.len()).bytes());
            b.extend(*t);
            b.extend(b"\r\n");
        }
        b
    }

    fn gespraech(eingang: &[u8]) -> (io::Result<()>, String, Empfangen) {
        let l = Liste::default();
        let mut aus = Vec::new();
        let e = bedienen(&mut &*eingang, &mut aus, &l);
        (e, String::from_utf8(aus).unwrap(), l.0.into_inner())
    }

    #[test]
    fn antwortet_wie_redis() {
        let eingang = [
            senden(&[b"HELLO", b"3"]),
            senden(&[b"ping"]),
            senden(&[b"publish", b"tfb_V_{XP7YGTEST00000001}", b"\r\n\0daten"]),
            senden(&[b"PUBLISH", b"tfb_V_{XP7YGTEST00000001}", b"defekt"]),
            senden(&[b"PUBLISH", b"tfb_alerts_{XP7YGTEST00000001}", b"x"]),
        ]
        .concat();
        let (e, aus, l) = gespraech(&eingang);
        e.unwrap();
        let arten: Vec<&str> = aus.lines().map(|z| &z[..4.min(z.len())]).collect();
        assert_eq!(arten, ["-ERR", "+PON", ":1", "-ERR", "-ERR"]);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], ("XP7YGTEST00000001".into(), b"\r\n\0daten".to_vec()));
    }

    #[test]
    fn falsches_beendet_die_verbindung() {
        for b in [
            &b"GET / HTTP/1.1\r\n"[..],
            b"*99\r\n",
            b"*-1\r\n",
            b"*+1\r\n",
            b"*1\r\n$9999999\r\n",
            b"*1\r\n$4\r\nPINGxx",
            b"*1\r\n$4\r\nPI",
            b"*2\r\n$4\r\nPING\r\n",
            b"*1",
        ] {
            let (e, aus, l) = gespraech(b);
            assert!(e.is_err(), "{b:?}");
            assert!(aus.is_empty() && l.is_empty());
        }
    }
}
