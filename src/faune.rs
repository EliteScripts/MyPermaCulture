//! Lapins et oiseaux sauvages : ils ont leur gîte, leur cycle de vie et leur effet sur le jardin.

use crate::{simulation::*, terrain::*};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sauvage {
    pub bete: Animal,
    /// Case du terrier (friche) ou du nid (arbre).
    pub gite: usize,
}

const FAUNE: [(Espece, Sol); 5] = [(Espece::Lapin, Sol::Friche), (Espece::Oiseau, Sol::Arbre), (Espece::Herisson, Sol::Friche), (Espece::Abeille, Sol::Arbre), (Espece::Renard, Sol::Friche)];
/// En dessous, les lapins restants sont trop malins pour le renard.
const REFUGE: usize = 4;

fn gites(t: &Terrain, sol: Sol) -> Vec<usize> {
    (0..N * N).filter(|i| t.cases[*i].sol == sol && t.cases[*i].sentier.is_none()).collect()
}

/// Individus que le milieu peut nourrir.
fn capacite(e: Espece, gites: usize) -> usize {
    match e {
        Espece::Lapin => (gites / 40).clamp(2, 28),
        Espece::Herisson => (gites / 80).clamp(1, 9),
        Espece::Abeille => (gites / 12).clamp(1, 18),
        // Un seul renard à la fois : son territoire dépasse le tien.
        Espece::Renard => 1,
        _ => (gites / 5).clamp(2, 60),
    }
}

fn naitre(e: Espece, age: f32, gite: usize, suivant: &mut u32, h: &mut Hasard) -> Sauvage {
    *suivant += 1;
    let vie = e.moeurs().vie * (0.75 + 0.5 * h.f());
    Sauvage { bete: Animal { id: *suivant, espece: e, femelle: suivant.is_multiple_of(2), age, vie, sante: 1.0 }, gite }
}

pub fn peupler(t: &Terrain, suivant: &mut u32, h: &mut Hasard) -> Vec<Sauvage> {
    let mut faune = Vec::new();
    for (e, sol) in FAUNE {
        let g = gites(t, sol);
        // Le renard ne vient que plus tard, attiré par les lapins.
        if g.is_empty() || e == Espece::Renard {
            continue;
        }
        for _ in 0..(capacite(e, g.len()) / 2 + 2).min(capacite(e, g.len()).max(2)) {
            let gite = g[(h.f() * g.len() as f32) as usize];
            faune.push(naitre(e, 5.0 + h.f() * 40.0, gite, suivant, h));
        }
    }
    faune
}

fn distance(gite: usize, b: &Lieu) -> f32 {
    let c = b.centre();
    ((gite % N) as f32 + 0.5 - c.0).hypot((gite / N) as f32 + 0.5 - c.1)
}

/// Oiseaux adultes nichant à moins de `rayon` cases d'un ouvrage.
pub fn oiseaux_pres(faune: &[Sauvage], b: &Lieu, rayon: f32) -> usize {
    pres(faune, b, Espece::Oiseau, rayon)
}
pub fn pres(faune: &[Sauvage], b: &Lieu, e: Espece, rayon: f32) -> usize {
    faune.iter().filter(|s| s.bete.espece == e && s.bete.grand() && distance(s.gite, b) < rayon).count()
}

