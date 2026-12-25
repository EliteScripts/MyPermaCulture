//! Lire le ciel : les dix genres de nuages, ce qu'ils annoncent, et le pari du joueur.

use crate::simulation::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nuage {
    Pur,
    Cirrus,
    Cirrocumulus,
    Cirrostratus,
    Altocumulus,
    Altostratus,
    Nimbostratus,
    Stratocumulus,
    Stratus,
    Cumulus,
    Cumulonimbus,
}
use Nuage::*;

impl Nuage {
    pub fn nom(self) -> &'static str {
        ["Ciel pur", "Cirrus", "Cirrocumulus", "Cirrostratus", "Altocumulus", "Altostratus", "Nimbostratus", "Stratocumulus", "Stratus", "Cumulus", "Cumulonimbus"][self as usize]
    }
    /// Étage : altitude habituelle sous nos latitudes.
    pub fn etage(self) -> &'static str {
        match self {
            Pur => "",
            Cirrus | Cirrocumulus | Cirrostratus => "Étage élevé, 5 à 13 km",
            Altocumulus | Altostratus => "Étage moyen, 2 à 7 km",
            Nimbostratus => "Étage moyen, souvent étalé vers le bas",
            Stratocumulus | Stratus | Cumulus => "Étage bas, sous 2 km",
            Cumulonimbus => "Du bas jusqu'à plus de 10 km",
        }
    }
    pub fn portrait(self) -> &'static str {
        match self {
            Pur => "Pas un nuage. Souvent, le beau temps dure. Souvent.",
            Cirrus => "Cheveux d'ange, en glace. S'ils s'épaississent, la pluie suit en général.",
            Cirrocumulus => "Petites rides de sable dans le ciel : l'air bouge là-haut, le temps change.",
            Cirrostratus => "Voile fin, parfois un halo autour du soleil : la pluie approche souvent.",
            Altocumulus => "Ciel moutonné. Le matin par temps chaud, il peut couver un orage.",
            Altostratus => "Le soleil semble vu à travers un verre dépoli : sors les bottes.",
            Nimbostratus => "Une couche grise qui pleut longtemps. Les vers de terre font la fête.",
            Stratocumulus => "Des galets gris serrés : ciel bas, mais rarement de vraie pluie.",
            Stratus => "Un brouillard qui n'a pas voulu descendre. Gris, humide, sans malice.",
            Cumulus => "Le coton des dessins d'enfants : beau temps, tant qu'il ne grandit pas.",
            Cumulonimbus => "L'enclume. Orage, grêle, vent : rentre le linge et les poules.",
        }
    }
    /// Couverture du ciel, de 0 à 1, pour la lumière et les ombres.
    pub fn couverture(self) -> f32 {
        [0.0, 0.12, 0.2, 0.3, 0.45, 0.75, 0.95, 0.7, 0.85, 0.35, 0.95][self as usize]
    }
}

/// Paris possibles : le gris compte comme sec, l'orage comme pluie.
pub const PARIS: [Meteo; 4] = [Meteo::Doux, Meteo::Pluie, Meteo::Canicule, Meteo::Gel];

fn famille(m: Meteo) -> Meteo {
    match m {
        Meteo::Couvert => Meteo::Doux,
        Meteo::Orage => Meteo::Pluie,
        m => m,
    }
}

impl Jeu {
    /// Le ciel du jour : le temps qu'il fait, et un indice sur demain.
    pub fn nuage(&self) -> Nuage {
        use Meteo::*;
        let pair = self.jour.is_multiple_of(2);
        match (self.meteo, self.presage.unwrap_or(self.demain)) {
            (Pluie, _) => Nimbostratus,
            (Orage, _) => Cumulonimbus,
            (Canicule | Doux, Orage) => Altocumulus,
            (Couvert, Pluie | Orage) => Altostratus,
            (Couvert, _) if pair => Stratus,
            (Couvert, _) => Stratocumulus,
            (_, Pluie) if pair => Cirrus,
            (_, Pluie | Orage) => Cirrostratus,
            (_, Couvert) => Cirrocumulus,
            (Canicule | Gel, _) | (Doux, Canicule | Gel) => Pur,
            (Doux, Doux) => Cumulus,
        }
    }

    /// Le ciel dit vrai cinq fois sur six.
    pub(crate) fn presager(&mut self) {
        let trompe = self.hasard.f() < 0.16;
        self.presage = Some(match self.demain {
            _ if !trompe => self.demain,
            m if m.mouille() => Meteo::Doux,
            _ => Meteo::Pluie,
        });
    }

    pub fn parier(&mut self, m: Meteo) {
        self.pari = if self.pari == Some(m) { None } else { Some(m) };
    }

    pub(crate) fn juger_pari(&mut self) {
        let Some(p) = self.pari.take() else { return };
        if famille(p) == famille(self.demain) {
            self.faits.flair += 1;
            self.compost += 0.2;
            self.journal.push(format!("Bien vu : {} ! +0,2 compost pour ton flair.", self.demain.nom()));
        } else {
            self.journal.push(format!("Raté : {}. Même les grenouilles se trompent.", self.demain.nom()));
        }
    }
}
