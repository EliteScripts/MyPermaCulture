// L'herbe : chaque brin lit dans les cartes du terrain sa hauteur, sa couleur et s'il pousse.
// Sommet : place du brin (uv), forme (position, y de 0 à 1), hasards et avancement (couleur).
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights},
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
@group(3) @binding(101) var usage: texture_2d<f32>;
@group(3) @binding(102) var doux: sampler;
@group(3) @binding(103) var vivant: texture_2d<f32>;
@group(3) @binding(104) var relief: texture_2d<f32>;

const N: f32 = 96.0;

fn hasard(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1130));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x * 7.13);
}
fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hasard(i), hasard(i + vec2(1.0, 0.0)), u.x), mix(hasard(i + vec2(0.0, 1.0)), hasard(i + vec2(1.0, 1.0)), u.x), u.y);
}
fn altitude(p: vec2<f32>) -> f32 {
    let fin = f32(textureDimensions(relief).x - 1u) / N;
    let q = clamp(p * fin, vec2<f32>(0.0), vec2<f32>(N * fin - 0.001));
    let i = vec2<i32>(q);
    let f = fract(q);
    let a = textureLoad(relief, i, 0).x;
    let b = textureLoad(relief, i + vec2(1, 0), 0).x;
    let c = textureLoad(relief, i + vec2(0, 1), 0).x;
    let d = textureLoad(relief, i + vec2(1, 1), 0).x;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

@vertex
fn vertex(brut: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(brut, brut.instance_index);
    let monde = mesh_functions::get_world_from_local(brut.instance_index);
    let pied = (monde * vec4<f32>(v.uv.x, 0.0, v.uv.y, 1.0)).xz;
    let p = pied + N * 0.5;
    let q = p + (vec2<f32>(bruit(p * 1.7), bruit(p * 1.7 + 17.0)) - 0.5) * 0.9;
    let u = textureSampleLevel(usage, doux, q / N, 0.0);
    let w = textureSampleLevel(vivant, doux, q / N, 0.0);
    let franc = textureSampleLevel(usage, doux, p / N, 0.0).r;
    let nu = textureSampleLevel(vivant, doux, p / N, 0.0).a;
    // Densité et hauteur suivent la vie du sol, la friche, l'ombre des arbres, le passage.
    let tache = bruit(p * 0.45);
    var dense = clamp((w.r - 0.07) * 7.0, 0.0, 1.0) * (0.7 + 0.5 * tache);
    dense *= 1.0 - 0.85 * smoothstep(0.25, 0.6, u.g);
    dense *= 1.0 - 0.7 * smoothstep(0.35, 0.9, w.b);
    dense *= (1.0 - smoothstep(0.25, 0.5, franc)) * (1.0 - smoothstep(0.2, 0.45, nu));
    let ici = altitude(p);
    // Rien ne pousse sous l'eau ni sur une paroi.
    let pente = abs(altitude(p + vec2(0.25, 0.0)) - altitude(p - vec2(0.25, 0.0))) + abs(altitude(p + vec2(0.0, 0.25)) - altitude(p - vec2(0.0, 0.25)));
    dense *= 1.0 - smoothstep(0.45, 0.7, pente);
    let friche = smoothstep(0.15, 0.7, w.g);
    var haut = mix(0.11 + 0.13 * w.r, 0.40, friche) * (0.55 + 0.8 * v.color.g) * (0.75 + 0.5 * tache);
    haut *= 1.0 - 0.55 * temps.etat.x;
    let vit = step(v.color.r, dense) * step(0.0, min(min(p.x, p.y), min(N - p.x, N - p.y)));
    let t = v.color.b;
    var m = vec3<f32>(pied.x, ici, pied.y);
    var plie = v.position;
    // Largeur et courbure séparées : une tige de friche est haute mais fine.
    let travers = vec2<f32>(cos(v.color.a * 6.2832), sin(v.color.a * 6.2832));
    let large = dot(plie.xz, travers);
    // Une tige sur trois porte un épi.
    let epi = friche * step(0.66, fract(v.color.g * 31.7 + v.color.r * 11.3)) * smoothstep(0.45, 0.65, t);
    let largeur = large * mix(haut * 4.0, 0.62 + 1.1 * epi, friche);
    let axe = (plie.xz - travers * large) * haut * 4.0 * mix(1.0, 1.25, friche);
    let s = globals.time;
    let rafale = bruit(pied * 0.14 - s * vec2<f32>(0.55, 0.22)) * 1.3 + 0.3 * sin(s * 2.4 + pied.x * 1.9 + pied.y * 1.3);
    let courbe = vec3<f32>(0.8, 0.0, 0.35) * rafale * temps.etat.y * t * t * haut * 0.55;
    // Le brin est tourné par le hasard de sa touffe, pas par la tuile.
    m += (vec3<f32>(axe.x + travers.x * largeur, plie.y * haut, axe.y + travers.y * largeur) * vit + courbe * vit);
    m.y -= 0.02 + 0.3 * abs(courbe.x) * t;
    let sol = normalize(vec3<f32>(altitude(p - vec2(0.4, 0.0)) - altitude(p + vec2(0.4, 0.0)), 0.8, altitude(p - vec2(0.0, 0.4)) - altitude(p + vec2(0.0, 0.4))));
    out.world_position = vec4<f32>(m, 1.0);
    out.position = position_world_to_clip(m);
    if (vit < 0.5) {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    let n = (monde * vec4<f32>(v.normal, 0.0)).xyz;
    out.world_normal = normalize(sol + n * 0.45);
    let vieux = step(0.86, fract(v.color.r * 57.3 + v.color.g * 13.1)) * 0.8 + 0.35 * friche;
    out.uv = vec2<f32>(t, friche);
    let nuance = (0.72 + 0.56 * bruit(p * 0.11)) * (0.75 + 0.5 * v.color.g);
    let vert = mix(temps.herbe.rgb, temps.friche.rgb, friche) * nuance;
    // Chaque brin a son âge : vert tendre, paille, brun.
    let age = fract(v.color.r * 23.7 + v.color.g * 7.9);
    var brin = mix(vert, vec3<f32>(0.24, 0.19, 0.085), clamp(vieux, 0.0, 1.0) * 0.6);
    let tons = mix(vec3<f32>(0.62, 0.92, 0.55), vec3<f32>(1.22, 1.02, 0.86), smoothstep(0.15, 0.85, age));
    brin *= mix(vec3<f32>(1.0), tons * mix(0.7, 1.15, fract(age * 9.1)), 0.45 + 0.55 * friche);
    out.color = vec4<f32>(mix(brin, vec3<f32>(0.15, 0.095, 0.05), epi * 0.75), 1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = brut.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(brut.instance_index, monde[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) avant: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr = pbr_input_from_standard_material(in, avant);
    let t = in.uv.x;
    // Pied à l'ombre, pointe claire.
    var c = in.color.rgb * mix(0.55, 1.45, t);
    c = mix(c, vec3<f32>(0.75, 0.79, 0.85), temps.etat.x * smoothstep(0.35, 1.0, t) * 0.8);
    if (temps.vue.x > 0.0) {
        c *= 0.8;
    }
    pbr.material.base_color = vec4<f32>(c, 1.0);
    // Un brin laisse passer la lumière : sa face à l'ombre se tourne un peu vers le soleil.
    let n = normalize(normalize(in.world_normal) + lights.directional_lights[0].direction_to_light.xyz * 0.4);
    pbr.N = n;
    pbr.world_normal = n;
    pbr.diffuse_occlusion = vec3<f32>(mix(0.35, 1.0, t));
    pbr.material.perceptual_roughness = mix(0.75, 0.6, temps.etat.w);
    // Les brins voisins cachent le ciel : une prairie mouillée luit, elle ne fait pas miroir.
    pbr.specular_occlusion = 0.2 * t;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