impl Jeu {
    pub fn vivre_faune(&mut self) {
        let saison = self.saison();
        for (e, sol) in FAUNE {
            let g = gites(&self.terrain, sol);
            let (m, plafond) = (e.moeurs(), capacite(e, g.len()));
            let hiver = saison == Saison::Hiver;
            let trop = self.faune.iter().filter(|s| s.bete.espece == e).count() > plafond * if hiver { 2 } else { 3 } / 3;
            let (h, mut nes) = (&mut self.hasard, 0);
            self.faune.retain_mut(|s| {
                if s.bete.espece != e {
                    return true;
                }
                let avant = s.bete.stade();
                s.bete.age += 1.0;
                nes += (avant == Age::Oeuf && s.bete.stade() != Age::Oeuf) as usize;
                // Devenu adulte, ou chassé de son gîte, il en cherche un autre.
                let part = avant == Age::Jeune && s.bete.grand();
                if part || self.terrain.cases[s.gite].sol != sol {
                    if g.is_empty() {
                        return false;
                    }
                    s.gite = g[(h.f() * g.len() as f32) as usize];
                }
                // La vieillesse, ou la disette quand ils sont trop nombreux.
                s.bete.age <= s.bete.vie && !(trop && s.bete.grand() && h.f() < 0.06)
            });
            if nes > 0 {
                let verbe = if matches!(e, Espece::Oiseau | Espece::Abeille) { "au nid" } else { "au terrier" };
                self.journal.push(format!("{nes} {} {verbe}.", m.petit[(nes > 1) as usize]));
            }

            if g.is_empty() {
                continue;
            }
            if e == Espece::Renard {
                let compte = |e| self.faune.iter().filter(|s| s.bete.espece == e).count();
                if compte(e) == 0 && compte(Espece::Lapin) > REFUGE && h.f() < 0.05 {
                    let gite = g[(h.f() * g.len() as f32) as usize];
                    let s = naitre(e, m.adulte, gite, &mut self.suivant, h);
                    self.faune.push(s);
                    self.journal.push("Un renard s'installe. Les lapins révisent leur testament.".into());
                }
                continue;
            }
            // Un groupe disparu finit par être remplacé par des voisins de passage.
            let adultes = |f: bool| self.faune.iter().filter(move |s| s.bete.espece == e && s.bete.stade() == Age::Adulte && s.bete.femelle == f);
            let couple = adultes(true).next().is_some() && adultes(false).next().is_some();
            let mut arrivees = Vec::new();
            if !couple && h.f() < 0.07 {
                let gite = g[(h.f() * g.len() as f32) as usize];
                arrivees.extend([(m.adulte, gite), (m.adulte, gite)]);
                self.journal.push(format!("Deux {} s'installent : la vie revient.", m.noms[1]));
            }
            let total = self.faune.iter().filter(|s| s.bete.espece == e).count();
            if couple && !trop && total < plafond && matches!(saison, Saison::Printemps | Saison::Ete) {
                for gite in adultes(true).map(|s| s.gite) {
                    if h.f() < m.ponte {
                        arrivees.extend((0..m.portee).map(|_| (0.0, gite)));
                    }
                }
            }
            for (age, gite) in arrivees {
                let s = naitre(e, age, gite, &mut self.suivant, &mut self.hasard);
                self.faune.push(s);
            }
        }
        self.grignoter();
    }

    /// Le renard régule les lapins, et visite les poulaillers mal fermés.
    pub fn renarder(&mut self) {
        if !self.faune.iter().any(|s| s.bete.espece == Espece::Renard && s.bete.grand()) {
            return;
        }
        let proies: Vec<usize> = self.faune.iter().enumerate().filter(|(_, s)| s.bete.espece == Espece::Lapin && s.bete.grand()).map(|(i, _)| i).collect();
        if proies.len() > REFUGE && self.hasard.f() < 0.15 {
            self.faune.remove(proies[(self.hasard.f() * proies.len() as f32) as usize]);
            self.journal.push("Le renard a croqué un lapin. Tes haricots n'ont rien vu, promis.".into());
        }
        if !self.jour.is_multiple_of(4) {
            return;
        }
        for b in self.lieux.iter_mut().filter(|b| b.genre == Genre::Poulailler && !b.cloture) {
            if b.grands(Espece::Poule) > 2
                && self.hasard.f() < 0.35
                && let Some(i) = b.animaux.iter().position(|a| a.grand())
            {
                b.animaux.remove(i);
                self.journal.push("Le renard a emporté une poule. Une clôture lui couperait l'appétit.".into());
            }
        }
    }

    /// Les lapins broutent les jeunes plants, les oiseaux picorent parfois un semis.
    fn grignoter(&mut self) {
        let h = &mut self.hasard;
        for (k, b) in self.lieux.iter_mut().enumerate().filter(|(_, b)| b.genre.culture()) {
            let lapins = self.faune.iter().filter(|s| s.bete.espece == Espece::Lapin && s.bete.grand() && distance(s.gite, b) < 7.0).count();
            let oiseaux = oiseaux_pres(&self.faune, b, 5.0);
            let mut manger = |n: usize, chance: f32, tendre: &dyn Fn(&Pied) -> bool| {
                let mut pris = 0;
                for _ in 0..n {
                    if h.f() >= chance {
                        continue;
                    }
                    let i = (h.f() * b.cases.len() as f32) as usize;
                    if b.cases[i].pied.as_ref().is_some_and(tendre) {
                        b.cases[i].pied = None;
                        b.cases[i].porte = false;
                        pris += 1;
                    }
                }
                pris
            };
            let gout = |p: &Pied| matches!(p.plante, Plante::Salade | Plante::Radis | Plante::Haricot | Plante::Mais) && matches!(p.stade(), Stade::Levee | Stade::Feuilles);
            let broutes = if b.cloture { 0 } else { manger(lapins, 0.4, &gout) };
            let picores = manger(oiseaux, 0.06, &|p| p.stade() == Stade::Graine);
            let nom = b.genre.plan().nom;
            for (n, qui) in [(broutes, "brouté par les lapins"), (picores, "picoré par les oiseaux")] {
                if n > 0 {
                    self.journal.push(format!("{nom} {} : {n} plant {qui}.", k + 1));
                }
            }
        }
    }
}
