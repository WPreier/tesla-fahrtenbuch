//! Szenarien: was die Fahrzeuge der Reihe nach tun.

use jiff::Timestamp;
use serde::Deserialize;

/// Ort in Millionstel Grad, damit nirgends gerundet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ort {
    pub lat_e6: i64,
    pub lon_e6: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Szenario {
    /// Kennung des Testfalls aus docs/20.
    pub kennung: String,
    pub beschreibung: String,
    pub start: Timestamp,
    /// Nachrichten, die ein Fahrzeug ohne Verbindung puffert (Tesla: 5000).
    #[serde(default = "puffer")]
    pub puffer_nachrichten: usize,
    pub fahrzeuge: Vec<Fahrzeug>,
}

fn puffer() -> usize {
    5000
}

fn version() -> String {
    "2026.44.3 sim".into()
}

fn ladelimit() -> i64 {
    80
}

fn temperatur() -> i64 {
    85
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fahrzeug {
    /// VIN im Zertifikat.
    pub vin: String,
    pub name: String,
    /// Abweichende VIN in der Nachricht (Fälschung).
    #[serde(default)]
    pub vin_im_inhalt: Option<String>,
    /// Nur zur Anzeige.
    #[serde(default)]
    pub modell: Option<String>,
    /// Nur zur Anzeige: Tesla liefert keine Adresse, nur Koordinaten.
    #[serde(default)]
    pub adresse: Option<String>,
    #[serde(default = "version")]
    pub version: String,
    /// Ladelimit in Prozent.
    #[serde(default = "ladelimit")]
    pub ladelimit: i64,
    /// Innen- und Außentemperatur in Zehntelgrad.
    #[serde(default = "temperatur")]
    pub innen_e1: i64,
    #[serde(default = "temperatur")]
    pub aussen_e1: i64,
    pub km_stand_m: i64,
    /// Ladestand in Hundertstel Prozent.
    pub ladestand_e2: i64,
    pub ort: Ort,
    #[serde(default)]
    pub zuhause: Option<Ort>,
    #[serde(default)]
    pub firma: Option<Ort>,
    pub ablauf: Vec<Schritt>,
    #[serde(default)]
    pub funkloecher: Vec<Funkloch>,
    /// Jede n-te Nachricht ein zweites Mal senden, als käme keine Bestätigung an.
    #[serde(default)]
    pub doppelt_jede: Option<usize>,
    /// Der virtuelle Schlüssel ist noch nicht gekoppelt: keine Telemetrie-Konfiguration.
    #[serde(default)]
    pub ohne_schluessel: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "tun", rename_all = "snake_case", deny_unknown_fields)]
pub enum Schritt {
    Parken {
        sekunden: i64,
    },
    Fahren {
        nach: Ort,
        meter: i64,
        kmh: i64,
        /// Navigationsziel, falls eines eingegeben ist.
        #[serde(default)]
        ziel: Option<String>,
    },
    Laden {
        ladeart: Ladeart,
        watt: i64,
        /// Energie laut Ladesäule bzw. Wallbox.
        wh: i64,
        ort_name: String,
        /// Bruttopreis; 0 = gratis.
        #[serde(default)]
        cent_je_kwh: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ladeart {
    Supercharger,
    /// Schnelllader eines anderen Anbieters.
    Fremd,
    /// Eigene Tesla-Wallbox, liefert Daten über die Fleet API.
    Wallbox,
}

/// Zeitraum ohne Verbindung, in Sekunden ab Beginn des Szenarios.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Funkloch {
    pub ab_s: i64,
    pub dauer_s: i64,
    /// Der Puffer geht verloren, danach sendet das Fahrzeug alle Werte neu.
    #[serde(default)]
    pub neustart: bool,
}

/// Längstes Szenario: hält den Speicherbedarf klein.
pub const MAX_SEKUNDEN: i64 = 48 * 3600;

/// Mitgelieferte Szenarien.
const EINGEBAUT: [&str; 10] = [
    include_str!("../szenarien/t-fahrt-01.json"),
    include_str!("../szenarien/t-fahrt-02.json"),
    include_str!("../szenarien/t-fahrt-03.json"),
    include_str!("../szenarien/t-fahrt-04.json"),
    include_str!("../szenarien/t-fahrt-05.json"),
    include_str!("../szenarien/t-fahrt-06.json"),
    include_str!("../szenarien/t-laden-01.json"),
    include_str!("../szenarien/t-laden-02.json"),
    include_str!("../szenarien/t-laden-03.json"),
    include_str!("../szenarien/hedwig.json"),
];

impl Szenario {
    pub fn aus_json(text: &str) -> Result<Self, String> {
        let s: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        s.pruefen()?;
        Ok(s)
    }

