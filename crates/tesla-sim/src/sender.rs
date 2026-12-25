//! Sendet die Nachrichten eines Fahrzeugs an einen Telemetrie-Server.
//!
//! WebSocket über TLS mit Fahrzeugzertifikat, eine Nachricht nach der anderen,
//! jede wird bestätigt. Bricht die Verbindung ab, wird nach 1, 2, 4 … höchstens
//! 30 Sekunden neu verbunden und die unbestätigte Nachricht erneut gesendet.

use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::{Message, WebSocket};

use crate::draht::{self, Antwort};
use crate::telemetrie::Zustellung;
use crate::zertifikate::Paar;

const WARTEN: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct Ziel {
    /// `host:port` für die Verbindung.
    pub adresse: String,
    /// Name im Server-Zertifikat.
    pub servername: String,
    /// CA, der das Fahrzeug vertraut (PEM). Sonst wird nichts akzeptiert.
    pub ca: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Tempo {
    /// Simulierte Sekunden je echter Sekunde; 0 = ohne Pausen.
    pub faktor: u32,
    /// Verbindungsversuche hintereinander, danach Fehler.
    pub versuche: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bilanz {
    pub verbindungen: u32,
    pub bestaetigt: u64,
    pub abgelehnt: u64,
}

type Leitung = WebSocket<StreamOwned<ClientConnection, TcpStream>>;

/// Ein Fahrzeug, wie es sich beim Server meldet.
#[derive(Debug)]
pub struct Sender {
    vin: String,
    vin_im_inhalt: String,
    ziel: Ziel,
    tls: Arc<ClientConfig>,
    tempo: Tempo,
}

impl Sender {
    pub fn neu(
        vin: &str,
        vin_im_inhalt: Option<&str>,
        paar: &Paar,
        ziel: Ziel,
        tempo: Tempo,
    ) -> Result<Self, String> {
        let mut wurzeln = RootCertStore::empty();
        for c in CertificateDer::pem_slice_iter(ziel.ca.as_bytes()) {
            let c = c.map_err(|e| format!("Server-CA: {e}"))?;
            wurzeln.add(c).map_err(|e| format!("Server-CA: {e}"))?;
        }
        let kette = CertificateDer::pem_slice_iter(paar.zertifikat.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Fahrzeugzertifikat: {e}"))?;
        let schluessel = PrivateKeyDer::from_pem_slice(paar.schluessel.as_bytes())
            .map_err(|e| format!("Fahrzeugschlüssel: {e}"))?;
        let anbieter = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls = ClientConfig::builder_with_provider(anbieter)
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_root_certificates(wurzeln)
            .with_client_auth_cert(kette, schluessel)
            .map_err(|e| format!("Fahrzeugzertifikat: {e}"))?;
        Ok(Self {
            vin: vin.into(),
            vin_im_inhalt: vin_im_inhalt.unwrap_or(vin).into(),
            ziel,
            tls: Arc::new(tls),
            tempo,
        })
    }

    /// Sendet alles der Reihe nach und wartet auf jede Bestätigung.
    pub fn senden(&self, zustellungen: &[Zustellung]) -> Result<Bilanz, String> {
        self.laufend(zustellungen.iter().cloned())
    }

    /// Wie [`Self::senden`], aber die Zustellungen dürfen erst nach und nach
    /// entstehen. Die Verbindung bleibt dazwischen offen.
    pub fn laufend(
        &self,
        zustellungen: impl IntoIterator<Item = Zustellung>,
    ) -> Result<Bilanz, String> {
        let mut bilanz = Bilanz::default();
        let mut leitung: Option<Leitung> = None;
        let beginn = Instant::now();
        let mut erste = None;
        for mut z in zustellungen {
            if z.neu_verbunden {
                // Das Funkloch trennt sofort, nicht erst bei der nächsten Nachricht.
                trennen(leitung.take());
            }
            self.abwarten(beginn, *erste.get_or_insert(z.um), &z);
            let txid = uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_OID,
                format!("{}:{}", self.vin, z.nachricht.nr).as_bytes(),
            )
            .to_string();
            let mut fehlschlaege = 0u32;
            loop {
                let ergebnis = match leitung.as_mut() {
                    Some(l) => self.eine(l, &txid, &z),
                    None => match self.verbinden() {
                        Ok(l) => {
                            bilanz.verbindungen += 1;
                            leitung = Some(l);
                            continue;
                        }
                        Err(e) => Err(e),
                    },
                };
                match ergebnis {
                    Ok(true) => bilanz.bestaetigt += 1,
                    Ok(false) => bilanz.abgelehnt += 1,
                    Err(e) => {
                        fehlschlaege += 1;
                        if fehlschlaege >= self.tempo.versuche.max(1) {
                            return Err(format!("{}: {e}", self.vin));
                        }
                        if leitung.take().is_some() {
                            z.erneut = true;
                        }
                        std::thread::sleep(pause(fehlschlaege));
                        continue;
                    }
                }
                break;
            }
        }
        trennen(leitung);
        Ok(bilanz)
    }

    fn abwarten(&self, beginn: Instant, erste: jiff::Timestamp, z: &Zustellung) {
        if self.tempo.faktor == 0 {
            return;
        }
        let simuliert = z.um.duration_since(erste).unsigned_abs() / self.tempo.faktor;
        std::thread::sleep(simuliert.saturating_sub(beginn.elapsed()));
    }

    fn verbinden(&self) -> Result<Leitung, String> {
        let adresse = self
            .ziel
            .adresse
            .to_socket_addrs()
            .map_err(|e| format!("{}: {e}", self.ziel.adresse))?
            .next()
            .ok_or_else(|| format!("{}: keine Adresse", self.ziel.adresse))?;
        let tcp = TcpStream::connect_timeout(&adresse, WARTEN).map_err(|e| e.to_string())?;
        tcp.set_nodelay(true).map_err(|e| e.to_string())?;
        tcp.set_read_timeout(Some(WARTEN))
            .map_err(|e| e.to_string())?;
        tcp.set_write_timeout(Some(WARTEN))
            .map_err(|e| e.to_string())?;
        let name = ServerName::try_from(self.ziel.servername.clone()).map_err(|e| e.to_string())?;
        let tls = ClientConnection::new(self.tls.clone(), name).map_err(|e| e.to_string())?;
        let mut anfrage = format!("wss://{}/", self.ziel.servername)
            .into_client_request()
            .map_err(|e| e.to_string())?;
        let kopf = anfrage.headers_mut();
        kopf.insert("X-Network-Interface", HeaderValue::from_static("cellular"));
        kopf.insert("Version", HeaderValue::from_static("tesla-sim"));
        tungstenite::client(anfrage, StreamOwned::new(tls, tcp))
            .map(|(l, _)| l)
            .map_err(|e| format!("Verbindungsaufbau: {e}"))
    }

    /// `true` = bestätigt, `false` = vom Server abgelehnt.
    fn eine(&self, l: &mut Leitung, txid: &str, z: &Zustellung) -> Result<bool, String> {
        let sekunden = u32::try_from(z.nachricht.zeit.as_second()).map_err(|e| e.to_string())?;
        let inhalt = z.protobuf(&self.vin_im_inhalt);
        let u = draht::umschlag(&self.vin, "V", txid, sekunden, &inhalt);
        l.send(Message::binary(u)).map_err(|e| e.to_string())?;
        let frist = Instant::now() + WARTEN;
        while Instant::now() < frist {
            match l.read() {
                Ok(Message::Binary(b)) => match draht::antwort(&b) {
                    Some(Antwort::Bestaetigt(t)) if t == txid => return Ok(true),
                    Some(Antwort::Abgelehnt(_)) => return Ok(false),
                    // Verspätete Bestätigung einer früheren Nachricht.
                    Some(Antwort::Bestaetigt(_)) => {}
                    None => return Err("Antwort des Servers ist unlesbar".into()),
                },
                Ok(Message::Close(_)) => return Err("Server hat getrennt".into()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    break;
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("keine Bestätigung vom Server".into())
    }
}

fn trennen(l: Option<Leitung>) {
    if let Some(mut l) = l {
        // Ob der Server die Verabschiedung noch annimmt, ist egal.
        let _ = l.close(None);
        let _ = l.flush();
    }
}

/// Pause vor dem nächsten Versuch: 1, 2, 4 … höchstens 30 Sekunden.
fn pause(fehlschlaege: u32) -> Duration {
    Duration::from_secs(1 << (fehlschlaege.clamp(1, 6) - 1)).min(Duration::from_secs(30))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_waechst_bis_30_sekunden() {
        let s: Vec<u64> = (1..=8).map(|n| pause(n).as_secs()).collect();
        assert_eq!(s, [1, 2, 4, 8, 16, 30, 30, 30]);
    }
}
