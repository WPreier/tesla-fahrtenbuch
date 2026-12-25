//! Ladungen und was sie kosten (docs/07).

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::{Kategorie, Kopf, Sicht, kennung, wort, zeitpunkt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ladeort {
    /// Von Tesla abgerechnet, alle anderen von Hand eingetragen.
    Supercharger,
    Zuhause,
    Firma,
    Fremd,
}

impl Ladeort {
    /// Nur die Orte, die ein Mensch eintragen kann.
    pub fn aus_wort(w: &str) -> Option<Self> {
        Some(match w {
            "zuhause" => Self::Zuhause,
            "firma" => Self::Firma,
            "fremd" => Self::Fremd,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ladung {
    pub id: Uuid,
    pub vin: String,
    pub monat: String,
    pub beginn: Timestamp,
    pub art: Ladeort,
    pub ort: String,
    pub wh: i64,
    pub cent: i64,
    pub waehrung: String,
    /// Bei Tesla: Ist die Sitzung schon bezahlt?
    pub bezahlt: bool,
    /// Wer sie eingetragen hat.
    pub person: Option<Uuid>,
    /// Grund, wenn sie zurückgenommen wurde.
    pub storniert: Option<String>,
}

impl Ladung {
    /// Von Hand eingetragen; `k` ist das Ereignis.
    pub(crate) fn hinzugefuegt(k: &Kopf, v: &Value) -> Option<Self> {
        Some(Self {
            art: Ladeort::aus_wort(v["art"].as_str()?)?,
            bezahlt: true,
            person: kennung(&v["durch"]),
            ..Self::supercharger(k, v)?
        })
    }

    pub(crate) fn supercharger(k: &Kopf, v: &Value) -> Option<Self> {
        Some(Self {
            id: k.id,
            vin: v["vin"].as_str()?.into(),
            monat: k.monat.clone(),
            beginn: zeitpunkt(&v["beginn"])?,
            art: Ladeort::Supercharger,
            ort: wort(&v["ort"]),
            wh: v["wh"].as_i64()?,
            cent: v["cent"].as_i64()?,
            waehrung: v["waehrung"].as_str().unwrap_or("EUR").into(),
            bezahlt: v["bezahlt"].as_bool().unwrap_or(false),
            person: None,
            storniert: None,
        })
    }
}

/// Ladungen und Kilometer eines Fahrzeugs in einem Monat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ladekosten {
    pub vin: String,
    /// Nach Beginn, zurückgenommene eingeschlossen.
    pub ladungen: Vec<Ladung>,
    pub wh: i64,
    pub eur_cent: i64,
    /// Beträge in anderen Währungen; sie zählen in keiner Kennzahl.
    pub andere: BTreeMap<String, i64>,
    /// Alle gefahrenen Meter, auch die ausgenommener Fahrten.
    pub gefahren_m: i64,
    pub privat_m: i64,
}

impl Ladekosten {
    /// Cent je 100 km, wenn genug gefahren wurde, dass die Zahl etwas sagt.
    pub fn cent_je_100_km(&self) -> Option<i64> {
        (self.gefahren_m >= 10_000)
            .then(|| (self.eur_cent * 100_000 + self.gefahren_m / 2) / self.gefahren_m)
    }

    /// Anteil der Privatfahrten an den Kosten, nach Kilometern aufgeteilt.
    pub fn privat_cent(&self) -> Option<i64> {
        (self.gefahren_m > 0)
            .then(|| (self.eur_cent * self.privat_m + self.gefahren_m / 2) / self.gefahren_m)
    }
}

impl Sicht {
    /// Je Fahrzeug, das in diesem Monat fuhr oder lud, nach Namen.
    pub fn ladekosten(&self, monat: &str) -> Vec<Ladekosten> {
        let mut l: BTreeMap<(&str, &str), Ladekosten> = BTreeMap::new();
        let name = |vin: &str| self.fahrzeuge.get(vin).map_or("", |f| f.name.as_str());
        for f in self.monat(monat) {
            let k = l.entry((name(&f.vin), &f.vin)).or_default();
            let m = f.strecke_m.unwrap_or_default();
            k.gefahren_m += m;
            if f.angaben.kategorie == Some(Kategorie::Privat) {
                k.privat_m += m;
            }
        }
        for x in self.ladungen.values().filter(|x| x.monat == monat) {
            let k = l.entry((name(&x.vin), &x.vin)).or_default();
            if x.storniert.is_none() {
                k.wh += x.wh;
                if x.waehrung == "EUR" {
                    k.eur_cent += x.cent;
                } else {
                    *k.andere.entry(x.waehrung.clone()).or_default() += x.cent;
                }
            }
            k.ladungen.push(x.clone());
        }
        l.into_iter()
            .map(|((_, vin), mut k)| {
                k.vin = vin.into();
                k.ladungen.sort_by_key(|x| (x.beginn, x.id));
                k
            })
            .collect()
    }
}
