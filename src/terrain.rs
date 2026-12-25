//! Terrain en grille et temps de marche : ce sont eux qui dessinent les zones.

use crate::biomes::Biome;
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BinaryHeap};

pub const N: usize = 96;
/// Surface rapportée au premier terrain du jeu, de 44 cases de côté : les réglages de densité en partent.
pub const AMPLEUR: f32 = (N * N) as f32 / (44.0 * 44.0);
/// Altitude la plus haute.
const SOMMET: f32 = 16.0;
/// Limites extérieures des zones 1 à 4, en minutes de marche. Au-delà : zone 5.
pub const LIMITES: [f32; 4] = [4.0, 8.0, 13.0, 19.0];
/// Chaque zone : son nom, sa fréquence de visite, ce qu'on y met.
pub const ZONES: [(&str, &str, &str); 5] = [
    ("Le pas de la porte", "chaque jour", "Salades, aromates, semis, serre."),
    ("Le potager", "tous les 1 à 2 jours", "Bacs, poulailler, compost, bassin."),
    ("Les grandes cultures", "1 à 2 fois par semaine", "Courges, patates, maïs, verger, mare."),
    ("Le demi-sauvage", "quelques fois par saison", "Bois, cueillette, grand lac."),
    ("Le sauvage", "pour regarder", "Rien à faire : la nature y donne des leçons."),
];
/// Vie d'une terre nue.
pub const NU: f32 = 0.05;
/// Jours de vie d'un arbre : une dizaine d'années.
pub const VIE_ARBRE: f32 = 480.0;
const LOIN: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Sol {
    Herbe,
    Friche,
    Arbre,
    Rocher,
    Eau,
    /// Fossé creusé en travers de la pente : il retient la pluie et l'infiltre.
    Fosse,
    Abri,
    Lieu(usize),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Case {
    pub sol: Sol,
    /// Jour de pose du sentier : retirable et remboursé le jour même.
    pub sentier: Option<u32>,
    /// Âge de la végétation sauvage, en jours.
    pub age: f32,
    /// Vie du sol, de 0 (terre nue et morte) à 1 (forêt).
    pub vie: f32,
    #[serde(default)]
    /// Part de sable : draine vite, retient peu.
    pub sable: f32,
    #[serde(default)]
    /// Tapis de mousse, à l'ombre et au frais.
    pub mousse: f32,
    #[serde(default)]
    /// Eau dans le sol, de 0 à 1 ; un fossé en garde davantage.
    pub eau: f32,
}

impl Case {
    /// Minutes pour traverser la case, ou rien si elle est infranchissable.
    fn cout(&self) -> Option<f32> {
        match self.sol {
            _ if self.sentier.is_some() => Some(0.35),
            Sol::Herbe => Some(1.0),
            Sol::Friche => Some(2.2),
            Sol::Fosse => Some(1.8),
            _ => None,
        }
    }
    pub fn libre(&self) -> bool {
        self.sentier.is_none() && matches!(self.sol, Sol::Herbe | Sol::Friche)
    }
}

/// Ce qu'on peut faire d'une case, dans l'éditeur comme en jeu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Geste {
    Monter,
    Creuser,
    Lisser,
    Aplanir,
    Fosse,
    Herbe,
    Friche,
    Arbre,
    Rocher,
    Eau,
    Sable,
    Nu,
}

