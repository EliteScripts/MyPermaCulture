//! Tout ce qui pousse et tout ce qui est posé dans la nature : arbres, buissons, fleurs et rochers.

use crate::{matiere::*, simulation::*, sol, terrain::*};
use bevy::{
    camera::visibility::{RenderLayers, VisibilityRange},
    light::NotShadowCaster,
    platform::collections::HashMap,
    prelude::*,
};

const ESSENCES: [&str; 6] = ["chene", "olivier", "tropique", "sapin", "cypres", "palmier"];
const PLANTES: [&str; 9] = ["buisson", "fougere", "ortie", "pissenlit", "gazania", "herbe_folle", "pervenche", "genet", "oseille"];
/// Modèles de roche et nombre de variantes.
const ROCHES: [(&str, usize); 3] = [("roche", 3), ("souche", 1), ("tronc", 1)];

/// Couche vue du soleil seul : les arbres y portent leur ombre en version simplifiée.
pub const OMBRES: usize = 1;

#[derive(Resource)]
pub struct Flore {
    /// Essence, variante, finesse, puis bois et feuilles.
    arbres: Vec<[[[Handle<Mesh>; 2]; 2]; 3]>,
    plantes: Vec<[Handle<Mesh>; 3]>,
    roches: Vec<Vec<Handle<Mesh>>>,
    bois: Vec<Handle<Feuillage>>,
    feuilles: Vec<Handle<Feuillage>>,
    nues: Handle<Feuillage>,
    herbes: Vec<Handle<Feuillage>>,
    pierres: Vec<Handle<Feuillage>>,
}

impl Flore {
    /// Tous les modèles sont-ils arrivés ? Un modèle en échec ne bloque pas.
    pub fn prete(&self, serveur: &AssetServer) -> bool {
        let tous = self.arbres.iter().flatten().flatten().flatten().chain(self.plantes.iter().flatten()).chain(self.roches.iter().flatten());
        tous.into_iter().all(|m| matches!(serveur.load_state(m), bevy::asset::LoadState::Loaded | bevy::asset::LoadState::Failed(_)))
    }
    pub fn matieres(&self) -> impl Iterator<Item = &Handle<Feuillage>> {
        self.bois.iter().chain(&self.feuilles).chain(&self.herbes).chain(&self.pierres).chain([&self.nues])
    }
}

/// Une plante posée, pour ne refaire que ce qui a changé.
#[derive(Resource, Default)]
pub struct Plantations(HashMap<usize, (u64, Vec<Entity>)>);

#[derive(Component)]
pub struct Lointain;
/// Arbre ou buisson du terrain, qui s'efface quand il cache le jardin ; l'ombre des arbres reste.
/// Hauteur du milieu, puis rayon.
#[derive(Component)]
pub struct Houppier(f32, f32);

pub fn effacer(camera: Single<&Transform, With<Camera3d>>, regard: Res<crate::scene::Cible>, mut arbres: Query<(&Transform, &Houppier, &mut Visibility), Without<Camera3d>>) {
    let (oeil, but) = (camera.translation, regard.0);
    let axe = but - oeil;
    let long = axe.length().max(0.1);
    for (t, h, mut v) in &mut arbres {
        // Milieu du houppier, comparé à la ligne qui va de l'œil au point regardé.
        let c = t.translation + Vec3::Y * h.0 * t.scale.y - oeil;
        let k = c.dot(axe) / long;
        let ecart = (c - axe / long * k).length();
        // Plus un arbre est près de l'œil, plus il cache ; ceux du fond ne gênent jamais.
        let marge = if *v == Visibility::Hidden { 0.8 } else { 0.0 };
        let gene = long < 45.0 && k > -3.0 && k < long * 0.72 + marge && ecart < h.1 * t.scale.x.max(0.9) + (k * 0.35).clamp(0.0, 2.7) + marge;
        v.set_if_neq(if gene { Visibility::Hidden } else { Visibility::Inherited });
    }
}

