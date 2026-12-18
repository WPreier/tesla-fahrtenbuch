//! Checkpoint-Text nach C2SP tlog-checkpoint:
//! `<origin>\n<größe>\n<wurzel base64>\n` und optionale Erweiterungszeilen.
//! Die Signaturzeilen (C2SP signed-note) hängt der Signierdienst an.

use crate::Hash;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Ein Checkpoint (ohne Signaturen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// Herkunft, eindeutiger Name des Logs, z. B. `seals.ppc.at/log/2027`.
    pub herkunft: String,
    /// Anzahl der Blätter.
    pub groesse: u64,
    /// Wurzel-Hash.
    pub wurzel: Hash,
    /// Erweiterungszeilen (ohne Zeilenende).
    pub erweiterungen: Vec<String>,
}

/// Fehler beim Lesen eines Checkpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fehler(pub &'static str);

impl Checkpoint {
    /// Text des Checkpoints, wie er signiert wird.
    pub fn text(&self) -> String {
        let mut t = format!(
            "{}\n{}\n{}\n",
            self.herkunft,
            self.groesse,
            STANDARD.encode(self.wurzel)
        );
        for e in &self.erweiterungen {
            t.push_str(e);
            t.push('\n');
        }
        t
    }

    /// Liest den Text (ohne Signaturblock).
    pub fn lesen(text: &str) -> Result<Self, Fehler> {
        let rumpf = text.strip_suffix('\n').ok_or(Fehler("Zeilenende fehlt"))?;
        let mut zeilen = rumpf.split('\n');
        let herkunft = zeilen
            .next()
            .filter(|s| !s.is_empty())
            .ok_or(Fehler("Herkunft fehlt"))?;
        let g = zeilen.next().ok_or(Fehler("Größe fehlt"))?;
        if g.is_empty()
            || (g.len() > 1 && g.starts_with('0'))
            || !g.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(Fehler("Größe ungültig"));
        }
        let groesse = g.parse().map_err(|_| Fehler("Größe zu groß"))?;
        let w = STANDARD
            .decode(zeilen.next().ok_or(Fehler("Wurzel fehlt"))?)
            .map_err(|_| Fehler("Wurzel kein Base64"))?;
        let wurzel: Hash = w.try_into().map_err(|_| Fehler("Wurzel nicht 32 Bytes"))?;
        let erweiterungen: Vec<String> = zeilen.map(str::to_string).collect();
        if erweiterungen.iter().any(String::is_empty) {
            return Err(Fehler("leere Erweiterungszeile"));
        }
        Ok(Self {
            herkunft: herkunft.to_string(),
            groesse,
            wurzel,
            erweiterungen,
        })
    }
}
