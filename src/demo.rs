//! Partie jouée seule (`--features demo`). `CERCLES_DEMO_DIR` : dossier des captures.
//! `CERCLES_DEMO_BIOME` et `CERCLES_DEMO_ABRI` : rangs dans leurs énumérations. `CERCLES_DEMO_FIN` : dernier jour.
//! `CERCLES_DEMO_FINI=1` : abri construit dès le départ. `CERCLES_DEMO_ROT` : ses quarts de tour.
//! `CERCLES_DEMO_VITE=1` : nuits et marches passées. Le premier orage et la première neige sont photographiés.
//! `CERCLES_DEMO_VUES=x,z,distance,tour,heure;...` : pas de partie, une photo par point de vue, puis fin.
//! Avec `CERCLES_DEMO_JOURS` jours déjà joués, et `CERCLES_DEMO_METEO` (rang).
//! `CERCLES_DEMO_NU=1` : sans interface.
//! `CERCLES_DEMO_LARGE=1` : fenêtre en 1920 × 1040.

use crate::{Ecran, Marche, Outil, Vue, partir, robot, simulation::*, terrain::*};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

/// Jours photographiés, une fois la tournée préparée.
const PHOTOS: [u32; 9] = [0, 2, 5, 14, 17, 21, 30, 40, ANNEE];

fn reglage(nom: &str, defaut: usize) -> usize {
    std::env::var(format!("CERCLES_DEMO_{nom}")).ok().and_then(|v| v.parse().ok()).unwrap_or(defaut)
}

#[derive(Default)]
pub struct Suivi {
    /// Étape avant la partie, et secondes passées dedans.
    acte: usize,
    temps: f32,
    jour: Option<u32>,
    images: u32,
    dernier: Option<std::time::Instant>,
    nuit: u32,
    /// Orage et gel déjà photographiés.
    ciels: [bool; 2],
}

