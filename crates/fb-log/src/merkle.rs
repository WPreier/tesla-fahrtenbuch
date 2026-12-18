//! Merkle-Baum nach RFC 9162 Abschnitt 2.1.

use crate::Hash;
use sha2::{Digest, Sha256};

/// Hash eines Blattes: `SHA-256(0x00 || daten)`.
pub fn blatt(daten: &[u8]) -> Hash {
    let mut h = Sha256::new();
    h.update([0u8]);
    h.update(daten);
    h.finalize().into()
}

/// Hash eines inneren Knotens: `SHA-256(0x01 || links || rechts)`.
pub fn knoten(links: &Hash, rechts: &Hash) -> Hash {
    let mut h = Sha256::new();
    h.update([1u8]);
    h.update(links);
    h.update(rechts);
    h.finalize().into()
}

/// Hash des leeren Baums: `SHA-256("")`.
pub fn leer() -> Hash {
    Sha256::digest([]).into()
}

/// Größte Zweierpotenz echt kleiner als `n` (für `n >= 2`).
fn teilung(n: usize) -> usize {
    debug_assert!(n >= 2);
    let mut k = 1;
    while k << 1 < n {
        k <<= 1;
    }
    k
}

/// Wurzel (MTH) über die Blatt-Hashes.
pub fn wurzel(blaetter: &[Hash]) -> Hash {
    match blaetter.len() {
        0 => leer(),
        1 => blaetter[0],
        n => {
            let k = teilung(n);
            knoten(&wurzel(&blaetter[..k]), &wurzel(&blaetter[k..]))
        }
    }
}

/// Einschlussbeweis (PATH) für Blatt `index` (RFC 9162 Abschnitt 2.1.3.1).
pub fn einschluss(blaetter: &[Hash], index: usize) -> Option<Vec<Hash>> {
    if index >= blaetter.len() {
        return None;
    }
    let mut aus = Vec::new();
    pfad(index, blaetter, &mut aus);
    Some(aus)
}

fn pfad(m: usize, d: &[Hash], aus: &mut Vec<Hash>) {
    let n = d.len();
    if n <= 1 {
        return;
    }
    let k = teilung(n);
    if m < k {
        pfad(m, &d[..k], aus);
        aus.push(wurzel(&d[k..]));
    } else {
        pfad(m - k, &d[k..], aus);
        aus.push(wurzel(&d[..k]));
    }
}

/// Prüft einen Einschlussbeweis (RFC 9162 Abschnitt 2.1.3.2).
pub fn einschluss_pruefen(
    index: u64,
    groesse: u64,
    blatt: &Hash,
    beweis: &[Hash],
    wurzel: &Hash,
) -> bool {
    if index >= groesse {
        return false;
    }
    let (mut f, mut s) = (index, groesse - 1);
    let mut r = *blatt;
    for p in beweis {
        if s == 0 {
            return false;
        }
        if f & 1 == 1 || f == s {
            r = knoten(p, &r);
            if f & 1 == 0 {
                while f & 1 == 0 && f != 0 {
                    f >>= 1;
                    s >>= 1;
                }
            }
        } else {
            r = knoten(&r, p);
        }
        f >>= 1;
        s >>= 1;
    }
    s == 0 && r == *wurzel
}

/// Konsistenzbeweis von Größe `alt` zur ganzen Liste (RFC 9162 Abschnitt 2.1.4.1).
pub fn konsistenz(blaetter: &[Hash], alt: usize) -> Option<Vec<Hash>> {
    if alt == 0 || alt > blaetter.len() {
        return None;
    }
    let mut aus = Vec::new();
    unterbeweis(alt, blaetter, true, &mut aus);
    Some(aus)
}

fn unterbeweis(m: usize, d: &[Hash], b: bool, aus: &mut Vec<Hash>) {
    let n = d.len();
    if m == n {
        if !b {
            aus.push(wurzel(d));
        }
        return;
    }
    let k = teilung(n);
    if m <= k {
        unterbeweis(m, &d[..k], b, aus);
        aus.push(wurzel(&d[k..]));
    } else {
        unterbeweis(m - k, &d[k..], false, aus);
        aus.push(wurzel(&d[..k]));
    }
}

/// Prüft einen Konsistenzbeweis (RFC 9162 Abschnitt 2.1.4.2).
pub fn konsistenz_pruefen(
    alt: u64,
    neu: u64,
    alt_wurzel: &Hash,
    neu_wurzel: &Hash,
    beweis: &[Hash],
) -> bool {
    if alt == 0 || alt > neu {
        return false;
    }
    if alt == neu {
        return beweis.is_empty() && alt_wurzel == neu_wurzel;
    }
    let mut pfad: Vec<Hash> = beweis.to_vec();
    if alt.is_power_of_two() {
        pfad.insert(0, *alt_wurzel);
    }
    let Some((erstes, rest)) = pfad.split_first() else {
        return false;
    };
    let (mut f, mut s) = (alt - 1, neu - 1);
    if f & 1 == 1 {
        while f & 1 == 1 {
            f >>= 1;
            s >>= 1;
        }
    }
    let (mut fr, mut sr) = (*erstes, *erstes);
    for c in rest {
        if s == 0 {
            return false;
        }
        if f & 1 == 1 || f == s {
            fr = knoten(c, &fr);
            sr = knoten(c, &sr);
            if f & 1 == 0 {
                while f & 1 == 0 && f != 0 {
                    f >>= 1;
                    s >>= 1;
                }
            }
        } else {
            sr = knoten(&sr, c);
        }
        f >>= 1;
        s >>= 1;
    }
    s == 0 && fr == *alt_wurzel && sr == *neu_wurzel
}
