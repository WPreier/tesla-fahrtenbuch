//! Der wachsende Baum muss bitgleich zu den einfachen Funktionen in `merkle` und `kacheln` rechnen.

use fb_log::Hash;
use fb_log::baum::Baum;
use fb_log::kacheln::{KachelPfad, kacheln, pfad_lesen};
use fb_log::merkle::*;

fn blaetter(n: usize) -> Vec<Hash> {
    (0..n).map(|i| blatt(&(i as u64).to_be_bytes())).collect()
}

#[test]
fn gleich_wie_merkle() {
    let alle = blaetter(70);
    let mut baum = Baum::neu();
    assert_eq!(baum.wurzel(0), Some(leer()));
    for b in &alle {
        baum.anhaengen(*b);
    }
    assert_eq!(baum.groesse(), 70);
    for n in 1..=70usize {
        let b = &alle[..n];
        assert_eq!(baum.wurzel(n as u64), Some(wurzel(b)), "Wurzel n={n}");
        for i in 0..n {
            assert_eq!(
                baum.einschluss(i as u64, n as u64),
                einschluss(b, i),
                "Einschluss n={n} i={i}"
            );
        }
        for alt in 1..=n {
            assert_eq!(
                baum.konsistenz(alt as u64, n as u64),
                konsistenz(b, alt),
                "Konsistenz {alt}→{n}"
            );
        }
    }
    assert_eq!(baum.wurzel(71), None);
    assert_eq!(baum.einschluss(70, 70), None);
    assert_eq!(baum.konsistenz(0, 5), Some(vec![]));
}

#[test]
fn kacheln_gleich() {
    let n = 256 * 3 + 17;
    let alle = blaetter(n);
    let mut baum = Baum::neu();
    for b in &alle {
        baum.anhaengen(*b);
    }
    for (pfad, inhalt) in kacheln(&alle, 0) {
        let p = pfad_lesen(&pfad).unwrap();
        assert_eq!(
            baum.kachel(0, p.index, p.breite, n as u64).as_deref(),
            Some(inhalt.as_slice()),
            "{pfad}"
        );
    }
    let (pfad, inhalt) = kacheln(&alle, 1).pop().unwrap();
    assert_eq!(pfad, "tile/1/000.p/3");
    assert_eq!(baum.kachel(1, 0, 3, n as u64), Some(inhalt));
    // Breiter als vorhanden oder für eine kleinere Größe: gibt es nicht.
    assert_eq!(baum.kachel(0, 3, 18, n as u64), None);
    assert_eq!(baum.kachel(0, 3, 1, 256 * 3), None);
    assert!(baum.kachel(0, 2, 256, 256 * 3).is_some());
}

#[test]
fn pfade_lesen() {
    assert_eq!(
        pfad_lesen("tile/0/x001/234.p/17"),
        Some(KachelPfad {
            ebene: Some(0),
            index: 1234,
            breite: 17
        })
    );
    assert_eq!(
        pfad_lesen("tile/entries/000"),
        Some(KachelPfad {
            ebene: None,
            index: 0,
            breite: 256
        })
    );
    for falsch in [
        "tile/0/1",
        "tile/0/001.p/256",
        "tile/0/001.p/0",
        "tile/0/x000/001",
        "tile/0/001/002",
        "tile/00/001",
        "tile/0/001.p/017",
        "tile/a/001",
        "tile/0/001/",
        "tiles/0/001",
    ] {
        assert_eq!(pfad_lesen(falsch), None, "{falsch}");
    }
}
