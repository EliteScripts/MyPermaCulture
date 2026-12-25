//! Rendu : terrain, contours des zones, cultures, tournée et jardinier.

pub use crate::forme::rgb;
use crate::{Ecran, Marche, Vue, betes, flore, forme::*, matiere::*, ouvrages::*, simulation::*, sol, terrain::*};
use bevy::{
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::AccumulatedMouseScroll,
    light::{Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, ShadowFilteringMethod, SunDisk, atmosphere::ScatteringMedium},
    pbr::AtmosphereSettings,
    post_process::bloom::Bloom,
    prelude::*,
    render::{render_resource::TextureFormat, view::{ColorGrading, ColorGradingGlobal}},
};

/// Couleur de chaque zone, de la maison vers le sauvage.
pub const TEINTES: [u32; 5] = [0xF2B33D, 0xDD7A3C, 0xC65A6E, 0x7D6BB3, 0x3E7C8C];

/// Centre d'une case de terrain dans le monde.
pub fn place(i: usize) -> Vec3 {
    let m = N as f32 / 2.0 - 0.5;
    Vec3::new((i % N) as f32 - m, 0.0, (i / N) as f32 - m)
}
/// Le sol tel qu'il est dessiné ; sans lui, celui des règles.
#[derive(Resource, Default)]
pub struct Fin(Option<sol::Relief>);

impl Fin {
    fn poser(&self, t: &Terrain, p: Vec3) -> Vec3 {
        let (x, y) = (p.x + N as f32 / 2.0, p.z + N as f32 / 2.0);
        p.with_y(self.altitude(t, x, y))
    }
    pub fn altitude(&self, t: &Terrain, x: f32, y: f32) -> f32 {
        self.0.as_ref().map_or_else(|| t.altitude(x, y), |r| r.altitude(x, y))
    }
    /// Contour lumineux posé sur le relief, rond ou carré, au remplissage discret.
    pub fn contour(&self, t: &Terrain, centre: Vec3, taille: Vec2, rond: bool) -> Mesh {
        const R: usize = 7;
        // Rayons des anneaux, serrés vers le bord où se voit le trait.
        let anneaux = [0.0, 0.35, 0.7, 0.9, 0.93, 0.98, 1.0];
        let alphas = [0.10, 0.10, 0.12, 0.16, 0.9, 0.9, 0.0];
        let m = 96;
        let (mut p, mut c, mut i) = (Vec::new(), Vec::new(), Vec::new());
        for (r, a) in anneaux.iter().zip(alphas) {
            for k in 0..m {
                let v = Vec2::from_angle(k as f32 / m as f32 * std::f32::consts::TAU);
                let v = if rond { v } else { v / v.x.abs().max(v.y.abs()) } * taille / 2.0 * *r;
                let q = self.poser(t, centre + Vec3::new(v.x, 0.0, v.y)) + Vec3::Y * 0.07;
                p.push(q.to_array());
                c.push([1.0, 1.0, 1.0, a]);
            }
        }
        for r in 0..(R - 1) as u32 {
            for k in 0..m as u32 {
                let (a, b) = (r * m as u32 + k, r * m as u32 + (k + 1) % m as u32);
                i.extend([a, b, b + m as u32, a, b + m as u32, a + m as u32]);
            }
        }
        let n = vec![[0.0, 1.0, 0.0]; p.len()];
        Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
            .with_inserted_indices(bevy::mesh::Indices::U32(i))
    }
    fn au_sol(&self, t: &Terrain, i: usize) -> Vec3 {
        self.poser(t, place(i))
    }
}
/// Milieu d'une emprise de `taille` cases posée en `coin`.
pub fn milieu(coin: (usize, usize), taille: (usize, usize)) -> Vec3 {
    let m = N as f32 / 2.0;
    Vec3::new(coin.0 as f32 + taille.0 as f32 / 2.0 - m, 0.0, coin.1 as f32 + taille.1 as f32 / 2.0 - m)
}
pub fn centre(b: &Lieu) -> Vec3 {
    milieu(b.coin, b.taille()) + Vec3::Y * b.niveau
}
// --- Formes ---------------------------------------------------------------

