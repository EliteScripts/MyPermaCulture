//! Animaux suivis un par un : œuf, jeune, adulte, vieux, mort.

use crate::{
    simulation::{Genre, Lieu, Saison},
    terrain::Hasard,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Espece {
    Poule,
    Canard,
    Poisson,
    Grenouille,
    Lapin,
    Oiseau,
    Herisson,
    Renard,
    Abeille,
}
use Espece::*;

pub struct Moeurs {
    /// Singulier et pluriel.
    pub noms: [&'static str; 2],
    pub petit: [&'static str; 2],
    /// Jours dans l'œuf, puis âge adulte, puis durée de vie moyenne.
    pub incubation: f32,
    pub adulte: f32,
    pub vie: f32,
    /// Chance quotidienne de portée par femelle, à la belle saison.
    pub ponte: f32,
    pub portee: u32,
    /// Part de la réserve de nourriture mangée par jour.
    pub appetit: f32,
    /// Rations d'œufs par femelle et par jour.
    pub oeufs: f32,
}

impl Espece {
    pub const TOUTES: [Self; 9] = [Poule, Canard, Poisson, Grenouille, Lapin, Oiseau, Herisson, Renard, Abeille];

    pub fn moeurs(self) -> Moeurs {
        match self {
            Poule => Moeurs { noms: ["poule", "poules"], petit: ["poussin", "poussins"], incubation: 3.0, adulte: 10.0, vie: 150.0, ponte: 0.05, portee: 3, appetit: 5.0, oeufs: 0.9 },
            Canard => Moeurs { noms: ["canard", "canards"], petit: ["caneton", "canetons"], incubation: 4.0, adulte: 11.0, vie: 170.0, ponte: 0.05, portee: 3, appetit: 3.0, oeufs: 0.4 },
            Poisson => Moeurs { noms: ["poisson", "poissons"], petit: ["alevin", "alevins"], incubation: 2.0, adulte: 15.0, vie: 130.0, ponte: 0.12, portee: 4, appetit: 1.1, oeufs: 0.0 },
            Grenouille => Moeurs { noms: ["grenouille", "grenouilles"], petit: ["têtard", "têtards"], incubation: 2.0, adulte: 9.0, vie: 80.0, ponte: 0.12, portee: 4, appetit: 0.2, oeufs: 0.0 },
            // Pour les lapins, « l'œuf » est la portée cachée au terrier.
            Lapin => Moeurs { noms: ["lapin", "lapins"], petit: ["lapereau", "lapereaux"], incubation: 2.0, adulte: 9.0, vie: 90.0, ponte: 0.10, portee: 3, appetit: 0.0, oeufs: 0.0 },
            Oiseau => Moeurs { noms: ["oiseau", "oiseaux"], petit: ["oisillon", "oisillons"], incubation: 3.0, adulte: 8.0, vie: 110.0, ponte: 0.10, portee: 3, appetit: 0.0, oeufs: 0.0 },
            Herisson => Moeurs { noms: ["hérisson", "hérissons"], petit: ["choupisson", "choupissons"], incubation: 3.0, adulte: 12.0, vie: 130.0, ponte: 0.05, portee: 2, appetit: 0.0, oeufs: 0.0 },
            Renard => Moeurs { noms: ["renard", "renards"], petit: ["renardeau", "renardeaux"], incubation: 4.0, adulte: 20.0, vie: 90.0, ponte: 0.0, portee: 0, appetit: 0.0, oeufs: 0.0 },
            // Une « bête » est ici une petite colonie d'abeilles sauvages.
            Abeille => Moeurs { noms: ["colonie d'abeilles", "colonies d'abeilles"], petit: ["jeune colonie", "jeunes colonies"], incubation: 2.0, adulte: 6.0, vie: 60.0, ponte: 0.12, portee: 1, appetit: 0.0, oeufs: 0.0 },
        }
    }

    /// Nombre d'individus qu'un ouvrage peut porter.
    pub fn place(self, g: Genre) -> usize {
        match (self, g) {
            (Poule, Genre::Poulailler) => 10,
            (Canard, Genre::Mare) => 4,
            (Canard, Genre::Lac) => 12,
            (Poisson, Genre::Mare) => 10,
            (Poisson, Genre::Lac) => 40,
            (Poisson, Genre::Bassin) => 26,
            (Grenouille, Genre::Mare) => 12,
            (Grenouille, Genre::Lac) => 20,
            _ => 0,
        }
    }

    /// Prix d'un groupe fondateur, en rations de la cave.
    pub fn troc(self) -> f32 {
        if self == Canard { 16.0 } else { 12.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Age {
    Oeuf,
    Jeune,
    Adulte,
    Vieux,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Animal {
    pub id: u32,
    pub espece: Espece,
    pub femelle: bool,
    pub age: f32,
    /// Durée de vie propre à cet individu.
    pub vie: f32,
    /// De 0 (mort) à 1.
    pub sante: f32,
}

impl Animal {
    pub fn stade(&self) -> Age {
        let m = self.espece.moeurs();
        match self.age {
            a if a < m.incubation => Age::Oeuf,
            a if a < m.adulte => Age::Jeune,
            a if a < self.vie * 0.8 => Age::Adulte,
            _ => Age::Vieux,
        }
    }
    pub fn grand(&self) -> bool {
        matches!(self.stade(), Age::Adulte | Age::Vieux)
    }
}

/// Reproducteurs laissés à l'eau par une pêche raisonnée.
pub const NOYAU: usize = 6;
pub const RATIONS_POISSON: f32 = 3.0;

impl Lieu {
    pub fn compte(&self, e: Espece) -> usize {
        self.animaux.iter().filter(|a| a.espece == e).count()
    }
    pub fn grands(&self, e: Espece) -> usize {
        self.animaux.iter().filter(|a| a.espece == e && a.grand()).count()
    }
    pub fn a_pecher(&self) -> usize {
        self.grands(Poisson).saturating_sub(NOYAU).min(8)
    }
    pub fn pecher(&mut self) -> usize {
        let n = self.a_pecher();
        // Les plus vieux d'abord.
        self.animaux.sort_by(|a, b| b.age.total_cmp(&a.age));
        let mut reste = n;
        self.animaux.retain(|a| {
            let pris = reste > 0 && a.espece == Poisson && a.grand();
            reste -= pris as usize;
            !pris
        });
        n
    }

    pub fn accueillir(&mut self, e: Espece, n: usize, age: f32, suivant: &mut u32, h: &mut Hasard) {
        for k in 0..n {
            if self.compte(e) >= e.place(self.genre) {
                return;
            }
            *suivant += 1;
            // Un mâle pour trois femelles dans un groupe fondateur, au hasard à la naissance.
            let femelle = if age > 0.0 { k % 4 != 0 } else { h.f() < 0.6 };
            let vie = e.moeurs().vie * (0.75 + 0.5 * h.f());
            self.animaux.push(Animal { id: *suivant, espece: e, femelle, age, vie, sante: 1.0 });
        }
    }

    /// Un jour de la vie des animaux du lieu. Rend les nouvelles à raconter.
    pub fn vivre(&mut self, saison: Saison, suivant: &mut u32, h: &mut Hasard) -> Vec<String> {
        let mut nouvelles = Vec::new();
        let aquatique = self.genre.eau();
        // L'étang nourrit une partie de ses habitants ; ailleurs, tout vient du jardinier.
        let mange: f32 = self.animaux.iter().map(|a| a.espece.moeurs().appetit * [0.0, 0.5, 1.0, 0.8][a.stade() as usize]).sum();
        let naturel = match self.genre {
            Genre::Mare => 18.0,
            Genre::Lac => 60.0,
            _ => 0.0,
        };
        self.nourriture = (self.nourriture + naturel - mange).clamp(0.0, 100.0);
        let affame = self.nourriture <= 0.0 && mange > 0.0;
        let asseche = aquatique && self.eau < 12.0;

        for e in Espece::TOUTES {
            let m = e.moeurs();
            let (mut nes, mut vieux, mut perdus) = (0, 0, 0);
            let canards = self.grands(Canard);
            for a in self.animaux.iter_mut().filter(|a| a.espece == e) {
                let oeuf = a.stade() == Age::Oeuf;
                // Un œuf ou un têtard peut finir en repas de canard.
                if e == Grenouille && !a.grand() && h.f() < 0.02 * canards as f32 {
                    a.sante = 0.0;
                    continue;
                }
                a.age += 1.0;
                nes += (oeuf && a.stade() != Age::Oeuf) as usize;
                let souffre = !oeuf && (affame && e != Grenouille || asseche);
                a.sante = (a.sante + if souffre { -0.25 } else { 0.2 }).min(1.0);
                if a.age > a.vie {
                    a.sante = 0.0;
                    vieux += 1;
                } else if a.sante <= 0.0 {
                    perdus += 1;
                }
            }
            self.animaux.retain(|a| a.espece != e || a.sante > 0.0);

            let accord = |n: usize| m.noms[(n > 1) as usize];
            if nes > 0 && e != Grenouille {
                nouvelles.push(format!("{nes} {} : éclosion.", m.petit[(nes > 1) as usize]));
            }
            if vieux > 0 && e != Grenouille {
                nouvelles.push(format!("{vieux} {} : mort de vieillesse.", accord(vieux)));
            }
            if perdus > 0 {
                nouvelles.push(format!("{perdus} {} : mort {}.", accord(perdus), if asseche { "faute d'eau" } else { "de faim" }));
            }

            // Reproduction : un couple adulte, le ventre plein, à la belle saison.
            let adultes = |f: bool| self.animaux.iter().filter(|a| a.espece == e && a.stade() == Age::Adulte && a.femelle == f).count();
            let (femelles, males) = (adultes(true), adultes(false));
            let saison_ok = saison == Saison::Printemps || saison == Saison::Ete;
            if saison_ok && !affame && !asseche && males > 0 {
                let portees = (0..femelles).filter(|_| h.f() < m.ponte).count();
                self.accueillir(e, portees * m.portee as usize, 0.0, suivant, h);
            }
            let lumiere = [1.0, 1.0, 0.7, 0.25][saison as usize];
            if !affame {
                self.oeufs = (self.oeufs + femelles as f32 * m.oeufs * lumiere).min(16.0);
            }
        }
        // Les grenouilles trouvent seules un point d'eau.
        if saison == Saison::Printemps && self.compte(Grenouille) == 0 && Grenouille.place(self.genre) > 0 && h.f() < 0.25 {
            self.accueillir(Grenouille, 4, 12.0, suivant, h);
            nouvelles.push("Des grenouilles se sont installées.".into());
        }
        nouvelles
    }
}
