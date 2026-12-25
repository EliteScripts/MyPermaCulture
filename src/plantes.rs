//! Plantes cultivées et leur cycle : graine, levée, croissance, fleur, fruit, semence, mort.

use crate::simulation::Saison::{self, *};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Plante {
    Salade,
    Radis,
    Basilic,
    Haricot,
    Mais,
    Courge,
    Patate,
    Poireau,
}
use Plante::*;

pub struct Fiche {
    pub nom: &'static str,
    pub famille: &'static str,
    pub semis: &'static [Saison],
    /// Jours de croissance dans de bonnes conditions.
    pub croissance: f32,
    /// Jours où le fruit attend sur pied avant de monter en graine.
    pub tenue: u32,
    /// Pour les plantes à récoltes répétées : jours avant la suivante.
    pub repousse: Option<f32>,
    pub rations: f32,
    /// Azote pris au sol chaque jour (négatif : la plante en fixe).
    pub azote: f32,
    pub hauteur: u8,
    /// Se garde à la cave.
    pub garde: bool,
    pub rustique: bool,
    pub couleur: u32,
    pub conseil: &'static str,
}

impl Fiche {
    /// Supporte l'hiver si une serre lui coupe le vent : une serre froide ne protège pas du gel les plantes d'été.
    pub fn tient_sous_serre(&self) -> bool {
        matches!(self.nom, "Salade" | "Radis" | "Poireau")
    }
}

impl Plante {
    pub const TOUTES: [Self; 8] = [Salade, Radis, Basilic, Haricot, Mais, Courge, Patate, Poireau];

    pub fn fiche(self) -> Fiche {
        let f = |nom, famille, semis, croissance, tenue, repousse, rations, azote| Fiche {
            nom, famille, semis, croissance, tenue, repousse, rations, azote,
            hauteur: 1, garde: false, rustique: false, couleur: 0, conseil: "",
        };
        match self {
            Salade => Fiche { couleur: 0x9BD14B, conseil: "Monte vite en graine : à garder près de l'abri. Aime l'ombre en été.",
                ..f("Salade", "Astéracées", &[Printemps, Ete, Automne], 5.0, 2, None, 2.2, 0.25) },
            Radis => Fiche { couleur: 0xE0527A, conseil: "Prêt en trois jours, creux au bout de deux.",
                ..f("Radis", "Brassicacées", &[Printemps, Ete, Automne], 3.0, 2, None, 1.1, 0.15) },
            Basilic => Fiche { couleur: 0x3FA55B, conseil: "Petite cueillette quotidienne. Éloigne les ravageurs de tout le bac.",
                ..f("Basilic", "Lamiacées", &[Printemps, Ete], 4.0, 3, Some(1.0), 0.5, 0.1) },
            Haricot => Fiche { hauteur: 2, garde: true, couleur: 0x5FB878, conseil: "Nourrit le sol en azote. Se cueille tous les trois jours.",
                ..f("Haricot", "Fabacées", &[Printemps, Ete], 7.0, 4, Some(3.0), 1.3, -0.35) },
            Mais => Fiche { hauteur: 3, garde: true, couleur: 0xF2C744, conseil: "Gourmand et haut : ombrage la case située au nord.",
                ..f("Maïs", "Poacées", &[Printemps, Ete], 10.0, 5, None, 5.0, 0.55) },
            Courge => Fiche { garde: true, couleur: 0xE8842C, conseil: "Couvre le sol et le garde humide. Les abeilles sauvages grossissent ses fruits. Bonne en zone 3.",
                ..f("Courge", "Cucurbitacées", &[Printemps, Ete], 11.0, 10, None, 5.6, 0.4) },
            Patate => Fiche { garde: true, couleur: 0xC79A5B, conseil: "Patiente et nourrissante : bonne en zone 3.",
                ..f("Pomme de terre", "Solanacées", &[Printemps, Ete], 9.0, 12, None, 4.4, 0.35) },
            Poireau => Fiche { hauteur: 2, garde: true, rustique: true, couleur: 0xBFE3C0, conseil: "Passe l'hiver dehors. Attend jusqu'à deux semaines.",
                ..f("Poireau", "Alliacées", &[Ete, Automne], 10.0, 14, None, 4.0, 0.3) },
        }
    }

    /// Effet du voisinage : 1 entraide, -1 gêne, 0 neutre.
    pub fn entente(self, autre: Self) -> i32 {
        const AMIES: [(Plante, Plante); 7] =
            [(Mais, Haricot), (Mais, Courge), (Haricot, Courge), (Salade, Radis), (Salade, Poireau), (Haricot, Patate), (Mais, Basilic)];
        const GENE: [(Plante, Plante); 3] = [(Haricot, Poireau), (Patate, Courge), (Radis, Patate)];
        let dans = |l: &[(Plante, Plante)]| l.contains(&(self, autre)) || l.contains(&(autre, self));
        dans(&AMIES) as i32 - dans(&GENE) as i32
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Stade {
    Graine,
    Levee,
    Feuilles,
    Fleur,
    Fruit,
    Semence,
}

impl Stade {
    pub const TOUS: [Self; 6] = [Self::Graine, Self::Levee, Self::Feuilles, Self::Fleur, Self::Fruit, Self::Semence];
    pub fn nom(self) -> &'static str {
        ["graine", "levée", "feuilles", "fleur", "mûr", "semence"][self as usize]
    }
}

/// Jours où la semence tient sur pied avant que la plante meure.
pub const GRENAISON: u32 = 5;
/// Jours de production d'une plante à récoltes répétées.
const PRODUCTION: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pied {
    pub plante: Plante,
    /// Croissance acquise, en jours idéaux.
    pub age: f32,
    /// Jours passés à maturité depuis la dernière cueillette.
    pub attente: u32,
    /// Jours réels depuis le semis.
    pub vecu: f32,
}

impl Pied {
    pub fn seme(plante: Plante) -> Self {
        Self { plante, age: 0.0, attente: 0, vecu: 0.0 }
    }
    pub fn progres(&self) -> f32 {
        (self.age / self.plante.fiche().croissance).min(1.0)
    }
    pub fn stade(&self) -> Stade {
        match self.progres() {
            p if p >= 1.0 => if self.attente > self.plante.fiche().tenue { Stade::Semence } else { Stade::Fruit },
            p if p >= 0.7 => Stade::Fleur,
            p if p >= 0.3 => Stade::Feuilles,
            p if p >= 0.1 => Stade::Levee,
            _ => Stade::Graine,
        }
    }
    pub fn mur(&self) -> bool {
        self.stade() == Stade::Fruit
    }
    /// Un jour de plus, `v` de croissance. Rend `false` quand la plante meurt.
    pub fn vieillir(&mut self, v: f32) -> bool {
        let f = self.plante.fiche();
        self.vecu += 1.0;
        // Épuisée par ses récoltes, la plante finit en semence.
        if f.repousse.is_some() && self.vecu > f.croissance * 1.5 + PRODUCTION {
            self.age = f.croissance;
            self.attente = self.attente.max(f.tenue);
        }
        if self.progres() >= 1.0 {
            self.attente += 1;
        } else {
            self.age += v;
        }
        self.attente <= f.tenue + GRENAISON
    }
}
