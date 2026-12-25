// Profondeur et ombres de la végétation : même vent, même découpe que `vegetal.wesl`.
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, mesh_view_bindings::view, view_transformations::position_world_to_clip},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

import bevy_render::globals::Globals;
@group(0) @binding(1) var<uniform> globals: Globals;

struct Temps {
    herbe: vec4<f32>,
    friche: vec4<f32>,
    feuille: vec4<f32>,
    etat: vec4<f32>,
    vue: vec4<f32>,
};
@group(3) @binding(1) var photo: texture_2d<f32>;
@group(3) @binding(2) var lisse: sampler;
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
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_COLORS)
    out.color = v.color;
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
    @builtin(sample_mask) masque: u32,
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    @builtin(frag_depth) fond: f32,
};

@fragment
fn fragment(in: VertexOutput) -> Sortie {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var out: Sortie;
    out.masque = couvrir(textureSample(photo, lisse, in.uv).a, in.position.xy, in.world_position.xyz);
    if (out.masque == 0u) {
        discard;
    }
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.fond = in.unclipped_depth;
    return out;
}