/// Temps de marche lissé aux cases infranchissables, pour des contours propres.
fn champ(jeu: &Jeu, depuis: &Trajets) -> Vec<f32> {
    let brut: Vec<_> = (0..N * N).map(|i| depuis.minutes(i)).collect();
    (0..N * N)
        .map(|i| {
            if jeu.terrain.cases[i].sol == Sol::Abri {
                return 0.0;
            }
            brut[i].unwrap_or_else(|| {
                let (x, y) = ((i % N) as i32, (i / N) as i32);
                let autour = (-2..=2).flat_map(|b| (-2..=2).map(move |a| (x + a, y + b)));
                let v: Vec<f32> = autour
                    .filter(|(x, y)| (0..N as i32).contains(x) && (0..N as i32).contains(y))
                    .filter_map(|(x, y)| brut[y as usize * N + x as usize])
                    .collect();
                if v.is_empty() { 99.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
            })
        })
        .collect()
}

fn itineraire(jeu: &Jeu, fin: &Fin) -> Mesh {
    let mut f = Forme::default();
    for t in jeu.troncons() {
        for p in t.windows(2) {
            // Un pas franchit parfois plusieurs cases : on suit le relief par petits bouts.
            let point = |k: u32| fin.poser(&jeu.terrain, place(p[0]).lerp(place(p[1]), k as f32 / 4.0)) + Vec3::Y * 0.14;
            for k in 0..4 {
                if k % 2 == 0 {
                    f.ruban(0xFFFFFF, point(k), point(k + 1), 0.07);
                }
            }
        }
    }
    f.maillage()
}

// --- Entités et systèmes ----------------------------------------------------

#[derive(Component)]
pub struct Paysage;
#[derive(Component)]
pub struct Cultures;
#[derive(Component)]
pub struct Verriere;
/// Un animal du jeu, retrouvé par son identifiant.
#[derive(Component)]
pub struct Bete {
    id: u32,
    but: Vec3,
    pause: f32,
    /// Départ du trajet en cours, pour l'arc de vol.
    de: Vec3,
    /// Encore dans l'œuf ? `None` tant que rien n'est dessiné.
    oeuf: Option<bool>,
}
#[derive(Component)]
pub struct Itineraire;
#[derive(Component)]
pub struct Jardinier;
#[derive(Component)]
pub struct Curseur;

/// L'eau, les fenêtres et le sol, dont le temps change l'aspect.
#[derive(Resource)]
pub struct Decor {
    sols: Handle<Sols>,
    murs: Handle<Murs>,
    herbe: Handle<Prairie>,
    eau: Handle<Onde>,
    voute: Handle<Voute>,
    cartes: Cartes,
}
#[derive(Component)]
pub struct Etang;
#[derive(Component)]
pub struct Horizon;
#[derive(Component)]
pub struct Lanterne;
/// Battant de la porte d'entrée.
#[derive(Component)]
pub struct Battant;

/// Biais du regard, depuis le sud.
const BIAIS: f32 = 0.38;

pub fn installer(
    mut commands: Commands,
    serveur: Res<AssetServer>,
    mut mailles: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut milieux: ResMut<Assets<ScatteringMedium>>,
    (mut matieres, mut sols, mut murs, mut feuillages, mut prairies, mut ondes, mut voutes): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<Sols>>, ResMut<Assets<Murs>>, ResMut<Assets<Feuillage>>, ResMut<Assets<Prairie>>, ResMut<Assets<Onde>>, ResMut<Assets<Voute>>),
) {
    let [couleurs, reliefs] = photos().map(|i| images.add(i));
    let cartes = Cartes {
        usage: images.add(carte(N, TextureFormat::Rgba8Unorm)),
        vivant: images.add(carte(N, TextureFormat::Rgba8Unorm)),
        relief: images.add(carte(N * sol::FIN + 1, TextureFormat::R32Float)),
        marche: images.add(carte(N, TextureFormat::R32Float)),
    };
    let temps = Temps::default();
    let decor = Decor {
        sols: sols.add(Sols { base: StandardMaterial::default(), extension: Terre { temps, couleurs: couleurs.clone(), reliefs: reliefs.clone(), usage: cartes.usage.clone(), vivant: cartes.vivant.clone(), marche: cartes.marche.clone() } }),
        murs: murs.add(Murs { base: StandardMaterial { double_sided: true, cull_mode: None, ..default() }, extension: Ouvre { temps, couleurs, reliefs } }),
        herbe: prairies.add(Prairie { base: StandardMaterial { perceptual_roughness: 0.75, reflectance: 0.25, cull_mode: None, ..default() }, extension: Herbe { temps, usage: cartes.usage.clone(), vivant: cartes.vivant.clone(), relief: cartes.relief.clone() } }),
        eau: ondes.add(Onde { base: StandardMaterial { alpha_mode: AlphaMode::Blend, ..default() }, extension: Eau { temps } }),
        voute: voutes.add(Voute::default()),
        cartes,
    };
    let vide = || Forme::default().maillage();
    let peint = decor.murs.clone();
    commands.spawn((Paysage, Mesh3d(mailles.add(vide())), MeshMaterial3d(decor.sols.clone())));
    commands.spawn((Horizon, NotShadowCaster, Mesh3d(mailles.add(vide())), MeshMaterial3d(decor.sols.clone())));
    commands.spawn((Etang, NotShadowCaster, Mesh3d(mailles.add(vide())), MeshMaterial3d(decor.eau.clone())));
    commands.spawn((Cultures, Mesh3d(mailles.add(vide())), MeshMaterial3d(peint.clone())));
    let verre = matieres.add(StandardMaterial { base_color: Color::srgba(0.82, 0.93, 0.92, 0.16), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.08, reflectance: 0.6, double_sided: true, cull_mode: None, ..default() });
    commands.spawn((Verriere, NotShadowCaster, Mesh3d(mailles.add(vide())), MeshMaterial3d(verre)));

    // L'herbe : des carrés identiques, tournés au hasard ; plus on est loin, moins de brins, mais plus larges.
    let degre = |a: f32, b: f32| bevy::camera::visibility::VisibilityRange { start_margin: a..a + if a > 0.0 { 6.0 } else { 0.0 }, end_margin: b..b + 6.0, use_aabb: false };
    let touffes = [(sol::herbe(9000, 1.0, 3), degre(0.0, 22.0)), (sol::herbe(4200, 1.7, 2), degre(22.0, 48.0)), (sol::herbe(1700, 3.0, 1), degre(48.0, 110.0))].map(|(m, d)| (mailles.add(m), d));
    let mut h = Hasard::graine(8);
    for y in 0..N / sol::TUILE {
        for x in 0..N / sol::TUILE {
            let c = |k: usize| (k as f32 + 0.5) * sol::TUILE as f32 - N as f32 / 2.0;
            let pied = Transform::from_xyz(c(x), 0.0, c(y)).with_rotation(quart((h.f() * 4.0) as u8));
            for (m, d) in &touffes {
                // Le shader pose les brins sur le relief : la boîte doit en couvrir toute la hauteur.
                commands.spawn((Prairiale, NotShadowCaster, bevy::camera::visibility::NoAutoAabb, bevy::camera::primitives::Aabb::from_min_max(Vec3::new(-4.5, 0.0, -4.5), Vec3::new(4.5, 18.0, 4.5)), Mesh3d(m.clone()), MeshMaterial3d(decor.herbe.clone()), pied, d.clone()));
            }
        }
    }
    commands.insert_resource(flore::planter_modeles(&serveur, &mut images, &mut feuillages));
    commands.init_resource::<flore::Plantations>();

    let trace = matieres.add(StandardMaterial { unlit: true, cull_mode: None, base_color: Color::srgba(1.0, 0.96, 0.82, 0.75), alpha_mode: AlphaMode::Blend, ..default() });
    commands.spawn((Itineraire, NotShadowCaster, Mesh3d(mailles.add(vide())), MeshMaterial3d(trace)));

    let j = commands.spawn((Jardinier, Transform::from_scale(Vec3::splat(1.15)), Visibility::Hidden)).id();
    incarner(&mut commands, &assembler(betes::jardinier(), &mut mailles), &peint, j);
    let mut b = Forme { couche: couche::PLANCHE, ..default() };
    // Charnière à gauche ; largeur et hauteur unité, ajustées à l'abri.
    b.bloc(0x6E4A2E, Vec3::X * 0.5, Vec3::new(1.0, 1.0, 0.06));
    b.couche = couche::UNI;
    b.bloc(0xB08A3E, Vec3::new(0.85, 0.45, 0.04), Vec3::new(0.09, 0.05, 0.05));
    commands.spawn((Battant, Mesh3d(mailles.add(b.maillage())), MeshMaterial3d(peint.clone()), Transform::default(), Visibility::Hidden));
    let corps = Espece::TOUTES.map(|e| assembler(betes::silhouette(e), &mut mailles));
    commands.insert_resource(Troupeau { peint, corps, oeuf: mailles.add(betes::oeuf()) });

    let halo = matieres.add(StandardMaterial { base_color: Color::srgb(1.0, 0.93, 0.72), alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, ..default() });
    commands.spawn((Curseur, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling, Mesh3d(mailles.add(vide())), MeshMaterial3d(halo), Visibility::Hidden));

    // Pluie et neige tombent autour de la caméra.
    let goutte = matieres.add(StandardMaterial { unlit: true, cull_mode: None, base_color: Color::srgba(0.8, 0.88, 0.95, 0.22), alpha_mode: AlphaMode::Blend, ..default() });
    commands.spawn((Averse, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling, Mesh3d(mailles.add(vide())), MeshMaterial3d(goutte), Transform::default(), Visibility::Hidden));
    commands.spawn((Dome, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling, Mesh3d(mailles.add(Sphere::new(1500.0).mesh().uv(48, 24))), MeshMaterial3d(decor.voute.clone()), Transform::default()));
    commands.insert_resource(decor);

    commands.insert_resource(GlobalAmbientLight { brightness: 0.0, ..default() });
    commands.insert_resource(DirectionalLightShadowMap { size: 2048 });
    commands.spawn(Atmosphere::earth(milieux.add(ScatteringMedium::earth(256, 256))));
    commands.spawn((
        Camera3d::default(),
        ShadowFilteringMethod::Gaussian,
        Msaa::Sample4,
        // La profondeur d'abord : on n'éclaire que les feuilles visibles.
        bevy::core_pipeline::prepass::DepthPrepass,
        Projection::Perspective(PerspectiveProjection { fov: 0.62, near: 0.2, far: 3000.0, ..default() }),
        // Une unité vaut un mètre et demi, et l'air du matin est un peu brumeux.
        AtmosphereSettings { aerial_view_lut_max_distance: 4000.0, ..default() },
        AtmosphereEnvironmentMapLight::default(),
        Exposure { ev100: 14.0 },
        Tonemapping::TonyMcMapface,
        ColorGrading { global: ColorGradingGlobal { post_saturation: 1.12, ..default() }, ..default() },
        Bloom { intensity: 0.06, ..Bloom::NATURAL },
        Transform::from_xyz(20.0, 25.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Soleil,
        DirectionalLight { shadow_maps_enabled: true, illuminance: 100_000.0, shadow_normal_bias: 1.2, ..default() },
        SunDisk::EARTH,
        // Le soleil voit aussi les silhouettes simplifiées qui portent l'ombre des arbres.
        bevy::camera::visibility::RenderLayers::from_layers(&[0, flore::OMBRES]),
        CascadeShadowConfigBuilder { num_cascades: 3, minimum_distance: 1.0, first_cascade_far_bound: 22.0, maximum_distance: 150.0, ..default() }.build(),
        Transform::from_xyz(-0.7, 1.1, 0.75).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((Lanterne, PointLight { color: Color::srgb(1.0, 0.62, 0.3), intensity: 0.0, range: 14.0, ..default() }, Transform::default()));
}

/// Un carré d'herbe.
#[derive(Component)]
pub struct Prairiale;

type Dessin = (u32, u32, u64);

/// Redessine ce qui a changé. Le terrain, plus lourd, seulement s'il a bougé.
pub fn dessiner(
    mut commands: Commands,
    jeu: Res<Jeu>,
    vue: Res<Vue>,
    decor: Res<Decor>,
    flore: Res<flore::Flore>,
    mut deja: ResMut<flore::Plantations>,
    mut fin: ResMut<Fin>,
    (mut mailles, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>),
    mut q: Query<(&mut Mesh3d, Has<Paysage>, Has<Cultures>, Has<Etang>, Has<Horizon>, Has<Verriere>), Or<(With<Paysage>, With<Cultures>, With<Etang>, With<Horizon>, With<Itineraire>, With<Verriere>)>>,
    lointains: Query<Entity, With<flore::Lointain>>,
    mut connu: Local<(Option<Dessin>, Option<(u32, Option<usize>, u64)>, Option<(u64, Biome, bool)>, u64)>,
) {
    let anneaux = Some((jeu.trace, vue.essai, vue.partie));
    let change = jeu.is_changed() || vue.is_changed();
    if !change && connu.1 == anneaux {
        return;
    }
    // Un ouvrage qui avance creuse ou nivelle le sol ; l'eau des mares monte et descend.
    let chantier = jeu.lieux.iter().fold(jeu.lieux.len() as u64, |h, b| h.wrapping_mul(0x0100_0000_01B3) ^ (b.reste as u64) << 8 ^ if b.genre.eau() { b.eau as u64 / 4 } else { 0 });
    // Le décor vit aussi : on le rafraîchit chaque jour.
    let dessin = Some((jeu.trace, jeu.jour, vue.partie));
    let neuf = connu.0 != dessin || connu.3 != chantier;
    if neuf {
        let r = sol::Relief::de(&jeu);
        flore::garnir(&mut commands, &jeu, &r, &flore, &mut deja);
        fin.0 = Some(r);
    }
    let Some(r) = &fin.0 else { return };
    if neuf || connu.1 != anneaux {
        let minutes = match vue.essai.filter(|_| jeu.abri.is_none()) {
            Some(porte) => champ(&jeu, &jeu.terrain.trajets(porte)),
            None => champ(&jeu, &jeu.maison),
        };
        r.cartographier(&jeu, &minutes, &decor.cartes, &mut images);
    }
    // La campagne ne change qu'avec le terrain de la partie, et l'hiver.
    let nu = jeu.saison() == Saison::Hiver && jeu.terrain.biome.climat().gel;
    let campagne = Some((vue.partie, jeu.terrain.biome, nu));
    let loin = connu.2 != campagne;
    if loin {
        lointains.iter().for_each(|e| commands.entity(e).despawn());
        flore::boiser(&mut commands, &jeu.terrain, nu, &flore);
    }
    for (mut m, est_sol, est_culture, est_eau, est_horizon, est_verre) in &mut q {
        let redessine = if est_horizon { loin } else if est_sol || est_eau { neuf } else { change };
        if !redessine {
            continue;
        }
        m.0 = mailles.add(match () {
            () if est_sol => r.maillage(),
            () if est_eau => r.eaux(&jeu),
            () if est_horizon => sol::horizon(&jeu.terrain),
            () if est_verre => verriere(&jeu),
            () if est_culture => ouvrages(&jeu, &vue),
            () => itineraire(&jeu, &fin),
        });
    }
    *connu = (dessin, anneaux, campagne, chantier);
}

// --- Animaux ----------------------------------------------------------------

/// Une patte, un bras ou une aile, qui bouge quand le corps avance.
#[derive(Component, Clone)]
pub struct Membre {
    pivot: Vec3,
    ampleur: f32,
    phase: f32,
    aile: bool,
}

/// Peau, poils et mouvement de chaque morceau.
type Corps = Vec<(Handle<Mesh>, Option<Handle<Mesh>>, Membre)>;

fn assembler(morceaux: Vec<betes::Morceau>, mailles: &mut Assets<Mesh>) -> Corps {
    morceaux.into_iter().map(|m| (mailles.add(m.maille), m.poils.map(|p| mailles.add(p)), Membre { pivot: m.pivot, ampleur: m.ampleur, phase: m.phase, aile: m.aile })).collect()
}

/// Donne un corps à une bête ; ses poils s'effacent au loin, où ils seraient plus fins qu'un pixel.
fn incarner(commands: &mut Commands, corps: &Corps, peint: &Handle<Murs>, pere: Entity) {
    for (m, poils, membre) in corps {
        let e = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(peint.clone()), Transform::from_translation(membre.pivot), membre.clone(), ChildOf(pere))).id();
        if let Some(p) = poils {
            commands.spawn((Mesh3d(p.clone()), MeshMaterial3d(peint.clone()), NotShadowCaster, bevy::camera::visibility::VisibilityRange { start_margin: 0.0..0.0, end_margin: 24.0..30.0, use_aabb: false }, ChildOf(e)));
        }
    }
}

/// Balance les membres de ceux qui se déplacent.
pub fn gesticuler(temps: Res<Time>, corps: Query<Ref<Transform>, Without<Membre>>, mut membres: Query<(&mut Transform, &Membre, &ChildOf)>, mut allure: Local<std::collections::HashMap<Entity, (Vec3, f32, f32)>>) {
    let dt = temps.delta_secs().max(1e-4);
    let mut vus = std::collections::HashSet::new();
    for (mut t, m, pere) in &mut membres {
        if m.ampleur == 0.0 {
            continue;
        }
        let Ok(c) = corps.get(pere.parent()) else { continue };
        let a = allure.entry(pere.parent()).or_insert((c.translation, 0.0, 0.0));
        if vus.insert(pere.parent()) {
            let v = c.translation.distance(a.0) / dt;
            a.0 = c.translation;
            a.1 += (v.min(4.0) - a.1) * (dt * 10.0).min(1.0);
            // Le pas suit le chemin parcouru : les pieds ne glissent pas.
            a.2 += a.1 * dt / c.scale.x.max(0.3) * 7.0;
        }
        let elan = (a.1 / 0.8).min(1.0);
        t.rotation = if m.aile {
            let bat = if a.1 > 0.6 { (temps.elapsed_secs() * 34.0).sin() * 0.9 } else { -1.2 };
            Quat::from_rotation_z(m.ampleur * bat)
        } else {
            Quat::from_rotation_x((a.2 + m.phase).sin() * m.ampleur * elan)
        };
        t.translation = m.pivot;
    }
    if allure.len() > 400 {
        allure.retain(|e, _| vus.contains(e));
    }
}

#[derive(Resource)]
pub struct Troupeau {
    peint: Handle<Murs>,
    corps: [Corps; 9],
    oeuf: Handle<Mesh>,
}

/// Là où vit une bête : un ouvrage, ou un gîte dans la nature.
#[derive(Clone, Copy)]
enum Foyer<'a> {
    Ouvrage(&'a Lieu),
    Gite(usize),
}

/// Prochain point de promenade d'une bête.
fn balade(jeu: &Jeu, fin: &Fin, foyer: Foyer, e: Espece, h: &mut Hasard) -> Vec3 {
    let mut tour = |r: f32| Vec2::from_angle(h.f() * std::f32::consts::TAU) * h.f().sqrt() * r;
    match foyer {
        // Sans clôture, les poules vont gratter alentour.
        Foyer::Ouvrage(b) if e == Espece::Poule && !b.cloture => {
            let v = tour(4.5);
            promenade(jeu, fin, centre(b) + Vec3::new(v.x, 0.0, v.y), 0.0).unwrap_or_else(|| centre(b))
        }
        Foyer::Ouvrage(b) => {
            let (l, p) = b.genre.plan().taille;
            let (part, haut) = match (e, b.genre) {
                (Espece::Poule, _) => (0.95, 0.02),
                (Espece::Poisson, Genre::Bassin) => (0.75, 0.3),
                (Espece::Poisson, _) => (0.6, 0.06),
                (Espece::Grenouille, _) => (1.0, 0.05),
                _ => (0.62, 0.0),
            };
            let v = tour(part);
            centre(b) + Vec3::new(v.x * l as f32 / 2.0, haut, v.y * p as f32 / 2.0)
        }
        Foyer::Gite(i) => {
            // Chacun son territoire : le renard parcourt presque tout le terrain.
            let v = tour(match e {
                Espece::Renard => 18.0,
                Espece::Oiseau => 12.0,
                Espece::Abeille => 9.0,
                Espece::Herisson => 8.0,
                _ => 6.5,
            });
            let bord = N as f32 / 2.0 - 0.5;
            let p = (place(i) + Vec3::new(v.x, 0.0, v.y)).clamp(Vec3::splat(-bord), Vec3::splat(bord));
            if !vole(e) {
                return promenade(jeu, fin, p, 0.0).unwrap_or_else(|| nid(jeu, fin, i, e));
            }
            if e == Espece::Abeille {
                return fin.poser(&jeu.terrain, p) + Vec3::Y * 0.75;
            }
            let m = N as f32 / 2.0;
            let case = (p.z + m) as usize * N + (p.x + m) as usize;
            // On ne traverse ni ouvrage ni rocher : à défaut, retour au gîte.
            match jeu.terrain.cases[case].sol {
                Sol::Arbre if e == Espece::Oiseau => fin.au_sol(&jeu.terrain, case) + Vec3::Y * 2.3,
                Sol::Herbe | Sol::Friche => fin.poser(&jeu.terrain, p) + Vec3::Y * if e == Espece::Oiseau { 0.12 } else { 0.0 },
                _ => nid(jeu, fin, i, e),
            }
        }
    }
}

fn vole(e: Espece) -> bool {
    matches!(e, Espece::Oiseau | Espece::Abeille)
}

/// But au sol, si l'on peut s'y tenir.
fn promenade(jeu: &Jeu, fin: &Fin, p: Vec3, haut: f32) -> Option<Vec3> {
    praticable(jeu, p).then(|| fin.poser(&jeu.terrain, p) + Vec3::Y * haut)
}

/// Un animal à pattes évite les ouvrages, les rochers, les troncs et l'eau.
fn praticable(jeu: &Jeu, p: Vec3) -> bool {
    let m = N as f32 / 2.0;
    let (x, y) = (p.x + m, p.z + m);
    (0.0..N as f32).contains(&x) && (0.0..N as f32).contains(&y) && matches!(jeu.terrain.cases[y as usize * N + x as usize].sol, Sol::Herbe | Sol::Friche | Sol::Fosse)
}

fn nid(jeu: &Jeu, fin: &Fin, i: usize, e: Espece) -> Vec3 {
    fin.au_sol(&jeu.terrain, i) + Vec3::Y * match e {
        Espece::Oiseau => 2.2,
        Espece::Abeille => 1.0,
        _ => 0.0,
    }
}

/// Fait apparaître les naissances, disparaître les morts, et vaquer les vivants.
pub fn animer(
    mut commands: Commands,
    temps: Res<Time>,
    jeu: Res<Jeu>,
    marche: Res<Marche>,
    troupeau: Res<Troupeau>,
    fin: Res<Fin>,
    mut hasard: Local<Option<Hasard>>,
    mut betes: Query<(Entity, &mut Bete, &mut Transform)>,
) {
    let h = hasard.get_or_insert_with(|| Hasard::graine(77));
    let nuit = heure(&marche) > 20.0 && heure(&marche) < 30.0;
    let mut vus = std::collections::HashSet::new();
    let eleves = jeu.lieux.iter().flat_map(|b| b.animaux.iter().map(move |a| (a.id, (a, Foyer::Ouvrage(b)))));
    let tous: std::collections::HashMap<u32, (&Animal, Foyer)> = eleves.chain(jeu.faune.iter().map(|s| (s.bete.id, (&s.bete, Foyer::Gite(s.gite))))).collect();
    let dt = temps.delta_secs();
    for (entite, mut bete, mut t) in &mut betes {
        let Some((a, foyer)) = tous.get(&bete.id) else {
            commands.entity(entite).despawn();
            continue;
        };
        vus.insert(bete.id);
        let oeuf = a.stade() == Age::Oeuf;
        if bete.oeuf != Some(oeuf) {
            // Éclosion : l'œuf laisse place au corps et à ses membres.
            bete.oeuf = Some(oeuf);
            commands.entity(entite).despawn_related::<Children>();
            if oeuf {
                commands.spawn((Mesh3d(troupeau.oeuf.clone()), MeshMaterial3d(troupeau.peint.clone()), ChildOf(entite)));
            } else {
                incarner(&mut commands, &troupeau.corps[a.espece as usize], &troupeau.peint, entite);
            }
        }
        let adulte = a.espece.moeurs().adulte;
        // La portée des lapins reste cachée au terrier.
        t.scale = Vec3::splat(match (oeuf, a.espece) {
            (true, Espece::Lapin) => 0.0,
            (true, _) => 1.0,
            _ => 0.4 + 0.75 * (a.age / adulte).min(1.0),
        });
        if oeuf {
            continue;
        }
        let oiseau = a.espece == Espece::Oiseau;
        // Le hérisson dort le jour, et tout l'hiver.
        if a.espece == Espece::Herisson && (!nuit || jeu.saison() == Saison::Hiver) {
            continue;
        }
        bete.pause -= dt;
        // La nuit, chacun rentre : les oiseaux au nid, les autres dorment sur place.
        if nuit && bete.pause <= 0.0 && !matches!(a.espece, Espece::Lapin | Espece::Grenouille | Espece::Herisson | Espece::Renard) {
            match foyer {
                Foyer::Gite(i) if bete.but != nid(&jeu, &fin, *i, a.espece) => (bete.de, bete.but) = (t.translation, nid(&jeu, &fin, *i, a.espece)),
                Foyer::Gite(_) => {}
                // Les poules rentrent se percher.
                Foyer::Ouvrage(b) if a.espece == Espece::Poule && t.translation.distance(centre(b)) > 1.5 => bete.but = centre(b),
                Foyer::Ouvrage(_) => continue,
            }
        }
        let vers = (bete.but - t.translation).with_y(0.0);
        if bete.pause > 0.0 {
            continue;
        }
        if vers.length() < 0.06 {
            t.translation = bete.but;
            if !(nuit && vole(a.espece)) {
                bete.de = bete.but;
                bete.but = balade(&jeu, &fin, *foyer, a.espece, h);
            }
            bete.pause = 0.4 + 2.5 * h.f();
            continue;
        }
        let allure = match (a.espece, a.stade()) {
            (Espece::Oiseau, _) => 4.5,
            (Espece::Lapin, Age::Vieux) => 1.0,
            (Espece::Lapin, _) => 2.2,
            (Espece::Renard, _) => 2.6,
            (Espece::Abeille, _) => 2.4,
            (_, Age::Vieux) => 0.35,
            _ => 0.8,
        };
        t.rotation = Quat::from_rotation_y(vers.x.atan2(vers.z));
        let pas = vers.normalize() * (allure * dt).min(vers.length());
        // Un obstacle devant : on change d'avis, sauf si l'on en sort.
        let marcheur = matches!(foyer, Foyer::Gite(_)) && !vole(a.espece);
        if marcheur && praticable(&jeu, t.translation) && !praticable(&jeu, t.translation + vers.normalize() * 0.3) {
            bete.but = balade(&jeu, &fin, *foyer, a.espece, h);
            bete.pause = 0.2;
            continue;
        }
        t.translation += pas;
        let phase = temps.elapsed_secs() * 7.0 + a.id as f32;
        if oiseau {
            let total = (bete.but - bete.de).with_y(0.0).length().max(0.1);
            let part = 1.0 - (vers.length() / total).min(1.0);
            t.translation.y = bete.de.y + (bete.but.y - bete.de.y) * part + (part * std::f32::consts::PI).sin() * (0.8 + total * 0.18);
        } else if a.espece == Espece::Abeille {
            t.translation.y = fin.poser(&jeu.terrain, t.translation).y + 0.75 + (phase * 0.6).sin() * 0.18;
        } else if matches!(foyer, Foyer::Gite(_)) {
            let bond = match a.espece {
                Espece::Lapin => 0.22,
                Espece::Renard => 0.06,
                _ => 0.02,
            };
            t.translation = fin.poser(&jeu.terrain, t.translation) + Vec3::Y * phase.sin().abs() * bond;
        } else if a.espece == Espece::Poule {
            let Foyer::Ouvrage(b) = foyer else { continue };
            let sol = fin.poser(&jeu.terrain, t.translation).y;
            let d = (t.translation - centre(b)).abs();
            let (l, p) = b.taille();
            t.translation.y = if d.x < l as f32 / 2.0 && d.z < p as f32 / 2.0 { b.niveau + 0.02 } else { sol };
        } else {
            let saut = if a.espece == Espece::Grenouille { phase.sin().abs() * 0.18 } else { 0.0 };
            t.translation.y = bete.but.y + saut;
        }
    }
    for (id, (a, foyer)) in tous.iter().filter(|(id, _)| !vus.contains(id)) {
        let ici = match foyer {
            Foyer::Gite(i) => nid(&jeu, &fin, *i, a.espece),
            f => balade(&jeu, &fin, *f, a.espece, h),
        };
        commands.spawn((Bete { id: *id, but: ici, pause: 3.0 * h.f(), de: ici, oeuf: None }, Transform::from_translation(ici), Visibility::default()));
    }
}

/// Point regardé, distance et tour, visés puis rejoints en douceur.
#[derive(Clone, Copy)]
pub struct Regard(Vec3, f32, f32);
/// Point du jardin que la caméra regarde.
#[derive(Resource, Default)]
pub struct Cible(pub Vec3);

pub fn camera(
    temps: Res<Time<Real>>,
    touches: Res<ButtonInput<KeyCode>>,
    molette: Res<AccumulatedMouseScroll>,
    vue: Res<Vue>,
    (jeu, fin): (Res<Jeu>, Res<Fin>),
    camera: Single<&mut Transform, With<Camera3d>>,
    mut centre: ResMut<Cible>,
    mut but: Local<Option<[Regard; 2]>>,
) {
    let mut t = camera.into_inner();
    let depart = Regard(Vec3::new(1.5, 0.0, 1.5), 34.0, 0.0);
    let [vise, ici] = but.get_or_insert([depart; 2]);
    #[cfg(feature = "demo")]
    if let Some([x, z, d, tour]) = vue.cadre {
        *vise = Regard(Vec3::new(x, 0.0, z), d, tour);
        *ici = *vise;
    }
    let dt = temps.delta_secs().min(0.1);
    let axe = |plus: [KeyCode; 2], moins: [KeyCode; 2]| touches.any_pressed(plus) as i8 as f32 - touches.any_pressed(moins) as i8 as f32;
    let avant = Quat::from_rotation_y(ici.2) * Vec3::new(BIAIS, 0.0, 1.0).normalize();
    let mut cible = *vise;
    if vue.ecran == Ecran::Menu {
        // Le terrain tourne lentement derrière le menu.
        ici.2 = (ici.2 + dt * 0.04 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        cible = Regard(Vec3::Y.cross(avant) * -5.0, 30.0, ici.2);
        *vise = depart;
    } else if !vue.carnet && !vue.aide {
        // Positions physiques : ZQSD, puis A et E, sur un clavier AZERTY.
        let dx = axe([KeyCode::KeyD, KeyCode::ArrowRight], [KeyCode::KeyA, KeyCode::ArrowLeft]);
        let dz = axe([KeyCode::KeyS, KeyCode::ArrowDown], [KeyCode::KeyW, KeyCode::ArrowUp]);
        vise.2 += (touches.just_pressed(KeyCode::KeyE) as i8 - touches.just_pressed(KeyCode::KeyQ) as i8) as f32 * std::f32::consts::FRAC_PI_4;
        let bord = N as f32 / 2.0 - 2.0;
        vise.0 = (vise.0 + (Vec3::Y.cross(avant) * dx + avant * dz) * vise.1 * 0.6 * dt).clamp(Vec3::splat(-bord), Vec3::splat(bord));
        vise.1 = (vise.1 * (1.0 - molette.delta.y.clamp(-3.0, 3.0) * 0.09)).clamp(6.0, 120.0);
        cible = *vise;
    }
    let k = 1.0 - (-10.0 * dt).exp();
    *ici = Regard(ici.0.lerp(cible.0, k), ici.1 + (cible.1 - ici.1) * k, ici.2 + (cible.2 - ici.2) * k);
    // De près, on est dans le jardin, le ciel devant soi ; de loin, on le survole.
    let part = ((ici.1 / 6.0).ln() / 20f32.ln()).clamp(0.0, 1.0);
    let hausse = if vue.ecran == Ecran::Menu { 0.2 } else { 0.2 + 0.78 * part.powf(0.8) };
    let point = fin.poser(&jeu.terrain, ici.0) + Vec3::Y * 0.8;
    centre.0 = point;
    let mut oeil = point + (avant * hausse.cos() + Vec3::Y * hausse.sin()) * ici.1;
    oeil.y = oeil.y.max(fin.poser(&jeu.terrain, oeil).y + 1.3);
    // Tout près, le regard se relève vers l'horizon.
    *t = Transform::from_translation(oeil).looking_at(point + Vec3::Y * ici.1 * 0.10 * (1.0 - part), Vec3::Y);
}

/// Aligne une bête de chaque espèce devant l'objectif (`CERCLES_DEMO_BETES=x,z`).
#[cfg(feature = "demo")]
pub fn exposer(mut commands: Commands, temps: Res<Time<Real>>, troupeau: Option<Res<Troupeau>>, fin: Res<Fin>, jeu: Res<Jeu>, mut fait: Local<bool>) {
    let (Ok(ou), Some(tr)) = (std::env::var("CERCLES_DEMO_BETES"), troupeau) else { return };
    if *fait || temps.elapsed_secs() < 3.0 {
        return;
    }
    *fait = true;
    let v: Vec<f32> = ou.split(',').filter_map(|v| v.parse().ok()).collect();
    for (k, corps) in tr.corps.iter().enumerate() {
        let p = Vec3::new(v[0] + (k % 5) as f32 * 0.8 - 1.6, 0.0, v[1] + (k / 5) as f32 * 0.9);
        let e = commands.spawn((Transform::from_translation(fin.poser(&jeu.terrain, p) + Vec3::Y * 0.12).with_rotation(Quat::from_rotation_y(1.0)), Visibility::default())).id();
        incarner(&mut commands, corps, &tr.peint, e);
    }
}

/// Coupe des effets pour mesurer leur coût : `CERCLES_DEMO_SANS=herbe;ombres,flore;reflets`, une liste par vue.
#[cfg(feature = "demo")]
#[allow(clippy::type_complexity)]
pub fn couper(mut commands: Commands, vue: Res<Vue>, mut connu: Local<Option<f32>>, mut rang: Local<usize>, camera: Single<(Entity, &mut Msaa), With<Camera3d>>, mut soleil: Single<&mut DirectionalLight, With<Soleil>>, mut herbes: Query<&mut Visibility, With<Prairiale>>, mut plantes: Query<&mut Visibility, (With<MeshMaterial3d<Feuillage>>, Without<Prairiale>)>) {
    let Ok(sans) = std::env::var("CERCLES_DEMO_SANS") else { return };
    let Some(cadre) = vue.cadre else { return };
    if *connu == Some(cadre[3]) {
        return;
    }
    if connu.replace(cadre[3]).is_some() {
        *rang += 1;
    }
    let sans = sans.split(';').nth(*rang).unwrap_or_default();
    println!("[demo] vue {} sans : {sans}", *rang);
    let montre = |nom: &str| if sans.contains(nom) { Visibility::Hidden } else { Visibility::Inherited };
    let (e, mut m) = camera.into_inner();
    herbes.iter_mut().for_each(|mut v| *v = montre("herbe"));
    plantes.iter_mut().for_each(|mut v| *v = montre("flore"));
    soleil.shadow_maps_enabled = !sans.contains("ombres");
    *m = if sans.contains("lisse") { Msaa::Off } else if sans.contains("deux") { Msaa::Sample2 } else { Msaa::Sample4 };
    commands.entity(e).insert(if sans.contains("doux") { ShadowFilteringMethod::Hardware2x2 } else { ShadowFilteringMethod::Gaussian });
    if sans.contains("reflets") {
        commands.entity(e).remove::<AtmosphereEnvironmentMapLight>();
    } else {
        commands.entity(e).insert(AtmosphereEnvironmentMapLight::default());
    }
}

/// Cache la scène au lancement.
#[derive(Component)]
pub struct Voile;
/// Le moteur a-t-il fini de préparer ses shaders ?
#[derive(Resource, Clone, Default)]
pub struct Shaders(std::sync::Arc<std::sync::atomic::AtomicBool>);

/// Surveille, côté rendu, les shaders en attente.
pub fn guetter(app: &mut App) {
    use bevy::render::{Render, RenderApp, render_resource::PipelineCache};
    let s = Shaders::default();
    app.insert_resource(s.clone());
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.insert_resource(s).add_systems(Render, |cache: Res<PipelineCache>, s: Res<Shaders>| s.0.store(cache.waiting_pipelines().next().is_none(), std::sync::atomic::Ordering::Relaxed));
    }
}

/// Lève le voile quand le décor est chargé et les shaders prêts, ou au bout de quinze secondes.
pub fn lever(mut commands: Commands, temps: Res<Time<Real>>, serveur: Res<AssetServer>, flore: Res<flore::Flore>, shaders: Res<Shaders>, voile: Option<Single<(Entity, &mut BackgroundColor, Option<&Children>), With<Voile>>>, mut calme: Local<u32>, mut clair: Local<f32>) {
    let Some(voile) = voile else { return };
    let (e, mut fond, mots) = voile.into_inner();
    if *calme < 10 {
        // Dix images de suite sans rien en attente : les derniers venus sont dessinés.
        let pret = shaders.0.load(std::sync::atomic::Ordering::Relaxed) && flore.prete(&serveur);
        *calme = if temps.elapsed_secs() > 15.0 { 10 } else if pret { *calme + 1 } else { 0 };
        if *calme == 10 {
            mots.into_iter().flatten().for_each(|m| commands.entity(*m).despawn());
            #[cfg(feature = "demo")]
            println!("[demo] décor prêt en {:.1} s", temps.elapsed_secs());
        }
        return;
    }
    *clair += temps.delta_secs().min(0.05) / 0.8;
    fond.0.set_alpha(1.0 - clair.min(1.0));
    if *clair >= 1.0 {
        commands.entity(e).despawn();
    }
}

/// Applique le réglage de qualité.
pub fn lisser(vue: Res<Vue>, mut commands: Commands, camera: Single<(Entity, &mut Msaa), With<Camera3d>>, soleil: Single<Entity, With<Soleil>>, mut ombres: ResMut<DirectionalLightShadowMap>, mut herbes: Query<&mut Visibility, With<Prairiale>>, mut connu: Local<Option<bool>>) {
    if *connu == Some(vue.rapide) {
        return;
    }
    *connu = Some(vue.rapide);
    let (e, mut m) = camera.into_inner();
    *m = if vue.rapide { Msaa::Off } else { Msaa::Sample4 };
    ombres.size = if vue.rapide { 1024 } else { 2048 };
    commands.entity(*soleil).insert(CascadeShadowConfigBuilder { num_cascades: if vue.rapide { 1 } else { 3 }, minimum_distance: 1.0, first_cascade_far_bound: 22.0, maximum_distance: if vue.rapide { 70.0 } else { 150.0 }, ..default() }.build());
    commands.entity(e).insert(if vue.rapide { ShadowFilteringMethod::Hardware2x2 } else { ShadowFilteringMethod::Gaussian });
    for mut v in &mut herbes {
        *v = if vue.rapide { Visibility::Hidden } else { Visibility::Inherited };
    }
}

/// Secondes du crépuscule à l'aube.
const DUREE_NUIT: f32 = 4.0;
/// Secondes pour passer la porte, et moment de la nuit où l'on ressort.
const DUREE_ENTREE: f32 = 0.9;
const LEVER: f32 = 0.8;

#[derive(Component)]
pub struct Soleil;

/// Heure du jour d'après l'avancement : matin au moment de préparer, soir au retour.
fn heure(m: &Marche) -> f32 {
    match m.nuit {
        _ if !m.en_cours => 8.5,
        Some(n) => 19.0 + 13.5 * n,
        None => 8.5 + 10.5 * m.faits as f32 / m.total.max(1) as f32,
    }
}

/// Soleil d'est en ouest, puis lune ; exposition, brume, et une lanterne à la porte.
pub fn eclairer(
    temps: Res<Time>,
    (marche, jeu, vue, fin): (Res<Marche>, Res<Jeu>, Res<Vue>, Res<Fin>),
    (decor, flore): (Res<Decor>, Res<flore::Flore>),
    astre: Single<(&mut Transform, &mut DirectionalLight), With<Soleil>>,
    lanterne: Single<(&mut Transform, &mut PointLight), (With<Lanterne>, Without<Soleil>)>,
    mut exposition: Single<&mut Exposure>,
    mut ambiance: ResMut<GlobalAmbientLight>,
    (mut sols, mut murs, mut feuillages, mut prairies, mut ondes, mut voutes): (ResMut<Assets<Sols>>, ResMut<Assets<Murs>>, ResMut<Assets<Feuillage>>, ResMut<Assets<Prairie>>, ResMut<Assets<Onde>>, ResMut<Assets<Voute>>),
    mut lisse: Local<Option<f32>>,
    mut voile: Local<f32>,
    mut connu: Local<Option<[i32; 24]>>,
) {
    // Rattrape l'heure visée sans saut, sauf quand la nuit est passée.
    let vise = heure(&marche);
    #[cfg(feature = "demo")]
    let vise = vue.heure.unwrap_or(vise);
    let h = lisse.get_or_insert(vise);
    *h = if vise < *h { vise } else { *h + (vise - *h) * (temps.delta_secs() * 5.0).min(1.0) };
    let angle = (*h - 6.0) / 12.0 * std::f32::consts::PI;
    let haut = angle.sin();
    let jour = ((haut + 0.02) / 0.3).clamp(0.0, 1.0);
    let genre = jeu.nuage();
    let c = genre.couverture();
    *voile += (c - *voile) * (temps.delta_secs() * 1.5).min(1.0);

    let (mut t, mut soleil) = astre.into_inner();
    // Le soleil d'hiver reste bas ; la lune passe par le même chemin.
    let zenith = match jeu.saison() {
        Saison::Hiver => 0.62,
        Saison::Ete => 1.25,
        _ => 0.95,
    };
    let vers = Vec3::new(angle.cos() * haut.signum(), haut.abs().max(0.05) * zenith, 0.55).normalize();
    *t = Transform::from_translation(vers).looking_at(Vec3::ZERO, Vec3::Y);
    let force = (haut.abs() / 0.12).min(1.0);
    soleil.illuminance = if haut > 0.0 { 105_000.0 * (1.0 - 0.72 * *voile) } else { 260.0 * (1.0 - 0.5 * *voile) } * force.max(0.02);
    soleil.color = if haut > 0.0 { Color::srgb(1.0, 0.965, 0.91) } else { Color::srgb(0.72, 0.82, 1.0) };
    // L'œil s'habitue à l'obscurité.
    exposition.ev100 = 5.7 + (13.7 - 0.9 * *voile - 5.7) * jour.powf(0.6);
    // Entre chien et loup : le ciel éclaire encore, sans soleil direct.
    let entre = (1.0 - ((haut + 0.08) / 0.26).abs()).max(0.0);
    let eclair = if jeu.meteo == Meteo::Orage { (1.0 - temps.elapsed_secs() % 9.0 / 0.4).max(0.0) } else { 0.0 };
    ambiance.color = Color::srgb(0.86 - 0.1 * entre, 0.92 - 0.06 * entre, 1.0);
    ambiance.brightness = 20.0 + 260.0 * entre + jour * (900.0 + 5200.0 * *voile) + 9000.0 * eclair;

    let (mut lieu, mut lampe) = lanterne.into_inner();
    lieu.translation = fin.au_sol(&jeu.terrain, jeu.porte) + Vec3::Y * 1.3;
    lampe.intensity = if jeu.abri.is_some() { 26_000.0 * (1.0 - jour) } else { 0.0 };

    // Voûte : une forme et une épaisseur par genre de nuage.
    let (echelle, bord, etire, epais, etage) = match genre {
        Nuage::Pur => (1.0, 0.3, 1.0, 0.5, 1.0),
        Nuage::Cirrus => (0.7, 0.6, 5.0, 0.15, 1.6),
        Nuage::Cirrocumulus => (3.6, 0.35, 1.0, 0.2, 1.6),
        Nuage::Cirrostratus => (0.35, 0.9, 2.0, 0.2, 1.4),
        Nuage::Altocumulus => (2.2, 0.28, 1.2, 0.6, 1.2),
        Nuage::Altostratus => (0.5, 0.7, 1.6, 0.9, 1.0),
        Nuage::Nimbostratus => (0.6, 0.6, 1.3, 2.4, 0.8),
        Nuage::Stratocumulus => (1.2, 0.3, 1.3, 1.3, 0.9),
        Nuage::Stratus => (0.4, 0.8, 1.4, 1.2, 0.7),
        Nuage::Cumulus => (1.1, 0.16, 1.0, 1.1, 0.9),
        Nuage::Cumulonimbus => (0.7, 0.22, 1.0, 3.2, 0.8),
    };
    if let Some(mut v) = voutes.get_mut(&decor.voute) {
        v.forme = Vec4::new(if genre == Nuage::Pur { 0.03 } else { 0.25 + 0.75 * *voile }, echelle, bord, etire);
        let rouge = Vec3::new(1.0, 0.55, 0.3).lerp(Vec3::ONE, (haut / 0.35).clamp(0.0, 1.0));
        v.soleil = (rouge * if haut > 0.0 { 21_000.0 * force } else { 42.0 }).extend(epais);
        v.ciel = (Vec3::new(0.78, 0.88, 1.0) * (6.0 + 5_200.0 * jour * (1.0 - 0.35 * *voile))).extend(etage);
        v.vers = vers.extend(eclair);
    }

    // Ce que la saison et le temps changent aux matières.
    let saison = jeu.saison();
    let gel = jeu.terrain.biome.climat().gel;
    let neige = match (saison, jeu.meteo) {
        (Saison::Hiver, _) if gel => 1.0,
        (_, Meteo::Gel) => 0.55,
        _ => 0.0,
    };
    let vent = match jeu.meteo {
        Meteo::Orage => 2.4,
        Meteo::Pluie => 1.4,
        Meteo::Canicule => 0.5,
        _ => 0.9,
    };
    let [herbe, friche, feuille] = palette(jeu.terrain.biome, saison);
    let limites = jeu.abri.is_some() || vue.essai.is_some();
    let neuf = Temps {
        herbe: herbe.extend(1.0),
        friche: friche.extend(1.0),
        feuille: feuille.extend(1.0),
        etat: Vec4::new(neige, vent, *voile, if jeu.meteo.mouille() { 1.0 } else { 0.0 }),
        vue: Vec4::new(vue.zones as u8 as f32, if limites { if vue.zones || vue.essai.is_some() { 1.0 } else { 0.55 } } else { 0.0 }, 1.6 * (1.0 - jour), 0.0),
    };
    let mut cle = [0; 24];
    for (k, v) in [neuf.herbe, neuf.friche, neuf.feuille, neuf.etat, neuf.vue].iter().flat_map(|v| v.to_array()).enumerate() {
        cle[k] = (v * 100.0) as i32;
    }
    // Refaire une matière coûte : seulement quand un écart se verrait.
    if *connu == Some(cle) {
        return;
    }
    *connu = Some(cle);
    if let Some(mut m) = sols.get_mut(&decor.sols) {
        m.extension.temps = neuf;
    }
    if let Some(mut m) = murs.get_mut(&decor.murs) {
        m.extension.temps = neuf;
    }
    if let Some(mut m) = prairies.get_mut(&decor.herbe) {
        m.extension.temps = neuf;
    }
    if let Some(mut m) = ondes.get_mut(&decor.eau) {
        m.extension.temps = neuf;
    }
    for h in flore.matieres() {
        if let Some(mut m) = feuillages.get_mut(h) {
            m.extension.temps = neuf;
        }
    }
}

// --- Ciel -------------------------------------------------------------------

#[derive(Component)]
pub struct Averse;
/// La voûte des nuages, centrée sur la caméra.
#[derive(Component)]
pub struct Dome;

/// Hauteur d'une tuile de pluie, qui se répète en tombant.
const TUILE: f32 = 16.0;

fn averse(neige: bool) -> Mesh {
    let mut f = Forme { cotes: 4, ..default() };
    let g = |s: usize| ((s as f32 * 12.9898).sin() * 43758.547).fract().abs();
    for s in 0..2600 {
        // Plus serré près de l'œil, où l'on voit chaque goutte.
        let r = 5.0 + 27.0 * g(s * 3 + 1).powf(0.8);
        let a = g(s * 7 + 2) * std::f32::consts::TAU;
        let o = Vec3::new(a.cos() * r, g(s * 11 + 3) * TUILE - TUILE, a.sin() * r);
        let cote = Vec3::new(-a.sin(), 0.0, a.cos());
        for t in [0.0, TUILE] {
            let p = o + Vec3::Y * t;
            if neige {
                let (u, v) = (cote * 0.022, Vec3::Y * 0.022);
                f.face(0xFFFFFF, &[p - u, p - v, p + u, p + v], Vec3::Y);
            } else {
                let u = cote * 0.0045;
                let bas = p + Vec3::new(0.06, 0.55, 0.0);
                f.face(0xFFFFFF, &[p - u, p + u, bas + u, bas - u], Vec3::Y);
            }
        }
    }
    f.maillage()
}

/// Pluie ou neige autour de l'œil, et voûte qui le suit.
pub fn peindre_ciel(
    temps: Res<Time>,
    (jeu, vue): (Res<Jeu>, Res<Vue>),
    mut mailles: ResMut<Assets<Mesh>>,
    camera: Single<&Transform, (With<Camera3d>, Without<Averse>, Without<Dome>)>,
    chute: Single<(&mut Transform, &mut Mesh3d, &mut Visibility), (With<Averse>, Without<Dome>)>,
    mut dome: Single<&mut Transform, With<Dome>>,
    mut connu: Local<Option<Meteo>>,
) {
    dome.translation = camera.translation;
    let (mut t, mut m, mut v) = chute.into_inner();
    let neige = jeu.meteo == Meteo::Gel;
    if *connu != Some(jeu.meteo) && (jeu.meteo.mouille() || neige) {
        m.0 = mailles.add(averse(neige));
    }
    *connu = Some(jeu.meteo);
    v.set_if_neq(if (jeu.meteo.mouille() || neige) && vue.ecran == Ecran::Jeu { Visibility::Visible } else { Visibility::Hidden });
    let vitesse = match jeu.meteo {
        Meteo::Orage => 24.0,
        Meteo::Pluie => 17.0,
        _ => 1.3,
    };
    let s = temps.elapsed_secs();
    let derive = if neige { Vec3::new((s * 0.5).sin() * 0.5, 0.0, (s * 0.37).cos() * 0.4) } else { Vec3::ZERO };
    t.translation = camera.translation + derive - Vec3::Y * ((s * vitesse) % TUILE - TUILE / 2.0);
}

/// Un point à l'intérieur de l'abri, juste derrière la porte.
fn dedans(jeu: &Jeu) -> Vec3 {
    let Some((a, coin, rot)) = jeu.abri else { return Vec3::ZERO };
    milieu(coin, tourner(a.plan().taille, rot)) + quart(rot) * Vec3::Z * (embrasure(a).2 - 0.45) + Vec3::Y * jeu.niveau_abri
}

/// Ouvre la porte quand le jardinier passe.
pub fn ouvrir(temps: Res<Time>, jeu: Res<Jeu>, marche: Res<Marche>, battant: Single<(&mut Transform, &mut Visibility), With<Battant>>, mut ouverture: Local<f32>) {
    let (mut t, mut v) = battant.into_inner();
    let Some((a, coin, rot)) = jeu.abri.filter(|_| jeu.abri_reste <= 0.0) else {
        *v = Visibility::Hidden;
        return;
    };
    *v = Visibility::Visible;
    let passe = marche.en_cours && (marche.entree > 0.0 && marche.nuit.is_none() || marche.nuit.is_some_and(|n| n > LEVER - 0.04));
    *ouverture += (passe as u8 as f32 - *ouverture) * (temps.delta_secs() * 9.0).min(1.0);
    let (l, h, z) = embrasure(a);
    let o = milieu(coin, tourner(a.plan().taille, rot)) + Vec3::Y * jeu.niveau_abri;
    t.translation = o + quart(rot) * Vec3::new(-l / 2.0, 0.0, z);
    t.rotation = quart(rot) * Quat::from_rotation_y(-1.9 * *ouverture);
    t.scale = Vec3::new(l, h, 1.0);
}

/// Déroule la tournée : marche, travail à chaque bac, retour, nuit.
pub fn marcher(temps: Res<Time>, fin: Res<Fin>, mut marche: ResMut<Marche>, mut jeu: ResMut<Jeu>, jardinier: Single<(&mut Transform, &mut Visibility), With<Jardinier>>) {
    let (mut t, mut visible) = jardinier.into_inner();
    if !marche.en_cours {
        if jeu.is_changed() {
            t.translation = fin.au_sol(&jeu.terrain, jeu.porte);
            *visible = if jeu.abri.is_some() { Visibility::Visible } else { Visibility::Hidden };
        }
        return;
    }
    let mut dt = temps.delta_secs();
    while dt > 0.0 {
        if marche.pause > 0.0 {
            let d = dt.min(marche.pause);
            marche.pause -= d;
            dt -= d;
            continue;
        }
        let Some(troncon) = marche.troncons.first() else {
            // On rentre d'abord chez soi.
            let (seuil, lit) = (fin.au_sol(&jeu.terrain, jeu.porte), dedans(&jeu));
            if marche.animer && marche.nuit.is_none() && marche.entree < 1.0 {
                marche.entree = (marche.entree + dt / DUREE_ENTREE).min(1.0);
                t.translation = seuil.lerp(lit, marche.entree);
                let vers = lit - seuil;
                t.rotation = Quat::from_rotation_y(vers.x.atan2(vers.z));
                return;
            }
            // Le soir tombe ; le jour change au cœur de la nuit.
            let nuit = marche.nuit.get_or_insert(0.0);
            let avant = *nuit;
            *nuit += dt / DUREE_NUIT;
            let fin = *nuit >= 1.0 || !marche.animer;
            if avant < 0.5 && (fin || marche.nuit.is_some_and(|n| n >= 0.5)) {
                jeu.finir_jour();
            }
            let sortie = if fin { 1.0 } else { (marche.nuit.unwrap_or(1.0) - LEVER) / (1.0 - LEVER) };
            *visible = if sortie < 0.0 { Visibility::Hidden } else { Visibility::Visible };
            t.translation = lit.lerp(seuil, sortie.clamp(0.0, 1.0));
            let vers = seuil - lit;
            t.rotation = Quat::from_rotation_y(vers.x.atan2(vers.z));
            marche.en_cours = !fin;
            return;
        };
        if marche.pas + 1 >= troncon.len() {
            marche.troncons.remove(0);
            marche.pas = 0;
            if let Some(k) = marche.visites.pop() {
                marche.pause = 0.35 + jeu.travaux(k).minutes() * 0.035;
                jeu.visiter(k);
            }
            continue;
        }
        let (arrivee, i) = (place(troncon[marche.pas + 1]), troncon[marche.pas + 1]);
        let vitesse = if jeu.terrain.cases[i].sentier.is_some() { 14.0 } else { 7.0 };
        let vers = arrivee - t.translation.with_y(0.0);
        let d = vers.length();
        if d > 0.01 {
            t.rotation = Quat::from_rotation_y(vers.x.atan2(vers.z));
        }
        if d <= vitesse * dt {
            t.translation = fin.poser(&jeu.terrain, arrivee);
            marche.pas += 1;
            marche.faits += 1;
            dt -= d / vitesse;
        } else {
            t.translation += vers / d * vitesse * dt;
            t.translation = fin.poser(&jeu.terrain, t.translation) + Vec3::Y * (temps.elapsed_secs() * 16.0).sin().abs() * 0.12;
            return;
        }
    }
}