pub fn planter_modeles(serveur: &AssetServer, images: &mut Assets<Image>, matieres: &mut Assets<Feuillage>) -> Flore {
    let maille = |nom: &str, k: usize| serveur.load(format!("nature/{nom}.glb#Mesh0/Primitive{k}"));
    let mut matiere = |couleur: Image, relief: Option<Image>, nature: Vec4, transmis: f32, rude: f32| {
        matieres.add(Feuillage {
            base: StandardMaterial {
                base_color_texture: Some(images.add(couleur)),
                normal_map_texture: relief.map(|r| images.add(r)),
                perceptual_roughness: rude,
                reflectance: 0.25,
                alpha_mode: if transmis > 0.0 { AlphaMode::Mask(0.42) } else { AlphaMode::Opaque },
                double_sided: transmis > 0.0,
                cull_mode: if transmis > 0.0 { None } else { Some(bevy::render::render_resource::Face::Back) },
                ..default()
            },
            extension: Vegetal { temps: Temps::default(), nature },
        })
    };
    let verts = [("feuilles_chene", 1.0), ("feuilles_olivier", 0.35), ("feuilles_tropiques", 0.5), ("feuilles_sapin", 0.35), ("feuilles_sapin", 0.35), ("palmes", 0.35)];
    // Une image par fil : la lecture prend le temps de la plus lourde, pas de toutes.
    let noms: Vec<String> = [10, 18].iter().map(|k| format!("sols/{k:02}_c.jpg")).chain(verts.iter().map(|(n, _)| format!("{n}.png"))).chain(["branchettes.png".into()]).chain(PLANTES.iter().map(|n| format!("plantes/{n}.png"))).chain(ROCHES.iter().map(|(n, _)| format!("roches/{n}_c.jpg"))).collect();
    let lues: HashMap<&String, Image> = std::thread::scope(|s| {
        let fils: Vec<_> = noms.iter().map(|n| (n, s.spawn(move || if n.ends_with("png") { feuilles(n) } else { photo(n, true) }))).collect();
        fils.into_iter().map(|(n, f)| (n, f.join().expect("lecture d'une image"))).collect()
    });
    let pris = |n: String| lues[&n].clone();
    let ecorce = [10, 10, 10, 18, 18, 18].map(|k| matiere(pris(format!("sols/{k:02}_c.jpg")), None, Vec4::new(0.0, 0.5, 1.0, 0.0), 0.0, 0.9)).to_vec();
    let feuillages = verts.map(|(n, saison)| {
        // Rameaux étalés à plat : on les voit surtout par la tranche.
        let plat = if matches!(n, "feuilles_sapin" | "palmes") { 1.0 } else { 0.0 };
        matiere(pris(format!("{n}.png")), None, Vec4::new(saison, 0.9, 1.0, plat), 0.35, 0.6)
    }).to_vec();
    let nues = matiere(pris("branchettes.png".into()), None, Vec4::new(0.0, 0.6, 1.0, 1.0), 0.02, 0.9);
    let saisons = [0.5, 0.5, 0.6, 0.2, 0.1, 0.5, 0.2, 0.4, 0.5];
    let herbes = PLANTES.iter().zip(saisons).map(|(n, s)| matiere(pris(format!("plantes/{n}.png")), None, Vec4::new(s, 0.8, 0.6, 0.0), 0.3, 0.65)).collect();
    let pierres = ROCHES.iter().map(|(n, _)| matiere(pris(format!("roches/{n}_c.jpg")), None, Vec4::new(-1.0, 1.0, 0.0, 0.0), 0.0, 0.85)).collect();
    Flore {
        arbres: ESSENCES.iter().map(|e| [0, 1, 2].map(|v| [0, 1].map(|l| [0, 1].map(|k| maille(&format!("arbres/{e}{v}_{l}"), k))))).collect(),
        plantes: PLANTES.iter().map(|p| [0, 1, 2].map(|v| maille(&format!("plantes/{p}{v}"), 0))).collect(),
        roches: ROCHES.iter().map(|(n, v)| (0..*v).map(|v| maille(&format!("roches/{n}{v}"), 0)).collect()).collect(),
        bois: ecorce,
        feuilles: feuillages,
        nues,
        herbes,
        pierres,
    }
}

