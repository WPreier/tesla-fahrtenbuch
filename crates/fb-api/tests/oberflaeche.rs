//! Der ganze Weg mit echter Datenbank: einladen, Passkey, PIN, Check-in,
//! simulierte Fahrt, Zweck, Rechte, Abschluss.
//!
//! Braucht `FB_TEST_DATABASE_URL` (Superuser eines Wegwerf-Clusters), docs/20.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use fb_api::b64;
use fb_api::dienst::{Anfrage, Angaben, Antwort, Dienst, TeslaApp};
use fb_api::einstellungen::partei;
use fb_api::zugang::Rolle;
use fb_fahrt::flotte::Flotte;
use fb_ledger::journal::{self, Antrag};
use fb_ledger::migration;
use fb_ledger::schluessel::{Hauptschluessel, zufall};
use jiff::{SignedDuration, Timestamp};
use postgres::{Client, Config, NoTls};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tesla_sim::szenario::Szenario;
use tesla_sim::telemetrie::{Takte, zustellungen};
use uuid::Uuid;

const ORIGIN: &str = "http://localhost:8040";

struct Umgebung {
    cfg: Config,
    db: String,
    admin: Client,
    schluessel: [u8; 32],
    dienst: Dienst,
    jetzt: Timestamp,
}

impl Drop for Umgebung {
    fn drop(&mut self) {
        if let Ok(mut c) = self.cfg.connect(NoTls) {
            let _ = c.batch_execute(&format!("DROP DATABASE {} WITH (FORCE)", self.db));
        }
    }
}

/// Eine Person mit Handy (Passkey) und Browser (Cookie).
struct Nutzer {
    paar: EcdsaKeyPair,
    kennung: [u8; 16],
    zaehler: u32,
    cookie: String,
    zeichen: String,
    id: String,
}

impl Umgebung {
    fn neu(jetzt: &str) -> Option<Self> {
        let Ok(url) = std::env::var("FB_TEST_DATABASE_URL") else {
            assert!(std::env::var("CI").is_err(), "Datenbank fehlt in der CI");
            eprintln!("übersprungen: FB_TEST_DATABASE_URL ist nicht gesetzt");
            return None;
        };
        let cfg: Config = url.parse().unwrap();
        let db = format!("fb_test_{}", Uuid::new_v4().simple());
        cfg.connect(NoTls)
            .unwrap()
            .batch_execute(&format!("CREATE DATABASE {db}"))
            .unwrap();
        let mut in_db = cfg.clone();
        in_db.dbname(&db);
        let mut admin = in_db.connect(NoTls).unwrap();
        migration::migrieren(&mut admin).unwrap();
        let schluessel: [u8; 32] = zufall().unwrap();
        let postgres::config::Host::Unix(p) = &cfg.get_hosts()[0] else {
            panic!("FB_TEST_DATABASE_URL muss auf einen Socket zeigen");
        };
        let port = cfg.get_ports().first().copied().unwrap_or(5432);
        let dienst = Dienst::neu(Angaben {
            // Unter der eigenen Rolle, mit nur deren Rechten.
            adresse: format!("host={} port={port} user=fb_api dbname={db}", p.display()),
            mandant: "ppc".into(),
            haupt: Hauptschluessel::neu(schluessel).unwrap(),
            partei: partei(ORIGIN).unwrap(),
            tesla: Some(TeslaApp {
                client_id: "app 1".into(),
                anmeldung: "http://127.0.0.1:8600".into(),
            }),
        })
        .unwrap();
        Some(Self {
            cfg,
            db,
            admin,
            schluessel,
            dienst,
            jetzt: jetzt.parse().unwrap(),
        })
    }

    fn roh(&self, n: Option<&Nutzer>, methode: &str, weg: &str, inhalt: &Value) -> Antwort {
        let (pfad, abfrage) = weg.split_once('?').unwrap_or((weg, ""));
        self.dienst.behandeln(&Anfrage {
            methode: methode.into(),
            pfad: pfad.into(),
            abfrage: abfrage.into(),
            origin: Some(ORIGIN.into()),
            zeichen: n.map(|n| n.zeichen.clone()),
            cookie: n.map(|n| n.cookie.clone()),
            inhalt: inhalt.to_string().into_bytes(),
            jetzt: self.jetzt,
        })
    }

    fn holen(&self, n: &Nutzer, weg: &str) -> Value {
        let a = self.roh(Some(n), "GET", weg, &json!(null));
        assert_eq!(a.status, 200, "{weg}: {}", a.inhalt);
        a.inhalt
    }

    fn senden(&self, n: &Nutzer, weg: &str, inhalt: Value) -> Value {
        let a = self.roh(Some(n), "POST", weg, &inhalt);
        assert_eq!(a.status, 200, "{weg}: {}", a.inhalt);
        a.inhalt
    }

    fn nein(&self, n: &Nutzer, weg: &str, inhalt: Value) -> String {
        let a = self.roh(Some(n), "POST", weg, &inhalt);
        assert_ne!(a.status, 200, "{weg}");
        a.inhalt["fehler"].as_str().unwrap().into()
    }

