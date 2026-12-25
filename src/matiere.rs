//! Matières du décor : sols et matériaux photographiés, feuillages, herbe, eau et ciel.

use crate::{biomes::Biome, simulation::Saison};
use bevy::{
    asset::{RenderAssetUsages, io::file::FileAssetReader},
    image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
    shader::ShaderRef,
};
use std::path::PathBuf;

pub type Sols = ExtendedMaterial<StandardMaterial, Terre>;
pub type Murs = ExtendedMaterial<StandardMaterial, Ouvre>;
pub type Feuillage = ExtendedMaterial<StandardMaterial, Vegetal>;
pub type Prairie = ExtendedMaterial<StandardMaterial, Herbe>;
pub type Onde = ExtendedMaterial<StandardMaterial, Eau>;

/// Couches photographiées, dans l'ordre de `outils/forge.py`.
pub mod couche {
    pub const HERBE: u8 = 0;
    pub const LABOUR: u8 = 4;
    pub const MOUSSE: u8 = 6;
    pub const PLANCHE: u8 = 11;
    pub const BARDAGE: u8 = 12;
    pub const TUILE: u8 = 13;
    pub const CHAUME: u8 = 14;
    pub const ENDUIT: u8 = 15;
    pub const PIERRE: u8 = 16;
    pub const TOLE: u8 = 17;
    pub const GALET: u8 = 19;
    /// Sans photo : couleur unie et mate.
    pub const UNI: u8 = 30;
    /// Vitre d'une fenêtre, éclairée la nuit.
    pub const VITRE: u8 = 31;
    pub const NOMBRE: usize = 20;
}

/// Ce que le temps qu'il fait change partout.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct Temps {
    /// Teintes de l'herbe, de la friche, et des feuillages.
    pub herbe: Vec4,
    pub friche: Vec4,
    pub feuille: Vec4,
    /// Neige, vent, couverture nuageuse, mouillé.
    pub etat: Vec4,
    /// Vue des zones, tracé des limites, lumière aux fenêtres, vieil or des feuilles.
    pub vue: Vec4,
}

impl Default for Temps {
    fn default() -> Self {
        Self { herbe: Vec4::ONE, friche: Vec4::ONE, feuille: Vec4::ONE, etat: Vec4::ZERO, vue: Vec4::ZERO }
    }
}

/// Couleurs réfléchies mesurables dehors : bien plus sombres et ternes qu'un vert de dessin.
pub fn palette(b: Biome, s: Saison) -> [Vec3; 3] {
    let v = |r: f32, g: f32, b: f32| Vec3::new(r, g, b);
    let (herbe, friche, feuille) = match (b, s) {
        (Biome::Tempere, Saison::Printemps) => (v(0.080, 0.135, 0.028), v(0.105, 0.130, 0.042), v(1.05, 1.15, 0.8)),
        (Biome::Tempere, Saison::Ete) => (v(0.110, 0.135, 0.036), v(0.160, 0.145, 0.060), v(0.85, 0.92, 0.75)),
        (Biome::Tempere, Saison::Automne) => (v(0.120, 0.120, 0.040), v(0.170, 0.125, 0.055), v(2.6, 1.0, 0.45)),
        (Biome::Tempere, Saison::Hiver) => (v(0.120, 0.115, 0.055), v(0.160, 0.130, 0.080), v(0.9, 0.8, 0.7)),
        (Biome::Mediterranee, Saison::Ete) => (v(0.230, 0.185, 0.080), v(0.250, 0.200, 0.095), v(1.0, 1.0, 0.95)),
        (Biome::Mediterranee, _) => (v(0.140, 0.145, 0.050), v(0.175, 0.160, 0.070), v(1.0, 1.05, 0.95)),
        (Biome::Montagne, Saison::Automne) => (v(0.145, 0.125, 0.045), v(0.175, 0.120, 0.050), v(1.0, 1.0, 0.95)),
        (Biome::Montagne, Saison::Hiver) => (v(0.120, 0.115, 0.060), v(0.150, 0.125, 0.080), v(0.9, 0.95, 1.0)),
        (Biome::Montagne, _) => (v(0.070, 0.130, 0.032), v(0.090, 0.125, 0.045), v(1.0, 1.08, 0.95)),
        (Biome::Tropical, _) => (v(0.060, 0.130, 0.024), v(0.070, 0.120, 0.030), v(0.85, 1.1, 0.75)),
    };
    [herbe, friche, feuille]
}