pub fn piloter(mut commands: Commands, temps: Res<Time<Real>>, mut virtuel: ResMut<Time<Virtual>>, mut s: Local<Suivi>, mut jeu: ResMut<Jeu>, mut vue: ResMut<Vue>, mut marche: ResMut<Marche>, mut fenetre: Single<&mut Window>, mut sortie: MessageWriter<AppExit>, voile: Query<(), With<crate::scene::Voile>>, mut racines: Query<&mut Visibility, With<crate::interface::Racine>>) {
    if reglage("NU", 0) == 1 {
        racines.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    let mut photo = |nom: String| {
        if let Ok(d) = std::env::var("CERCLES_DEMO_DIR") {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{d}/{nom}.png")));
        }
    };
    let biome = Biome::TOUS[reglage("BIOME", 0) % 4];
    s.images += 1;
    // Soixante images par seconde au plus : inutile de chauffer la carte. `CERCLES_DEMO_LIBRE=1` pour mesurer.
    if reglage("LIBRE", 0) == 0 {
        std::thread::sleep(std::time::Duration::from_micros(16_600).saturating_sub(s.dernier.map_or(default(), |d| d.elapsed())));
        s.dernier = Some(std::time::Instant::now());
    }
    let avant = s.temps;
    s.temps += temps.delta_secs().min(0.2);
    let franchi = |t: f32| avant < t && s.temps >= t;
    if s.images == 1 && reglage("LARGE", 0) == 1 {
        fenetre.resolution.set(1920.0, 1040.0);
    }
    if let Ok(vues) = std::env::var("CERCLES_DEMO_VUES") {
        visiter(&vues, biome, &mut s, &mut jeu, &mut vue, &mut photo, &temps, &mut sortie);
        return;
    }
    if s.acte < 5 {
        // Le décor se prépare encore : la première photo attendra.
        if !voile.is_empty() {
            s.temps = 0.0;
            return;
        }
        // Menu, terrain nu, terrain sculpté, terrain tiré au sort, choix de l'abri.
        if franchi(1.0) {
            photo(format!("a{}", s.acte));
        }
        if s.temps < 1.5 {
            return;
        }
        s.acte += 1;
        s.temps = 0.0;
        let mut h = Hasard::graine(12);
        match s.acte {
            1 => {
                *jeu = Jeu::sur(Terrain::nu(biome), 3);
                *vue = Vue { outil: Outil::Terrain(Geste::Monter), ..vue.vers(Ecran::Editeur, 3) };
            }
            2 => {
                for (g, i, r) in [(Geste::Monter, 38 * N + 38, 6.0), (Geste::Eau, 54 * N + 56, 3.6), (Geste::Arbre, 36 * N + 58, 5.0), (Geste::Herbe, 52 * N + 40, 5.0), (Geste::Friche, 60 * N + 46, 3.0)] {
                    for _ in 0..if g == Geste::Monter { 9 } else { 1 } {
                        jeu.terrain.appliquer(g, i, r, &mut h, 180.0);
                    }
                }
                jeu.trace += 1;
            }
            3 => {
                *jeu = Jeu::sur(Terrain::aleatoire(biome, &mut h), 4);
                jeu.trace = 90;
            }
            4 => {
                *vue = vue.vers(Ecran::Jeu, 5);
                let (ab, milieu) = (Abri::Maison, N * N / 2 + N / 2);
                vue.outil = Outil::Abri(ab);
                vue.essai = (milieu..N * N).find_map(|i| jeu.porte_abri(ab, (i % N, i / N), 1));
            }
            _ => {
                robot::installer_tourne(&mut jeu, Abri::TOUS[reglage("ABRI", 1) % 3], reglage("ROT", 0) as u8);
                if reglage("FINI", 0) == 1 {
                    jeu.abri_reste = 0.0;
                }
                jeu.apprendre();
                vue.outil = Outil::Observer;
                vue.essai = None;
                // Marche accélérée : une année tient en une minute.
                virtuel.set_relative_speed(8.0);
            }
        }
        return;
    }
    if marche.en_cours {
        // Rentrer, dormir, ressortir : le sixième jour, au ralenti.
        if jeu.jour == 5 || jeu.jour == 6 {
            virtuel.set_relative_speed(1.0);
            let vus = [marche.entree > 0.55 && marche.nuit.is_none(), marche.nuit.is_some_and(|n| n > 0.36), marche.nuit.is_some_and(|n| n > 0.9)];
            if vus.get(s.nuit as usize) == Some(&true) {
                photo(format!("nuit{}", s.nuit));
                s.nuit += 1;
            }
        } else {
            virtuel.set_relative_speed(8.0);
        }
        return;
    }
    let ciel = [Meteo::Orage, Meteo::Gel].iter().position(|m| *m == jeu.meteo).filter(|n| !s.ciels[*n]);
    let pose = PHOTOS.contains(&jeu.jour) || ciel.is_some();
    if s.jour != Some(jeu.jour) {
        (s.jour, s.temps) = (Some(jeu.jour), 0.0);
        if !jeu.bilan {
            if jeu.jour == 1 {
                let but = jeu.lieux.last().map_or(0, |b| b.acces);
                for c in jeu.maison.chemin(but) {
                    jeu.poser_sentier(c);
                }
            }
            if jeu.jour == 3 {
                // Un fossé et un banc de sable, sous les yeux de la caméra.
                let mut h = Hasard::graine(1);
                for x in 46..55 {
                    jeu.terrain.appliquer(Geste::Fosse, 53 * N + x, 0.0, &mut h, 0.0);
                    jeu.terrain.appliquer(Geste::Sable, 57 * N + x, 1.0, &mut h, 0.0);
                }
                jeu.trace += 1;
            }
            robot::preparer(&mut jeu, 3);
            vue.lieu = Some(jeu.jour as usize % jeu.lieux.len());
            vue.outil = match jeu.jour {
                14 => Outil::Batir(Genre::Mare),
                17 => Outil::Terrain(Geste::Arbre),
                _ => Outil::Observer,
            };
            vue.carnet = jeu.jour == 21;
            vue.zones = jeu.jour == 5;
        }
        return;
    }
    if pose && franchi(0.8) {
        println!("[demo] {biome:?} jour {}, autonomie {:.0} %, vie {:.2}, leçon {}, {:.0} images/s", jeu.jour, jeu.autonomie(), jeu.terrain.vie_moyenne(), jeu.lecon, s.images as f32 / temps.elapsed_secs());
        photo(format!("{:02}", jeu.jour));
    }
    if s.temps < if pose { 1.4 } else { 0.05 } {
        return;
    }
    if let Some(n) = ciel {
        s.ciels[n] = true;
    }
    vue.carnet = false;
    if jeu.bilan || jeu.jour as usize >= reglage("FIN", 9999) {
        sortie.write(AppExit::Success);
    } else {
        let vite = reglage("VITE", 0) == 1;
        partir(&mut jeu, &mut marche, !vite);
        if vite {
            crate::abreger(&mut jeu, &mut marche);
        }
    }
}

/// Série de photos d'un jardin déjà vivant.
#[allow(clippy::too_many_arguments)]
fn visiter(vues: &str, biome: Biome, s: &mut Suivi, jeu: &mut ResMut<Jeu>, vue: &mut ResMut<Vue>, photo: &mut impl FnMut(String), temps: &Time<Real>, sortie: &mut MessageWriter<AppExit>) {
    if s.images == 1 {
        let mut h = Hasard::graine(reglage("GRAINE", 12) as u64);
        **jeu = Jeu::sur(Terrain::aleatoire(biome, &mut h), 4);
        **vue = vue.vers(Ecran::Jeu, 5);
        robot::installer_tourne(jeu, Abri::TOUS[reglage("ABRI", 1) % 3], reglage("ROT", 0) as u8);
        jeu.abri_reste = 0.0;
        for _ in 0..reglage("JOURS", 0) {
            robot::jouer_un_jour(jeu, 3);
            if jeu.bilan {
                jeu.nouvelle_annee();
            }
        }
        if let Some(m) = [Meteo::Doux, Meteo::Pluie, Meteo::Canicule, Meteo::Gel, Meteo::Couvert, Meteo::Orage].get(reglage("METEO", 99)) {
            jeu.meteo = *m;
        }
        let m = N as f32 / 2.0;
        println!("[demo] porte en {:.0}, {:.0} ; lieux {:?}", (jeu.porte % N) as f32 - m, (jeu.porte / N) as f32 - m, jeu.lieux.iter().map(|b| (b.genre, b.coin.0 as f32 - m, b.coin.1 as f32 - m)).collect::<Vec<_>>());
        s.temps = 0.0;
    }
    let vues: Vec<Vec<f32>> = vues.split(';').map(|v| v.split(',').filter_map(|v| v.trim().parse().ok()).collect()).collect();
    let Some([x, z, d, tour, heure]) = vues.get(s.acte).and_then(|v| v.first_chunk().copied()) else {
        sortie.write(AppExit::Success);
        return;
    };
    // Toucher à la vue fait tout redessiner : une fois par photo suffit.
    if vue.cadre != Some([x, z, d, tour]) || vue.heure != Some(heure) {
        vue.rapide = reglage("RAPIDE", 0) == 1;
        vue.zones = reglage("ZONES", 0) == 1;
        vue.outil = Outil::Observer;
        (vue.cadre, vue.heure) = (Some([x, z, d, tour]), Some(heure));
    }
    // Le premier rendu compile les shaders et charge les modèles.
    let (pose, fin) = if s.acte == 0 { let a = reglage("ATTENTE", 7) as f32; (a, a + 0.5) } else { let a = reglage("PAUSE", 1) as f32; (a + 0.2, a + 0.6) };
    if s.temps < pose - 0.8 {
        s.nuit = s.images;
    }
    if s.images > 5 && s.temps - temps.delta_secs().min(0.2) < pose && s.temps >= pose {
        println!("[demo] vue {} : {:.1} ms par image", s.acte, 800.0 / (s.images - s.nuit).max(1) as f32);
        photo(format!("v{}", s.acte));
    }
    if s.temps > fin {
        s.temps = 0.0;
        s.acte += 1;
    }
}
