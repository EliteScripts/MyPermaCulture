//! Règles du jeu, sans rendu : abri, ouvrages, tournée et passage des jours.

pub use crate::{animaux::*, biomes::*, ciel::*, defis::*, faune::*, lecons::*, plantes::*, score::*};
use crate::terrain::*;
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const JOURS_MOIS: u32 = 4;
pub const JOURS_SAISON: u32 = JOURS_MOIS * 3;
pub const ANNEE: u32 = JOURS_SAISON * 4;
/// L'année commence au printemps.
pub const MOIS: [&str; 12] = ["Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Sept.", "Oct.", "Nov.", "Déc.", "Janv.", "Févr."];
pub const BESOIN: f32 = 33.0;
pub const PRIX_CLOTURE: f32 = 12.0;
pub const PRIX_PAILLAGE: f32 = 5.0;
pub const LIEUX_MAX: usize = 20;
pub const PRIX_SENTIER: f32 = 2.0;
/// Tant que l'abri n'est pas fini : minutes par jour, cave, fraîcheur.
const CAMP: (f32, f32, f32) = (90.0, 110.0, 0.4);
/// Semences données par un pied laissé en graine.
pub const SEMENCES: u32 = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Saison {
    Printemps,
    Ete,
    Automne,
    Hiver,
}
use Saison::*;

impl Saison {
    pub fn du_jour(jour: u32) -> Self {
        [Printemps, Ete, Automne, Hiver][(jour / JOURS_SAISON % 4) as usize]
    }
    pub fn nom(self) -> &'static str {
        ["Printemps", "Été", "Automne", "Hiver"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Meteo {
    Doux,
    Pluie,
    Canicule,
    Gel,
    Couvert,
    Orage,
}

impl Meteo {
    pub fn nom(self) -> &'static str {
        ["temps doux", "pluie", "canicule", "gel", "ciel couvert", "orage"][self as usize]
    }
    pub fn mouille(self) -> bool {
        matches!(self, Self::Pluie | Self::Orage)
    }
    fn tirer(h: &mut Hasard, s: Saison, b: Biome) -> Self {
        // L'orage est une pluie de saison chaude ; un temps doux est parfois gris.
        match Self::grand_temps(h, s, b) {
            Self::Pluie if h.f() < if s == Ete || b == Biome::Tropical { 0.4 } else { 0.08 } => Self::Orage,
            Self::Doux if h.f() < 0.3 => Self::Couvert,
            m => m,
        }
    }
    fn grand_temps(h: &mut Hasard, s: Saison, b: Biome) -> Self {
        let [chaud, pluie, gel] = b.climat().meteo[s as usize];
        match h.f() {
            v if v < chaud => Self::Canicule,
            v if v < chaud + pluie => Self::Pluie,
            v if v < chaud + pluie + gel => Self::Gel,
            _ => Self::Doux,
        }
    }
}

/// Emprise après `rot` quarts de tour.
pub fn tourner((l, p): (usize, usize), rot: u8) -> (usize, usize) {
    if rot % 2 == 1 { (p, l) } else { (l, p) }
}

// --- Abri et ouvrages -------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Abri {
    Cabane,
    Maison,
    Conteneur,
}

pub struct PlanAbri {
    pub nom: &'static str,
    pub taille: (usize, usize),
    /// Minutes de construction. D'ici là, on campe.
    pub prix: f32,
    /// Minutes disponibles par jour, entretien déduit.
    pub journee: f32,
    pub cave: f32,
    /// Part des produits frais encore bons le lendemain.
    pub fraicheur: f32,
    pub conseil: &'static str,
}

