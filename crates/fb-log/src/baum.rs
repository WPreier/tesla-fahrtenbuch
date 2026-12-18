//! Wachsender Merkle-Baum für den Betrieb.
//!
//! [`crate::merkle`] rechnet jeden Beweis aus allen Blättern neu (einfach, gut prüfbar,
//! aber linear in der Baumgröße). [`Baum`] hält zusätzlich alle **vollständigen**
//! Teilbäume jeder Ebene. Vollständige Teilbäume ändern sich nie, wenn Blätter
//! hinzukommen; deshalb gelten sie für jede frühere Baumgröße weiter. Damit kosten
//! Wurzel, Einschluss- und Konsistenzbeweis für jede Größe `n ≤ groesse()` nur
//! `O(log² n)` Hash-Berechnungen, und Kacheln (C2SP tlog-tiles) sind einfache Ausschnitte.
//!
//! Die Ergebnisse sind bitgleich zu [`crate::merkle`] (geprüft in `tests/baum.rs`).

use crate::Hash;
use crate::kacheln::{BREITE, HOEHE};
use crate::merkle::{knoten, leer};

/// Merkle-Baum nach RFC 9162, an den nur angehängt wird.
#[derive(Debug, Clone, Default)]
pub struct Baum {
    /// `ebenen[k][i]` = Wurzel des vollständigen Teilbaums über die Blätter
    /// `i·2^k .. (i+1)·2^k`. `ebenen[0]` sind die Blatt-Hashes.
    ebenen: Vec<Vec<Hash>>,
}

impl Baum {
    /// Leerer Baum.
    pub fn neu() -> Self {
        Self::default()
    }

    /// Anzahl der Blätter.
    pub fn groesse(&self) -> u64 {
        self.ebenen.first().map_or(0, |e| e.len() as u64)
    }

    /// Hängt einen Blatt-Hash (schon `SHA-256(0x00 ‖ daten)`) an.
    pub fn anhaengen(&mut self, blatt: Hash) {
        let mut wert = blatt;
        let mut k = 0;
        loop {
            if self.ebenen.len() <= k {
                self.ebenen.push(Vec::new());
            }
            let Some(ebene) = self.ebenen.get_mut(k) else {
                return;
            };
            ebene.push(wert);
            let n = ebene.len();
            if !n.is_multiple_of(2) {
                return;
            }
            match (ebene.get(n - 2), ebene.get(n - 1)) {
                (Some(l), Some(r)) => wert = knoten(l, r),
                _ => return,
            }
            k += 1;
        }
    }

    /// Blatt-Hash an Stelle `index`.
    pub fn blatt(&self, index: u64) -> Option<Hash> {
        self.knoten_auf_ebene(0, index)
    }

    /// Wurzel des vollständigen Teilbaums der Ebene `ebene` mit Index `index`.
    pub fn knoten_auf_ebene(&self, ebene: u32, index: u64) -> Option<Hash> {
        let e = self.ebenen.get(usize::try_from(ebene).ok()?)?;
        e.get(usize::try_from(index).ok()?).copied()
    }

    /// MTH(D[start..start+laenge]) nach RFC 9162, `laenge ≥ 1`.
    fn teilwurzel(&self, start: u64, laenge: u64) -> Option<Hash> {
        if laenge == 0 {
            return None;
        }
        if laenge.is_power_of_two() && start.is_multiple_of(laenge) {
            return self.knoten_auf_ebene(laenge.trailing_zeros(), start / laenge);
        }
        let k = teilung(laenge);
        let l = self.teilwurzel(start, k)?;
        let r = self.teilwurzel(start + k, laenge - k)?;
        Some(knoten(&l, &r))
    }

    /// Wurzel des Baums mit den ersten `n` Blättern (`n ≤ groesse()`).
    pub fn wurzel(&self, n: u64) -> Option<Hash> {
        if n > self.groesse() {
            return None;
        }
        if n == 0 {
            return Some(leer());
        }
        self.teilwurzel(0, n)
    }

    /// Einschlussbeweis für Blatt `index` im Baum der Größe `n` (RFC 9162 Abschnitt 2.1.3.1).
    pub fn einschluss(&self, index: u64, n: u64) -> Option<Vec<Hash>> {
        if index >= n || n > self.groesse() {
            return None;
        }
        let mut pfad = Vec::new();
        self.pfad(index, 0, n, &mut pfad)?;
        Some(pfad)
    }

    fn pfad(&self, m: u64, start: u64, laenge: u64, aus: &mut Vec<Hash>) -> Option<()> {
        if laenge <= 1 {
            return Some(());
        }
        let k = teilung(laenge);
        if m < k {
            self.pfad(m, start, k, aus)?;
            aus.push(self.teilwurzel(start + k, laenge - k)?);
        } else {
            self.pfad(m - k, start + k, laenge - k, aus)?;
            aus.push(self.teilwurzel(start, k)?);
        }
        Some(())
    }

    /// Konsistenzbeweis von Größe `alt` zu Größe `neu` (RFC 9162 Abschnitt 2.1.4.1).
    pub fn konsistenz(&self, alt: u64, neu: u64) -> Option<Vec<Hash>> {
        if alt > neu || neu > self.groesse() {
            return None;
        }
        let mut beweis = Vec::new();
        if alt == 0 || alt == neu {
            return Some(beweis);
        }
        self.teilbeweis(alt, 0, neu, true, &mut beweis)?;
        Some(beweis)
    }

    fn teilbeweis(&self, m: u64, start: u64, n: u64, b: bool, aus: &mut Vec<Hash>) -> Option<()> {
        if m == n {
            if !b {
                aus.push(self.teilwurzel(start, n)?);
            }
            return Some(());
        }
        let k = teilung(n);
        if m <= k {
            self.teilbeweis(m, start, k, b, aus)?;
            aus.push(self.teilwurzel(start + k, n - k)?);
        } else {
            self.teilbeweis(m - k, start + k, n - k, false, aus)?;
            aus.push(self.teilwurzel(start, k)?);
        }
        Some(())
    }

    /// Inhalt der Hash-Kachel `kachelebene`/`index` mit Breite `breite` (1 bis 256) für einen
    /// Baum der Größe `n`. `None`, wenn es diese Kachel bei Größe `n` (noch) nicht gibt.
    pub fn kachel(&self, kachelebene: u32, index: u64, breite: u64, n: u64) -> Option<Vec<u8>> {
        if breite == 0 || breite > BREITE || n > self.groesse() {
            return None;
        }
        let h = kachelebene.checked_mul(HOEHE)?;
        let vorhanden = n.checked_shr(h).unwrap_or(0);
        let anfang = index.checked_mul(BREITE)?;
        let ende = anfang.checked_add(breite)?;
        if ende > vorhanden {
            return None;
        }
        let ebene = self.ebenen.get(usize::try_from(h).ok()?)?;
        let teil = ebene.get(usize::try_from(anfang).ok()?..usize::try_from(ende).ok()?)?;
        Some(teil.iter().flat_map(|x| x.iter().copied()).collect())
    }
}

/// Größte Zweierpotenz `k` mit `k < n` (für `n ≥ 2`).
fn teilung(n: u64) -> u64 {
    let mut k = 1;
    while k << 1 < n {
        k <<= 1;
    }
    k
}