    fn client_data(typ: &str, aufgabe: &Value) -> Vec<u8> {
        json!({"type": typ, "challenge": aufgabe, "origin": ORIGIN})
            .to_string()
            .into_bytes()
    }

    /// Einladung annehmen: Passkey anlegen und anmelden.
    fn einrichten(&self, link: &str) -> Nutzer {
        let einladung = link.rsplit('/').next().unwrap();
        let a = self.roh(
            None,
            "POST",
            "einladung/beginnen",
            &json!({ "einladung": einladung }),
        );
        assert_eq!(a.status, 200, "{}", a.inhalt);
        let paar = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_ASN1_SIGNING).unwrap();
        let kennung: [u8; 16] = zufall().unwrap();
        let cd = Self::client_data("webauthn.create", &a.inhalt["aufgabe"]);
        let attestation = attestierung(&paar, &kennung);
        let ein = json!({"einladung": einladung, "passkey": {
            "client_data": b64::encode(&cd), "attestation": b64::encode(&attestation)}});
        let a = self.roh(None, "POST", "einladung", &ein);
        assert_eq!(a.status, 200, "{}", a.inhalt);
        // Zweimal geht nicht.
        assert_eq!(self.roh(None, "POST", "einladung", &ein).status, 410);
        let mut n = Nutzer {
            paar,
            kennung,
            zaehler: 0,
            cookie: a.cookie.unwrap(),
            zeichen: String::new(),
            id: String::new(),
        };
        let ich = self.holen(&n, "ich");
        n.zeichen = ich["zeichen"].as_str().unwrap().into();
        n.id = ich["id"].as_str().unwrap().into();
        n
    }

    fn neu_anmelden(&self, n: &mut Nutzer) {
        let a = self.roh(None, "POST", "anmelden/beginnen", &json!({}));
        let nachweis = n.nachweis(&a.inhalt["aufgabe"]);
        let a = self.roh(None, "POST", "anmelden", &nachweis);
        assert_eq!(a.status, 200, "{}", a.inhalt);
        n.cookie = a.cookie.unwrap();
        n.zeichen = self.holen(n, "ich")["zeichen"].as_str().unwrap().into();
    }

    fn bestaetigen(&self, n: &mut Nutzer, weg: &str, mut inhalt: Value) -> Antwort {
        let a = self.senden(n, "bestaetigen", json!({}));
        inhalt["nachweis"] = n.nachweis(&a["aufgabe"]);
        self.roh(Some(n), "POST", weg, &inhalt)
    }

    /// Bucht, was `fb-ingest` zu einem Szenario buchen würde, und gibt dessen
    /// Ereignisse der Reihe nach frei.
    fn fahren(&mut self, szenario: &Szenario) {
        let f = &szenario.fahrzeuge[0];
        let mut flotte = Flotte::neu([f.vin.as_str()]);
        let mut l = Vec::new();
        for z in zustellungen(szenario, f, &Takte::projekt().unwrap()) {
            flotte.nachricht(z.um, &z.protobuf(&f.vin), &mut l);
            self.jetzt = self.jetzt.max(z.um);
        }
        self.jetzt += SignedDuration::from_mins(10);
        flotte.uhr(self.jetzt, &mut l);
        let haupt = Hauptschluessel::neu(self.schluessel).unwrap();
        for b in l {
            let a = Antrag {
                event_id: b.event_id,
                mandant: "ppc".into(),
                monat: b.monat,
                typ: b.typ.into(),
                schema: 1,
                inhalt: b.inhalt,
                bezug: b.bezug,
                belege: Vec::new(),
            };
            journal::buchen(&mut self.admin, &haupt, &a).unwrap();
        }
    }
}

impl Nutzer {
    fn nachweis(&mut self, aufgabe: &Value) -> Value {
        self.zaehler += 1;
        let cd = Umgebung::client_data("webauthn.get", aufgabe);
        let mut ad = Sha256::digest(b"localhost").to_vec();
        ad.push(0x05);
        ad.extend(self.zaehler.to_be_bytes());
        let mut nachricht = ad.clone();
        nachricht.extend(Sha256::digest(&cd));
        let zufall = aws_lc_rs::rand::SystemRandom::new();
        let sig = self.paar.sign(&zufall, &nachricht).unwrap();
        json!({"kennung": b64::encode(&self.kennung), "client_data": b64::encode(&cd),
               "auth_data": b64::encode(&ad), "signatur": b64::encode(sig.as_ref())})
    }
}

/// `attestationObject` mit `fmt: none`, von Hand als CBOR.
fn attestierung(paar: &EcdsaKeyPair, kennung: &[u8; 16]) -> Vec<u8> {
    let punkt = paar.public_key().as_ref();
    let mut ad = Sha256::digest(b"localhost").to_vec();
    ad.push(0x45);
    ad.extend([0; 4]);
    ad.extend([0; 16]);
    ad.extend([0, 16]);
    ad.extend(kennung);
    ad.extend([0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20]);
    ad.extend(&punkt[1..33]);
    ad.extend([0x22, 0x58, 0x20]);
    ad.extend(&punkt[33..65]);
    let mut o = b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData\x58".to_vec();
    o.push(u8::try_from(ad.len()).unwrap());
    o.extend(ad);
    o
}