/// Hasard fixe d'une case, entre 0 et 1.
fn grain(i: usize, sel: usize) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ (sel as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

fn essence(b: Biome, g: f32) -> usize {
    match b {
        Biome::Tempere => 0,
        Biome::Mediterranee => if g < 0.35 { 4 } else { 1 },
        Biome::Montagne => if g < 0.12 { 0 } else { 3 },
        Biome::Tropical => if g < 0.45 { 5 } else { 2 },
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Pose {
    Arbre(usize),
    Plante(usize),
    Roche(usize),
}

/// Ce qui se dresse sur une case : quoi, où dans la case, quelle taille.
fn contenu(t: &Terrain, i: usize, saison: Saison) -> Vec<(Pose, Vec2, f32)> {
    let c = &t.cases[i];
    let g = |s| grain(i, s);
    let place = |s: usize, e: f32| Vec2::new(grain(i, s) - 0.5, grain(i, s + 50) - 0.5) * e;
    let mut v = Vec::new();
    if c.sentier.is_some() {
        return v;
    }
    let hiver = saison == Saison::Hiver && t.biome.climat().gel;
    match c.sol {
        Sol::Arbre => {
            let e = essence(t.biome, g(1));
            let age = 0.22 + 0.78 * (c.age / 170.0).min(1.0);
            v.push((Pose::Arbre(e), place(2, 0.5), age * (0.82 + 0.36 * g(3))));
            if g(4) < 0.35 && !hiver {
                v.push((Pose::Plante(1), place(5, 0.95), 0.8 + 0.5 * g(6)));
            }
            if g(7) < 0.03 {
                v.push((Pose::Roche(2), place(8, 0.6), 0.9));
            }
        }
        Sol::Friche => {
            let age = 0.5 + 0.5 * (c.age / 50.0).min(1.0);
            // Les hautes herbes d'abord ; les buissons viennent avec l'âge.
            let broussaille = match t.biome {
                Biome::Tempere => [0, 2, 5, 7],
                Biome::Mediterranee => [7, 0, 5, 7],
                Biome::Montagne => [7, 1, 5, 2],
                Biome::Tropical => [1, 0, 1, 2],
            };
            if g(10) < 0.30 * age + 0.05 {
                let k = broussaille[(g(11) * 4.0) as usize];
                v.push((Pose::Plante(k), place(12, 0.7), age * (0.75 + 0.6 * g(13)) * if hiver { 0.8 } else { 1.0 }));
            }
            if g(14) < 0.35 && !hiver {
                v.push((Pose::Plante(broussaille[(g(15) * 4.0) as usize].max(1)), place(16, 0.95), age * (0.6 + 0.5 * g(17))));
            }
            if g(18) < 0.012 {
                v.push((Pose::Roche(1), place(19, 0.4), 0.8 + 0.4 * g(20)));
            }
        }
        Sol::Rocher => {
            v.push((Pose::Roche(0), place(21, 0.3), 0.85 + 0.6 * g(22)));
            if g(23) < 0.5 {
                v.push((Pose::Roche(0), place(24, 1.1), 0.3 + 0.25 * g(25)));
            }
        }
        Sol::Herbe if !hiver => {
            // Les fleurs viennent quand la terre va bien.
            if c.vie > 0.3 && c.sable < 0.5 && saison != Saison::Automne {
                for k in 0..2 {
                    if g(30 + k) < 0.16 * ((c.vie - 0.2) * 3.0).min(1.0) {
                        v.push((Pose::Plante([3, 4, 6, 8, 3, 5][(g(32 + k) * 6.0) as usize]), place(34 + k, 0.95), 0.75 + 0.6 * g(38 + k)));
                    }
                }
            }
            let rive = c.eau > 0.55 && c.vie > 0.25;
            if rive && g(40) < 0.10 {
                v.push((Pose::Plante(if g(41) < 0.5 { 1 } else { 2 }), place(42, 0.9), 0.7 + 0.5 * g(43)));
            }
            if g(44) < 0.012 {
                v.push((Pose::Roche(0), place(45, 0.8), 0.18 + 0.2 * g(46)));
            }
        }
        _ => {}
    }
    v
}

/// Met à jour la végétation du terrain, case par case.
pub fn garnir(commands: &mut Commands, jeu: &Jeu, relief: &sol::Relief, flore: &Flore, deja: &mut Plantations) {
    let t = &jeu.terrain;
    let saison = jeu.saison();
    let nu = saison == Saison::Hiver && t.biome.climat().gel;
    let m = N as f32 / 2.0;
    for i in 0..N * N {
        let poses = contenu(t, i, saison);
        if poses.is_empty() && !deja.0.contains_key(&i) {
            continue;
        }
        let (x, y) = ((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
        let mut marque: u64 = (nu as u64) << 1 | 1;
        let poses: Vec<_> = poses
            .into_iter()
            .enumerate()
            .map(|(k, (p, d, taille))| {
                let h = relief.altitude(x + d.x, y + d.y);
                let q = match p {
                    Pose::Arbre(e) => e,
                    Pose::Plante(e) => 10 + e,
                    Pose::Roche(e) => 30 + e,
                };
                // Un écart de taille ou d'altitude visible suffit à la refaire.
                for v in [q as u64 + 1, (taille * 25.0) as u64, (h * 20.0) as i64 as u64] {
                    marque = marque.wrapping_mul(0x0100_0000_01B3) ^ v;
                }
                let pied = Transform::from_translation(Vec3::new(x + d.x - m, h - 0.03 * taille, y + d.y - m)).with_rotation(Quat::from_rotation_y(grain(i, 90 + k) * std::f32::consts::TAU)).with_scale(Vec3::splat(taille));
                (p, pied, (grain(i, 95 + k) * 3.0) as usize)
            })
            .collect();
        if deja.0.get(&i).is_some_and(|d| d.0 == marque) {
            continue;
        }
        if let Some((_, vieux)) = deja.0.remove(&i) {
            vieux.into_iter().for_each(|e| commands.entity(e).despawn());
        }
        let mut neufs = Vec::new();
        for (p, pied, v) in poses {
            match p {
                Pose::Arbre(e) => {
                    for (l, portee) in [VisibilityRange { start_margin: 0.0..0.0, end_margin: 49.0..51.0, use_aabb: false }, VisibilityRange { start_margin: 49.0..51.0, end_margin: 2000.0..2000.0, use_aabb: false }].into_iter().enumerate() {
                        let vert = if nu && e == 0 { &flore.nues } else { &flore.feuilles[e] };
                        for (k, mat) in [&flore.bois[e], vert].into_iter().enumerate() {
                            neufs.push(commands.spawn((Mesh3d(flore.arbres[e][v][l][k].clone()), MeshMaterial3d(mat.clone()), pied, portee.clone(), NotShadowCaster, Houppier(2.2, 2.4))).id());
                            if l == 1 {
                                neufs.push(commands.spawn((Mesh3d(flore.arbres[e][v][1][k].clone()), MeshMaterial3d(mat.clone()), pied, RenderLayers::layer(OMBRES))).id());
                            }
                        }
                    }
                }
                Pose::Plante(e) => {
                    let mut c = commands.spawn((Mesh3d(flore.plantes[e][v].clone()), MeshMaterial3d(flore.herbes[e].clone()), pied, VisibilityRange { start_margin: 0.0..0.0, end_margin: 80.0..95.0, use_aabb: false }, Houppier(0.4, 0.8)));
                    if e != 0 && e != 7 {
                        c.insert(NotShadowCaster);
                    }
                    neufs.push(c.id());
                }
                Pose::Roche(e) => {
                    let r = &flore.roches[e];
                    neufs.push(commands.spawn((Mesh3d(r[v % r.len()].clone()), MeshMaterial3d(flore.pierres[e].clone()), pied)).id());
                }
            }
        }
        if !neufs.is_empty() {
            deja.0.insert(i, (marque, neufs));
        }
    }
}

/// Forêts et bosquets de la campagne, jusqu'à l'horizon.
pub fn boiser(commands: &mut Commands, t: &Terrain, nu: bool, flore: &Flore) {
    let (m, n) = (N as f32 / 2.0, N as f32);
    let mut h = Hasard::graine(5);
    let (mut poses, mut essais) = (0, 0);
    while poses < 1900 && essais < 60_000 {
        essais += 1;
        // Plus serrés près du terrain, où l'on voit chaque arbre.
        let (a, r) = (h.f() * std::f32::consts::TAU, m * 1.05 + 260.0 * h.f().powf(1.7));
        let (x, y) = (m + a.cos() * r * 1.15, m + a.sin() * r * 1.15);
        let d = (x - x.clamp(0.0, n)).hypot(y - y.clamp(0.0, n));
        // Une lisière dégagée laisse voir le jardin.
        if d < 5.0 || sol::bruit(x * 0.03 + 4.0, y * 0.03 + 9.0) * 0.7 + sol::bruit(x * 0.11, y * 0.11) * 0.3 < 0.5 {
            continue;
        }
        let e = essence(t.biome, h.f());
        let pied = Transform::from_translation(Vec3::new(x - m, sol::campagne(t, x, y) - 0.1, y - m)).with_rotation(Quat::from_rotation_y(h.f() * std::f32::consts::TAU)).with_scale(Vec3::splat(0.9 + 0.7 * h.f()));
        let v = (h.f() * 3.0) as usize;
        for (k, mat) in [&flore.bois[e], if nu && e == 0 { &flore.nues } else { &flore.feuilles[e] }].into_iter().enumerate() {
            commands.spawn((Lointain, NotShadowCaster, Mesh3d(flore.arbres[e][v][1][k].clone()), MeshMaterial3d(mat.clone()), pied));
        }
        poses += 1;
    }
}