impl Abri {
    pub const TOUS: [Self; 3] = [Self::Cabane, Self::Maison, Self::Conteneur];
    pub fn plan(self) -> PlanAbri {
        match self {
            Self::Cabane => PlanAbri { nom: "Cabane", taille: (2, 2), prix: 120.0, journee: 105.0, cave: 220.0, fraicheur: 0.5, conseil: "Presque pas d'entretien, petite cave." },
            Self::Maison => PlanAbri { nom: "Maison", taille: (3, 3), prix: 300.0, journee: 90.0, cave: 520.0, fraicheur: 0.6, conseil: "Grande cave pour l'hiver, mais du ménage." },
            Self::Conteneur => PlanAbri { nom: "Conteneur", taille: (4, 2), prix: 80.0, journee: 97.0, cave: 340.0, fraicheur: 0.85, conseil: "Isolé : les produits frais y tiennent bien." },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Genre {
    Carre,
    Butte,
    Mare,
    Lac,
    Bassin,
    Poulailler,
    Planche,
    Ronde,
    Serre,
    Grange,
}

pub struct Plan {
    pub nom: &'static str,
    /// Largeur et profondeur sur le terrain.
    pub taille: (usize, usize),
    /// Colonnes et lignes de culture.
    pub grille: (usize, usize),
    pub prix: f32,
    pub conseil: &'static str,
}

/// Volume de la cave ajouté par une grange, et paille gardée au sec.
pub const CAVE_GRANGE: f32 = 120.0;
const PAILLE_DEHORS: f32 = 4.0;
const PAILLE_GRANGE: f32 = 20.0;

impl Genre {
    /// Ce qui se construit, du plus simple au plus long. `Butte` n'existe plus que dans les vieilles parties.
    pub const TOUS: [Self; 9] = [Self::Planche, Self::Carre, Self::Ronde, Self::Mare, Self::Poulailler, Self::Bassin, Self::Serre, Self::Grange, Self::Lac];

    /// Zones conseillées, de la plus proche à la plus lointaine.
    pub fn zones(self) -> (usize, usize) {
        match self {
            Self::Carre | Self::Serre => (1, 1),
            Self::Planche | Self::Ronde | Self::Butte | Self::Poulailler | Self::Bassin | Self::Grange => (1, 2),
            Self::Mare => (1, 3),
            Self::Lac => (3, 4),
        }
    }
    /// Un seul de chaque : au-delà, l'hiver et la cave n'auraient plus de poids.
    fn unique(self) -> bool {
        matches!(self, Self::Serre | Self::Grange)
    }
    pub fn plan(self) -> Plan {
        let p = |nom, taille, grille, prix, conseil| Plan { nom, taille, grille, prix, conseil };
        match self {
            Self::Planche => p("Bac au sol", (2, 2), (4, 4), 20.0, "Seize cases à même la terre : vite fait, garde l'eau, mais dépend du sol et plaît aux limaces."),
            Self::Carre => p("Bac surélevé", (2, 2), (4, 4), 45.0, "Rempli de bonne terre, il chauffe tôt au printemps et décourage les limaces. En échange, il sèche vite."),
            Self::Ronde => p("Butte ronde", (3, 3), (4, 4), 55.0, "Douze cases en cercle sur du bois enterré, compost au centre : se nourrit seule et sèche moins vite."),
            Self::Serre => p("Serre", (4, 2), (6, 2), 120.0, "Prolonge la saison et abrite salades, radis et poireaux l'hiver. La pluie n'y entre pas : arrose, et ouvre-la quand il fait chaud."),
            Self::Grange => p("Grange", (4, 3), (0, 0), 120.0, "Garde récoltes et paille au sec. Son toit remplit une cuve qui arrose les bacs à moins de 6 cases."),
            Self::Butte => p("Butte", (4, 2), (6, 2), 55.0, "Douze cases sur du bois enterré : se nourrit seule et sèche deux fois moins vite."),
            Self::Mare => p("Mare", (3, 3), (0, 0), 70.0, "Attire les grenouilles, qui mangent les limaces des bacs voisins, et garde l'air humide."),
            Self::Lac => p("Lac", (7, 5), (0, 0), 240.0, "Trois jours de terrassement. Grand vivier autonome, mais il faut en faire le tour."),
            Self::Bassin => p("Bassin d'aquaculture", (3, 2), (0, 0), 100.0, "Élevage de poissons dense : à nourrir souvent. Son eau enrichit les bacs voisins."),
            Self::Poulailler => p("Poulailler", (3, 2), (0, 0), 90.0, "Des œufs toute l'année et du fumier. À nourrir tous les quatre jours environ."),
        }
    }
    pub fn eau(self) -> bool {
        matches!(self, Self::Mare | Self::Lac | Self::Bassin)
    }
    pub fn culture(self) -> bool {
        matches!(self, Self::Carre | Self::Butte | Self::Planche | Self::Ronde | Self::Serre)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Projet {
    Semer(Plante),
    Arracher,
    /// Laisser le pied aller jusqu'à la semence.
    Grainer,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Emplacement {
    pub pied: Option<Pied>,
    pub projet: Option<Projet>,
    /// Porte-graine : ne pas cueillir le fruit.
    pub porte: bool,
    /// Culture passée : la refaire au même endroit fatigue le sol.
    pub precedent: Option<Plante>,
}

#[derive(Serialize, Deserialize)]
pub struct Lieu {
    pub genre: Genre,
    /// Quarts de tour.
    pub rot: u8,
    /// Minutes de chantier restantes.
    pub reste: f32,
    /// Coin nord-ouest.
    pub coin: (usize, usize),
    /// Altitude de la terrasse.
    pub niveau: f32,
    /// Protégé des lapins.
    pub cloture: bool,
    /// Aérations de la serre ouvertes.
    #[serde(default)]
    pub ouvert: bool,
    /// Paillis restant, de 0 à 1.
    #[serde(default)]
    pub paillis: f32,
    /// Sol d'origine, rendu si l'ouvrage est retiré.
    dessous: Vec<Case>,
    pub cases: Vec<Emplacement>,
    /// Humidité de la terre, ou niveau de l'eau.
    pub eau: f32,
    pub azote: f32,
    pub ravageurs: f32,
    /// De 0 (terre épuisée) à 1 (terre vivante des friches) : azote rendu chaque jour.
    pub richesse: f32,
    pub animaux: Vec<Animal>,
    pub nourriture: f32,
    /// Rations d'œufs à ramasser.
    pub oeufs: f32,
    /// Case d'où l'on travaille, et trajets depuis elle.
    pub acces: usize,
    #[serde(skip)]
    trajets: OnceLock<Trajets>,
}

impl Lieu {
    pub fn fini(&self) -> bool {
        self.reste <= 0.0
    }
    pub fn taille(&self) -> (usize, usize) {
        tourner(self.genre.plan().taille, self.rot)
    }
    /// Colonnes (ouest-est) et lignes (nord-sud) de culture.
    pub fn grille(&self) -> (usize, usize) {
        tourner(self.genre.plan().grille, self.rot)
    }
    /// Temps de marche depuis cet ouvrage, calculés à la première demande.
    pub fn trajets(&self, t: &Terrain) -> &Trajets {
        self.trajets.get_or_init(|| t.trajets(self.acces))
    }
    pub fn centre(&self) -> (f32, f32) {
        let (l, p) = self.taille();
        (self.coin.0 as f32 + l as f32 / 2.0, self.coin.1 as f32 + p as f32 / 2.0)
    }
    /// Distance entre les bords, à peu près.
    pub fn ecart(&self, autre: &Self) -> f32 {
        let (a, b) = (self.centre(), autre.centre());
        let rayon = |l: &Self| l.taille().0.min(l.taille().1) as f32 / 2.0;
        (a.0 - b.0).hypot(a.1 - b.1) - rayon(self) - rayon(autre)
    }

    /// Les coins de la grille d'une butte ronde n'existent pas.
    pub fn utile(&self, i: usize) -> bool {
        self.genre != Genre::Ronde || !matches!(i, 0 | 3 | 12 | 15)
    }

    pub fn voisins(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (cols, ligs) = self.grille();
        let (l, c) = ((i / cols) as i32, (i % cols) as i32);
        let ronde = self.genre == Genre::Ronde;
        [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .map(move |(a, b)| (l + a, c + b))
            .filter(move |(l, c)| (0..ligs as i32).contains(l) && (0..cols as i32).contains(c))
            .map(move |(l, c)| l as usize * cols + c as usize)
            .filter(move |i| !ronde || !matches!(i, 0 | 3 | 12 | 15))
    }

    /// Plante présente, ou prévue si la case est à semer.
    pub fn plante(&self, i: usize) -> Option<Plante> {
        match self.cases[i].projet {
            Some(Projet::Semer(p)) => Some(p),
            Some(Projet::Arracher) => None,
            _ => self.cases[i].pied.map(|p| p.plante),
        }
    }

    /// Bilan des voisines d'une case, projets compris.
    pub fn voisinage(&self, i: usize) -> i32 {
        let Some(p) = self.plante(i) else { return 0 };
        self.voisins(i).filter_map(|v| self.plante(v)).map(|v| p.entente(v)).sum()
    }

    /// Une plante plus haute juste au sud prend la lumière.
    pub fn ombre(&self, i: usize) -> bool {
        let Some(p) = self.plante(i) else { return false };
        let sud = i + self.grille().0;
        sud < self.cases.len() && self.plante(sud).is_some_and(|s| s.fiche().hauteur > p.fiche().hauteur)
    }

    pub fn vitesse(&self, i: usize, saison: Saison, biome: Biome) -> f32 {
        let Some(pied) = self.cases[i].pied else { return 0.0 };
        let eau = 0.1 + 0.9 * (self.eau / 45.0).min(1.0);
        let azote = 0.4 + 0.6 * (self.azote / 40.0).min(1.0);
        let ravageurs = 1.0 - 0.7 * ((self.ravageurs - 40.0) / 60.0).clamp(0.0, 1.0);
        let voisins = 1.0 + 0.12 * (self.voisinage(i).clamp(-3, 3)) as f32;
        let lumiere = match (self.ombre(i), pied.plante) {
            (true, Plante::Salade) if saison == Ete => 1.15,
            (true, _) => 0.65,
            (false, Plante::Salade) if saison == Ete => 0.8,
            _ => 1.0,
        };
        let rotation = if self.cases[i].precedent == Some(pied.plante) { 0.75 } else { 1.0 };
        let temps = biome.climat().croissance[saison as usize];
        let temps = match (self.genre, saison) {
            (Genre::Serre, _) if self.ouvert => temps,
            (Genre::Serre, Printemps | Automne) => temps * 1.25,
            (Genre::Serre, Ete) => temps * 0.7,
            (Genre::Serre, Hiver) => temps.max(0.6),
            // La terre surélevée se réchauffe la première.
            (Genre::Carre, Printemps) => temps * 1.12,
            _ => temps,
        };
        eau * azote * ravageurs * voisins * lumiere * rotation * temps
    }

    /// Ce que le jardinier remarque, sans chiffres.
    pub fn indices(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if !self.fini() {
            return vec!["En chantier"];
        }
        if self.genre == Genre::Grange {
            return vec![if self.eau < 15.0 { "Cuve presque vide" } else if self.eau > 80.0 { "Cuve pleine" } else { "Au sec" }];
        }
        if self.genre.culture() {
            match self.eau {
                e if e < 20.0 => v.push("Sol craquelé, feuilles molles"),
                e if e < 45.0 => v.push("Terre sèche en surface"),
                e if e > 90.0 => v.push("Terre gorgée d'eau"),
                _ => {}
            }
            match self.azote {
                a if a < 20.0 => v.push("Feuilles jaunes"),
                a if a < 40.0 => v.push("Vert un peu pâle"),
                _ => {}
            }
            match self.ravageurs {
                r if r > 65.0 => v.push("Feuilles dévorées"),
                r if r > 35.0 => v.push("Traces de limaces"),
                _ => {}
            }
        } else {
            if self.genre.eau() && self.eau < 40.0 {
                v.push(if self.eau < 15.0 { "Presque à sec" } else { "Le niveau baisse" });
            }
            if self.animaux.iter().any(|a| a.sante < 0.6) {
                v.push("Des bêtes dépérissent");
            }
            if !self.animaux.is_empty() && self.nourriture < 30.0 {
                v.push("Ils cherchent à manger");
            }
        }
        if v.is_empty() {
            v.push("Tout va bien");
        }
        v
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Travaux {
    pub recoltes: usize,
    pub graines: usize,
    pub semis: usize,
    pub arrachages: usize,
    pub peche: usize,
    pub oeufs: bool,
    pub arrosage: bool,
    pub compost: bool,
    pub ravageurs: bool,
    pub nourrir: bool,
    /// Minutes consacrées au chantier de l'ouvrage.
    pub chantier: f32,
}

impl Travaux {
    pub fn minutes(&self) -> f32 {
        let oui = |b: bool, m: f32| if b { m } else { 0.0 };
        (self.recoltes + self.graines) as f32 * 0.75
            + (self.semis + self.arrachages + self.peche) as f32
            + oui(self.oeufs, 2.0)
            + oui(self.arrosage, 6.0)
            + oui(self.compost, 6.0)
            + oui(self.ravageurs, 5.0)
            + oui(self.nourrir, 4.0)
            + self.chantier
    }
    pub fn texte(&self) -> String {
        let mut v = Vec::new();
        if self.chantier > 0.0 {
            v.push(format!("{:.0} min de chantier", self.chantier));
        }
        for (n, quoi) in [
            (self.recoltes, "à récolter"),
            (self.graines, "semences à prendre"),
            (self.semis, "à semer"),
            (self.arrachages, "à arracher"),
            (self.peche, "poissons à pêcher"),
        ] {
            if n > 0 {
                v.push(format!("{n} {quoi}"));
            }
        }
        for (oui, quoi) in [
            (self.oeufs, "œufs à ramasser"),
            (self.nourrir, "nourrir"),
            (self.arrosage, "apport d'eau"),
            (self.compost, "compost"),
            (self.ravageurs, "chasse aux limaces"),
        ] {
            if oui {
                v.push(quoi.into());
            }
        }
        if v.is_empty() { "rien à faire".into() } else { v.join(", ") }
    }
}

/// Ce que le joueur a déjà accompli, pour les leçons.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Faits {
    pub semis: u32,
    pub associations: u32,
    pub composts: u32,
    pub semences: u32,
    pub rotations: u32,
    pub arbres: u32,
    pub couverts: u32,
    pub fosses: u32,
    pub paillages: u32,
    pub recoltes: u32,
    pub oeufs: f32,
    pub poissons: u32,
    pub courges: u32,
    pub clotures: u32,
    pub sentiers: u32,
    /// Temps du lendemain bien deviné.
    pub flair: u32,
}

/// Compteurs remis à zéro chaque année, pour le score.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Annee {
    pub arrosages: f32,
    /// Jours cumulés de bacs plantés.
    pub bacs: f32,
    pub defis: u32,
}

#[derive(Resource, Serialize, Deserialize)]
pub struct Jeu {
    pub terrain: Terrain,
    /// Type, coin nord-ouest et quarts de tour de l'abri, choisis au début.
    pub abri: Option<(Abri, (usize, usize), u8)>,
    pub abri_reste: f32,
    pub porte: usize,
    pub niveau_abri: f32,
    #[serde(skip)]
    pub maison: Trajets,
    pub lieux: Vec<Lieu>,
    pub faune: Vec<Sauvage>,
    pub faits: Faits,
    /// Leçon en cours.
    pub lecon: usize,
    /// Parts de chantier fixées au départ de la tournée.
    parts: Option<Vec<(usize, f32)>>,
    pub jour: u32,
    /// Minutes de chantier déjà dépensées aujourd'hui.
    pub chantier: f32,
    pub tournee: Vec<usize>,
    pub hier: Vec<usize>,
    pub meteo: Meteo,
    pub demain: Meteo,
    /// Météo des jours écoulés de l'année.
    pub passe: Vec<Meteo>,
    pub semences: [u32; 8],
    pub compost: f32,
    pub frais: f32,
    pub cave: f32,
    /// Rations de l'année venant du jardin, et total nécessaire.
    pub mange: f32,
    pub besoin: f32,
    pub travail: f32,
    /// L'année vient de se terminer : bilan à lire.
    pub bilan: bool,
    pub journal: Vec<String>,
    /// Change à chaque remaniement du terrain, pour redessiner au bon moment.
    pub trace: u32,
    pub suivant: u32,
    pub hasard: Hasard,
    /// Bottes de paille.
    #[serde(default)]
    pub paille: f32,
    /// Ce que le ciel laisse croire pour demain. Il se trompe parfois.
    #[serde(default)]
    pub presage: Option<Meteo>,
    /// Temps deviné par le joueur pour demain.
    #[serde(default)]
    pub pari: Option<Meteo>,
    #[serde(default)]
    pub annee: Annee,
    #[serde(default)]
    pub defi: Option<EnCours>,
    /// Meilleur score annuel de la partie.
    #[serde(default)]
    pub record: f32,
    /// L'humeur du matin.
    #[serde(default)]
    pub mot: String,
}

impl Jeu {
    pub fn nouveau(graine: u64) -> Self {
        let mut hasard = Hasard::graine(graine);
        let terrain = Terrain::aleatoire(Biome::Tempere, &mut hasard);
        Self::sur(terrain, graine)
    }

    /// Une partie neuve sur un terrain préparé dans l'éditeur.
    pub fn sur(terrain: Terrain, graine: u64) -> Self {
        let mut hasard = Hasard::graine(graine.wrapping_add(99));
        let mut suivant = 0;
        Self {
            faune: peupler(&terrain, &mut suivant, &mut hasard),
            maison: Trajets::default(),
            demain: Meteo::tirer(&mut hasard, Printemps, terrain.biome),
            terrain,
            abri: None,
            abri_reste: 0.0,
            porte: 0,
            niveau_abri: 0.0,
            lieux: Vec::new(),
            faits: Faits::default(),
            lecon: 0,
            parts: None,
            jour: 0,
            chantier: 0.0,
            tournee: Vec::new(),
            hier: Vec::new(),
            meteo: Meteo::Doux,
            passe: Vec::new(),
            semences: [30; 8],
            compost: 3.0,
            frais: 0.0,
            cave: CAMP.1,
            mange: 0.0,
            besoin: 0.0,
            travail: 0.0,
            bilan: false,
            journal: Vec::new(),
            trace: 0,
            suivant,
            hasard,
            paille: 2.0,
            presage: None,
            pari: None,
            annee: Annee::default(),
            defi: None,
            record: 0.0,
            mot: String::new(),
        }
    }

    /// Remet d'aplomb une partie relue : les trajets ne sont pas sauvegardés.
    /// Une partie commencée sur un terrain plus petit garde tout, au milieu du nouveau.
    pub fn agrandir(&mut self, n: usize) {
        let m = (N - n) / 2;
        let case = |i: usize| (i / n + m) * N + i % n + m;
        self.terrain.agrandir(n, &mut Hasard::graine(self.suivant as u64 + 7));
        self.porte = case(self.porte);
        if let Some((_, coin, _)) = &mut self.abri {
            *coin = (coin.0 + m, coin.1 + m);
        }
        for b in &mut self.lieux {
            b.coin = (b.coin.0 + m, b.coin.1 + m);
            b.acces = case(b.acces);
        }
        self.faune.iter_mut().for_each(|s| s.gite = case(s.gite));
        self.trace += 1;
    }

    pub fn reprendre(&mut self) {
        self.arpenter();
        self.proposer_defi();
    }

    /// Semis possible dans cet ouvrage : la serre fermée brave l'hiver.
    pub fn semable_ici(&self, k: usize, p: Plante) -> bool {
        self.semable(p) || self.lieux[k].genre == Genre::Serre && self.saison() == Hiver && p.fiche().tient_sous_serre()
    }
    pub fn semable(&self, p: Plante) -> bool {
        let saison = self.saison();
        match self.terrain.biome {
            Biome::Tropical => true,
            // Sans gel, l'hiver se cultive comme l'automne.
            b if saison == Hiver && !b.climat().gel => p.fiche().semis.contains(&Automne),
            _ => p.fiche().semis.contains(&saison),
        }
    }
    /// Plan de l'abri une fois construit.
    fn chez_soi(&self) -> Option<PlanAbri> {
        self.abri.filter(|_| self.abri_reste <= 0.0).map(|a| a.0.plan())
    }
    pub fn cave_max(&self) -> f32 {
        self.chez_soi().map_or(CAMP.1, |p| p.cave) + if self.grange() { CAVE_GRANGE } else { 0.0 }
    }

    fn grange(&self) -> bool {
        self.lieux.iter().any(|b| b.genre == Genre::Grange && b.fini())
    }
    pub fn paille_max(&self) -> f32 {
        if self.grange() { PAILLE_GRANGE } else { PAILLE_DEHORS }
    }

    pub fn saison(&self) -> Saison {
        Saison::du_jour(self.jour)
    }
    pub fn journee(&self) -> f32 {
        if self.abri.is_none() { 0.0 } else { self.chez_soi().map_or(CAMP.0, |p| p.journee) }
    }
    pub fn autonomie(&self) -> f32 {
        if self.besoin > 0.0 { self.mange / self.besoin * 100.0 } else { 0.0 }
    }
    /// Jours écoulés dans l'année en cours (l'année entière au moment du bilan).
    pub fn jours_comptes(&self) -> f32 {
        self.besoin / BESOIN
    }

    // --- Chantiers -------------------------------------------------------

    /// Porte d'un abri posé là : au sud, puis est, nord, ouest en tournant. Rien si la place manque.
    pub fn porte_abri(&self, a: Abri, coin: (usize, usize), rot: u8) -> Option<usize> {
        let (l, p) = tourner(a.plan().taille, rot);
        let (x, y) = coin;
        let (px, py) = match rot % 4 {
            0 => (x + l / 2, y + p),
            1 => (x + l, y + p / 2),
            2 => (x + l / 2, y.checked_sub(1)?),
            _ => (x.checked_sub(1)?, y + p / 2),
        };
        let dedans = x + l <= N && y + p <= N && px < N && py < N;
        (dedans && self.terrain.cases[py * N + px].libre() && self.terrain.constructible(coin, (l, p)) && emprise(coin, (l, p)).all(|i| self.terrain.cases[i].libre()))
            .then_some(py * N + px)
    }

    pub fn poser_abri(&mut self, a: Abri, coin: (usize, usize), rot: u8) -> Result<(), &'static str> {
        if self.abri.is_some() {
            return Err("L'abri est déjà posé");
        }
        let porte = self.porte_abri(a, coin, rot).ok_or("Il faut une place dégagée et presque plate, porte comprise")?;
        let taille = tourner(a.plan().taille, rot);
        let avant = self.terrain.cases.clone();
        for i in emprise(coin, taille) {
            self.terrain.cases[i].sol = Sol::Abri;
        }
        self.terrain.cases[porte].sol = Sol::Herbe;
        // Une clairière fermée par les arbres condamnerait la partie.
        let sortie = self.terrain.trajets(porte);
        if sortie.etendue() < N * N / 3 {
            self.terrain.cases = avant;
            return Err("Cet endroit est enfermé");
        }
        self.porte = porte;
        self.niveau_abri = self.terrain.bornes(coin, taille).1;
        self.abri = Some((a, coin, rot));
        self.abri_reste = a.plan().prix;
        self.arpenter();
        Ok(())
    }

    /// Recalcule tous les temps de marche après un changement du terrain.
    fn arpenter(&mut self) {
        self.trace += 1;
        self.maison = self.terrain.trajets(self.porte);
        for b in &mut self.lieux {
            b.acces = pourtour(b.coin, b.taille())
                .filter_map(|i| self.maison.minutes(i).map(|m| (i, m)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(self.porte, |a| a.0);
            b.trajets = OnceLock::new();
        }
    }

    fn tout_accessible(&self) -> bool {
        self.lieux.iter().all(|b| pourtour(b.coin, b.taille()).any(|i| self.maison.minutes(i).is_some()))
    }

    /// Reste de la journée, chantiers et tournée prévue déduits.
    pub fn reste(&self) -> f32 {
        self.journee() - self.chantier - self.duree()
    }

    pub fn peut_batir(&self, g: Genre, coin: (usize, usize), rot: u8) -> Result<(), &'static str> {
        let (l, p) = tourner(g.plan().taille, rot);
        if self.abri.is_none() {
            return Err("D'abord l'abri");
        }
        if self.lieux.len() >= LIEUX_MAX {
            return Err("Vingt ouvrages au plus");
        }
        if g.unique() && self.lieux.iter().any(|b| b.genre == g) {
            return Err("Une seule suffit");
        }
        if coin.0 + l > N || coin.1 + p > N {
            return Err("Trop près du bord");
        }
        if emprise(coin, (l, p)).any(|i| i == self.porte || !self.terrain.cases[i].libre()) {
            return Err("Place occupée");
        }
        if !self.terrain.constructible(coin, (l, p)) {
            return Err("Pente trop forte : aplanis d'abord");
        }
        if !pourtour(coin, (l, p)).any(|i| self.maison.minutes(i).is_some()) {
            return Err("Inaccessible");
        }
        Ok(())
    }

    /// Richesse d'une emprise : la vie du sol alentour, l'herbe pauvre comptant pour zéro.
    pub fn richesse(&self, (x, y): (usize, usize), (l, p): (usize, usize)) -> f32 {
        let (mut somme, mut n) = (0.0, 0.0);
        for b in y.saturating_sub(2)..(y + p + 2).min(N) {
            for a in x.saturating_sub(2)..(x + l + 2).min(N) {
                somme += ((self.terrain.cases[b * N + a].vie - 0.3) / 0.5).clamp(0.0, 1.0);
                n += 1.0;
            }
        }
        somme / n
    }

    /// Ouvre un chantier : l'ouvrage naît au fil des visites.
    pub fn batir(&mut self, g: Genre, coin: (usize, usize), rot: u8) -> Result<(), &'static str> {
        self.peut_batir(g, coin, rot)?;
        let (plan, k) = (g.plan(), self.lieux.len());
        let taille = tourner(plan.taille, rot);
        let richesse = self.richesse(coin, taille).max(match g {
            Genre::Ronde => 0.45,
            Genre::Carre | Genre::Serre => 0.35,
            _ => 0.0,
        });
        let dessous = emprise(coin, taille).map(|i| self.terrain.cases[i]).collect();
        for i in emprise(coin, taille) {
            self.terrain.cases[i].sol = Sol::Lieu(k);
        }
        self.lieux.push(Lieu {
            genre: g,
            rot,
            reste: plan.prix,
            coin,
            niveau: self.terrain.bornes(coin, taille).1,
            cloture: false,
            ouvert: false,
            paillis: 0.0,
            dessous,
            cases: vec![Emplacement::default(); plan.grille.0 * plan.grille.1],
            eau: if g == Genre::Grange { 20.0 } else if g.eau() { 80.0 } else { 60.0 },
            azote: 45.0 + 45.0 * richesse,
            ravageurs: 0.0,
            richesse,
            animaux: Vec::new(),
            nourriture: 80.0,
            oeufs: 0.0,
            acces: self.porte,
            trajets: OnceLock::new(),
        });
        let avant = self.maison.etendue();
        self.arpenter();
        // Un ouvrage ne doit couper ni un accès, ni un morceau du terrain.
        if !self.tout_accessible() || self.maison.etendue() + taille.0 * taille.1 + 6 < avant {
            self.demonter(k);
            return Err("Cela couperait un passage");
        }
        self.tournee.push(k);
        Ok(())
    }

    /// Retire un ouvrage et rend le terrain à la nature.
    pub fn demonter(&mut self, k: usize) {
        let b = self.lieux.remove(k);
        let taille = b.taille();
        for (i, case) in emprise(b.coin, taille).zip(b.dessous) {
            let vie = self.terrain.cases[i].vie.max(case.vie);
            self.terrain.cases[i] = Case { vie, eau: self.terrain.cases[i].eau, ..case };
        }
        for case in &mut self.terrain.cases {
            if let Sol::Lieu(n) = &mut case.sol
                && *n > k
            {
                *n -= 1;
            }
        }
        for liste in [&mut self.tournee, &mut self.hier] {
            liste.retain(|n| *n != k);
            liste.iter_mut().filter(|n| **n > k).for_each(|n| *n -= 1);
        }
        self.arpenter();
    }

    /// Travaille le terrain en cours de partie, contre des minutes.
    pub fn gester(&mut self, g: Geste, i: usize) -> Result<(), &'static str> {
        let prix = g.prix(self.terrain.cases[i].sol);
        if self.reste() < prix {
            return Err("Pas assez de temps aujourd'hui");
        }
        if i == self.porte && matches!(g, Geste::Arbre | Geste::Rocher | Geste::Eau | Geste::Friche | Geste::Fosse) {
            return Err("C'est le pas de ta porte");
        }
        let (avant, etendue) = (self.terrain.clone(), self.maison.etendue());
        if !self.terrain.appliquer(g, i, if g.relief() { 1.0 } else { 0.0 }, &mut self.hasard, 0.0) {
            return Err("Rien à changer ici");
        }
        self.arpenter();
        if !self.tout_accessible() || self.maison.etendue() + 6 < etendue {
            self.terrain = avant;
            self.arpenter();
            return Err("Cela couperait un passage");
        }
        self.chantier += prix;
        self.faits.arbres += (g == Geste::Arbre) as u32;
        self.faits.couverts += (g == Geste::Herbe) as u32;
        self.faits.fosses += (g == Geste::Fosse) as u32;
        // Une friche fauchée donne de la paille.
        if avant.cases[i].sol == Sol::Friche && g == Geste::Herbe {
            self.paille = (self.paille + 0.5).min(self.paille_max());
        }
        if avant.cases[i].sol == Sol::Arbre && self.terrain.cases[i].sol != Sol::Arbre {
            self.compost += 0.5;
        }
        Ok(())
    }

    pub fn poser_sentier(&mut self, i: usize) -> bool {
        if self.abri.is_none() || !self.terrain.cases[i].libre() || self.reste() < PRIX_SENTIER {
            return false;
        }
        self.terrain.cases[i].sentier = Some(self.jour);
        self.faits.sentiers += 1;
        self.chantier += PRIX_SENTIER;
        self.arpenter();
        true
    }

    pub fn retirer_sentier(&mut self, i: usize) -> bool {
        if self.terrain.cases[i].sentier != Some(self.jour) {
            return false;
        }
        self.terrain.cases[i].sentier = None;
        self.faits.sentiers = self.faits.sentiers.saturating_sub(1);
        self.chantier -= PRIX_SENTIER;
        self.arpenter();
        true
    }

    pub fn cloturer(&mut self, k: usize) -> Result<(), &'static str> {
        if self.lieux[k].cloture {
            return Err("Déjà clôturé");
        }
        if self.reste() < PRIX_CLOTURE {
            return Err("Pas assez de temps aujourd'hui");
        }
        self.lieux[k].cloture = true;
        self.faits.clotures += 1;
        self.chantier += PRIX_CLOTURE;
        Ok(())
    }

    /// Couvre la terre d'un bac : elle garde l'eau et se nourrit en se décomposant.
    pub fn pailler(&mut self, k: usize) -> Result<(), &'static str> {
        if self.lieux[k].paillis > 0.5 {
            return Err("Le paillis est encore épais");
        }
        if self.paille < 1.0 {
            return Err("Plus de paille : fauche une friche ou récolte du maïs");
        }
        if self.reste() < PRIX_PAILLAGE {
            return Err("Pas assez de temps aujourd'hui");
        }
        self.lieux[k].paillis = 1.0;
        self.paille -= 1.0;
        self.faits.paillages += 1;
        self.chantier += PRIX_PAILLAGE;
        Ok(())
    }

    /// Ouvre ou ferme les aérations de la serre. Ne coûte rien.
    pub fn aerer(&mut self, k: usize) {
        self.lieux[k].ouvert = !self.lieux[k].ouvert;
    }

    /// Un groupe fondateur contre des rations de la cave.
    pub fn introduire(&mut self, k: usize, e: Espece) -> Result<(), &'static str> {
        let b = &mut self.lieux[k];
        if b.compte(e) >= e.place(b.genre) {
            return Err("Plus de place");
        }
        if self.cave < e.troc() {
            return Err("Pas assez de rations à la cave");
        }
        self.cave -= e.troc();
        let (n, age) = if e == Espece::Canard { (3, 14.0) } else { (8, 9.0) };
        b.accueillir(e, n, age, &mut self.suivant, &mut self.hasard);
        Ok(())
    }

    // --- Tournée ---------------------------------------------------------

    /// Semences encore libres, projets déduits.
    pub fn semences_libres(&self, p: Plante) -> u32 {
        let prevues = self.lieux.iter().flat_map(|b| &b.cases).filter(|c| c.projet == Some(Projet::Semer(p))).count() as u32;
        self.semences[p as usize].saturating_sub(prevues)
    }

    /// Prévoit une action sur une case. Rend `true` si quelque chose a changé.
    pub fn projeter(&mut self, k: usize, i: usize, projet: Option<Projet>) -> bool {
        if !self.lieux[k].utile(i) {
            return false;
        }
        let libres = if let Some(Projet::Semer(p)) = projet { if self.semable_ici(k, p) { self.semences_libres(p) } else { 0 } } else { 0 };
        let case = &mut self.lieux[k].cases[i];
        let avant = (case.projet, case.porte);
        match projet {
            Some(Projet::Semer(p)) => {
                if case.projet == projet || libres == 0 {
                    return false;
                }
                // La même plante déjà en place : seulement si elle est à remplacer.
                case.projet = if case.pied.is_some_and(|q| q.plante == p && q.progres() < 1.0) { None } else { projet };
                case.porte = false;
            }
            Some(Projet::Arracher) => {
                case.projet = case.pied.map(|_| Projet::Arracher);
                case.porte = false;
            }
            Some(Projet::Grainer) => case.porte = case.pied.is_some() && case.projet.is_none(),
            None => (case.projet, case.porte) = (None, false),
        }
        (case.projet, case.porte) != avant
    }

    pub fn basculer_etape(&mut self, k: usize) {
        if let Some(p) = self.tournee.iter().position(|v| *v == k) {
            self.tournee.remove(p);
        } else {
            self.tournee.push(k);
        }
    }

    pub fn travaux(&self, k: usize) -> Travaux {
        let b = &self.lieux[k];
        if !b.fini() {
            return Travaux { chantier: self.part(k), ..Default::default() };
        }
        if !b.genre.culture() {
            return Travaux {
                peche: b.a_pecher(),
                oeufs: b.oeufs >= 1.0,
                arrosage: b.genre.eau() && b.genre != Genre::Lac && b.eau < 45.0 && !self.meteo.mouille(),
                nourrir: b.nourriture < 60.0 && b.animaux.iter().any(|a| a.espece != Espece::Grenouille),
                ..Default::default()
            };
        }
        let mut t = Travaux {
            arrosage: b.eau < 60.0 && (b.genre == Genre::Serre || !self.meteo.mouille()) && b.cases.iter().any(|c| c.pied.is_some() || c.projet.is_some()),
            ravageurs: b.ravageurs > 25.0,
            ..Default::default()
        };
        for c in &b.cases {
            let stade = c.pied.map(|p| p.stade());
            let cueilli = stade == Some(Stade::Fruit) && !c.porte;
            t.recoltes += cueilli as usize;
            t.graines += (stade == Some(Stade::Semence)) as usize;
            let vide = c.pied.is_none_or(|p| stade == Some(Stade::Semence) || cueilli && p.plante.fiche().repousse.is_none());
            t.semis += matches!(c.projet, Some(Projet::Semer(_))) as usize;
            t.arrachages += (c.projet.is_some() && !vide) as usize;
        }
        // Le compost va aux premiers bacs de la tournée qui en ont besoin.
        let faim = |k: usize| self.lieux[k].fini() && self.lieux[k].genre.culture() && self.lieux[k].azote < 45.0;
        let avant = self.tournee.iter().take_while(|v| **v != k).filter(|v| faim(**v)).count();
        t.compost = faim(k) && self.compost >= avant as f32 + 1.0;
        t
    }

    /// Minutes qu'un chantier recevra : ce que la tournée laisse libre, dans l'ordre des étapes.
    fn part(&self, k: usize) -> f32 {
        if let Some(parts) = &self.parts {
            return parts.iter().find(|p| p.0 == k).map_or(0.0, |p| p.1);
        }
        let mut libre = self.journee() - self.chantier - self.marche();
        libre -= self.tournee.iter().filter(|n| self.lieux[**n].fini()).map(|n| self.travaux(*n).minutes()).sum::<f32>();
        for n in self.tournee.iter().filter(|n| !self.lieux[**n].fini()) {
            let p = self.lieux[*n].reste.min(libre.max(0.0));
            if *n == k {
                return p;
            }
            libre -= p;
        }
        self.lieux[k].reste.min(libre.max(0.0))
    }

    /// Étapes en cases de terrain : abri, ouvrages, abri.
    pub fn troncons(&self) -> Vec<Vec<usize>> {
        let mut v = Vec::new();
        let mut depuis = &self.maison;
        for k in &self.tournee {
            v.push(depuis.chemin(self.lieux[*k].acces));
            depuis = self.lieux[*k].trajets(&self.terrain);
        }
        if !self.tournee.is_empty() {
            v.push(depuis.chemin(self.porte));
        }
        v
    }

    pub fn marche(&self) -> f32 {
        let mut total = 0.0;
        let mut depuis = &self.maison;
        for k in &self.tournee {
            total += depuis.minutes(self.lieux[*k].acces).unwrap_or(0.0);
            depuis = self.lieux[*k].trajets(&self.terrain);
        }
        if self.tournee.is_empty() { 0.0 } else { total + depuis.minutes(self.porte).unwrap_or(0.0) }
    }

    pub fn duree(&self) -> f32 {
        self.marche() + self.tournee.iter().map(|k| self.travaux(*k).minutes()).sum::<f32>()
    }

    /// Fait tout le travail d'une étape.
    pub fn visiter(&mut self, k: usize) {
        let t = self.travaux(k);
        let (mut frais, mut cave) = (0.0, 0.0);
        // Les fleurs de courge ont besoin de visites : des abeilles proches font de plus gros fruits.
        let abeilles = pres(&self.faune, &self.lieux[k], Espece::Abeille, 10.0).min(3) as f32;
        let mut paille = 0.0;
        let b = &mut self.lieux[k];
        if !b.fini() {
            b.reste -= t.chantier;
            if b.reste < 0.5 {
                b.reste = 0.0;
                match b.genre {
                    Genre::Poulailler => b.accueillir(Espece::Poule, 4, 14.0, &mut self.suivant, &mut self.hasard),
                    Genre::Bassin => b.accueillir(Espece::Poisson, 12, 8.0, &mut self.suivant, &mut self.hasard),
                    _ => {}
                }
                self.journal.push(format!("{} {} : chantier terminé.", b.genre.plan().nom, k + 1));
            }
            return;
        }
        // Associations et rotations réussies, pour le carnet.
        for i in 0..b.cases.len() {
            if let (Some(Projet::Semer(p)), avant) = (b.cases[i].projet, b.cases[i].precedent) {
                self.faits.semis += 1;
                self.faits.associations += (b.voisinage(i) > 0) as u32;
                self.faits.rotations += avant.is_some_and(|a| a.fiche().famille != p.fiche().famille) as u32;
            }
        }
        for c in &mut b.cases {
            if let Some(p) = c.pied.as_mut() {
                let f = p.plante.fiche();
                match p.stade() {
                    Stade::Fruit if !c.porte => {
                        let pollen = if p.plante == Plante::Courge { 1.0 + 0.05 * abeilles } else { 1.0 };
                        *(if f.garde { &mut cave } else { &mut frais }) += f.rations * pollen;
                        paille += if p.plante == Plante::Mais { 0.2 } else { 0.0 };
                        self.faits.recoltes += 1;
                        self.faits.courges += (p.plante == Plante::Courge) as u32;
                        match f.repousse {
                            Some(r) => (p.age, p.attente) = (f.croissance - r, 0),
                            None => (c.precedent, c.pied) = (Some(p.plante), None),
                        }
                    }
                    Stade::Semence => {
                        self.semences[p.plante as usize] += SEMENCES;
                        (c.precedent, c.pied, c.porte) = (Some(p.plante), None, false);
                    }
                    _ => {}
                }
            }
            if let Some(projet) = c.projet.take() {
                if let Some(p) = c.pied.take() {
                    c.precedent = Some(p.plante);
                }
                if let Projet::Semer(plante) = projet
                    && self.semences[plante as usize] > 0
                {
                    self.semences[plante as usize] -= 1;
                    c.pied = Some(Pied::seme(plante));
                }
            }
        }
        if t.arrosage {
            self.annee.arrosages += b.genre.culture() as u8 as f32;
            b.eau = 95.0;
        }
        if t.ravageurs {
            b.ravageurs = 0.0;
        }
        if t.compost {
            b.azote = (b.azote + 40.0).min(100.0);
            self.compost -= 1.0;
            self.faits.composts += 1;
        }
        if t.nourrir {
            b.nourriture = 100.0;
        }
        if t.oeufs {
            self.faits.oeufs += b.oeufs;
            frais += std::mem::take(&mut b.oeufs);
        }
        if t.peche > 0 {
            let n = b.pecher();
            self.faits.poissons += n as u32;
            frais += n as f32 * RATIONS_POISSON;
        }
        let nom = b.genre.plan().nom;
        self.paille = (self.paille + paille).min(self.paille_max());
        self.frais += frais;
        self.cave = (self.cave + cave).min(self.cave_max());
        self.compost += (frais + cave) * 0.03 + t.arrachages as f32 * 0.05;
        if frais + cave > 0.0 {
            self.journal.push(format!("{nom} {} : {:.1} rations.", k + 1, frais + cave));
        }
        if t.graines > 0 {
            self.faits.semences += t.graines as u32 * SEMENCES;
            self.journal.push(format!("{nom} {} : {} semences gardées.", k + 1, t.graines as u32 * SEMENCES));
        }
    }

    // --- Prévisions et passage du jour ------------------------------------

    /// Événements attendus : jour, nombre, nature. Au rythme de croissance d'aujourd'hui.
    pub fn previsions(&self) -> Vec<(u32, String, bool)> {
        let mut v = Vec::new();
        for (k, b) in self.lieux.iter().enumerate() {
            let nom = format!("{} {}", b.genre.plan().nom, k + 1);
            let mut jours: Vec<(u32, Plante, usize)> = Vec::new();
            for (i, c) in b.cases.iter().enumerate() {
                let Some(p) = c.pied.filter(|p| p.progres() < 1.0) else { continue };
                let vitesse = b.vitesse(i, self.saison(), self.terrain.biome);
                if vitesse < 0.05 {
                    continue;
                }
                let jour = self.jour + ((p.plante.fiche().croissance - p.age) / vitesse).ceil() as u32;
                match jours.iter_mut().find(|j| j.0 == jour && j.1 == p.plante) {
                    Some(j) => j.2 += 1,
                    None => jours.push((jour, p.plante, 1)),
                }
            }
            v.extend(jours.into_iter().map(|(j, p, n)| (j, format!("{nom} : {n} {} à récolter", p.fiche().nom.to_lowercase()), false)));
            let mut nids: Vec<(u32, Espece, usize)> = Vec::new();
            for a in b.animaux.iter().filter(|a| a.stade() == Age::Oeuf) {
                let jour = self.jour + (a.espece.moeurs().incubation - a.age).ceil() as u32;
                match nids.iter_mut().find(|j| j.0 == jour && j.1 == a.espece) {
                    Some(j) => j.2 += 1,
                    None => nids.push((jour, a.espece, 1)),
                }
            }
            v.extend(nids.into_iter().map(|(j, e, n)| (j, format!("{nom} : {n} {}", e.moeurs().petit[(n > 1) as usize]), true)));
        }
        v
    }

    /// À appeler au matin de la tournée, avant la première visite.
    pub fn partir(&mut self) {
        self.parts = Some(self.tournee.iter().filter(|k| !self.lieux[**k].fini()).map(|k| (*k, self.part(*k))).collect());
        self.journal.clear();
        // Le temps libre avance l'abri, tant qu'il n'est pas fini.
        let libre = self.reste().max(0.0).min(self.abri_reste);
        self.travail += self.chantier + self.duree() + libre;
        if libre > 0.0 {
            self.abri_reste -= libre;
            if self.abri_reste < 0.5 {
                self.abri_reste = 0.0;
                self.journal.push("Ton abri est terminé.".into());
            }
        }
    }

    pub fn finir_jour(&mut self) {
        let saison = self.saison();
        // Repas : le frais d'abord, puis la cave.
        let frais = self.frais.min(BESOIN);
        let cave = self.cave.min(BESOIN - frais);
        self.frais -= frais;
        self.cave -= cave;
        self.mange += frais + cave;
        self.besoin += BESOIN;
        self.compost += 0.12 + self.frais * 0.02;
        self.frais *= self.chez_soi().map_or(CAMP.2, |p| p.fraicheur);
        let (biome, climat) = (self.terrain.biome, self.terrain.biome.climat());

        // Ce que chaque ouvrage reçoit de ses voisins : prédateurs, fraîcheur, engrais.
        let aides: Vec<(f32, f32, f32)> = self
            .lieux
            .iter()
            .map(|b| {
                let (mut chasse, mut fraicheur, mut engrais): (f32, f32, f32) = (0.0, 1.0, 0.0);
                for v in self.lieux.iter().filter(|v| v.fini()) {
                    let d = b.ecart(v);
                    if d < 7.0 {
                        chasse += v.grands(Espece::Grenouille) as f32 * 0.05 + v.grands(Espece::Canard) as f32 * 0.12 + v.grands(Espece::Poule) as f32 * 0.04;
                    }
                    if d < 4.0 && v.genre.eau() && v.eau > 20.0 {
                        fraicheur = 0.75;
                    }
                    if d < 4.0 {
                        engrais += v.grands(Espece::Poule) as f32 * 0.2 + if v.genre == Genre::Bassin { v.compte(Espece::Poisson) as f32 * 0.06 } else { 0.0 };
                    }
                }
                let c = b.centre();
                // Une flaque ne suffit pas : il faut au moins quatre cases d'eau.
                let eau = (0..N * N).filter(|i| self.terrain.cases[*i].sol == Sol::Eau && ((i % N) as f32 + 0.5 - c.0).hypot((i / N) as f32 + 0.5 - c.1) < 5.0).count();
                if eau >= 4 {
                    fraicheur = 0.75;
                    chasse += 0.1;
                }
                chasse += oiseaux_pres(&self.faune, b, 8.0) as f32 * 0.05;
                // L'hiver, le hérisson dort.
                if saison != Hiver {
                    chasse += pres(&self.faune, b, Espece::Herisson, 9.0) as f32 * 0.08;
                }
                // Le sol humide alentour, pluie infiltrée ou fossé, soulage le bac.
                fraicheur *= 1.05 - 0.25 * self.humidite(b.coin, b.taille());
                (chasse.min(0.85), fraicheur, engrais.min(2.0))
            })
            .collect();

        let richesses: Vec<f32> = self.lieux.iter().map(|b| self.richesse(b.coin, b.taille())).collect();
        let gouttes = self.goutte_a_goutte();
        for (k, b) in self.lieux.iter_mut().enumerate().filter(|(_, b)| b.fini()) {
            if b.genre == Genre::Grange {
                b.eau = (b.eau + [0.0, 40.0, 0.0, 0.0, 0.0, 70.0][self.meteo as usize]).min(100.0);
                continue;
            }
            // La terre du bac suit, lentement, la vie du sol qui l'entoure.
            b.richesse += (richesses[k] - b.richesse).max(0.0) * 0.05;
            let (chasse, fraicheur, engrais) = aides[k];
            let canicule = self.meteo == Meteo::Canicule;
            let nom = b.genre.plan().nom;
            if !b.genre.culture() {
                let perte = [2.0, 5.0, 1.0, 0.0][saison as usize] + if canicule { 6.0 } else { 0.0 };
                b.eau -= perte * if b.genre == Genre::Lac { 0.4 } else { 1.0 };
                b.eau = (b.eau + if self.meteo.mouille() { 22.0 } else { 0.0 }).clamp(0.0, 100.0);
                for n in b.vivre(saison, &mut self.suivant, &mut self.hasard) {
                    self.journal.push(format!("{nom} {} : {n}", k + 1));
                }
                continue;
            }
            // Une serre fermée en pleine canicule cuit ses plantes.
            let serre = b.genre == Genre::Serre;
            let four = serre && canicule && !b.ouvert;
            let ciel = if four { 0.25 } else if self.meteo == Meteo::Couvert { 0.93 } else { 1.0 };
            let vitesses: Vec<f32> = (0..b.cases.len()).map(|i| b.vitesse(i, saison, biome) * ciel).collect();
            if four {
                self.journal.push("Serre fermée en pleine canicule : tes salades font sauna. Ouvre-la !".into());
            }
            let compte = |p| b.cases.iter().filter(|c| c.pied.is_some_and(|q| q.plante == p)).count();
            let (basilics, courges) = (compte(Plante::Basilic).min(3) as f32, compte(Plante::Courge));
            let (mut morts, mut montes, mut ressemes) = (0, 0, 0);
            for (c, v) in b.cases.iter_mut().zip(vitesses) {
                let Some(p) = &mut c.pied else { continue };
                let avant = p.stade();
                if avant < Stade::Fruit {
                    b.azote -= p.plante.fiche().azote;
                }
                if p.vieillir(v) {
                    montes += (avant == Stade::Fruit && p.stade() == Stade::Semence && !c.porte) as usize;
                    continue;
                }
                // Mort sur pied : la plante rend son humus, et parfois se ressème.
                let plante = p.plante;
                b.azote += 2.0;
                c.precedent = Some(plante);
                c.porte = false;
                let reprise = (biome == Biome::Tropical || plante.fiche().semis.contains(&saison)) && self.hasard.f() < 0.35;
                c.pied = reprise.then(|| Pied::seme(plante));
                morts += 1;
                ressemes += reprise as usize;
            }
            if montes > 0 {
                self.journal.push(format!("{nom} {} : {montes} plants montent en graine.", k + 1));
            }
            if morts > 0 {
                let suite = if ressemes > 0 { format!(", {ressemes} se ressèment") } else { String::new() };
                self.journal.push(format!("{nom} {} : {morts} plants morts sur pied{suite}.", k + 1));
            }
            let soif = [14.0, 24.0, 10.0, 4.0][saison as usize] + if canicule { 14.0 } else { 0.0 };
            // L'eau descend : les hauteurs sèchent, les creux restent frais.
            let exposition = 0.8 + 0.12 * b.niveau.min(4.0);
            let ouvrage = match b.genre {
                Genre::Ronde | Genre::Butte if biome != Biome::Mediterranee => 0.75,
                Genre::Carre => 1.25,
                Genre::Planche => 0.9,
                Genre::Serre if saison == Ete => 1.3,
                _ => 1.0,
            };
            let couvert = (1.0 - 0.4 * b.paillis) * if courges >= 3 { 0.65 } else { 1.0 } * if self.meteo == Meteo::Couvert { 0.75 } else { 1.0 };
            // Même bien soigné, un bac boit : la sécheresse reste une menace.
            b.eau -= soif * climat.soif * (exposition * fraicheur * ouvrage * couvert).max(0.3);
            b.eau += gouttes[k];
            if b.paillis > 0.0 {
                b.azote += 0.6 * b.paillis;
                b.paillis = (b.paillis - 0.04).max(0.0);
            }
            if self.meteo.mouille() && !serre {
                // L'averse d'orage ruisselle plus qu'elle ne pénètre.
                b.eau += if self.meteo == Meteo::Orage { 35.0 } else { 55.0 };
                // Les grosses pluies tropicales lessivent la terre.
                b.azote -= if biome == Biome::Tropical { 3.0 } else { 0.0 };
            }
            b.eau = b.eau.clamp(0.0, 100.0);
            b.azote = (b.azote + 4.0 * b.richesse + engrais).clamp(0.0, 100.0);
            let vivant = b.cases.iter().any(|c| c.pied.is_some());
            self.annee.bacs += vivant as u8 as f32;
            let abord = match b.genre {
                Genre::Carre => 0.75,
                Genre::Planche => 1.15,
                Genre::Serre => 0.8,
                _ => 1.0,
            };
            let hiver = if saison == Hiver && climat.gel { 0.25 } else { 1.0 };
            let hausse = (4.0 + b.eau / 18.0) * (0.6 + 0.8 * self.hasard.f()) * hiver * if biome == Biome::Tropical { 1.4 } else { 1.0 } * (1.0 - 0.22 * basilics) * (1.0 - chasse) * abord;
            b.ravageurs = if vivant { (b.ravageurs + hausse).min(100.0) } else { b.ravageurs * 0.7 };
        }

        if self.meteo == Meteo::Orage {
            self.greler();
        }
        self.vivre_faune();
        self.renarder();

        let [pluie, soif] = match self.meteo {
            Meteo::Pluie => [0.5, 0.4],
            Meteo::Orage => [0.9, 0.7],
            Meteo::Canicule => [0.0, 1.6],
            Meteo::Gel => [0.05, 0.2],
            Meteo::Couvert => [0.0, 0.6],
            Meteo::Doux => [0.0, 0.9],
        };
        self.terrain.ruisseler(pluie, soif * climat.soif);
        self.terrain.respirer(self.meteo == Meteo::Canicule);
        // Végétation sauvage, sans jamais fermer un accès.
        let change = self.terrain.pousser(&mut self.hasard);
        if !change.is_empty() {
            let avant = self.maison.etendue();
            self.arpenter();
            if !self.tout_accessible() || self.maison.etendue() + change.len() + 20 < avant {
                for (i, case) in change {
                    self.terrain.cases[i] = case;
                }
                self.arpenter();
            }
        }

        self.passe.push(self.meteo);
        self.jour += 1;
        self.chantier = 0.0;
        self.hier = std::mem::take(&mut self.tournee);
        self.juger_pari();
        self.meteo = self.demain;
        self.parts = None;
        // Les chantiers ouverts sont d'office au programme du lendemain.
        self.tournee = (0..self.lieux.len()).filter(|k| !self.lieux[*k].fini()).collect();
        self.demain = Meteo::tirer(&mut self.hasard, Saison::du_jour(self.jour + 1), biome);
        self.presager();
        self.suivre_defi();
        if self.jour.is_multiple_of(JOURS_SAISON) {
            self.changer_saison();
            self.defi = None;
        }
        self.proposer_defi();
        self.bilan = self.jour.is_multiple_of(ANNEE);
        if self.bilan {
            self.record = self.record.max(self.score());
        }
        self.mot = self.humeur();
        self.apprendre();
    }

    /// Humidité moyenne du sol autour d'une emprise, de 0 à 1.
    pub fn humidite(&self, (x, y): (usize, usize), (l, p): (usize, usize)) -> f32 {
        let (mut somme, mut n) = (0.0, 0.0);
        for b in y.saturating_sub(2)..(y + p + 2).min(N) {
            for a in x.saturating_sub(2)..(x + l + 2).min(N) {
                let c = &self.terrain.cases[b * N + a];
                if !matches!(c.sol, Sol::Lieu(_) | Sol::Abri) {
                    somme += c.eau.min(1.0);
                    n += 1.0;
                }
            }
        }
        if n > 0.0 { somme / n } else { 0.5 }
    }

    /// La cuve de la grange arrose les bacs assoiffés du voisinage. Rend l'eau reçue par ouvrage.
    fn goutte_a_goutte(&mut self) -> Vec<f32> {
        let mut recu = vec![0.0; self.lieux.len()];
        let Some(g) = self.lieux.iter().position(|b| b.genre == Genre::Grange && b.fini()) else { return recu };
        let mut cuve = self.lieux[g].eau;
        for (k, r) in recu.iter_mut().enumerate() {
            let b = &self.lieux[k];
            if b.fini() && b.genre.culture() && b.eau < 60.0 && cuve >= 12.0 && b.ecart(&self.lieux[g]) < 6.0 && b.cases.iter().any(|c| c.pied.is_some()) {
                cuve -= 12.0;
                *r = 25.0;
            }
        }
        self.lieux[g].eau = cuve;
        recu
    }

    /// La grêle d'orage hache quelques plants, sauf sous la serre.
    fn greler(&mut self) {
        let mut n = 0;
        for c in self.lieux.iter_mut().filter(|b| b.genre.culture() && b.genre != Genre::Serre).flat_map(|b| &mut b.cases) {
            if c.pied.is_some() && self.hasard.f() < 0.03 {
                (c.precedent, c.pied, c.porte) = (c.pied.map(|p| p.plante), None, false);
                n += 1;
            }
        }
        if n > 0 {
            self.journal.push(format!("La grêle a haché {n} plants. Le ciel n'aime pas les crudités."));
        }
    }

    /// Referme le bilan et ouvre l'année suivante.
    pub fn nouvelle_annee(&mut self) {
        self.bilan = false;
        self.passe.clear();
        self.annee = Annee::default();
        (self.mange, self.besoin, self.travail) = (0.0, 0.0, 0.0);
    }

    fn changer_saison(&mut self) {
        let saison = self.saison();
        self.journal.push(format!("{} : les semis possibles changent.", saison.nom()));
        let semables: Vec<Plante> = Plante::TOUTES.into_iter().filter(|p| self.semable(*p)).collect();
        let gel = self.terrain.biome.climat().gel;
        let mut gelees = 0;
        for (serre, c) in self.lieux.iter_mut().flat_map(|b| {
            let serre = b.genre == Genre::Serre;
            b.cases.iter_mut().map(move |c| (serre, c))
        }) {
            let abritee = |p: Plante| serre && p.fiche().tient_sous_serre();
            if let Some(Projet::Semer(p)) = c.projet
                && !semables.contains(&p)
                && !(saison == Hiver && abritee(p))
            {
                c.projet = None;
            }
            if gel && saison == Hiver && c.pied.is_some_and(|p| !p.plante.fiche().rustique && !abritee(p.plante)) {
                c.precedent = c.pied.take().map(|p| p.plante);
                (c.porte, c.projet) = (false, None);
                gelees += 1;
            }
        }
        if gelees > 0 {
            self.journal.push(format!("Le gel a détruit {gelees} plants. Seul le poireau y résiste dehors."));
        }
    }
}

/// Cases de terrain sous un ouvrage.
pub fn emprise((x, y): (usize, usize), (l, p): (usize, usize)) -> impl Iterator<Item = usize> {
    (0..l * p).map(move |k| (y + k / l) * N + x + k % l)
}

/// Cases touchant un ouvrage par un côté.
fn pourtour((x, y): (usize, usize), (l, p): (usize, usize)) -> impl Iterator<Item = usize> {
    let (x, y, l, p) = (x as i32, y as i32, l as i32, p as i32);
    (0..l)
        .flat_map(move |a| [(x + a, y - 1), (x + a, y + p)])
        .chain((0..p).flat_map(move |b| [(x - 1, y + b), (x + l, y + b)]))
        .filter(|(x, y)| (0..N as i32).contains(x) && (0..N as i32).contains(y))
        .map(|(x, y)| y as usize * N + x as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::robot;

    /// Partie installée : maison et deux bacs au plus près.
    fn partie(graine: u64) -> Jeu {
        let mut j = Jeu::nouveau(graine);
        robot::installer(&mut j, Abri::Maison);
        j
    }
    /// Ouvrage terminé sans attendre, avec ses premiers habitants.
    fn bati(j: &mut Jeu, g: Genre) -> usize {
        robot::batir_pres(j, g);
        let k = j.lieux.len() - 1;
        j.lieux[k].reste = 0.1;
        j.visiter(k);
        assert!(j.lieux[k].fini());
        k
    }
    fn vivre(j: &mut Jeu, jours: u32) {
        (0..jours).for_each(|_| j.finir_jour());
    }

    #[test]
    fn rien_avant_l_abri() {
        let mut j = Jeu::nouveau(1);
        assert!(j.batir(Genre::Carre, (5, 5), 0).is_err() && !j.poser_sentier(5 * N + 5));
        robot::installer(&mut j, Abri::Conteneur);
        assert_eq!(j.lieux.len(), 2);
        assert!(j.poser_abri(Abri::Cabane, (2, 2), 0).is_err());
    }

    #[test]
    fn un_sentier_rapproche() {
        let mut j = partie(1);
        let i = (0..N * N).filter(|i| j.terrain.cases[*i].libre() && j.maison.minutes(*i).is_some_and(|m| m > 9.0)).min().unwrap();
        let avant = j.maison.minutes(i).unwrap();
        for c in j.maison.chemin(i) {
            j.terrain.cases[c].sentier = Some(0);
        }
        j.arpenter();
        assert!(j.maison.minutes(i).unwrap() < avant * 0.8);
    }

    #[test]
    fn un_chantier_prend_plusieurs_jours() {
        let mut j = partie(1);
        robot::batir_pres(&mut j, Genre::Lac);
        let mut jours = 0;
        while !j.lieux[2].fini() {
            assert_eq!(j.tournee, [2], "le chantier est au programme");
            assert!(j.travaux(2).chantier > 0.0 && j.reste() >= -0.01);
            j.partir();
            j.visiter(2);
            j.finir_jour();
            jours += 1;
            assert!(jours < 9);
        }
        assert!(jours >= 3, "{jours}");
    }

    #[test]
    fn demonter_rend_le_sol_et_renumerote() {
        let mut j = partie(1);
        let sols = |j: &Jeu| j.terrain.cases.iter().map(|c| c.sol).collect::<Vec<_>>();
        let avant = sols(&j);
        robot::batir_pres(&mut j, Genre::Mare);
        robot::batir_pres(&mut j, Genre::Carre);
        j.tournee = vec![3, 2, 0];
        j.demonter(2);
        assert_eq!(j.tournee, [2, 0]);
        let b = &j.lieux[2];
        assert_eq!(j.terrain.cases[b.coin.1 * N + b.coin.0].sol, Sol::Lieu(2));
        j.demonter(2);
        assert!(sols(&j) == avant);
    }

    #[test]
    fn tourner_change_l_emprise_et_la_porte() {
        let j = Jeu::sur(Terrain::nu(Biome::Tempere), 1);
        let portes: Vec<_> = (0..4).map(|r| j.porte_abri(Abri::Conteneur, (10, 10), r).unwrap()).map(|p| (p % N, p / N)).collect();
        assert_eq!(portes, [(12, 12), (12, 12), (12, 9), (9, 12)]);
        assert_eq!(j.porte_abri(Abri::Maison, (0, 5), 3), None, "porte hors du terrain");
        let mut j = partie(1);
        let i = (0..N * N).find(|i| j.peut_batir(Genre::Serre, (i % N, i / N), 1).is_ok()).unwrap();
        j.batir(Genre::Serre, (i % N, i / N), 1).unwrap();
        assert_eq!((j.lieux[2].taille(), j.lieux[2].grille()), ((2, 4), (2, 6)));
    }

    #[test]
    fn la_vie_revient_sur_une_terre_nue() {
        let mut j = Jeu::sur(Terrain::nu(Biome::Tempere), 7);
        assert!(j.faune.is_empty());
        j.poser_abri(Abri::Cabane, (20, 20), 0).unwrap();
        for (x, y) in [(10, 10), (12, 11), (30, 12), (31, 30), (12, 30), (14, 33), (33, 20), (8, 21)] {
            j.terrain.appliquer(Geste::Arbre, y * N + x, 0.0, &mut Hasard::graine(1), 0.0);
            j.terrain.appliquer(Geste::Friche, y * N + x + 2, 2.0, &mut Hasard::graine(1), 0.0);
        }
        let avant = j.terrain.vie_moyenne();
        vivre(&mut j, ANNEE);
        println!("vie : {avant:.2} puis {:.2}, {} bêtes", j.terrain.vie_moyenne(), j.faune.len());
        assert!(j.terrain.vie_moyenne() > avant * 1.4 && j.faune.len() >= 2);
    }

    #[test]
    fn la_partie_survit_a_la_sauvegarde() {
        let mut j = partie(3);
        for _ in 0..15 {
            robot::jouer_un_jour(&mut j, 3);
        }
        let mut relue: Jeu = serde_json::from_str(&serde_json::to_string(&j).unwrap()).unwrap();
        relue.reprendre();
        for _ in 0..6 {
            robot::jouer_un_jour(&mut j, 3);
            robot::jouer_un_jour(&mut relue, 3);
        }
        assert_eq!((j.cave, j.jour, j.mange), (relue.cave, relue.jour, relue.mange));
    }

    #[test]
    fn chaque_biome_se_joue() {
        for b in Biome::TOUS {
            let mut j = Jeu::sur(Terrain::aleatoire(b, &mut Hasard::graine(5)), 5);
            robot::installer(&mut j, Abri::Maison);
            while !j.bilan {
                robot::jouer_un_jour(&mut j, 3);
            }
            println!("{} : {:.0} %, leçon {}", b.climat().nom, j.autonomie(), j.lecon);
            assert!(j.autonomie() > 35.0, "{b:?} {}", j.autonomie());
        }
    }

    #[test]
    fn la_tournee_est_un_circuit_continu() {
        let mut j = partie(3);
        bati(&mut j, Genre::Lac);
        j.tournee = vec![2, 0];
        let t = j.troncons();
        assert_eq!((t[0][0], *t[2].last().unwrap()), (j.porte, j.porte));
        assert!(t.windows(2).all(|p| p[0].last() == p[1].first()));
        assert!(j.duree() >= j.marche() && j.marche() > 0.0);
    }

    #[test]
    fn une_salade_vit_tout_son_cycle() {
        let mut p = Pied::seme(Plante::Salade);
        let mut stades = vec![p.stade()];
        while p.vieillir(0.5) {
            if *stades.last().unwrap() != p.stade() {
                stades.push(p.stade());
            }
        }
        assert_eq!(stades, Stade::TOUS);
    }

    #[test]
    fn les_semences_se_consomment_et_se_refont() {
        let mut j = partie(1);
        j.lecon = usize::MAX; // pas de semences offertes pendant le test
        let s = Plante::Salade as usize;
        assert!(j.projeter(0, 0, Some(Projet::Semer(Plante::Salade))));
        j.visiter(0);
        assert_eq!(j.semences[s], 29);
        assert!(j.projeter(0, 0, Some(Projet::Grainer)));
        j.lieux[0].cases[0].pied = Some(Pied { plante: Plante::Salade, age: 5.0, attente: 0, vecu: 5.0 });
        assert_eq!(j.travaux(0).recoltes, 0, "un porte-graine ne se cueille pas");
        vivre(&mut j, 3);
        j.visiter(0);
        assert_eq!(j.semences[s], 29 + SEMENCES);
        j.semences[s] = 1;
        assert!(j.projeter(0, 1, Some(Projet::Semer(Plante::Salade))));
        assert!(!j.projeter(0, 2, Some(Projet::Semer(Plante::Salade))), "plus de semences");
    }

    #[test]
    fn les_trois_soeurs_poussent_plus_vite() {
        let mut j = partie(1);
        let pied = |p| Some(Pied::seme(p));
        j.lieux[0].cases[12].pied = pied(Plante::Mais);
        let seul = j.lieux[0].vitesse(12, Printemps, Biome::Tempere);
        j.lieux[0].cases[13].pied = pied(Plante::Haricot);
        j.lieux[0].cases[8].pied = pied(Plante::Courge);
        assert!(j.lieux[0].vitesse(12, Printemps, Biome::Tempere) > seul);
        assert!(j.lieux[0].ombre(8), "le maïs au sud fait de l'ombre");
    }

    #[test]
    fn les_poules_naissent_vieillissent_et_meurent() {
        let mut j = partie(2);
        let k = bati(&mut j, Genre::Poulailler);
        let fondatrices: Vec<u32> = j.lieux[k].animaux.iter().map(|a| a.id).collect();
        let (mut petits, mut vieux) = (false, false);
        for _ in 0..ANNEE * 5 {
            j.lieux[k].nourriture = 100.0;
            j.finir_jour();
            petits |= j.lieux[k].animaux.iter().any(|a| a.stade() == Age::Jeune);
            vieux |= j.lieux[k].animaux.iter().any(|a| a.stade() == Age::Vieux);
            assert!(j.lieux[k].animaux.len() <= Espece::Poule.place(Genre::Poulailler));
        }
        assert!(petits && vieux);
        assert!(j.lieux[k].animaux.iter().all(|a| !fondatrices.contains(&a.id)), "aucune n'est éternelle");
    }

    #[test]
    fn sans_nourriture_l_elevage_meurt() {
        let mut j = partie(2);
        bati(&mut j, Genre::Bassin);
        assert_eq!(j.lieux[2].animaux.len(), 12);
        vivre(&mut j, 25);
        assert_eq!(j.lieux[2].animaux.len(), 0);
    }

    #[test]
    fn la_mare_attire_les_grenouilles_contre_les_limaces() {
        // Leur arrivée tient au hasard : on juge sur plusieurs parties.
        let mares = (1..=8).filter(|g| {
            let mut j = partie(*g);
            bati(&mut j, Genre::Mare);
            vivre(&mut j, 11);
            j.lieux[2].grands(Espece::Grenouille) > 0
        });
        assert!(mares.count() >= 6);
        let mut j = partie(4);
        bati(&mut j, Genre::Mare);
        j.cave = 50.0;
        // La pêche laisse toujours de quoi se reproduire.
        j.introduire(2, Espece::Poisson).unwrap();
        j.lieux[2].animaux.iter_mut().for_each(|a| a.age = 20.0);
        j.lieux[2].pecher();
        assert_eq!(j.lieux[2].grands(Espece::Poisson), NOYAU);
    }

    #[test]
    fn monter_coute_plus_que_descendre() {
        let j = Jeu::nouveau(1);
        let par_hauteur = |a: &usize, b: &usize| j.terrain.hauteur(*a).total_cmp(&j.terrain.hauteur(*b));
        let bas = (0..N * N).filter(|i| j.terrain.cases[*i].libre()).min_by(par_hauteur).unwrap();
        let montee = j.terrain.trajets(bas);
        let haut = (0..N * N).filter(|i| montee.minutes(*i).is_some()).max_by(par_hauteur).unwrap();
        assert!(j.terrain.hauteur(haut) > 1.5, "le terrain a du relief");
        assert!(montee.minutes(haut).unwrap() > j.terrain.trajets(haut).minutes(bas).unwrap() + 1.5);
    }

    #[test]
    fn la_faune_se_renouvelle_sans_deborder() {
        for graine in 1..5 {
            let mut j = partie(graine);
            let anciens: Vec<u32> = j.faune.iter().map(|s| s.bete.id).collect();
            vivre(&mut j, ANNEE * 5);
            let n = |e| j.faune.iter().filter(|s| s.bete.espece == e).count();
            println!("graine {graine} : {} lapins, {} oiseaux", n(Espece::Lapin), n(Espece::Oiseau));
            assert!((1..60).contains(&n(Espece::Lapin)) && (1..60).contains(&n(Espece::Oiseau)));
            assert!(j.faune.iter().all(|s| !anciens.contains(&s.bete.id)));
        }
    }

    #[test]
    fn la_cloture_arrete_les_lapins() {
        let restants = |cloture| {
            let mut j = partie(1);
            if cloture {
                j.cloturer(0).unwrap();
                assert!(j.chantier >= PRIX_CLOTURE);
            }
            let gite = j.lieux[0].acces;
            j.terrain.cases[gite].sol = Sol::Friche;
            for s in j.faune.iter_mut().filter(|s| s.bete.espece == Espece::Lapin) {
                (s.gite, s.bete.age) = (gite, 20.0);
            }
            for c in &mut j.lieux[0].cases {
                c.pied = Some(Pied { plante: Plante::Haricot, age: 2.5, attente: 0, vecu: 3.0 });
            }
            j.finir_jour();
            j.finir_jour();
            j.lieux[0].cases.iter().filter(|c| c.pied.is_some()).count()
        };
        assert_eq!(restants(true), 16);
        assert!(restants(false) < 16);
    }

    #[test]
    fn la_friche_evolue_sans_enfermer_personne() {
        let mut j = partie(5);
        let compte = |j: &Jeu, s| j.terrain.cases.iter().filter(|c| c.sol == s).count();
        let avant = (compte(&j, Sol::Friche), compte(&j, Sol::Arbre));
        vivre(&mut j, ANNEE * 4);
        println!("friche et arbres : {avant:?} puis {:?}", (compte(&j, Sol::Friche), compte(&j, Sol::Arbre)));
        assert_ne!(avant, (compte(&j, Sol::Friche), compte(&j, Sol::Arbre)));
        assert!(j.tout_accessible());
    }

    #[test]
    fn les_joueurs_soigneux_sont_recompenses() {
        let (mut totaux, mut scores) = ([0.0; 4], [0.0; 4]);
        for graine in 1..6 {
            for soin in 0..4 {
                let mut j = partie(graine);
                // Deux ans : on juge la seconde, quand les chantiers ont porté leurs fruits.
                let mut an = [(0.0, 0.0); 2];
                for a in &mut an {
                    while !j.bilan {
                        robot::jouer_un_jour(&mut j, soin);
                    }
                    *a = (j.autonomie(), j.travail / ANNEE as f32);
                    scores[soin as usize] += j.score() / 10.0;
                    j.nouvelle_annee();
                }
                println!("graine {graine}, soin {soin} : {an:.0?}");
                totaux[soin as usize] += an[1].0 / 5.0;
            }
        }
        println!("moyennes {totaux:.0?}, scores {scores:.0?}");
        let [rien, moyen, proche, bon] = totaux;
        assert!(rien < 15.0 && moyen > rien + 10.0 && proche > moyen + 5.0 && bon > proche);
        // Diversifier nourrit un peu mieux, mais c'est surtout l'équilibre qui paie.
        assert!(scores[0] < 20.0 && scores[1] > scores[0] && scores[2] > scores[1] + 15.0 && scores[3] > scores[2] + 7.0, "{scores:?}");
        assert!(bon < 95.0, "trop facile");
    }

    #[test]
    fn la_butte_ronde_n_a_pas_de_coins() {
        let mut j = partie(1);
        let k = bati(&mut j, Genre::Ronde);
        let semees = (0..16).filter(|i| j.projeter(k, *i, Some(Projet::Semer(Plante::Radis)))).count();
        assert_eq!(semees, 12);
        assert!((0..16).filter(|i| j.lieux[k].utile(*i)).all(|i| j.lieux[k].voisins(i).all(|v| j.lieux[k].utile(v))));
    }

    #[test]
    fn un_fosse_garde_l_eau_de_la_pente() {
        // Un versant régulier, avec et sans fossé en travers.
        let humide = |fosse: bool| {
            let mut t = Terrain::nu(Biome::Tempere);
            for (c, h) in t.coins.iter_mut().enumerate() {
                *h = (N - c / (N + 1)) as f32 * 0.12;
            }
            if fosse {
                (10..30).for_each(|x| t.cases[20 * N + x].sol = Sol::Fosse);
            }
            t.ruisseler(0.5, 0.4);
            (0..4).for_each(|_| t.ruisseler(0.0, 1.0));
            (14..26).map(|x| t.cases[21 * N + x].eau).sum::<f32>() / 12.0
        };
        let (sans, avec) = (humide(false), humide(true));
        println!("humidité en aval : {sans:.2} sans fossé, {avec:.2} avec");
        assert!(avec > sans * 1.15);
    }

    #[test]
    fn la_mousse_veut_de_l_ombre_et_le_sable_seche() {
        let mut t = Terrain::nu(Biome::Tempere);
        t.cases[10 * N + 10].sol = Sol::Arbre;
        t.cases[30 * N + 30].sable = 1.0;
        for n in 0..60 {
            t.ruisseler(if n % 3 == 0 { 0.5 } else { 0.0 }, 0.6);
        }
        assert!(t.cases[10 * N + 11].mousse > 0.5 && t.cases[20 * N + 20].mousse == 0.0);
        assert!(t.cases[30 * N + 30].eau < t.cases[30 * N + 20].eau);
    }

    #[test]
    fn la_serre_sauve_les_salades_pas_les_courges() {
        let mut j = partie(1);
        let k = bati(&mut j, Genre::Serre);
        j.jour = JOURS_SAISON * 3 - 1;
        let pied = |p| Some(Pied { plante: p, age: 1.0, attente: 0, vecu: 1.0 });
        (j.lieux[k].cases[0].pied, j.lieux[k].cases[1].pied, j.lieux[0].cases[0].pied) = (pied(Plante::Salade), pied(Plante::Courge), pied(Plante::Salade));
        j.meteo = Meteo::Doux;
        j.finir_jour();
        assert!(j.lieux[k].cases[0].pied.is_some() && j.lieux[k].cases[1].pied.is_none() && j.lieux[0].cases[0].pied.is_none());
        assert!(j.semable_ici(k, Plante::Radis) && !j.semable_ici(0, Plante::Radis) && !j.semable_ici(k, Plante::Mais));
        assert!(j.peut_batir(Genre::Serre, (0, 0), 0).is_err(), "une seule serre");
    }

    #[test]
    fn le_renard_regule_sans_exterminer() {
        for cloture in [false, true] {
            let mut j = partie(3);
            let k = bati(&mut j, Genre::Poulailler);
            j.lieux[k].cloture = cloture;
            let gite = j.faune[0].gite;
            let (mut lapins, mut visites) = (usize::MAX, 0);
            for _ in 0..ANNEE {
                j.faune.retain(|s| s.bete.espece != Espece::Renard);
                let bete = Animal { id: 1, espece: Espece::Renard, femelle: false, age: 30.0, vie: 900.0, sante: 1.0 };
                j.faune.push(Sauvage { bete, gite });
                let avant = j.lieux[k].grands(Espece::Poule);
                j.renarder();
                visites += avant - j.lieux[k].grands(Espece::Poule);
                j.jour += 1;
                lapins = lapins.min(j.faune.iter().filter(|s| s.bete.espece == Espece::Lapin).count());
            }
            assert!(lapins >= 4, "{lapins}");
            assert!(j.lieux[k].grands(Espece::Poule) >= 2);
            assert_eq!(visites > 0, !cloture);
        }
    }

    #[test]
    fn le_ciel_annonce_souvent_juste() {
        let mut j = partie(2);
        let (mut justes, mut vus) = (0, std::collections::HashSet::new());
        for _ in 0..ANNEE * 6 {
            j.finir_jour();
            justes += (j.presage == Some(j.demain)) as u32;
            vus.insert(j.nuage().nom());
        }
        let part = justes as f32 / (ANNEE * 6) as f32;
        println!("{} ciels vus : {vus:?}, justes {part:.2}", vus.len());
        assert!((0.75..0.92).contains(&part));
        assert_eq!(vus.len(), 11, "dix genres, et le ciel pur");
        j.parier(Meteo::Pluie);
        j.demain = Meteo::Orage;
        let avant = j.faits.flair;
        j.finir_jour();
        assert_eq!(j.faits.flair, avant + 1, "un orage compte comme pluie");
    }

    #[test]
    fn une_partie_d_avant_se_relit() {
        // On retire tout ce qui a été ajouté depuis la première version.
        fn vieillir(v: &mut serde_json::Value) {
            const NEUFS: [&str; 22] = [
                "sable", "mousse", "eau_sol", "ouvert", "paillis", "paille", "presage", "pari", "annee", "defi", "record", "mot", "fosses", "paillages", "recoltes", "poissons", "courges",
                "clotures", "sentiers", "flair", "defis", "arrosages",
            ];
            match v {
                serde_json::Value::Object(o) => {
                    if o.contains_key("sol") {
                        o.remove("eau");
                    }
                    o.retain(|c, _| !NEUFS.contains(&c.as_str()));
                    o.values_mut().for_each(vieillir);
                }
                serde_json::Value::Array(a) => a.iter_mut().for_each(vieillir),
                _ => {}
            }
        }
        let mut j = partie(3);
        (0..9).for_each(|_| robot::jouer_un_jour(&mut j, 1));
        let mut v = serde_json::to_value(&j).unwrap();
        vieillir(&mut v);
        let mut relue: Jeu = serde_json::from_value(v).unwrap();
        relue.reprendre();
        assert!(relue.jour == j.jour && relue.cave == j.cave && relue.defi.is_some());
        (0..ANNEE).for_each(|_| robot::jouer_un_jour(&mut relue, 1));
    }
}
