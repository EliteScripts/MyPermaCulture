// Surface d'eau : rides mouvantes, reflet du ciel, transparence près des rives.
// Couleur du sommet : profondeur dans le rouge.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Temps {
    herbe: vec4<f32>,
    friche: vec4<f32>,
    feuille: vec4<f32>,
    etat: vec4<f32>,
    vue: vec4<f32>,
};
@group(3) @binding(100) var<uniform> temps: Temps;

fn onde(p: vec2<f32>, d: vec2<f32>, k: f32, w: f32, a: f32) -> vec2<f32> {
    return d * cos(dot(p, d) * k + globals.time * w) * a;
}

@fragment
fn fragment(entree: VertexOutput, @builtin(front_facing) avant: bool) -> FragmentOutput {
    var in = entree;
    let fond = in.color.r;
    in.color = vec4<f32>(1.0);
    var pbr = pbr_input_from_standard_material(in, avant);
    let p = in.world_position.xz;
    let vent = 0.4 + temps.etat.y;
    var g = onde(p, vec2<f32>(0.8, 0.6), 2.3, 1.3, 0.020) + onde(p, vec2<f32>(-0.5, 0.86), 3.9, 1.9, 0.016) + onde(p, vec2<f32>(0.96, -0.28), 6.7, 2.6, 0.013)
        + onde(p + g_tord(p), vec2<f32>(0.3, 0.95), 11.0, 3.3, 0.012) + onde(p + g_tord(p * 1.7), vec2<f32>(-0.9, 0.43), 17.0, 4.6, 0.010);
    g *= vent * (1.0 - temps.etat.x);
    // Gouttes de pluie : un frisson serré.
    g += temps.etat.w * 0.05 * vec2<f32>(sin(p.x * 41.0 + globals.time * 17.0) * sin(p.y * 37.0 - globals.time * 13.0), cos(p.x * 33.0 - globals.time * 19.0) * sin(p.y * 43.0 + globals.time * 11.0));
    let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
    pbr.N = n;
    pbr.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    let v = normalize(view.world_position.xyz - in.world_position.xyz);
    let rasant = pow(1.0 - max(dot(n, v), 0.0), 4.0);
    // L'eau d'une mare est verte et sombre ; on n'en voit le fond qu'au bord.
    let trouble = 1.0 - exp(-max(fond, 0.0) * 4.5);
    let glace = temps.etat.x;
    pbr.material.base_color = vec4<f32>(mix(vec3<f32>(0.018, 0.030, 0.020), vec3<f32>(0.55, 0.64, 0.70), glace), clamp(mix(trouble * 0.93, 1.0, rasant) + glace, 0.0, 1.0) * smoothstep(0.0, 0.04, fond));
    pbr.material.perceptual_roughness = mix(0.06, 0.38, glace);
    pbr.material.reflectance = vec3<f32>(0.4);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

fn g_tord(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(sin(p.y * 1.7 + globals.time * 0.4), cos(p.x * 1.3 - globals.time * 0.3)) * 0.35;
}
