//! Zustandsmaschine eines Fahrzeugs.
//!
//! Gerechnet wird nur mit der Zeit in den Nachrichten. Wann eine Nachricht
//! ankommt, ist egal: Nachgelieferte Daten aus einem Funkloch ergeben dieselben
//! Fahrten wie live gesendete.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::telemetrie::{Gang, Ort, Werte};

/// So lange nach P zählen Werte noch zur Fahrt: Kilometerstand und Ort kommen
/// nur alle 10, Energie und Ladestand alle 60 Sekunden, der letzte Wert also
/// erst nach dem Parken. Muss länger sein als jeder dieser Takte.
pub const NACHLAUF: SignedDuration = SignedDuration::from_secs(70);
/// Kommt nach P gar nichts mehr, endet die Fahrt nach dieser Zeit auf der Uhr.
pub const NACHLAUF_UHR: SignedDuration = SignedDuration::from_mins(5);
/// Ab dieser Pause in den Daten einer Fahrt ist zu prüfen, ob etwas fehlt.
pub const PAUSE: SignedDuration = SignedDuration::from_mins(15);
/// Größerer Unterschied im Kilometerstand ohne Fahrt = Lückenfahrt.
pub const TOLERANZ_M: i64 = 500;
/// Halt bis zu dieser Länge: Vorschlag zum Zusammenführen.
pub const KURZER_HALT: SignedDuration = SignedDuration::from_mins(2);
/// Schneller kann der Kilometerstand nicht wachsen (Meter je Sekunde).
const MAX_M_JE_S: i64 = 100;