#[test]
fn vom_einsteigen_bis_zum_abschluss() {
    let szenario = Szenario::laden("T-FAHRT-01").unwrap();
    let vin = szenario.fahrzeuge[0].vin.clone();
    let vorher = szenario.start - SignedDuration::from_mins(5);
    let Some(mut u) = Umgebung::neu(&vorher.to_string()) else {
        return;
    };
    // Die Einladung von der Befehlszeile gilt ab der echten Uhrzeit.
    let link = u
        .dienst
        .person_anlegen("Anna Chef", Rolle::Verwaltung)
        .unwrap();
    let mut chef = u.einrichten(&link);
    let a = u.bestaetigen(
        &mut chef,
        "personen",
        json!({"name": "Bert", "rolle": "fahrer"}),
    );
    let mut bert = u.einrichten(a.inhalt["einladung"].as_str().unwrap());
    let a = u.bestaetigen(
        &mut chef,
        "personen",
        json!({"name": "Cara", "rolle": "fahrer"}),
    );
    let cara = u.einrichten(a.inhalt["einladung"].as_str().unwrap());

    let auto = u.senden(&chef, "fahrzeuge", json!({"vin": vin, "name": "Hedwig"}));
    let auto = auto["id"].as_str().unwrap().to_string();
    assert!(!auto.contains(&vin));
    u.senden(
        &chef,
        &format!("fahrzeuge/{auto}/stammfahrer"),
        json!({"person": cara.id}),
    );
    assert_eq!(
        u.nein(&bert, "fahrzeuge", json!({"vin": vin, "name": "x"})),
        "verboten"
    );

    // Check-in nur mit PIN.
    let ein = |pin: &str| json!({"fahrzeug": auto, "pin": pin});
    assert_eq!(u.nein(&bert, "checkin", ein("480217")), "pin_fehlt");
    assert_eq!(
        u.nein(&bert, "pin", json!({"pin": "480217"})),
        "form",
        "ohne Passkey"
    );
    assert_eq!(
        u.bestaetigen(&mut bert, "pin", json!({"pin": "123456"}))
            .status,
        400
    );
    assert_eq!(
        u.bestaetigen(&mut bert, "pin", json!({"pin": "480217"}))
            .status,
        200
    );
    assert_eq!(u.nein(&bert, "checkin", ein("000000")), "pin_falsch");
    u.senden(&bert, "checkin", ein("480217"));
    let sicht = |n: &Nutzer| u.holen(n, "fahrzeuge")["fahrzeuge"][0].clone();
    assert_eq!(sicht(&bert)["ich_angemeldet"], true);
    assert_eq!(sicht(&cara)["belegt"], true);
    assert!(
        sicht(&cara).get("angemeldet").is_none(),
        "Namen nur für die Verwaltung"
    );

    u.fahren(&szenario);
    let monat = szenario.start.to_string()[..7].to_string();
    let liste = format!("fahrten?monat={monat}");
    let l = u.holen(&bert, &liste);
    let f = &l["fahrten"][0];
    assert_eq!(
        (&f["kategorie"], &f["offen"]),
        (&json!("betrieblich"), &json!(true))
    );
    let weg = format!("fahrten/{}", f["id"].as_str().unwrap());
    assert_eq!(u.holen(&cara, &liste)["fahrten"], json!([]));
    assert_eq!(u.nein(&cara, &weg, json!({"zweck": "x"})), "unbekannt");

    u.senden(
        &bert,
        &weg,
        json!({"zweck": "Kundenbesuch", "ziel": "Halle 3"}),
    );
    u.senden(&bert, &weg, json!({"zweck": "Montage"}));
    let f = u.holen(&bert, &liste)["fahrten"][0].clone();
    assert_eq!(
        (&f["offen"], &f["ziel"]),
        (&json!(false), &json!("Halle 3"))
    );
    assert_eq!(f["aenderungen"].as_array().unwrap().len(), 3);
    assert_eq!(u.nein(&bert, &weg, json!({"strecke_m": "1"})), "form");
    assert_eq!(u.nein(&bert, &weg, json!({"zweck": "a\u{0}b"})), "text");

    // Private Fahrten sieht die Verwaltung nur mit Zeit und Kilometern.
    let alle = format!("{liste}&alle=1");
    assert_eq!(u.holen(&chef, &alle)["fahrten"][0]["zweck"], "Montage");
    u.senden(&bert, &weg, json!({"kategorie": "privat"}));
    let f = u.holen(&chef, &alle)["fahrten"][0].clone();
    assert_eq!(f["verdeckt"], true);
    for k in ["zweck", "ziel", "ort_ende", "aenderungen"] {
        assert!(f.get(k).is_none(), "{k}");
    }
    assert!(f["strecke_m"].as_i64().unwrap() > 0);
    assert_eq!(u.nein(&chef, &weg, json!({"zweck": "x"})), "verdeckt");
    assert_eq!(u.roh(Some(&bert), "GET", &alle, &json!(null)).status, 403);
    let z = u.holen(&bert, "zugriffe");
    assert_eq!(z["zugriffe"].as_array().unwrap().len(), 2);
    assert_eq!(z["zugriffe"][0]["wer"], "Anna Chef");

    // Zweite Fahrt ohne Anmeldung: Stammfahrer, privat.
    let mut zweites = szenario.clone();
    zweites.start = u.jetzt + SignedDuration::from_hours(1);
    u.fahren(&zweites);
    let f = u.holen(&cara, &liste)["fahrten"][0].clone();
    assert_eq!(
        (&f["kategorie"], &f["fahrer_quelle"]),
        (&json!("privat"), &json!("stammfahrer"))
    );

    // Beide Fahrten enden am selben Ort, aber aus Berts privater Fahrt folgt für Cara nichts.
    assert_eq!(f["vorschlag"], json!(null));
    // Seit der ersten Fahrt fehlt kein Kilometer, das Szenario beginnt aber wieder von vorn.
    let l = u.holen(&chef, &alle);
    assert!(l["luecken"][0]["fehlt_m"].as_i64().unwrap() < 0);
    assert!(
        u.holen(&cara, &liste)["luecken"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Cara trägt den Zweck ein, die nächste Fahrt dorthin bekommt ihn als Vorschlag.
    let caras = format!("fahrten/{}", f["id"].as_str().unwrap());
    u.senden(
        &cara,
        &caras,
        json!({"kategorie": "betrieblich", "zweck": "Abholung", "kunde": "Muster"}),
    );
    zweites.start = u.jetzt + SignedDuration::from_hours(1);
    u.fahren(&zweites);
    let f = u.holen(&cara, &liste)["fahrten"][1].clone();
    let v = f["vorschlag"].clone();
    assert_eq!(
        (&v["regel"], &v["kategorie"], &v["zweck"], &v["kunde"]),
        (
            &json!("frueher"),
            &json!("betrieblich"),
            &json!("Abholung"),
            &json!("Muster")
        )
    );
    let l = u.holen(&chef, &alle);
    assert_eq!(
        l["fahrten"][2]["vorschlag"],
        json!(null),
        "nur für Cara selbst"
    );
    let nimm = |v: &Value| json!({"liste": [{"id": f["id"], "vorschlag": v}]});
    let mut falsch = v.clone();
    falsch["zweck"] = json!("Anderes");
    assert_eq!(u.nein(&cara, "vorschlaege", nimm(&falsch)), "vorschlag_alt");
    assert_eq!(u.nein(&bert, "vorschlaege", nimm(&v)), "unbekannt");
    assert_eq!(u.nein(&cara, "vorschlaege", json!({"liste": []})), "form");
    u.senden(&cara, "vorschlaege", nimm(&v));
    let f = u.holen(&cara, &liste)["fahrten"][1].clone();
    assert_eq!(
        (&f["zweck"], &f["vorschlag"]),
        (&json!("Abholung"), &json!(null))
    );
    assert_eq!(u.nein(&cara, "vorschlaege", nimm(&v)), "vorschlag_alt");

    // Nachtrag, zweimal gesendet, steht einmal im Buch.
    let neu = json!({"id": Uuid::new_v4(), "fahrzeug": auto,
        "beginn": (vorher - SignedDuration::from_hours(5)).to_string(),
        "ende": (vorher - SignedDuration::from_hours(4)).to_string(), "strecke_m": 42000,
        "angaben": {"start": "Wien", "ziel": "Graz", "kategorie": "betrieblich", "zweck": "Messe"}});
    u.senden(&bert, "fahrten", neu.clone());
    u.senden(&bert, "fahrten", neu.clone());
    assert_eq!(
        u.holen(&bert, &liste)["fahrten"].as_array().unwrap().len(),
        2
    );
    let mut andere = neu;
    andere["id"] = json!(Uuid::new_v4());
    assert_eq!(u.nein(&bert, "fahrten", andere), "ueberschneidung");

    // Abschluss: nicht zu früh, dann endgültig.
    let schluss = format!("monate/{monat}/abschluss");
    let a = u.bestaetigen(&mut chef, &schluss, json!({}));
    assert_eq!(a.inhalt["fehler"], "monat_laeuft");
    assert!(u.dienst.takt(u.jetzt).unwrap().is_empty());
    let faellig = u.jetzt + SignedDuration::from_hours(24 * 47);
    assert_eq!(
        u.dienst.takt(faellig).unwrap(),
        std::slice::from_ref(&monat)
    );
    assert!(u.dienst.takt(faellig).unwrap().is_empty());

    // Fahrtenbuch: endgültig, bei jedem Abruf bytegleich, einmal im Journal.
    // Die Wartung räumt nach der echten Uhr auf, die Sitzungen sind also weg.
    u.jetzt = faellig;
    u.neu_anmelden(&mut chef);
    u.neu_anmelden(&mut bert);
    let auto_buch = format!("fahrtenbuch?monat={monat}&fahrzeug={auto}");
    let datei = |n: &Nutzer, weg: &str| u.roh(Some(n), "GET", weg, &json!(null));
    assert_eq!(datei(&bert, &auto_buch).status, 403);
    assert_eq!(
        datei(
            &bert,
            &format!("fahrtenbuch?monat={monat}&person={}", cara.id)
        )
        .status,
        403
    );
    let pdf = datei(&chef, &auto_buch).datei.unwrap();
    assert_eq!(pdf.name, format!("fahrtenbuch-{monat}-hedwig.pdf"));
    assert!(pdf.inhalt.starts_with(b"%PDF-"));
    assert_eq!(datei(&chef, &auto_buch).datei.unwrap(), pdf);
    let csv = datei(&chef, &format!("{auto_buch}&format=csv"))
        .datei
        .unwrap();
    let csv = String::from_utf8(csv.inhalt).unwrap();
    assert_eq!(csv.lines().count(), 5, "{csv}");
    assert!(
        csv.contains(";Wien;Graz;") && csv.contains(";42,000;betrieblich;Messe;"),
        "{csv}"
    );
    assert!(
        !csv.contains("Montage") && !csv.contains("Halle 3"),
        "privat: {csv}"
    );
    let eigenes = datei(&bert, &format!("fahrtenbuch?monat={monat}"))
        .datei
        .unwrap();
    assert_eq!(eigenes.name, format!("fahrtenbuch-{monat}-bert.pdf"));
    assert_eq!(
        u.holen(&bert, "zugriffe")["zugriffe"][0]["was"],
        "fahrtenbuch"
    );
    let n: i64 = u
        .admin
        .query_one(
            "SELECT count(*) FROM journal.ereignis WHERE typ = 'EXPORT_ERSTELLT'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(n, 2);
}

#[test]
fn fremde_seiten_und_alte_sitzungen() {
    let Some(mut u) = Umgebung::neu(&Timestamp::now().to_string()) else {
        return;
    };
    let link = u.dienst.person_anlegen("Anna", Rolle::Verwaltung).unwrap();
    let mut n = u.einrichten(&link);

    let ohne = |f: &dyn Fn(&mut Anfrage)| {
        let mut a = Anfrage {
            methode: "POST".into(),
            pfad: "abmelden".into(),
            abfrage: String::new(),
            origin: Some(ORIGIN.into()),
            zeichen: Some(n.zeichen.clone()),
            cookie: Some(n.cookie.clone()),
            inhalt: b"{}".to_vec(),
            jetzt: u.jetzt,
        };
        f(&mut a);
        u.dienst.behandeln(&a).status
    };
    assert_eq!(
        ohne(&|a| a.origin = Some("https://boese.example".into())),
        403
    );
    assert_eq!(ohne(&|a| a.origin = None), 403);
    assert_eq!(ohne(&|a| a.zeichen = None), 403);
    assert_eq!(ohne(&|a| a.cookie = Some("x".into())), 401);
    assert_eq!(ohne(&|a| a.methode = "DELETE".into()), 405);

    // Die letzte Verwaltung kann sich nicht aussperren.
    let weg = format!("personen/{}", n.id);
    let a = u.bestaetigen(
        &mut n,
        &weg,
        json!({"name": "Anna", "rolle": "fahrer", "aktiv": true}),
    );
    assert_eq!(a.inhalt["fehler"], "letzte_verwaltung");

    // PIN: fünf Fehler sperren, auch für die richtige.
    let auto = u.senden(
        &n,
        "fahrzeuge",
        json!({"vin": "XP7YGTEST00000001", "name": "A"}),
    );
    assert_eq!(
        u.bestaetigen(&mut n, "pin", json!({"pin": "480217"}))
            .status,
        200
    );
    let ein = |p: &str| json!({"fahrzeug": auto["id"], "pin": p});
    for _ in 0..4 {
        assert_eq!(u.nein(&n, "checkin", ein("000001")), "pin_falsch");
    }
    assert_eq!(u.nein(&n, "checkin", ein("000001")), "pin_gesperrt");
    assert_eq!(u.nein(&n, "checkin", ein("480217")), "pin_gesperrt");
    u.jetzt += SignedDuration::from_mins(16);
    u.senden(&n, "checkin", ein("480217"));

    // Nach 12 Stunden Ruhe ist die Sitzung zu Ende, mit dem Passkey geht es weiter.
    u.jetzt += SignedDuration::from_hours(13);
    assert_eq!(u.roh(Some(&n), "GET", "ich", &json!(null)).status, 401);
    let a = u.roh(None, "POST", "anmelden/beginnen", &json!({}));
    let nachweis = n.nachweis(&a.inhalt["aufgabe"]);
    let a = u.roh(None, "POST", "anmelden", &nachweis);
    assert_eq!(a.status, 200);
    assert_eq!(
        u.roh(None, "POST", "anmelden", &nachweis).status,
        401,
        "wiederholt"
    );

    // Weder Name noch PIN stehen lesbar in der Datenbank.
    let klar: i64 = u
        .admin
        .query_one(
            "SELECT (SELECT count(*) FROM zugang.person WHERE pin LIKE '%480217%')
                  + (SELECT count(*) FROM journal.ereignis WHERE position('Anna'::bytea IN chiffrat) > 0)",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(klar, 0);
    // fb_api darf nichts buchen, was nur das Fahrzeug meldet.
    let e = u
        .admin
        .batch_execute("SET SESSION AUTHORIZATION fb_api; DELETE FROM journal.ereignis");
    assert!(e.is_err());
}

#[test]
fn ladekosten_und_kilometergeld() {
    let Some(mut u) = Umgebung::neu("2026-11-20T12:00:00Z") else {
        return;
    };
    let neu = |u: &Umgebung, name: &str, rolle| {
        u.einrichten(&u.dienst.person_anlegen(name, rolle).unwrap())
    };
    let chef = neu(&u, "Anna Chef", Rolle::Verwaltung);
    let bert = neu(&u, "Bert", Rolle::Fahrer);
    let cara = neu(&u, "Cara", Rolle::Fahrer);
    let vin = "XP7YGTEST00000001";
    let stamm = |mehr: Value| {
        let mut v = json!({"vin": vin, "name": "Hedwig"});
        v.as_object_mut()
            .unwrap()
            .extend(mehr.as_object().unwrap().clone());
        v
    };
    let auto = u.senden(&chef, "fahrzeuge", stamm(json!({})))["id"].clone();

    let ladung = |wh: i64, cent: i64| {
        json!({"id": Uuid::new_v4(), "fahrzeug": auto, "beginn": "2026-11-05T18:00:00Z",
               "art": "zuhause", "ort": "", "wh": wh, "cent": cent})
    };
    let eine = ladung(42_000, 1378);
    u.senden(&bert, "ladungen", eine.clone());
    u.senden(&bert, "ladungen", eine);
    u.senden(&cara, "ladungen", ladung(10_000, 500));
    assert_eq!(u.nein(&bert, "ladungen", ladung(0, 1)), "ladung");
    let mut falsch = ladung(1, 1);
    falsch["art"] = json!("supercharger");
    assert_eq!(u.nein(&bert, "ladungen", falsch), "ladung");

    // Bert sieht nur seine eigene Ladung, die Verwaltung beide mit Summe.
    let weg = "kosten?monat=2026-11";
    let k = u.holen(&bert, weg);
    assert_eq!(k["fahrzeuge"][0]["ladungen"].as_array().unwrap().len(), 1);
    assert!(k["fahrzeuge"][0].get("summe").is_none());
    let k = u.holen(&chef, weg);
    assert_eq!(k["fahrzeuge"][0]["summe"]["cent"], 1878);
    let ladungen = k["fahrzeuge"][0]["ladungen"].as_array().unwrap().clone();
    let caras = ladungen.iter().find(|l| l["person"] == "Cara").unwrap();
    let storno = format!("ladungen/{}/storno", caras["id"].as_str().unwrap());
    assert_eq!(
        u.nein(&bert, &storno, json!({"grund": "falsch"})),
        "unbekannt"
    );
    u.senden(&cara, &storno, json!({"grund": "falsches Auto"}));
    assert_eq!(
        u.nein(&cara, &storno, json!({"grund": "x"})),
        "schon_geschehen"
    );
    assert_eq!(u.holen(&chef, weg)["fahrzeuge"][0]["summe"]["cent"], 1378);

    // Kilometergeld erst, wenn das Auto Bert gehört.
    u.senden(
        &bert,
        "fahrten",
        json!({"id": Uuid::new_v4(), "fahrzeug": auto, "beginn": "2026-11-06T08:00:00Z",
               "ende": "2026-11-06T09:00:00Z", "strecke_m": 42_100,
               "angaben": {"start": "Wien", "ziel": "Graz", "kategorie": "betrieblich", "zweck": "Messe"}}),
    );
    let datei = |n: &Nutzer, weg: &str| u.roh(Some(n), "GET", weg, &json!(null));
    let geld = "kilometergeld?monat=2026-11";
    assert_eq!(u.holen(&bert, weg)["kilometergeld"], json!([]));
    assert_eq!(datei(&bert, geld).status, 404);
    u.senden(&chef, "fahrzeuge", stamm(json!({"privat_von": bert.id})));
    // Ohne die Angabe bleibt der Halter.
    u.senden(&chef, "fahrzeuge", stamm(json!({"modell": "Model Y"})));
    assert_eq!(u.holen(&bert, weg)["kilometergeld"][0]["cent"], 2105);
    assert_eq!(u.holen(&cara, weg)["kilometergeld"], json!([]));
    let berts = format!("{geld}&person={}", bert.id);
    assert_eq!(datei(&cara, &berts).status, 403);
    let d = datei(&chef, &berts).datei.unwrap();
    assert_eq!(d.name, "kilometergeld-2026-11-bert-vorlaeufig.pdf");
    assert!(d.inhalt.starts_with(b"%PDF-"));
    let z = u.holen(&bert, "zugriffe");
    assert_eq!(z["zugriffe"][0]["was"], "kilometergeld");

    assert_eq!(datei(&bert, "ladekosten?monat=2026-11").status, 403);
    let csv = datei(&chef, "ladekosten?monat=2026-11&format=csv");
    let csv = String::from_utf8(csv.datei.unwrap().inhalt).unwrap();
    assert!(csv.contains(";zu Hause;;42,000;13,78;EUR;"), "{csv}");
    assert!(csv.contains("zurückgenommen: falsches Auto;nein;"), "{csv}");

    // Nach dem Abschluss ist Schluss, und jeder Abruf gibt dieselbe Datei.
    u.jetzt = "2026-12-16T12:00:00Z".parse().unwrap();
    u.dienst.takt(u.jetzt).unwrap();
    let mut chef = chef;
    u.neu_anmelden(&mut chef);
    assert_eq!(
        u.nein(&chef, "ladungen", ladung(1000, 1)),
        "monat_abgeschlossen"
    );
    let datei = |weg: &str| {
        u.roh(Some(&chef), "GET", weg, &json!(null))
            .datei
            .unwrap()
            .inhalt
    };
    let zahl = |u: &mut Umgebung| -> i64 {
        let q = "SELECT count(*) FROM journal.ereignis WHERE typ = 'EXPORT_ERSTELLT'";
        u.admin.query_one(q, &[]).unwrap().get(0)
    };
    for w in [&berts, "ladekosten?monat=2026-11"] {
        assert_eq!(datei(w), datei(w));
    }
    assert_eq!(zahl(&mut u), 2);
}

#[test]
fn einladung_zurueckziehen() {
    let Some(u) = Umgebung::neu(&Timestamp::now().to_string()) else {
        return;
    };
    let d = &u.dienst;
    assert!(d.person_anlegen("--api", Rolle::Verwaltung).is_err());
    let anna = d.person_anlegen("Anna Chef", Rolle::Verwaltung).unwrap();
    let bert = d.person_anlegen("Bert", Rolle::Fahrer).unwrap();
    let namen = || -> Vec<String> {
        let l = d.einladungen().unwrap();
        l.into_iter().map(|(n, _)| n).collect()
    };
    assert_eq!(namen().len(), 2);
    assert_eq!(d.einladung_zurueckziehen("Ann").unwrap(), 0);
    assert_eq!(d.einladung_zurueckziehen(&bert).unwrap(), 1);
    assert_eq!(d.einladung_zurueckziehen(&bert).unwrap(), 0);
    assert_eq!(namen(), ["Anna Chef"]);
    let link = bert.rsplit('/').next().unwrap();
    let ein = json!({ "einladung": link });
    assert_eq!(u.roh(None, "POST", "einladung/beginnen", &ein).status, 410);

    // Verwendete Einladungen sind nicht mehr offen.
    let chef = u.einrichten(&anna);
    assert!(namen().is_empty());
    assert_eq!(d.einladung_zurueckziehen("Anna Chef").unwrap(), 0);
    let l = u.holen(&chef, "personen");
    assert_eq!(l["personen"][0]["aktiv"], true);
    assert_eq!(l["personen"][1]["aktiv"], false);
}

#[test]
fn personen_loeschen() {
    let Some(u) = Umgebung::neu(&Timestamp::now().to_string()) else {
        return;
    };
    let neu = |u: &Umgebung, name: &str, rolle| {
        u.einrichten(&u.dienst.person_anlegen(name, rolle).unwrap())
    };
    let mut chef = neu(&u, "Anna Chef", Rolle::Verwaltung);
    let mut bert = neu(&u, "Bert", Rolle::Fahrer);
    let versehen = u.dienst.person_anlegen("Versehen", Rolle::Fahrer).unwrap();
    u.dienst.einladung_zurueckziehen(&versehen).unwrap();
    let zora = u.dienst.person_anlegen("Zora", Rolle::Fahrer).unwrap();
    let id = |u: &Umgebung, chef: &Nutzer, name: &str| -> Option<String> {
        let l = u.holen(chef, "personen");
        let l = l["personen"].as_array().unwrap();
        let p = l.iter().find(|p| p["name"] == name)?;
        Some(p["id"].as_str().unwrap().into())
    };
    let weg = |id: &str| format!("personen/{id}/loeschen");
    let versehen = id(&u, &chef, "Versehen").unwrap();
    let zora_id = id(&u, &chef, "Zora").unwrap();

    // Nur die Verwaltung, nur mit Passkey, nur gesperrte Personen.
    assert_eq!(
        u.bestaetigen(&mut bert, &weg(&versehen), json!({})).status,
        403
    );
    assert_eq!(u.nein(&chef, &weg(&versehen), json!({})), "form");
    let a = u.bestaetigen(&mut chef, &weg(&zora_id), json!({}));
    assert_eq!(a.inhalt["fehler"], "person_aktiv");
    let a = u.bestaetigen(&mut chef, &weg(&versehen), json!({}));
    assert_eq!(a.status, 200);
    assert_eq!(id(&u, &chef, "Versehen"), None);
    let a = u.bestaetigen(&mut chef, &weg(&versehen), json!({}));
    assert_eq!(a.status, 404);

    // Bert ist Stammfahrer gewesen, Zora hat nur ihren Zugang angelegt.
    let auto = u.senden(
        &chef,
        "fahrzeuge",
        json!({"vin": "XP7YGTEST00000001", "name": "A"}),
    );
    let stamm = format!("fahrzeuge/{}/stammfahrer", auto["id"].as_str().unwrap());
    u.senden(&chef, &stamm, json!({"person": bert.id}));
    u.senden(&chef, &stamm, json!({"person": null}));
    u.einrichten(&zora);
    for (name, id) in [("Bert", bert.id.to_string()), ("Zora", zora_id)] {
        let zu = json!({"name": name, "rolle": "fahrer", "aktiv": false});
        let a = u.bestaetigen(&mut chef, &format!("personen/{id}"), zu);
        assert_eq!(a.status, 200);
        let a = u.bestaetigen(&mut chef, &weg(&id), json!({}));
        if name == "Bert" {
            assert_eq!(a.inhalt["fehler"], "person_verwendet");
        } else {
            assert_eq!(a.status, 200);
        }
    }
    let l = u.holen(&chef, "personen");
    assert_eq!(l["personen"].as_array().unwrap().len(), 2);
}

#[test]
fn tesla_konto_verbinden() {
    let Some(mut u) = Umgebung::neu(&Timestamp::now().to_string()) else {
        return;
    };
    let neu = |u: &Umgebung, name: &str, rolle| {
        let link = u.dienst.person_anlegen(name, rolle).unwrap();
        u.einrichten(&link)
    };
    let mut chef = neu(&u, "Anna Chef", Rolle::Verwaltung);
    let mut zweite = neu(&u, "Zora Chef", Rolle::Verwaltung);
    let fahrer = neu(&u, "Bert", Rolle::Fahrer);
    assert_eq!(
        u.roh(Some(&fahrer), "GET", "tesla", &json!(null)).status,
        403
    );
    assert_eq!(u.holen(&chef, "tesla")["zustand"], "getrennt");
    assert_eq!(
        u.nein(&chef, "tesla/beginnen", json!({})),
        "form",
        "ohne Passkey"
    );

    let a = u.bestaetigen(&mut chef, "tesla/beginnen", json!({}));
    let adresse = a.inhalt["adresse"].as_str().unwrap();
    assert!(adresse.starts_with("http://127.0.0.1:8600/oauth2/v3/authorize?"));
    assert!(adresse.contains("client_id=app%201&"));
    assert!(
        adresse.contains("redirect_uri=http%3A%2F%2Flocalhost%3A8040%2Fapi%2Ftesla%2Fcallback")
    );
    let zeichen = adresse
        .split_once("&state=")
        .unwrap()
        .1
        .split('&')
        .next()
        .unwrap();

    // Zurück von Tesla kommt der Browser ohne Cookie.
    let ziel = |abfrage: &str| {
        let a = u.roh(
            None,
            "GET",
            &format!("tesla/callback?{abfrage}"),
            &json!(null),
        );
        assert_eq!(a.status, 303);
        a.weiter.unwrap()
    };
    assert_eq!(
        ziel(&format!("code=EU_abc-1&state={zeichen}")),
        format!("{ORIGIN}/app/#tesla/{zeichen}/EU_abc-1")
    );
    for schlecht in [
        "error=access_denied&state=x",
        "code=a%0d%0aSet-Cookie&state=x",
        "code=<script>&state=x",
        "",
    ] {
        assert_eq!(ziel(schlecht), format!("{ORIGIN}/app/#tesla"));
    }

    let ein = json!({"zeichen": zeichen, "code": "EU_abc-1"});
    // Nur wer begonnen hat, und nur einmal.
    assert_eq!(
        u.nein(&zweite, "tesla/abschliessen", ein.clone()),
        "tesla_abgelaufen"
    );
    u.senden(&chef, "tesla/abschliessen", ein.clone());
    assert_eq!(u.nein(&chef, "tesla/abschliessen", ein), "tesla_abgelaufen");
    assert_eq!(u.holen(&chef, "tesla")["wartet"], true);
    let c: Vec<u8> = u
        .admin
        .query_one("SELECT code FROM fleet.auftrag", &[])
        .unwrap()
        .get(0);
    assert!(!c.windows(6).any(|w| w == b"EU_abc"));

    // Zu spät.
    let a = u.bestaetigen(&mut zweite, "tesla/beginnen", json!({}));
    let adresse = a.inhalt["adresse"].as_str().unwrap().to_string();
    let zeichen = adresse
        .split_once("&state=")
        .unwrap()
        .1
        .split('&')
        .next()
        .unwrap();
    u.jetzt += SignedDuration::from_mins(16);
    assert_eq!(
        u.nein(
            &zweite,
            "tesla/abschliessen",
            json!({"zeichen": zeichen, "code": "x"})
        ),
        "tesla_abgelaufen"
    );
    assert_eq!(
        u.nein(&chef, "tesla/trennen", json!({})),
        "form",
        "ohne Passkey"
    );
    assert_eq!(
        u.bestaetigen(&mut chef, "tesla/trennen", json!({})).status,
        200
    );
}