/// Cartes du terrain, communes au sol et à l'herbe.
#[derive(Clone, Default)]
pub struct Cartes {
    /// Sentier, sable, mousse, eau.
    pub usage: Handle<Image>,
    /// Vie, friche, arbre, terre nue.
    pub vivant: Handle<Image>,
    /// Altitude fine.
    pub relief: Handle<Image>,
    /// Minutes de marche depuis la porte.
    pub marche: Handle<Image>,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Terre {
    #[uniform(100)]
    pub temps: Temps,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub couleurs: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    pub reliefs: Handle<Image>,
    #[texture(104)]
    #[sampler(105)]
    pub usage: Handle<Image>,
    #[texture(106)]
    pub vivant: Handle<Image>,
    #[texture(107, sample_type = "float", filterable = false)]
    pub marche: Handle<Image>,
}
impl MaterialExtension for Terre {
    fn fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/terre.wesl".into()
    }
}

/// Murs, bois, toits : une photo par matériau, teintée par sommet. La couche est dans la transparence.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Ouvre {
    #[uniform(100)]
    pub temps: Temps,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub couleurs: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    pub reliefs: Handle<Image>,
}
impl MaterialExtension for Ouvre {
    fn fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/ouvre.wesl".into()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Vegetal {
    #[uniform(100)]
    pub temps: Temps,
    /// Part de la teinte de saison, neige retenue, souplesse, rameaux plats ou nus.
    #[uniform(101)]
    pub nature: Vec4,
}
impl MaterialExtension for Vegetal {
    fn vertex_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/vegetal.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/vegetal.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/vegetal_fond.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/vegetal_fond.wesl".into()
    }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // Le shader choisit lui-même les échantillons couverts.
        d.multisample.alpha_to_coverage_enabled = false;
        // La passe préalable a déjà écrit la profondeur : ne plus l'écrire permet d'écarter tôt les feuilles cachées.
        if d.label.as_ref().is_none_or(|l| !l.contains("prepass"))
            && let Some(p) = &mut d.depth_stencil
        {
            p.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Herbe {
    #[uniform(100, visibility(vertex, fragment))]
    pub temps: Temps,
    #[texture(101, visibility(vertex, fragment))]
    #[sampler(102, visibility(vertex, fragment))]
    pub usage: Handle<Image>,
    #[texture(103, visibility(vertex, fragment))]
    pub vivant: Handle<Image>,
    #[texture(104, sample_type = "float", filterable = false, visibility(vertex, fragment))]
    pub relief: Handle<Image>,
}
impl MaterialExtension for Herbe {
    fn vertex_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/herbe.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/herbe.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Eau {
    #[uniform(100)]
    pub temps: Temps,
}
impl MaterialExtension for Eau {
    fn fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/eau.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// La voûte où passent les nuages.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Voute {
    /// Couverture, échelle, douceur du bord, étirement.
    #[uniform(0)]
    pub forme: Vec4,
    /// Lumière du soleil sur les nuages, puis épaisseur.
    #[uniform(0)]
    pub soleil: Vec4,
    /// Lumière du ciel, puis hauteur relative.
    #[uniform(0)]
    pub ciel: Vec4,
    /// Direction du soleil, puis éclair.
    #[uniform(0)]
    pub vers: Vec4,
}
impl Material for Voute {
    fn fragment_shader() -> ShaderRef {
        "embedded://cercles_et_carres/nuanceurs/voute.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct Matieres;
impl Plugin for Matieres {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "nuanceurs/terre.wesl");
        bevy::asset::embedded_asset!(app, "nuanceurs/ouvre.wesl");
        bevy::asset::embedded_asset!(app, "nuanceurs/vegetal.wesl");
        bevy::asset::embedded_asset!(app, "nuanceurs/vegetal_fond.wesl");
        bevy::asset::embedded_asset!(app, "nuanceurs/herbe.wesl");
        bevy::asset::embedded_asset!(app, "nuanceurs/eau.wesl");
        bevy::asset::embedded_asset!(app, "nuanceurs/voute.wesl");
        app.add_plugins((MaterialPlugin::<Sols>::default(), MaterialPlugin::<Murs>::default(), MaterialPlugin::<Feuillage>::default(), MaterialPlugin::<Prairie>::default(), MaterialPlugin::<Onde>::default(), MaterialPlugin::<Voute>::default()));
    }
}

/// Dossier du décor : à côté du programme, sinon dans les sources.
pub fn dossier() -> PathBuf {
    let ici = FileAssetReader::get_base_path().join("assets");
    if ici.join("nature").is_dir() { ici } else { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets") }
}

fn repete() -> ImageSamplerDescriptor {
    ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    }
}

const COTE: usize = 1024;
const NIVEAUX: u32 = COTE.ilog2() + 1;

/// Réduit de moitié, canal par canal ; les couleurs se mélangent en lumière et non en code.
fn reduire(a: &[u8], cote: usize, couleur: bool) -> Vec<u8> {
    let m = cote / 2;
    let mut r = Vec::with_capacity(m * m * 4);
    for y in 0..m {
        for x in 0..m {
            for c in 0..4 {
                let v = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| a[((2 * y + j) * cote + 2 * x + i) * 4 + c] as f32);
                r.push(if couleur && c < 3 { (v.iter().map(|v| v * v).sum::<f32>() / 4.0).sqrt() } else { v.iter().sum::<f32>() / 4.0 } as u8);
            }
        }
    }
    r
}

/// Suite de réductions d'une image. `masque` garde la densité des feuillages vus de loin.
fn niveaux(mut a: Vec<u8>, mut cote: usize, couleur: bool, masque: bool) -> Vec<u8> {
    let part = |a: &[u8], k: f32| a.as_chunks::<4>().0.iter().filter(|p| p[3] as f32 * k > 127.0).count() as f32 / (a.len() / 4) as f32;
    let plein = part(&a, 1.0);
    let mut tout = a.clone();
    while cote > 1 {
        a = reduire(&a, cote, couleur);
        cote /= 2;
        let mut n = a.clone();
        if masque && cote > 4 {
            let mut k = 1.0;
            while part(&n, k) < plein && k < 4.0 {
                k += 0.05;
            }
            n.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = (p[3] as f32 * k).min(255.0) as u8);
        }
        tout.extend(n);
    }
    tout
}

