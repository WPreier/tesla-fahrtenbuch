//! Prüfungen gegen die Testvektoren von Certificate Transparency (RFC 6962/9162)
//! und vollständige Prüfung aller Beweise kleiner Bäume.

use fb_log::Hash;
use fb_log::checkpoint::Checkpoint;
use fb_log::kacheln::{eintrags_pfad, hash_pfad, index_pfad, kacheln};
use fb_log::merkle::*;

fn ct_blaetter() -> Vec<Hash> {
    let daten: [&[u8]; 8] = [
        b"",
        b"\x00",
        b"\x10",
        b"\x20\x21",
        b"\x30\x31",
        b"\x40\x41\x42\x43",
        b"\x50\x51\x52\x53\x54\x55\x56\x57",
        b"\x60\x61\x62\x63\x64\x65\x66\x67\x68\x69\x6a\x6b\x6c\x6d\x6e\x6f",
    ];
    daten.iter().map(|d| blatt(d)).collect()
}

#[test]
fn ct_wurzeln() {
    let soll = [
        "6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d",
        "fac54203e7cc696cf0dfcb42c92a1d9dbaf70ad9e621f4bd8d98662f00e3c125",
        "aeb6bcfe274b70a14fb067a5e5578264db0fa9b51af5e0ba159158f329e06e77",
        "d37ee418976dd95753c1c73862b9398fa2a2cf9b4ff0fdfe8b30cd95209614b7",
        "4e3bbb1f7b478dcfe71fb631631519a3bca12c9aefca1612bfce4c13a86264d4",
        "76e67dadbcdf1e10e1b74ddc608abd2f98dfb16fbce75277b5232a127f2087ef",
        "ddb89be403809e325750d3d263cd78929c2942b7942a34b77e122c9594a74c8c",
        "5dc9da79a70659a9ad559cb701ded9a2ab9d823aad2f4960cfe370eff4604328",
    ];
    let b = ct_blaetter();
    for (n, s) in soll.iter().enumerate() {
        assert_eq!(hex::encode(wurzel(&b[..=n])), *s, "Größe {}", n + 1);
    }
    assert_eq!(
        hex::encode(leer()),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

fn blaetter(n: usize) -> Vec<Hash> {
    (0..n).map(|i| blatt(&(i as u64).to_be_bytes())).collect()
}

#[test]
fn alle_einschlussbeweise() {
    for n in 1..=40 {
        let b = blaetter(n);
        let w = wurzel(&b);
        for i in 0..n {
            let p = einschluss(&b, i).unwrap();
            assert!(
                einschluss_pruefen(i as u64, n as u64, &b[i], &p, &w),
                "n={n} i={i}"
            );
            let mut falsch = b[i];
            falsch[0] ^= 1;
            assert!(!einschluss_pruefen(i as u64, n as u64, &falsch, &p, &w));
            if !p.is_empty() {
                assert!(!einschluss_pruefen(i as u64, n as u64, &b[i], &p[1..], &w));
            }
            assert!(
                !einschluss_pruefen(n as u64, n as u64, &b[i], &p, &w),
                "Index außerhalb"
            );
        }
        assert!(einschluss(&b, n).is_none());
    }
}

#[test]
fn alle_konsistenzbeweise() {
    for n in 1..=40 {
        let b = blaetter(n);
        let wn = wurzel(&b);
        for m in 1..=n {
            let wm = wurzel(&b[..m]);
            let p = konsistenz(&b, m).unwrap();
            assert!(
                konsistenz_pruefen(m as u64, n as u64, &wm, &wn, &p),
                "m={m} n={n}"
            );
            let mut falsch = wm;
            falsch[31] ^= 1;
            assert!(
                !konsistenz_pruefen(m as u64, n as u64, &falsch, &wn, &p),
                "m={m} n={n}"
            );
            if m < n {
                assert!(!konsistenz_pruefen(m as u64, n as u64, &wm, &wm, &p));
            }
        }
    }
}

#[test]
fn kachelpfade() {
    assert_eq!(index_pfad(0), "000");
    assert_eq!(index_pfad(1234067), "x001/x234/067");
    assert_eq!(hash_pfad(0, 1234067, 256), "tile/0/x001/x234/067");
    assert_eq!(hash_pfad(1, 5, 17), "tile/1/005.p/17");
    assert_eq!(eintrags_pfad(2, 3), "tile/entries/002.p/3");
}

#[test]
fn kacheln_ergeben_die_wurzel() {
    let b = blaetter(256 * 3 + 5);
    let k0 = kacheln(&b, 0);
    assert_eq!(k0.len(), 4);
    assert_eq!(k0[3].0, "tile/0/003.p/5");
    assert_eq!(k0[0].1.len(), 256 * 32);
    let k1 = kacheln(&b, 1);
    assert_eq!(k1.len(), 1);
    assert_eq!(k1[0].0, "tile/1/000.p/3");
    // Die drei Hashes der Ebene 8 sind die Wurzeln der vollen Teilbäume.
    assert_eq!(&k1[0].1[..32], &wurzel(&b[..256]));
}

#[test]
fn checkpoint_hin_und_zurueck() {
    let c = Checkpoint {
        herkunft: "seals.ppc.at/log/test".into(),
        groesse: 8,
        wurzel: wurzel(&ct_blaetter()),
        erweiterungen: vec!["ppc-seal 1".into()],
    };
    let t = c.text();
    assert_eq!(
        t,
        "seals.ppc.at/log/test\n8\nXcnaeacGWamtVZy3Ad7ZoqudgjqtL0lgz+Nw7/RgQyg=\nppc-seal 1\n"
    );
    assert_eq!(Checkpoint::lesen(&t).unwrap(), c);
    assert!(Checkpoint::lesen("x\n08\nAA==\n").is_err());
    assert!(Checkpoint::lesen("x\n1\nAA==").is_err());
}
