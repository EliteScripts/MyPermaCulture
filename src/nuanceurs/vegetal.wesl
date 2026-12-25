// Arbres, buissons et roches : vent, teinte de saison, neige retenue.
// Couleur du sommet : ombre propre, souplesse, hasard.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct Temps {
    herbe: vec4<f32>,
    friche: vec4<f32>,
    feuille: vec4<f32>,
    etat: vec4<f32>,
    vue: vec4<f32>,
};
@group(3) @binding(100) var<uniform> temps: Temps;
@group(3) @binding(101) var<uniform> nature: vec4<f32>;

@vertex
fn vertex(brut: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(brut, brut.instance_index);
    let monde = mesh_functions::get_world_from_local(brut.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(monde, vec4<f32>(v.position, 1.0));
    let s = v.color.g * nature.z;
    if (s > 0.0) {
        let t = globals.time;
        let vent = temps.etat.y;
        let pied = monde[3].xz;
        // Balancement de l'arbre, puis frisson de chaque rameau.
        let houle = sin(t * 0.9 + pied.x * 0.21 + pied.y * 0.13) + 0.4 * sin(t * 2.1 + pied.x * 0.7);
        let f = v.color.b * 40.0;
        let frisson = vec3<f32>(sin(t * 3.1 + f + p.y), 0.6 * sin(t * 4.3 + f * 1.7), cos(t * 2.7 + f + p.x));
        p = vec4<f32>(p.xyz + vec3<f32>(houle * 0.05, 0.0, houle * 0.025) * s * vent + frisson * 0.022 * s * s * vent, 1.0);
    }
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, brut.instance_index);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(monde, v.tangent, brut.instance_index);
@if(VERTEX_COLORS)
    // Chaque plante a sa nuance, tirée de sa place.
    out.color = vec4<f32>(v.color.r, fract(sin(dot(floor(monde[3].xz * 2.0), vec2<f32>(12.99, 78.23))) * 437.5), v.color.b, 1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = brut.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(brut.instance_index, monde[3]);
    return out;
}

// Part des quatre échantillons du pixel que couvre la feuille. Même calcul dans les deux passes :
// un échantillon écrit en profondeur est toujours un échantillon peint.
fn couvrir(alpha: f32, p: vec2<f32>, monde: vec3<f32>) -> u32 {
    // Un rameau vu par la tranche n'est qu'une traînée : on l'efface, sauf l'écorce et les branches plates des conifères.
    let face = abs(dot(normalize(cross(dpdx(monde), dpdy(monde))), normalize(view.world_position.xyz - monde)));
    // Tout près de l'œil, le feuillage s'écarte. Rien de cela pour les ombres (vue du soleil, sans perspective).
    let pres = smoothstep(3.0, 7.0, distance(view.world_position.xyz, monde));
    let montre = select(1.0, max(smoothstep(0.10, 0.34, face), nature.w) * pres, nature.y > 0.55 && nature.z > 0.9 && view.clip_from_view[3][3] == 0.0);
    let a = clamp((alpha * montre - 0.42) / max(fwidth(alpha), 0.02) + 0.5, 0.0, 1.0);
    let n = u32(round(a * 4.0));
    let r = (u32(p.x) + 2u * u32(p.y)) & 3u;
    let m = ((1u << n) - 1u) << r;
    return (m | (m >> 4u)) & 15u;
}

struct Sortie {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) masque: u32,
};

@fragment
fn fragment(entree: VertexOutput, @builtin(front_facing) avant: bool) -> Sortie {
    var in = entree;
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    let donnees = in.color;
    in.color = vec4<f32>(1.0);
    var pbr = pbr_input_from_standard_material(in, avant);
    let masque = couvrir(pbr.material.base_color.a, in.position.xy, in.world_position.xyz);
    if (masque == 0u) {
        discard;
    }
    var c = pbr.material.base_color.rgb;
    // Une valeur négative désigne la pierre : ses photos tirent trop sur l'orangé.
    c = select(c, mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.6, 0.1))), c, 0.45) * vec3<f32>(1.08, 1.08, 1.1), nature.x < 0.0);
    let feuillu = max(nature.x, 0.0);
    let saison = mix(vec3<f32>(1.0), temps.feuille.rgb, feuillu);
    // Un feuillage réel est plus sourd et plus contrasté que sa photo prise à plat.
    let clarte = dot(c, vec3<f32>(0.25, 0.65, 0.1));
    c = mix(c, mix(vec3<f32>(clarte), c, 0.8) * mix(0.62, 1.12, smoothstep(0.03, 0.22, clarte)), feuillu);
    let g = donnees.g - 0.5;
    c *= saison * (vec3<f32>(1.0) + vec3<f32>(0.35, 0.12, -0.1) * g * feuillu);
    // Le feuillage est éclairé comme un volume : la face arrière garde la normale du houppier.
    let n = normalize(in.world_normal);
    if (nature.x > 0.0 || nature.w > 0.0) {
        // La lumière traverse les feuilles : leur face à l'ombre se tourne un peu vers le soleil.
        // Chaque rameau garde un peu de sa propre orientation : le houppier scintille au lieu d'être lisse.
        var f = normalize(cross(dpdy(entree.world_position.xyz), dpdx(entree.world_position.xyz)));
        f *= sign(dot(f, n) + 0.0001);
        let l = normalize(n + f * 0.55 * feuillu + lights.directional_lights[0].direction_to_light.xyz * 0.45 * feuillu);
        pbr.N = l;
        pbr.world_normal = l;
    }
    let neige = temps.etat.x * nature.y * smoothstep(0.25, 0.75, n.y + (donnees.b - 0.5) * 0.4);
    c = mix(c * (1.0 - 0.2 * temps.etat.w), vec3<f32>(0.78, 0.81, 0.86), neige * 0.85);
    pbr.material.base_color = vec4<f32>(c, 1.0);
    pbr.diffuse_occlusion *= donnees.r;
    // Dans l'ombre du houppier, les feuilles ne reflètent pas le ciel.
    pbr.specular_occlusion *= mix(1.0, 0.25 * donnees.r, feuillu);
    // Au cœur du houppier, il fait sombre.
    pbr.directional_shadow_factor = mix(1.0, smoothstep(0.35, 0.8, donnees.r), feuillu * 0.6);
    var out: Sortie;
    out.masque = masque;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
