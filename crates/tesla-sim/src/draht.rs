//! Drahtformat zwischen Fahrzeug und `fleet-telemetry`.
//!
//! Protobuf-Nachrichten nach `protos/vehicle_data.proto`, verpackt in den
//! FlatBuffers-Umschlag aus `messages/tesla` (fleet-telemetry v0.10.2,
//! Apache-2.0). Nur die verwendeten Teile, von Hand nachgeschrieben.

use flatbuffers::{FlatBufferBuilder, UnionWIPOffset, WIPOffset};
use prost::Message;

/// Umschlagart „Nachricht vom Fahrzeug“.
const ART_STREAM: u8 = 4;
/// Umschlagart „Bestätigung vom Server“.
const ART_ACK: u8 = 5;

#[derive(Clone, PartialEq, Message)]
pub struct Payload {
    #[prost(message, repeated, tag = "1")]
    pub data: Vec<Datum>,
    #[prost(message, optional, tag = "2")]
    pub created_at: Option<Zeitpunkt>,
    #[prost(string, tag = "3")]
    pub vin: String,
    #[prost(bool, tag = "4")]
    pub is_resend: bool,
}

/// `google.protobuf.Timestamp`
#[derive(Clone, Copy, PartialEq, Message)]
pub struct Zeitpunkt {
    #[prost(int64, tag = "1")]
    pub seconds: i64,
    #[prost(int32, tag = "2")]
    pub nanos: i32,
}

#[derive(Clone, PartialEq, Message)]
pub struct Datum {
    /// Nummer aus `enum Field`.
    #[prost(int32, tag = "1")]
    pub key: i32,
    #[prost(message, optional, tag = "2")]
    pub value: Option<Value>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Value {
    #[prost(oneof = "Wert", tags = "1, 2, 5, 6, 7, 9, 10, 13, 32, 40, 41")]
    pub value: Option<Wert>,
}

/// Aufzählungen stehen als `int32`; auf der Leitung ist das dasselbe.
#[derive(Clone, PartialEq, prost::Oneof)]
pub enum Wert {
    #[prost(string, tag = "1")]
    Text(String),
    #[prost(int32, tag = "2")]
    Ganz(i32),
    #[prost(double, tag = "5")]
    Zahl(f64),
    #[prost(bool, tag = "6")]
    JaNein(bool),
    #[prost(message, tag = "7")]
    Ort(LocationValue),
    #[prost(int32, tag = "9")]
    Gang(i32),
    /// Kein gültiger Wert, z. B. kein Navigationsziel.
    #[prost(bool, tag = "10")]
    Ungueltig(bool),
    #[prost(int32, tag = "13")]
    Waechter(i32),
    #[prost(int32, tag = "32")]
    Ladezustand(i32),
    #[prost(int32, tag = "40")]
    Schnelllader(i32),
    #[prost(int32, tag = "41")]
    Kabel(i32),
}

#[derive(Clone, Copy, PartialEq, Message)]
pub struct LocationValue {
    #[prost(double, tag = "1")]
    pub latitude: f64,
    #[prost(double, tag = "2")]
    pub longitude: f64,
}

/// Verpackt eine Nachricht. `thema` ist `V` für Fahrzeugdaten.
pub fn umschlag(vin: &str, thema: &str, txid: &str, sekunden: u32, inhalt: &[u8]) -> Vec<u8> {
    let mut b = FlatBufferBuilder::with_capacity(inhalt.len() + 256);
    let absender = b.create_byte_string(format!("vehicle_device.{vin}").as_bytes());
    let inhalt = b.create_byte_string(inhalt);
    let geraeteart = b.create_byte_string(b"vehicle_device");
    let geraet = b.create_byte_string(vin.as_bytes());
    let t = b.start_table();
    b.push_slot::<u32>(4, sekunden, 0);
    b.push_slot_always(6, absender);
    b.push_slot_always(8, inhalt);
    b.push_slot_always(10, geraeteart);
    b.push_slot_always(12, geraet);
    let strom: WIPOffset<UnionWIPOffset> = WIPOffset::new(b.end_table(t).value());

    let txid = b.create_byte_string(txid.as_bytes());
    let thema = b.create_byte_string(thema.as_bytes());
    let t = b.start_table();
    b.push_slot_always(4, txid);
    b.push_slot_always(6, thema);
    b.push_slot::<u8>(8, ART_STREAM, 0);
    b.push_slot_always(10, strom);
    let wurzel = b.end_table(t);
    b.finish_minimal(wurzel);
    b.finished_data().to_vec()
}

/// Antwort des Servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Antwort {
    /// Nachricht mit dieser `txid` ist angekommen.
    Bestaetigt(String),
    /// Der Server lehnt den Inhalt ab; erneut senden hilft nicht.
    Abgelehnt(String),
}