/// Zustand des Fahrzeugs zu einem Zeitpunkt. `None` = nie gemeldet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stand {
    pub km_stand_m: Option<i64>,
    pub ort: Option<Ort>,
    pub ladestand_e2: Option<i64>,
    pub energie_wh: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beginn {
    pub zeit: Timestamp,
    pub stand: Stand,
    /// Das Fahrzeug fuhr schon, als die ersten Daten kamen.
    pub mitten_in_fahrt: bool,
    /// Beginn der Vorfahrt, wenn der Halt dazwischen kurz war.
    pub kurzer_halt_nach: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ende {
    /// Beginn derselben Fahrt.
    pub beginn: Timestamp,
    pub zeit: Timestamp,
    pub stand: Stand,
    /// Kilometerstand Ende minus Beginn.
    pub strecke_m: Option<i64>,
    pub energie_wh: Option<i64>,
    /// Letztes Navigationsziel während der Fahrt.
    pub ziel_name: Option<String>,
    pub ziel_ort: Option<Ort>,
    /// Das Parken selbst fehlt in den Daten; `zeit` ist der letzte bekannte Stand.
    pub ohne_parken: bool,
}

/// Gefahrene Kilometer ohne Aufzeichnung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Luecke {
    pub von: Timestamp,
    pub bis: Timestamp,
    pub stand_von: Stand,
    pub stand_bis: Stand,
    pub strecke_m: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ereignis {
    FahrtBegonnen(Beginn),
    FahrtBeendet(Ende),
    LueckeErkannt(Luecke),
}

/// Was mit einer Nachricht geschah.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufnahme {
    Verarbeitet,
    /// Schon bekannt.
    Doppelt,
    /// Älter als bereits verarbeitete Daten; nicht mehr einzuordnen.
    Verspaetet,
    /// Kilometerstand rückwärts oder unmöglich schnell; dieser Wert wurde verworfen.
    KmStandUnmoeglich,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Fahrt {
    beginn: Beginn,
    ziel_name: Option<String>,
    ziel_ort: Option<Ort>,
    /// P wurde gemeldet; die Fahrt wartet auf die letzten Werte.
    geparkt: Option<Timestamp>,
    /// Lange keine Daten seit dann; ob etwas fehlt, zeigt der nächste km-Stand.
    pause: Option<(Timestamp, Stand)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Erkennung {
    /// Messzeit der letzten verarbeiteten Nachricht und alles, was dazu schon kam.
    zuletzt: Option<Timestamp>,
    zuletzt_werte: Vec<Werte>,
    stand: Stand,
    /// Messzeit des letzten Kilometerstands.
    km_zeit: Option<Timestamp>,
    ziel_name: Option<String>,
    ziel_ort: Option<Ort>,
    fahrt: Option<Fahrt>,
    /// Beginn und Ende der letzten Fahrt.
    vorfahrt: Option<(Timestamp, Timestamp)>,
}

impl Erkennung {
    /// Verarbeitet eine Nachricht und hängt neue Ereignisse an `aus` an.
    pub fn melden(&mut self, zeit: Timestamp, w: &Werte, aus: &mut Vec<Ereignis>) -> Aufnahme {
        match self.zuletzt {
            Some(z) if zeit < z => return Aufnahme::Verspaetet,
            Some(z) if zeit == z => {
                if self.zuletzt_werte.contains(w) {
                    return Aufnahme::Doppelt;
                }
            }
            _ => self.zuletzt_werte.clear(),
        }
        self.zuletzt_werte.push(w.clone());

        if let Some(f) = &self.fahrt
            && f.geparkt
                .is_some_and(|p| zeit.duration_since(p) >= NACHLAUF)
        {
            self.beenden(aus);
        }
        if let (Some(f), Some(z)) = (&mut self.fahrt, self.zuletzt)
            && f.geparkt.is_none()
            && f.pause.is_none()
            && zeit.duration_since(z) >= PAUSE
        {
            f.pause = Some((z, self.stand.clone()));
        }
        let davor = self.zuletzt.replace(zeit);

        // Beginn einer Fahrt ist der Stand vor dem Gangwechsel.
        let mut vor_wechsel = self.stand.clone();
        let mut aufnahme = Aufnahme::Verarbeitet;
        let mut km = w.km_stand_m;
        if let (Some(neu), Some(alt)) = (km, self.stand.km_stand_m)
            && !self.km_moeglich(alt, neu, zeit)
        {
            aufnahme = Aufnahme::KmStandUnmoeglich;
            km = None;
        }
        let stand_alt = self.stand.clone();
        let neustart_geparkt = w.gang == Some(Gang::P) && w.vollstaendig();
        let setzen = |s: &mut Stand| {
            s.km_stand_m = km.or(s.km_stand_m);
            s.ort = w.ort.or(s.ort);
            s.ladestand_e2 = w.ladestand_e2.or(s.ladestand_e2);
            s.energie_wh = w.energie_wh.or(s.energie_wh);
        };
        setzen(&mut self.stand);
        if km.is_some() {
            self.km_zeit = Some(zeit);
        }
        if self.luecke(zeit, davor, stand_alt, km, neustart_geparkt, aus) {
            vor_wechsel = self.stand.clone();
        }
        // Beim ersten Kontakt gibt es keinen Stand davor.
        let erster = davor.is_none();
        if erster {
            vor_wechsel = self.stand.clone();
        }

        if let Some(n) = &w.ziel_name {
            self.ziel_name.clone_from(n);
        }
        if let Some(o) = &w.ziel_ort {
            self.ziel_ort = *o;
        }
        match w.gang {
            Some(Gang::P) => {
                if let Some(f) = &mut self.fahrt {
                    f.geparkt.get_or_insert(zeit);
                    if !neustart_geparkt {
                        // Das Parken selbst kam an: lange gewartet, nichts verloren.
                        f.pause = None;
                    }
                }
            }
            Some(_) => {
                if self.fahrt.as_ref().is_some_and(|f| f.geparkt.is_some()) {
                    self.beenden(aus);
                    // Kurzer Halt: Ende und neuer Beginn teilen sich denselben Stand.
                    vor_wechsel = self.stand.clone();
                }
                if self.fahrt.is_none() {
                    self.beginnen(zeit, vor_wechsel, erster, aus);
                }
            }
            None => {}
        }
        if let Some(f) = &mut self.fahrt
            && f.geparkt.is_none()
        {
            if self.ziel_name.is_some() {
                f.ziel_name.clone_from(&self.ziel_name);
            }
            f.ziel_ort = self.ziel_ort.or(f.ziel_ort);
        }
        aufnahme
    }

    /// Schließt eine geparkte Fahrt ab, wenn vom Fahrzeug nichts mehr kommt.
    pub fn uhr(&mut self, jetzt: Timestamp, aus: &mut Vec<Ereignis>) {
        let geparkt = self.fahrt.as_ref().and_then(|f| f.geparkt);
        if geparkt.is_some_and(|p| jetzt.duration_since(p) >= NACHLAUF_UHR) {
            self.beenden(aus);
        }
    }

    pub fn faehrt(&self) -> bool {
        self.fahrt.as_ref().is_some_and(|f| f.geparkt.is_none())
    }

    fn km_moeglich(&self, alt: i64, neu: i64, zeit: Timestamp) -> bool {
        let s = self
            .km_zeit
            .map_or(0, |z| zeit.duration_since(z).as_secs().max(0));
        neu >= alt && neu - alt <= TOLERANZ_M + s.saturating_mul(MAX_M_JE_S)
    }

    /// Prüft, ob der neue Kilometerstand auf fehlende Daten hinweist.
    fn luecke(
        &mut self,
        zeit: Timestamp,
        davor: Option<Timestamp>,
        stand_alt: Stand,
        km: Option<i64>,
        neustart_geparkt: bool,
        aus: &mut Vec<Ereignis>,
    ) -> bool {
        let (Some(neu), Some(davor)) = (km, davor) else {
            return false;
        };
        let (von, stand_von) = match &mut self.fahrt {
            // Unterwegs zählt jeder Kilometer zur Fahrt, außer nach einer Pause.
            Some(f) if f.geparkt.is_none() => match f.pause.take() {
                Some(p) => p,
                None => return false,
            },
            Some(_) => return false,
            None => (davor, stand_alt),
        };
        let Some(strecke_m) = stand_von.km_stand_m.map(|alt| neu - alt) else {
            return false;
        };
        if strecke_m <= TOLERANZ_M {
            // Neustart im Stand: geparkt wurde schon während der Pause.
            if let Some(f) = &mut self.fahrt
                && neustart_geparkt
            {
                f.pause = Some((von, stand_von));
            }
            return false;
        }
        if let Some(f) = self.fahrt.take() {
            self.abschliessen(f, von, stand_von.clone(), true, aus);
        }
        aus.push(Ereignis::LueckeErkannt(Luecke {
            von,
            bis: zeit,
            stand_von,
            stand_bis: self.stand.clone(),
            strecke_m,
        }));
        true
    }

    fn beginnen(
        &mut self,
        zeit: Timestamp,
        stand: Stand,
        mitten_in_fahrt: bool,
        aus: &mut Vec<Ereignis>,
    ) {
        let beginn = Beginn {
            zeit,
            stand,
            mitten_in_fahrt,
            kurzer_halt_nach: self
                .vorfahrt
                .filter(|(_, ende)| zeit.duration_since(*ende) < KURZER_HALT)
                .map(|(beginn, _)| beginn),
        };
        aus.push(Ereignis::FahrtBegonnen(beginn.clone()));
        self.fahrt = Some(Fahrt {
            beginn,
            ziel_name: None,
            ziel_ort: None,
            geparkt: None,
            pause: None,
        });
    }

    fn beenden(&mut self, aus: &mut Vec<Ereignis>) {
        let Some(mut f) = self.fahrt.take() else {
            return;
        };
        let Some(geparkt) = f.geparkt else {
            self.fahrt = Some(f);
            return;
        };
        // Nach langer Pause stand das Fahrzeug schon beim letzten Lebenszeichen.
        let (zeit, ohne_parken) = match f.pause.take() {
            Some((z, _)) => (z, true),
            None => (geparkt, false),
        };
        self.abschliessen(f, zeit, self.stand.clone(), ohne_parken, aus);
    }

    fn abschliessen(
        &mut self,
        f: Fahrt,
        zeit: Timestamp,
        stand: Stand,
        ohne_parken: bool,
        aus: &mut Vec<Ereignis>,
    ) {
        let differenz = |bis: Option<i64>, von: Option<i64>| Some(bis? - von?);
        let a = &f.beginn.stand;
        aus.push(Ereignis::FahrtBeendet(Ende {
            beginn: f.beginn.zeit,
            zeit,
            strecke_m: differenz(stand.km_stand_m, a.km_stand_m),
            energie_wh: differenz(stand.energie_wh, a.energie_wh),
            stand,
            ziel_name: f.ziel_name,
            ziel_ort: f.ziel_ort,
            ohne_parken,
        }));
        self.vorfahrt = Some((f.beginn.zeit, zeit));
    }
}
