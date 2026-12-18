//! Kacheln nach C2SP tlog-tiles: Höhe 8, volle Breite 256.
//!
//! Eine Hash-Kachel der Ebene `L` mit Index `N` enthält die Knoten-Hashes der
//! Baumebene `8·L` an den Stellen `N·256` bis `N·256 + W − 1`, aneinandergehängt
//! (je 32 Bytes). Unvollständige Kacheln haben die Endung `.p/<W>`.

use crate::Hash;
use crate::merkle::knoten;

/// Breite einer vollen Kachel.
pub const BREITE: u64 = 256;
/// Höhe einer Kachel in Baumebenen.
pub const HOEHE: u32 = 8;

/// Index als Pfad: Gruppen zu drei Ziffern, alle außer der letzten mit `x` davor
/// (`1234067` → `x001/x234/067`).
pub fn index_pfad(n: u64) -> String {
    let mut teile = Vec::new();
    let mut r = n;
    loop {
        teile.push(r % 1000);
        r /= 1000;
        if r == 0 {
            break;
        }
    }
    teile.reverse();
    let letzte = teile.len() - 1;
    teile
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if i < letzte {
                format!("x{t:03}")
            } else {
                format!("{t:03}")
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn endung(breite: u64) -> String {
    if breite == BREITE {
        String::new()
    } else {
        format!(".p/{breite}")
    }
}

/// Pfad einer Hash-Kachel, z. B. `tile/0/x001/234.p/17`.
pub fn hash_pfad(ebene: u32, index: u64, breite: u64) -> String {
    format!("tile/{ebene}/{}{}", index_pfad(index), endung(breite))
}

/// Pfad einer Eintragskachel, z. B. `tile/entries/000`.
pub fn eintrags_pfad(index: u64, breite: u64) -> String {
    format!("tile/entries/{}{}", index_pfad(index), endung(breite))
}

/// Alle Knoten einer Baumebene `h` (0 = Blätter) für einen Baum aus `blaetter`:
/// nur vollständige Teilbäume der Größe `2^h`.
pub fn ebene(blaetter: &[Hash], h: u32) -> Vec<Hash> {
    let mut stufe = blaetter.to_vec();
    for _ in 0..h {
        stufe = stufe
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[l, r]| knoten(l, r))
            .collect();
    }
    stufe
}

/// Inhalt aller Hash-Kacheln einer Kachelebene für einen Baum der Größe `blaetter.len()`:
/// Liste aus (Pfad, Bytes).
pub fn kacheln(blaetter: &[Hash], kachelebene: u32) -> Vec<(String, Vec<u8>)> {
    let knoten = ebene(blaetter, kachelebene * HOEHE);
    knoten
        .chunks(BREITE as usize)
        .enumerate()
        .map(|(i, teil)| {
            let bytes: Vec<u8> = teil.iter().flat_map(|h| h.iter().copied()).collect();
            (hash_pfad(kachelebene, i as u64, teil.len() as u64), bytes)
        })
        .collect()
}

/// Gelesener Kachelpfad (Teil nach `tile/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KachelPfad {
    /// Kachelebene; `None` für Eintragskacheln (`tile/entries/…`).
    pub ebene: Option<u32>,
    /// Kachelindex.
    pub index: u64,
    /// Breite 1 bis 256.
    pub breite: u64,
}

/// Liest einen Kachelpfad wie `tile/0/x001/234.p/17` oder `tile/entries/000`.
/// Nur die kanonische Schreibweise wird angenommen (sonst `None`).
pub fn pfad_lesen(pfad: &str) -> Option<KachelPfad> {
    let rest = pfad.strip_prefix("tile/")?;
    let (kopf, rest) = rest.split_once('/')?;
    let ebene = if kopf == "entries" {
        None
    } else {
        if kopf.len() > 2 || kopf.is_empty() || !kopf.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(kopf.parse::<u32>().ok()?)
    };
    let (index_teil, breite) = match rest.split_once(".p/") {
        Some((i, w)) => {
            if w.is_empty() || w.len() > 3 || !w.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (i, w.parse::<u64>().ok()?)
        }
        None => (rest, BREITE),
    };
    if breite == 0 || breite > BREITE {
        return None;
    }
    let mut index: u64 = 0;
    for teil in index_teil.split('/') {
        let ziffern = teil.strip_prefix('x').unwrap_or(teil);
        if ziffern.len() != 3 || !ziffern.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        index = index
            .checked_mul(1000)?
            .checked_add(ziffern.parse::<u64>().ok()?)?;
    }
    let gelesen = KachelPfad {
        ebene,
        index,
        breite,
    };
    let kanonisch = match ebene {
        Some(e) => hash_pfad(e, index, breite),
        None => eintrags_pfad(index, breite),
    };
    (kanonisch == pfad).then_some(gelesen)
}
