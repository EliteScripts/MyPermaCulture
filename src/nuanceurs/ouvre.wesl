// Bois, pierre, tuiles, enduit : chaque face plane reçoit sa photo, droite dans le sens de la pente.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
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
@group(3) @binding(101) var couleurs: texture_2d_array<f32>;
@group(3) @binding(102) var photo: sampler;
@group(3) @binding(103) var reliefs: texture_2d_array<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) avant: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, avant);
    let n = normalize(in.world_normal);
    let k = i32(round(in.color.a * 32.0));
    let p = in.world_position.xyz;
    var teinte = in.color.rgb;
    var rude = 0.75;
    var occ = 1.0;
    var N = n;
    if (k < 20) {
        var t = vec3<f32>(1.0, 0.0, 0.0);
        if (abs(n.y) < 0.97) {
            t = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n));
        }
        let b = cross(n, t);
        // Taille réelle de chaque photo, en cases.
        let e = array<f32, 20>(0.42, 0.42, 0.6, 0.42, 0.7, 0.42, 0.7, 0.4, 0.4, 0.4, 0.7, 0.75, 0.55, 0.42, 0.7, 0.4, 0.55, 0.8, 0.7, 0.6)[k];
        let uv = vec2<f32>(dot(p, t), -dot(p, b)) * e;
        let c = textureSample(couleurs, photo, uv, k);
        let r = textureSample(reliefs, photo, uv, k);
        let moyenne = textureSampleLevel(couleurs, photo, uv, k, 10.0).rgb;
        teinte *= mix(vec3<f32>(1.0), c.rgb / max(moyenne, vec3<f32>(0.02)), 0.9);
        N = normalize(n + (t * (r.x * 2.0 - 1.0) + b * (r.y * 2.0 - 1.0)));
        rude = r.z;
        occ = r.w;
    } else if (k == 31) {
        rude = 0.08;
        pbr.material.emissive = vec4<f32>(vec3<f32>(1.0, 0.55, 0.2) * temps.vue.z, 1.0);
    }
    let neige = temps.etat.x * smoothstep(0.5, 0.8, n.y) * step(0.5, f32(k != 31));
    teinte = mix(teinte * (1.0 - 0.3 * temps.etat.w), vec3<f32>(0.78, 0.81, 0.86), neige * 0.92);
    pbr.material.base_color = vec4<f32>(teinte, 1.0);
    pbr.material.perceptual_roughness = clamp(mix(rude, 0.4, temps.etat.w * 0.6), 0.06, 1.0);
    pbr.N = N;
    pbr.world_normal = n;
    pbr.diffuse_occlusion *= occ;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