impl Geste {
    pub const TOUS: [Self; 12] = [
        Self::Monter, Self::Creuser, Self::Lisser, Self::Aplanir, Self::Fosse, Self::Herbe, Self::Friche, Self::Arbre, Self::Rocher, Self::Eau, Self::Sable, Self::Nu,
    ];
    pub fn relief(self) -> bool {
        matches!(self, Self::Monter | Self::Creuser | Self::Lisser | Self::Aplanir)
    }
    /// Minutes de travail en jeu, selon ce qu'il faut d'abord retirer.
    pub fn prix(self, sol: Sol) -> f32 {
        let retrait = match sol {
            Sol::Arbre | Sol::Rocher => 7.0,
            Sol::Friche => 2.0,
            _ => 0.0,
        };
        match self {
            _ if self.relief() => 4.0,
            Self::Herbe | Self::Nu => 1.0 + retrait,
            Self::Fosse => 5.0 + retrait,
            Self::Sable => 3.0 + retrait,
            Self::Friche => 2.0 + retrait,
            Self::Arbre => 5.0 + retrait,
            Self::Rocher => 5.0 + retrait,
            _ => 9.0 + retrait,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Hasard(u64);

impl Hasard {
    pub fn graine(g: u64) -> Self {
        Self(g.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    /// Tirage uniforme dans [0, 1[ (xorshift).
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Temps de marche depuis un point vers toutes les cases, en centièmes de minute.
#[derive(Default)]
pub struct Trajets {
    temps: Vec<u32>,
    venant: Vec<usize>,
}

impl Trajets {
    /// Nombre de cases atteignables.
    pub fn etendue(&self) -> usize {
        self.temps.iter().filter(|t| **t != LOIN).count()
    }
    /// Rien n'est atteignable tant qu'aucun abri n'est posé.
    pub fn minutes(&self, case: usize) -> Option<f32> {
        self.temps.get(case).filter(|t| **t != LOIN).map(|t| *t as f32 / 100.0)
    }
    /// Cases traversées de l'origine jusqu'à `case`, extrémités comprises.
    pub fn chemin(&self, case: usize) -> Vec<usize> {
        let mut suite = vec![case];
        let mut c = case;
        while self.venant[c] != c {
            c = self.venant[c];
            suite.push(c);
        }
        suite.reverse();
        suite
    }
}

/// Pas possibles : voisins, diagonales et sauts de cavalier, pour des cercles bien ronds.
/// Chaque pas donne les cases traversées (la dernière est l'arrivée) et sa longueur.
type Pas = (&'static [(i32, i32)], f32);
const PAS: [Pas; 16] = [
    (&[(1, 0)], 1.0),
    (&[(-1, 0)], 1.0),
    (&[(0, 1)], 1.0),
    (&[(0, -1)], 1.0),
    (&[(1, 0), (0, 1), (1, 1)], 1.414),
    (&[(-1, 0), (0, 1), (-1, 1)], 1.414),
    (&[(1, 0), (0, -1), (1, -1)], 1.414),
    (&[(-1, 0), (0, -1), (-1, -1)], 1.414),
    (&[(1, 0), (1, 1), (2, 1)], 2.236),
    (&[(1, 0), (1, -1), (2, -1)], 2.236),
    (&[(-1, 0), (-1, 1), (-2, 1)], 2.236),
    (&[(-1, 0), (-1, -1), (-2, -1)], 2.236),
    (&[(0, 1), (1, 1), (1, 2)], 2.236),
    (&[(0, 1), (-1, 1), (-1, 2)], 2.236),
    (&[(0, -1), (1, -1), (1, -2)], 2.236),
    (&[(0, -1), (-1, -1), (-1, -2)], 2.236),
];

#[derive(Clone, Serialize, Deserialize)]
pub struct Terrain {
    pub biome: Biome,
    pub cases: Vec<Case>,
    /// Altitude des coins de cases, sur (N + 1)² points.
    pub coins: Vec<f32>,
}

/// Minutes par unité d'altitude gagnée, et perdue.
const MONTEE: f32 = 2.4;
const DESCENTE: f32 = 0.5;

impl Terrain {
    /// Un carré de terre nue et plate : tout est à faire.
    pub fn nu(biome: Biome) -> Self {
        Self { biome, cases: vec![Case { sol: Sol::Herbe, sentier: None, age: 0.0, vie: NU, sable: 0.0, mousse: 0.0, eau: 0.4 }; N * N], coins: vec![1.0; (N + 1) * (N + 1)] }
    }

    pub fn aleatoire(biome: Biome, h: &mut Hasard) -> Self {
        let climat = biome.climat();
        let mut t = Self { coins: relief(h, climat.relief), ..Self::nu(biome) };
        for case in &mut t.cases {
            case.vie = 0.2 + 0.1 * h.f();
        }
        let [friche, arbre, rocher] = climat.taches;
        for k in 0..(20.0 * AMPLEUR * friche) as usize {
            let (x, y) = (h.f() * N as f32, h.f() * N as f32);
            // Un bosquet sur huit est un vrai bois.
            let rayon = if k % 8 < 2 { 4.0 + h.f() * 4.0 } else { 1.5 + h.f() * 2.7 };
            for (i, case) in t.cases.iter_mut().enumerate() {
                if ((i % N) as f32 - x).hypot((i / N) as f32 - y) < rayon {
                    case.sol = match h.f() {
                        v if k % 3 == 0 && v < 0.36 * arbre => Sol::Arbre,
                        v if k % 3 == 1 && v < 0.12 * rocher => Sol::Rocher,
                        _ => Sol::Friche,
                    };
                    case.age = h.f() * if case.sol == Sol::Arbre { VIE_ARBRE * 0.9 } else { 60.0 };
                    case.vie = if case.sol == Sol::Arbre { 0.95 } else { 0.8 };
                }
            }
        }
        // Les creux se remplissent : un ou deux étangs naturels.
        let mut tri: Vec<f32> = (0..N * N).map(|i| t.hauteur(i)).collect();
        tri.sort_by(f32::total_cmp);
        let niveau = tri[N * N / 40];
        for i in 0..N * N {
            if t.hauteur(i) <= niveau {
                t.cases[i] = Case { sol: Sol::Eau, sentier: None, age: 0.0, vie: 0.9, sable: 0.0, mousse: 0.0, eau: 1.0 };
            }
        }
        t.coins.iter_mut().for_each(|c| *c = c.max(niveau));
        // Du sable sur les rives, et par bancs selon le biome.
        for i in 0..N * N {
            let rive = Self::autour(i).any(|j| t.cases[j].sol == Sol::Eau);
            if rive && t.cases[i].sol == Sol::Herbe && h.f() < 0.75 {
                t.cases[i].sable = 0.6 + 0.4 * h.f();
            }
        }
        for _ in 0..(climat.sable as f32 * AMPLEUR) as usize {
            let (x, y, rayon) = (h.f() * N as f32, h.f() * N as f32, 1.5 + h.f() * 2.5);
            for (i, case) in t.cases.iter_mut().enumerate() {
                let d = ((i % N) as f32 - x).hypot((i / N) as f32 - y) / rayon;
                if d < 1.0 && case.sol != Sol::Eau {
                    case.sable = case.sable.max(1.0 - 0.5 * d);
                }
            }
        }
        // Quelques jours de pluie et de mousse avant l'arrivée du joueur.
        for _ in 0..30 {
            t.ruisseler(0.12, 1.0);
        }
        t
    }

    /// Agrandit un terrain carré de l'ancienne taille `n` : il se retrouve au milieu d'une nature neuve.
    pub fn agrandir(&mut self, n: usize, h: &mut Hasard) {
        let (marge, autour) = ((N - n) / 2, Self::aleatoire(self.biome, h));
        let vieux = std::mem::replace(self, autour);
        let neuves = self.coins.clone();
        for c in 0..(N + 1) * (N + 1) {
            let (x, y) = (c % (N + 1), c / (N + 1));
            let (a, b) = (x.clamp(marge, marge + n), y.clamp(marge, marge + n));
            let ancienne = vieux.coins[(b - marge) * (n + 1) + a - marge];
            let d = (x as f32 - a as f32).hypot(y as f32 - b as f32);
            // Le relief d'avant se fond dans le nouveau sur une dizaine de cases.
            self.coins[c] = (neuves[c] + (ancienne - neuves[b * (N + 1) + a]) * (-d / 9.0).exp()).clamp(0.0, SOMMET);
        }
        for i in 0..N * N {
            let (x, y) = (i % N, i / N);
            if (marge..marge + n).contains(&x) && (marge..marge + n).contains(&y) {
                self.cases[i] = vieux.cases[(y - marge) * n + x - marge];
            } else if self.cases[i].sol == Sol::Eau {
                // Son niveau a bougé avec le relief : l'eau doit rester plane.
                let c = Self::coins_de(i).map(|c| self.coins[c]);
                if c.iter().any(|v| (v - c[0]).abs() > 0.02) {
                    self.cases[i] = Case { sol: Sol::Herbe, vie: 0.5, ..self.cases[i] };
                }
            }
        }
    }

    fn coins_de(i: usize) -> [usize; 4] {
        let c = i / N * (N + 1) + i % N;
        [c, c + 1, c + N + 1, c + N + 2]
    }

    /// Un coup de pinceau autour d'une case. Rend `true` si le terrain a changé.
    /// Ce qui est bâti n'est jamais touché. `semis` donne l'âge des plantes posées.
    pub fn appliquer(&mut self, g: Geste, centre: usize, rayon: f32, h: &mut Hasard, semis: f32) -> bool {
        let (cx, cy) = ((centre % N) as f32, (centre / N) as f32);
        let bati = |c: &Case| matches!(c.sol, Sol::Abri | Sol::Lieu(_));
        if g.relief() {
            let fixes: std::collections::HashSet<usize> = (0..N * N).filter(|i| bati(&self.cases[*i])).flat_map(Self::coins_de).collect();
            let cible = self.hauteur(centre);
            let avant = self.coins.clone();
            for (c, valeur) in avant.iter().enumerate() {
                let (x, y) = ((c % (N + 1)) as f32 - 0.5, (c / (N + 1)) as f32 - 0.5);
                let force = 1.0 - (x - cx).hypot(y - cy) / (rayon + 1.2);
                if force <= 0.0 || fixes.contains(&c) {
                    continue;
                }
                let bouge = match g {
                    Geste::Monter => valeur + 0.3 * force,
                    Geste::Creuser => valeur - 0.3 * force,
                    Geste::Aplanir => valeur + (cible - valeur) * 0.6,
                    _ => {
                        let v: Vec<f32> = [c.wrapping_sub(1), c + 1, c.wrapping_sub(N + 1), c + N + 1].iter().filter_map(|k| avant.get(*k)).copied().collect();
                        valeur + (v.iter().sum::<f32>() / v.len() as f32 - valeur) * 0.6
                    }
                };
                self.coins[c] = bouge.clamp(0.0, SOMMET);
            }
            return self.coins.iter().zip(&avant).any(|(a, b)| (a - b).abs() > 0.004);
        }
        let mut change = false;
        for i in 0..N * N {
            let d = ((i % N) as f32 - cx).hypot((i / N) as f32 - cy);
            let case = self.cases[i];
            if d > rayon + 0.2 || bati(&case) || case.sentier.is_some() {
                continue;
            }
            // Au large pinceau, arbres et rochers se dispersent.
            if rayon >= 1.0 && matches!(g, Geste::Arbre | Geste::Rocher) && h.f() > 0.16 {
                continue;
            }
            let (sol, vie, age) = match g {
                Geste::Herbe => (Sol::Herbe, case.vie.max(0.4), 0.0),
                Geste::Friche => (Sol::Friche, case.vie.max(0.6), semis),
                Geste::Arbre => (Sol::Arbre, case.vie.max(0.5), semis),
                Geste::Rocher => (Sol::Rocher, case.vie, 0.0),
                Geste::Eau => (Sol::Eau, 0.8, 0.0),
                Geste::Fosse => (Sol::Fosse, case.vie, 0.0),
                Geste::Sable => (Sol::Herbe, case.vie.min(0.25), 0.0),
                _ => (Sol::Herbe, NU, 0.0),
            };
            let sable = if g == Geste::Sable { 1.0 } else { case.sable };
            if case.sol == sol && (case.vie - vie).abs() < 0.01 && (case.sable - sable).abs() < 0.01 {
                continue;
            }
            change = true;
            let eau = if sol == Sol::Eau { 1.0 } else { case.eau };
            self.cases[i] = Case { sol, age, vie, sable, eau, mousse: if sol == case.sol { case.mousse } else { 0.0 }, ..case };
            if sol == Sol::Eau {
                // L'eau est plane : ses coins descendent au plus bas.
                let c = Self::coins_de(i);
                let bas = c.iter().map(|c| self.coins[*c]).fold(f32::MAX, f32::min);
                c.iter().for_each(|c| self.coins[*c] = bas);
            }
        }
        change
    }

    /// Un jour de vie du sol : elle gagne de proche en proche depuis l'eau, les arbres et les friches.
    pub fn respirer(&mut self, canicule: bool) {
        let avant: Vec<f32> = self.cases.iter().map(|c| c.vie).collect();
        for (i, case) in self.cases.iter_mut().enumerate() {
            let (mut somme, mut n) = (0.0, 0.0);
            for j in Self::autour(i) {
                somme += avant[j];
                n += 1.0;
            }
            let (cible, rythme) = match case.sol {
                Sol::Arbre => (1.0, 0.02),
                Sol::Friche => (0.85, 0.012),
                Sol::Eau => (0.9, 0.02),
                // La mousse, pionnière, prépare la terre ; le sable la retarde.
                Sol::Herbe | Sol::Fosse if case.sentier.is_none() => (0.5 + 0.1 * case.mousse - 0.15 * case.sable, 0.004),
                Sol::Lieu(_) => (0.8, 0.006),
                _ => (case.vie, 0.0),
            };
            case.vie += (cible - case.vie) * rythme + (somme / n - case.vie).max(0.0) * 0.05;
            if canicule && case.sol == Sol::Herbe {
                case.vie -= 0.003;
            }
            case.vie = case.vie.clamp(0.0, 1.0);
        }
    }

    /// Un jour d'eau : la pluie tombe, dévale les pentes, s'infiltre, puis s'évapore.
    /// Un sol vivant freine l'eau, un fossé la retient et la rend à ses voisines.
    pub fn ruisseler(&mut self, pluie: f32, soif: f32) {
        let fond = |c: &Case, h: f32| if c.sol == Sol::Fosse { h - 0.35 } else { h };
        let hauteurs: Vec<f32> = (0..N * N).map(|i| fond(&self.cases[i], self.hauteur(i))).collect();
        self.cases.iter_mut().for_each(|c| c.eau += pluie);
        if pluie > 0.0 {
            let mut ordre: Vec<usize> = (0..N * N).collect();
            ordre.sort_by(|a, b| hauteurs[*b].total_cmp(&hauteurs[*a]));
            for i in ordre {
                if matches!(self.cases[i].sol, Sol::Fosse | Sol::Eau) {
                    continue;
                }
                let Some(j) = Self::autour(i).min_by(|a, b| hauteurs[*a].total_cmp(&hauteurs[*b])) else { continue };
                let part = ((hauteurs[i] - hauteurs[j]) * 0.9).clamp(0.0, 0.6) * (1.0 - 0.6 * self.cases[i].vie);
                let coule = self.cases[i].eau * part;
                self.cases[i].eau -= coule;
                self.cases[j].eau += coule;
            }
        }
        let mut infiltre = vec![0.0; N * N];
        for (i, case) in self.cases.iter_mut().enumerate() {
            if case.sol == Sol::Fosse {
                let q = case.eau.min(2.5) * 0.35;
                case.eau -= q;
                Self::autour(i).for_each(|j| infiltre[j] += q / 8.0);
            }
        }
        for i in 0..N * N {
            let voisin = |f: fn(Sol) -> bool| Self::autour(i).any(|j| f(self.cases[j].sol));
            let (rive, ombre) = (voisin(|s| s == Sol::Eau), voisin(|s| matches!(s, Sol::Arbre | Sol::Rocher)));
            let c = &mut self.cases[i];
            if c.sol == Sol::Eau {
                c.eau = 1.0;
                continue;
            }
            let plein = if c.sol == Sol::Fosse { 2.5 } else { 1.0 };
            let perte = 0.2 * soif * (1.0 + 0.8 * c.sable) * (1.0 - 0.4 * c.vie) * (1.0 - 0.3 * c.mousse);
            c.eau = ((c.eau + infiltre[i]).min(plein) * (1.0 - perte.min(0.9))).max(if rive { 0.6 } else { 0.0 });
            let propice = c.eau > 0.4 && (ombre || c.sol == Sol::Rocher) && c.sentier.is_none();
            c.mousse = (c.mousse + if propice { 0.035 } else { -0.012 * soif }).clamp(0.0, 1.0);
        }
    }

    pub fn vie_moyenne(&self) -> f32 {
        self.cases.iter().map(|c| c.vie).sum::<f32>() / (N * N) as f32
    }

    /// Altitude en un point, en cases depuis le coin nord-ouest.
    pub fn altitude(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.clamp(0.0, N as f32 - 0.001), y.clamp(0.0, N as f32 - 0.001));
        let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
        let c = |i: usize, j: usize| self.coins[j * (N + 1) + i];
        (c(i, j) * (1.0 - u) + c(i + 1, j) * u) * (1.0 - v) + (c(i, j + 1) * (1.0 - u) + c(i + 1, j + 1) * u) * v
    }
    pub fn hauteur(&self, i: usize) -> f32 {
        self.altitude((i % N) as f32 + 0.5, (i / N) as f32 + 0.5)
    }
    /// Altitude la plus basse et la plus haute sous une emprise.
    pub fn bornes(&self, (x, y): (usize, usize), (l, p): (usize, usize)) -> (f32, f32) {
        let points = (y..=y + p).flat_map(|b| (x..=x + l).map(move |a| b * (N + 1) + a));
        points.map(|i| self.coins[i]).fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(h), b.max(h)))
    }
    /// Une terrasse rattrape une pente modérée, pas un versant.
    pub fn constructible(&self, coin: (usize, usize), taille: (usize, usize)) -> bool {
        let (bas, haut) = self.bornes(coin, taille);
        haut - bas <= 0.6 + 0.15 * taille.0 as f32
    }

    fn autour(i: usize) -> impl Iterator<Item = usize> {
        let (x, y) = ((i % N) as i32, (i / N) as i32);
        (-1..=1)
            .flat_map(move |b| (-1..=1).map(move |a| (x + a, y + b)))
            .filter(move |c| *c != (x, y) && (0..N as i32).contains(&c.0) && (0..N as i32).contains(&c.1))
            .map(|(x, y)| y as usize * N + x as usize)
    }

    /// Succession naturelle d'un jour : l'herbe s'embroussaille, la friche devient bois,
    /// les vieux arbres tombent et rouvrent la place. Rend ce qui a changé.
    pub fn pousser(&mut self, h: &mut Hasard) -> Vec<(usize, Case)> {
        let mut avant = Vec::new();
        for i in 0..N * N {
            self.cases[i].age += 1.0;
            let case = self.cases[i];
            if case.sentier.is_some() {
                continue;
            }
            let voisins = |s: Sol| Self::autour(i).filter(|j| self.cases[*j].sol == s).count();
            // Rien ne s'installe contre un ouvrage : le jardinier y passe.
            let entretenu = || Self::autour(i).any(|j| matches!(self.cases[j].sol, Sol::Abri | Sol::Lieu(_)) || self.cases[j].sentier.is_some());
            let devient = match case.sol {
                Sol::Herbe if case.vie > 0.3 && h.f() < 0.0012 * voisins(Sol::Friche) as f32 && !entretenu() => Sol::Friche,
                Sol::Friche if case.age > 70.0 && h.f() < 0.0012 && voisins(Sol::Arbre) < 4 && !entretenu() => Sol::Arbre,
                Sol::Arbre if case.age > VIE_ARBRE * 0.8 && h.f() < 0.01 => Sol::Friche,
                _ => continue,
            };
            avant.push((i, case));
            self.cases[i] = Case { sol: devient, age: 0.0, ..case };
        }
        avant
    }

    pub fn trajets(&self, origine: usize) -> Trajets {
        let (mut temps, mut venant) = (vec![LOIN; N * N], (0..N * N).collect::<Vec<_>>());
        let couts: Vec<_> = self.cases.iter().map(Case::cout).collect();
        let hauteurs: Vec<f32> = (0..N * N).map(|i| self.hauteur(i)).collect();
        let mut file = BinaryHeap::from([Reverse((0, origine))]);
        temps[origine] = 0;
        while let Some(Reverse((t, i))) = file.pop() {
            if t > temps[i] {
                continue;
            }
            let Some(ici) = couts[i] else { continue };
            'pas: for (cases, longueur) in PAS {
                let (mut somme, mut j) = (ici, i);
                for (dx, dy) in cases {
                    let (x, y) = ((i % N) as i32 + dx, (i / N) as i32 + dy);
                    if x < 0 || y < 0 || x >= N as i32 || y >= N as i32 {
                        continue 'pas;
                    }
                    j = y as usize * N + x as usize;
                    let Some(c) = couts[j] else { continue 'pas };
                    somme += c;
                }
                let pente = hauteurs[j] - hauteurs[i];
                // Un sentier monte en marches : l'effort est divisé par deux.
                let marches = if self.cases[j].sentier.is_some() { 0.5 } else { 1.0 };
                let effort = if pente > 0.0 { pente * MONTEE } else { -pente * DESCENTE } * marches;
                let t = t + ((somme / (cases.len() + 1) as f32 * longueur + effort) * 100.0) as u32;
                if t < temps[j] {
                    (temps[j], venant[j]) = (t, i);
                    file.push(Reverse((t, j)));
                }
            }
        }
        Trajets { temps, venant }
    }
}

/// Un vallon qui serpente entre des collines de plusieurs tailles, ramené à zéro au plus bas.
fn relief(h: &mut Hasard, ampleur: f32) -> Vec<f32> {
    let cote = N as f32;
    let mut bosses = Vec::new();
    for (nombre, rayon, haut) in [(8, 15.0, 2.2), ((9.0 * AMPLEUR) as usize, 5.5, 0.6)] {
        for _ in 0..nombre {
            bosses.push([h.f() * cote, h.f() * cote, rayon * (1.0 + 0.9 * h.f()), haut * (1.0 + 2.2 * h.f()) * ampleur]);
        }
    }
    // Le vallon traverse le terrain sans passer par le milieu, où l'on s'installe volontiers.
    let (travers, bord, onde, phase) = (h.f() < 0.5, if h.f() < 0.5 { 0.24 } else { 0.76 }, 4.0 + 5.0 * h.f(), h.f() * 6.0);
    let mut c: Vec<f32> = (0..(N + 1) * (N + 1))
        .map(|i| {
            let (x, y) = ((i % (N + 1)) as f32, (i / (N + 1)) as f32);
            let (a, b) = if travers { (x, y) } else { (y, x) };
            let ecart = b - cote * bord - onde * (a * 0.075 + phase).sin();
            let vallon = 3.2 * ampleur * (-(ecart * ecart) / 162.0).exp();
            let grain = 0.12 * ((x * 0.61 + phase).sin() * (y * 0.53 - phase).cos() + 0.5 * (x * 1.13 - y * 0.97).sin());
            bosses.iter().map(|[a, b, r, haut]| haut * (-((x - a).powi(2) + (y - b).powi(2)) / (2.0 * r * r)).exp()).sum::<f32>() - vallon + grain
        })
        .collect();
    let bas = c.iter().copied().fold(f32::MAX, f32::min);
    c.iter_mut().for_each(|v| *v -= bas);
    c
}

/// Numéro de zone (1 à 5) d'après le temps de marche.
pub fn zone(minutes: f32) -> usize {
    1 + LIMITES.iter().filter(|l| minutes > **l).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_abri_rien_n_est_atteignable() {
        assert_eq!(Trajets::default().minutes(0), None);
    }
}
