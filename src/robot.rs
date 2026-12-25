//! Joueur automatique, pour équilibrer le jeu et faire tourner la démonstration.

use crate::{simulation::*, terrain::N};
use Plante::*;

fn coins() -> impl Iterator<Item = (usize, usize)> {
    (0..N * N).map(|i| (i % N, i / N))
}

#[cfg(test)]
pub fn installer(j: &mut Jeu, a: Abri) {
    installer_tourne(j, a, 0);
}

/// Pose l'abri au plus près du centre, puis deux bacs déjà finis.
pub fn installer_tourne(j: &mut Jeu, a: Abri, rot: u8) {
    let loin = |c: &(usize, usize)| (c.0 as i32 - N as i32 / 2).pow(2) + (c.1 as i32 - N as i32 / 2).pow(2);
    let mut places: Vec<_> = coins().filter(|c| j.porte_abri(a, *c, rot).is_some()).collect();
    places.sort_by_key(loin);
    assert!(places.into_iter().any(|c| j.poser_abri(a, c, rot).is_ok()), "aucune place pour l'abri");
    for _ in 0..2 {
        batir_pres(j, Genre::Carre);
        j.lieux.last_mut().unwrap().reste = 0.0;
    }
    j.tournee.clear();
}

pub fn batir_pres(j: &mut Jeu, g: Genre) {
    assert!(batir_note(j, g, 0.0), "aucune place pour {g:?}");
}

/// Compromis entre la richesse du sol et l'éloignement.
fn batir_note(j: &mut Jeu, g: Genre, poids: f32) -> bool {
    let note = |j: &Jeu, c: (usize, usize)| poids * j.richesse(c, g.plan().taille) - j.maison.minutes(c.1 * N + c.0).unwrap_or(99.0);
    let mut possibles: Vec<_> = coins().filter(|c| j.peut_batir(g, *c, 0).is_ok()).collect();
    possibles.sort_by(|a, b| note(j, *b).total_cmp(&note(j, *a)));
    possibles.into_iter().take(80).any(|c| j.batir(g, c, 0).is_ok())
}

/// Prépare la journée. `soin` : 0 ne fait rien, 1 garde deux bacs, 2 s'agrandit près de la maison,
/// 3 vise les terres riches et ajoute eau et animaux.
pub fn preparer(j: &mut Jeu, soin: u32) {
    if soin == 0 {
        return;
    }
    let suite: &[Genre] = match soin {
        1 => &[],
        2 => &[Genre::Planche; 4],
        _ => &[Genre::Planche, Genre::Carre, Genre::Ronde, Genre::Mare, Genre::Planche, Genre::Poulailler, Genre::Serre, Genre::Grange, Genre::Bassin, Genre::Planche],
    };
    if let Some(g) = suite.get(j.lieux.len() - 2).filter(|_| j.lieux.iter().all(|b| b.fini())) {
        batir_note(j, *g, if soin == 3 && g.culture() { 12.0 } else { 0.0 });
    }
    // Les bacs proches des friches attirent les lapins.
    if soin == 3
        && let Some(k) = j.lieux.iter().position(|b| b.genre.culture() && !b.cloture && b.richesse > 0.15)
    {
        let _ = j.cloturer(k);
    }
    let saison = j.saison();
    if soin == 3 {
        for k in 0..j.lieux.len() {
            let b = &j.lieux[k];
            if b.genre == Genre::Serre && b.ouvert != (saison == Saison::Ete || j.meteo == Meteo::Canicule) {
                j.aerer(k);
            }
            if j.lieux[k].genre.culture() && j.lieux[k].fini() && j.reste() > 30.0 {
                let _ = j.pailler(k);
            }
        }
    }
    for k in 0..j.lieux.len() {
        let (cols, _) = j.lieux[k].grille();
        for i in 0..j.lieux[k].cases.len() {
            let choix: &[Plante] = match (soin, saison, k) {
                (_, Saison::Hiver, k) if !j.terrain.biome.climat().gel || j.lieux[k].genre == Genre::Serre => &[Salade, Poireau],
                (_, Saison::Hiver, _) => &[],
                (1, Saison::Automne, _) => &[Salade],
                (1, ..) => &[Patate],
                (_, Saison::Automne, 0) => &[Salade, Radis],
                (_, Saison::Automne, _) => &[Poireau],
                (_, _, 0) => &[Salade, Radis],
                (_, _, k) if k % 2 == 1 => &[Mais, Haricot, Courge],
                _ => &[Haricot, Patate],
            };
            let case = j.lieux[k].cases[i];
            if let Some(p) = case.pied {
                // Un porte-graine quand le stock baisse.
                if j.semences[p.plante as usize] < 14 && i % 7 == 3 {
                    j.projeter(k, i, Some(Projet::Grainer));
                    continue;
                }
            }
            let occupee = case.pied.is_some_and(|p| p.progres() < 1.0 || case.porte || p.plante.fiche().repousse.is_some());
            if case.projet.is_some() || occupee || choix.is_empty() {
                continue;
            }
            let p = if choix.len() == 3 { choix[(i / cols).min(2)] } else { choix[(i + i / cols) % choix.len()] };
            j.projeter(k, i, Some(Projet::Semer(p)));
        }
    }
    // Les chantiers passent après les soins : ils prennent le temps qui reste.
    let sites = std::mem::take(&mut j.tournee);
    for k in 0..j.lieux.len() {
        let (t, b) = (j.travaux(k), &j.lieux[k]);
        let urgent = !b.fini() && sites.contains(&k)
            || t.recoltes + t.semis + t.peche + t.graines > 2
            || b.eau < 45.0 && t.arrosage
            || b.ravageurs > 40.0
            || t.nourrir && b.nourriture < 45.0
            || b.oeufs > 7.0;
        if urgent && !j.tournee.contains(&k) {
            j.tournee.push(k);
            if j.reste() < 0.0 {
                j.tournee.pop();
            }
        }
    }
}

pub fn jouer_un_jour(j: &mut Jeu, soin: u32) {
    preparer(j, soin);
    assert!(j.reste() >= 0.0);
    j.partir();
    for k in j.tournee.clone() {
        j.visiter(k);
    }
    j.finir_jour();
}