fn lire(nom: &str) -> Vec<u8> {
    let chemin = dossier().join("nature").join(nom);
    let octets = std::fs::read(&chemin).unwrap_or_else(|e| panic!("décor manquant, {} : {e}", chemin.display()));
    let genre = ImageType::Extension(if nom.ends_with("png") { "png" } else { "jpg" });
    let i = Image::from_buffer(&octets, genre, CompressedImageFormats::NONE, false, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).unwrap_or_else(|e| panic!("{nom} : {e}"));
    let i = if i.texture_descriptor.format == TextureFormat::Rgba8Unorm { i } else { i.convert(TextureFormat::Rgba8Unorm).unwrap_or_else(|| panic!("{nom} : format inattendu")) };
    assert_eq!(i.width() as usize, COTE, "{nom}");
    i.data.unwrap_or_default()
}

fn image(data: Vec<u8>, couches: u32, couleur: bool, sampler: ImageSamplerDescriptor) -> Image {
    let taille = Extent3d { width: COTE as u32, height: COTE as u32, depth_or_array_layers: couches };
    let mut i = Image::new_uninit(taille, TextureDimension::D2, if couleur { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm }, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor.mip_level_count = NIVEAUX;
    i.data = Some(data);
    i.sampler = ImageSampler::Descriptor(sampler);
    if couches > 1 {
        i.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    }
    i
}

/// Toutes les couches photographiées : couleur et relief ; normale, rugosité et occlusion.
pub fn photos() -> [Image; 2] {
    let couches: Vec<[Vec<u8>; 2]> = std::thread::scope(|s| {
        let fils: Vec<_> = (0..couche::NOMBRE)
            .map(|k| {
                s.spawn(move || {
                    let [mut c, mut n, h] = ["c", "n", "h"].map(|q| lire(&format!("sols/{k:02}_{q}.jpg")));
                    for i in 0..COTE * COTE {
                        c[i * 4 + 3] = h[i * 4];
                        n[i * 4 + 3] = h[i * 4 + 1];
                    }
                    [niveaux(c, COTE, true, false), niveaux(n, COTE, false, false)]
                })
            })
            .collect();
        fils.into_iter().map(|f| f.join().expect("lecture d'une photo")).collect()
    });
    [0, 1].map(|q| image(couches.iter().flat_map(|c| c[q].iter().copied()).collect(), couche::NOMBRE as u32, q == 0, repete()))
}

/// Une planche de feuilles, lisible de loin.
pub fn feuilles(nom: &str) -> Image {
    image(niveaux(lire(nom), COTE, true, nom.ends_with("png")), 1, true, ImageSamplerDescriptor { address_mode_u: ImageAddressMode::ClampToEdge, address_mode_v: ImageAddressMode::ClampToEdge, ..repete() })
}
pub fn photo(nom: &str, couleur: bool) -> Image {
    image(niveaux(lire(nom), COTE, couleur, false), 1, couleur, repete())
}

/// Petite carte de données, une valeur par case.
pub fn carte(cote: usize, format: TextureFormat) -> Image {
    let mut i = Image::new_fill(Extent3d { width: cote as u32, height: cote as u32, depth_or_array_layers: 1 }, TextureDimension::D2, &[0; 4], format, RenderAssetUsages::default());
    i.sampler = ImageSampler::linear();
    i
}