/// Liest eine Antwort; `None`, wenn der Umschlag kaputt ist.
pub fn antwort(b: &[u8]) -> Option<Antwort> {
    let wurzel = u32_bei(b, 0)?;
    let txid = String::from_utf8(bytes_feld(b, wurzel, 4)?.to_vec()).ok()?;
    match *b.get(feld(b, wurzel, 8)?)? {
        ART_ACK => Some(Antwort::Bestaetigt(txid)),
        ART_STREAM => Some(Antwort::Abgelehnt(txid)),
        _ => None,
    }
}

/// Inhalt einer Fahrzeugnachricht (`thema`, `txid`, Protobuf), für Testempfänger.
pub fn auspacken(b: &[u8]) -> Option<(String, String, Vec<u8>)> {
    let wurzel = u32_bei(b, 0)?;
    if *b.get(feld(b, wurzel, 8)?)? != ART_STREAM {
        return None;
    }
    let text = |f| String::from_utf8(bytes_feld(b, wurzel, f)?.to_vec()).ok();
    let zeiger = feld(b, wurzel, 10)?;
    let strom = zeiger.checked_add(u32_bei(b, zeiger)?)?;
    Some((text(6)?, text(4)?, bytes_feld(b, strom, 8)?.to_vec()))
}

/// Bestätigung, wie `fleet-telemetry` sie schickt, für Testempfänger.
pub fn bestaetigung(txid: &str, thema: &str) -> Vec<u8> {
    let mut b = FlatBufferBuilder::new();
    let txid = b.create_byte_string(txid.as_bytes());
    let thema = b.create_byte_string(thema.as_bytes());
    let t = b.start_table();
    b.push_slot_always(4, txid);
    b.push_slot_always(6, thema);
    b.push_slot::<u8>(8, ART_ACK, 0);
    let wurzel = b.end_table(t);
    b.finish_minimal(wurzel);
    b.finished_data().to_vec()
}

// Kleiner FlatBuffers-Leser: jeder Zugriff ist geprüft, kaputte Daten ergeben `None`.

fn u32_bei(b: &[u8], i: usize) -> Option<usize> {
    let r = b.get(i..i.checked_add(4)?)?;
    usize::try_from(u32::from_le_bytes(r.try_into().ok()?)).ok()
}

/// Stelle des Felds mit vtable-Versatz `slot`.
fn feld(b: &[u8], tabelle: usize, slot: usize) -> Option<usize> {
    let u16_bei = |i: usize| {
        let r = b.get(i..i.checked_add(2)?)?;
        Some(usize::from(u16::from_le_bytes(r.try_into().ok()?)))
    };
    let r = b.get(tabelle..tabelle.checked_add(4)?)?;
    let versatz = isize::try_from(i32::from_le_bytes(r.try_into().ok()?)).ok()?;
    let vtable = tabelle.checked_add_signed(versatz.checked_neg()?)?;
    if slot >= u16_bei(vtable)? {
        return None;
    }
    match u16_bei(vtable.checked_add(slot)?)? {
        0 => None,
        v => tabelle.checked_add(v),
    }
}

fn bytes_feld(b: &[u8], tabelle: usize, slot: usize) -> Option<&[u8]> {
    let zeiger = feld(b, tabelle, slot)?;
    let ab = zeiger.checked_add(u32_bei(b, zeiger)?)?;
    let laenge = u32_bei(b, ab)?;
    b.get(ab.checked_add(4)?..ab.checked_add(4)?.checked_add(laenge)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umschlag_hin_und_zurueck() {
        let u = umschlag("XP7YGTEST00000001", "V", "tx-1", 1_800_000_000, b"inhalt");
        assert_eq!(
            auspacken(&u),
            Some(("V".into(), "tx-1".into(), b"inhalt".to_vec()))
        );
        assert_eq!(antwort(&u), Some(Antwort::Abgelehnt("tx-1".into())));
        assert_eq!(
            antwort(&bestaetigung("tx-1", "V")),
            Some(Antwort::Bestaetigt("tx-1".into()))
        );
    }

    #[test]
    fn kaputte_daten_sind_kein_absturz() {
        let u = umschlag("XP7YGTEST00000001", "V", "tx-1", 1, b"inhalt");
        for i in 0..u.len() {
            let _ = auspacken(&u[..i]);
            for wert in [0, 0x7f, 0xff] {
                let mut k = u.clone();
                k[i] = wert;
                let _ = (auspacken(&k), antwort(&k));
            }
        }
    }
}