    /// Mitgeliefertes Szenario nach Kennung (`T-FAHRT-01`), sonst eine Datei.
    pub fn laden(name: &str) -> Result<Self, String> {
        if let Some(s) = eingebaute()?
            .into_iter()
            .find(|s| s.kennung.eq_ignore_ascii_case(name))
        {
            return Ok(s);
        }
        let text = std::fs::read_to_string(name).map_err(|e| format!("{name}: {e}"))?;
        Self::aus_json(&text).map_err(|e| format!("{name}: {e}"))
    }

    fn pruefen(&self) -> Result<(), String> {
        for f in &self.fahrzeuge {
            let falsch = |t: &str| Err(format!("{} {}: {t}", self.kennung, f.vin));
            let vin_ok = |v: &str| {
                v.len() == 17
                    && v.bytes()
                        .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
            };
            if !vin_ok(&f.vin) || f.vin_im_inhalt.as_deref().is_some_and(|v| !vin_ok(v)) {
                return falsch("VIN braucht 17 Großbuchstaben und Ziffern");
            }
            if f.ablauf.is_empty() || f.km_stand_m < 0 || !(0..=10_000).contains(&f.ladestand_e2) {
                return falsch("Ablauf, Kilometerstand oder Ladestand ungültig");
            }
            if !(50..=100).contains(&f.ladelimit)
                || [f.innen_e1, f.aussen_e1]
                    .iter()
                    .any(|t| !(-500..=800).contains(t))
            {
                return falsch("Ladelimit oder Temperatur ungültig");
            }
            let mut summe = 0i64;
            for s in &f.ablauf {
                if !s.gueltig() {
                    return falsch("Schritt mit ungültigem Wert");
                }
                summe = summe.saturating_add(s.sekunden());
            }
            if summe > MAX_SEKUNDEN {
                return falsch("länger als 48 Stunden");
            }
            if f.funkloecher.iter().any(|l| l.ab_s < 0 || l.dauer_s <= 0)
                || f.funkloecher
                    .windows(2)
                    .any(|w| w[0].ab_s.saturating_add(w[0].dauer_s) >= w[1].ab_s)
            {
                return falsch("Funklöcher müssen der Reihe nach und getrennt sein");
            }
            if f.doppelt_jede == Some(0) {
                return falsch("doppelt_jede beginnt bei 1");
            }
        }
        if self.fahrzeuge.is_empty() {
            return Err(format!("{}: kein Fahrzeug", self.kennung));
        }
        Ok(())
    }
}

impl Schritt {
    pub fn gueltig(&self) -> bool {
        match self {
            Self::Parken { sekunden } => (1..=MAX_SEKUNDEN).contains(sekunden),
            Self::Fahren { meter, kmh, .. } => {
                (1..=2_000_000).contains(meter) && (1..=250).contains(kmh)
            }
            Self::Laden {
                watt,
                wh,
                cent_je_kwh,
                ..
            } => {
                (1..=1_000_000).contains(watt)
                    && (1..=200_000).contains(wh)
                    && (0..=1000).contains(cent_je_kwh)
            }
        }
    }

    /// Dauer in Sekunden, mindestens 1.
    pub fn sekunden(&self) -> i64 {
        match self {
            Self::Parken { sekunden } => *sekunden,
            Self::Fahren { meter, kmh, .. } => aufrunden(meter * 36, kmh * 10),
            Self::Laden { watt, wh, .. } => aufrunden(wh * 3600, *watt),
        }
    }
}

fn aufrunden(z: i64, n: i64) -> i64 {
    ((z + n - 1) / n).max(1)
}

/// Alle mitgelieferten Szenarien.
pub fn eingebaute() -> Result<Vec<Szenario>, String> {
    EINGEBAUT.iter().map(|t| Szenario::aus_json(t)).collect()
}
