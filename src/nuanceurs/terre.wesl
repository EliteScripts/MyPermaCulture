// Le sol : photos mélangées selon la vie du terrain, sans que les cases se voient.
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
@group(3) @binding(101) var couleurs: texture_2d_array<f32>;
@group(3) @binding(102) var photo: sampler;
@group(3) @binding(103) var reliefs: texture_2d_array<f32>;
@group(3) @binding(104) var usage: texture_2d<f32>;
@group(3) @binding(105) var doux: sampler;
@group(3) @binding(106) var vivant: texture_2d<f32>;
@group(3) @binding(107) var marche: texture_2d<f32>;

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
fn nappe(p: vec2<f32>) -> f32 {
    return 0.5 * bruit(p) + 0.3 * bruit(p * 2.13 + 7.7) + 0.2 * bruit(p * 4.31 + 3.1);
}

struct Mele {
    teinte: vec3<f32>,
    normale: vec2<f32>,
    rude: f32,
    occ: f32,
    poids: f32,
};

/// Ajoute une couche. La photo donne le grain, `cible` la couleur moyenne ; le relief décide qui passe devant.
fn poser(m: ptr<function, Mele>, k: i32, w: f32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, cible: vec3<f32>) {
    if (w < 0.004) {
        return;
    }
    let c = textureSampleGrad(couleurs, photo, uv, k, dx, dy);
    let n = textureSampleGrad(reliefs, photo, uv, k, dx, dy);
    let moyenne = textureSampleLevel(couleurs, photo, uv, k, 10.0).rgb;
    let force = w * w * (0.08 + c.a) * 4.0;
    var t = c.rgb;
    if (cible.x >= 0.0) {
        t = c.rgb / max(moyenne, vec3<f32>(0.02)) * cible;
    }
    (*m).teinte += t * force;
    (*m).normale += (n.xy * 2.0 - 1.0) * force;
    (*m).rude += n.z * force;
    (*m).occ += n.w * force;
    (*m).poids += force;
}

fn minutes(p: vec2<f32>) -> f32 {
    let q = clamp(p - 0.5, vec2<f32>(0.0), vec2<f32>(N - 1.001));
    let i = vec2<i32>(q);
    let f = fract(q);
    let a = textureLoad(marche, i, 0).x;
    let b = textureLoad(marche, i + vec2(1, 0), 0).x;
    let c = textureLoad(marche, i + vec2(0, 1), 0).x;
    let d = textureLoad(marche, i + vec2(1, 1), 0).x;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn teinte_zone(m: f32) -> vec3<f32> {
    if (m < 4.0) { return vec3<f32>(0.89, 0.45, 0.047); }
    if (m < 8.0) { return vec3<f32>(0.73, 0.195, 0.045); }
    if (m < 13.0) { return vec3<f32>(0.565, 0.103, 0.156); }
    if (m < 19.0) { return vec3<f32>(0.205, 0.147, 0.451); }
    return vec3<f32>(0.048, 0.202, 0.262);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) avant: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, avant);
    let p = in.world_position.xz + N * 0.5;
    let loin = distance(view.world_position.xyz, in.world_position.xyz);
    // Les bords de chaque milieu ondulent : aucune case ne se devine.
    let tord = vec2<f32>(nappe(p * 0.9), nappe(p * 0.9 + 31.7)) - 0.5;
    let fin = vec2<f32>(bruit(p * 4.7), bruit(p * 4.7 + 11.3)) - 0.5;
    let q = p + tord * 1.5 + fin * 0.35;
    var u = textureSampleLevel(usage, doux, q / N, 0.0);
    var v = textureSampleLevel(vivant, doux, q / N, 0.0);
    let sente = textureSampleLevel(usage, doux, (p + fin * 0.5) / N, 0.0).r;
    // Au-delà du terrain : une campagne ordinaire, prés et sous-bois.
    let ecart = max(max(-p.x, p.x - N), max(-p.y, p.y - N));
    let dehors = smoothstep(-1.5, 5.0, ecart + tord.x * 6.0);
    let grand = nappe(p * 0.021 + 5.0);
    u = mix(u, vec4<f32>(0.0, 0.0, 0.0, 0.45), dehors);
    v = mix(v, vec4<f32>(0.5, smoothstep(0.45, 0.62, grand), smoothstep(0.6, 0.7, grand), 0.0), dehors);

    let n0 = normalize(in.world_normal);
    let raide = 1.0 - smoothstep(0.55, 0.74, n0.y + (tord.x + fin.y) * 0.15);
    // Le fond des mares, sous la surface, est fait de galets et de vase.
    let fond = in.color.r;
    let vert = clamp((v.r - 0.07 + fin.x * 0.08 + tord.y * 0.14) / 0.16, 0.0, 1.0);
    var reste = 1.0;
    let w_roche = raide;
    reste *= 1.0 - w_roche;
    let w_fond = fond * reste;
    reste -= w_fond;
    let w_nu = smoothstep(0.35, 0.65, v.a) * reste;
    reste -= w_nu;
    let w_sente = smoothstep(0.3, 0.6, sente) * reste;
    reste -= w_sente;
    let w_sable = smoothstep(0.2, 0.6, u.g * (1.0 - 0.5 * v.r)) * reste;
    reste -= w_sable;
    let w_mousse = smoothstep(0.35, 0.75, u.b + fin.x * 0.3) * reste * 0.75;
    reste -= w_mousse;
    let w_litiere = smoothstep(0.25, 0.7, v.b + tord.y * 0.4) * reste * 0.85;
    reste -= w_litiere;
    let w_friche = smoothstep(0.2, 0.7, v.g) * reste;
    reste -= w_friche;
    let w_herbe = reste * vert;
    let w_terre = reste - w_herbe;

    let e = 0.42;
    let uv = p * e;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    // Seconde échelle, tournée : elle casse la répétition des photos.
    let r2 = vec2<f32>(uv.x * 0.31 - uv.y * 0.22, uv.x * 0.22 + uv.y * 0.31);
    let d2x = vec2<f32>(dx.x * 0.31 - dx.y * 0.22, dx.x * 0.22 + dx.y * 0.31);
    let d2y = vec2<f32>(dy.x * 0.31 - dy.y * 0.22, dy.x * 0.22 + dy.y * 0.31);
    let libre = vec3<f32>(-1.0);
    let large = nappe(p * 0.11);
    let nuance = (0.72 + 0.56 * large) * (0.85 + 0.3 * bruit(p * 0.7));
    var m = Mele(vec3<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0, 0.0001);
    let vert_herbe = mix(temps.herbe.rgb, temps.herbe.rgb * vec3<f32>(1.35, 1.05, 0.9), smoothstep(0.4, 0.75, bruit(p * 0.31 + 9.0))) * nuance;
    poser(&m, 0, w_herbe * 0.65, uv, dx, dy, vert_herbe);
    poser(&m, 0, w_herbe * 0.5, r2, d2x, d2y, vert_herbe);
    poser(&m, 1, w_friche * 0.9, uv, dx, dy, temps.friche.rgb * nuance);
    poser(&m, 2, w_litiere, uv * 1.3, dx * 1.3, dy * 1.3, vec3<f32>(0.075, 0.055, 0.032));
    poser(&m, 3, w_terre * 0.75, uv, dx, dy, vec3<f32>(0.175, 0.118, 0.072) * nuance);
    poser(&m, 9, w_terre * 0.4, r2, d2x, d2y, vec3<f32>(0.19, 0.135, 0.085) * nuance);
    poser(&m, 4, w_nu, uv, dx, dy, vec3<f32>(0.105, 0.066, 0.040));
    poser(&m, 5, w_sable, uv, dx, dy, vec3<f32>(0.47, 0.37, 0.235));
    poser(&m, 6, w_mousse, uv * 1.6, dx * 1.6, dy * 1.6, vec3<f32>(0.055, 0.095, 0.018));
    poser(&m, 19, w_fond, uv * 0.8, dx * 0.8, dy * 0.8, vec3<f32>(0.10, 0.088, 0.062));
    poser(&m, 9, w_sente, uv, dx, dy, vec3<f32>(0.275, 0.205, 0.135));
    // Les pentes raides montrent la roche, projetée de côté.
    let axe = select(in.world_position.zy, in.world_position.xy, abs(n0.z) > abs(n0.x)) * 0.35;
    poser(&m, 7, w_roche, axe, dpdx(axe), dpdy(axe), vec3<f32>(0.19, 0.165, 0.135));

    var teinte = m.teinte / m.poids;
    var plat = m.normale / m.poids;
    var rude = m.rude / m.poids;
    var occ = m.occ / m.poids;

    // Mouillé : plus sombre, plus lisse.
    let humide = clamp(max(temps.etat.w * 0.85, smoothstep(0.55, 1.0, u.a) * 0.35) + fond * 0.6 + in.color.g, 0.0, 1.0);
    teinte *= 1.0 - 0.45 * humide;
    let flaque = clamp(fond * 1.5 + in.color.g, 0.0, 1.0);
    rude = mix(rude, mix(0.7, 0.35, flaque), humide * 0.7);

    // Neige : elle comble les creux et fuit les pentes.
    let neige = temps.etat.x * (1.0 - fond) * smoothstep(0.55, 0.85, n0.y + (nappe(p * 0.6) - 0.5) * 0.3 + temps.etat.x * 0.1 - 0.1) * (1.0 - 0.45 * w_sente) * smoothstep(0.05, 0.4, temps.etat.x + nappe(p * 0.45) - 0.35);
    if (neige > 0.01) {
        let c = textureSampleGrad(couleurs, photo, uv * 0.6, 8, dx * 0.6, dy * 0.6);
        let n = textureSampleGrad(reliefs, photo, uv * 0.6, 8, dx * 0.6, dy * 0.6);
        teinte = mix(teinte, vec3<f32>(0.78, 0.81, 0.86) * (0.85 + 0.15 * c.a), neige);
        plat = mix(plat, n.xy * 2.0 - 1.0, neige);
        rude = mix(rude, 0.62, neige);
        occ = mix(occ, 1.0, neige);
    }

    // Limites des zones, tracées au sol ; la vue des zones les remplit.
    if (temps.vue.y > 0.0 && ecart < 0.0) {
        let t = minutes(p);
        let g = max(fwidth(t), 0.0005);
        teinte = mix(teinte, teinte_zone(t) * 0.75, temps.vue.x * 0.55);
        var bord = 100.0;
        for (var k = 0; k < 4; k++) {
            let l = array<f32, 4>(4.0, 8.0, 13.0, 19.0)[k];
            bord = min(bord, abs(t - l) / g);
        }
        // Épaisseur : quelques points d'écran, plus fins de loin.
        let ligne = 1.0 - smoothstep(1.0, 2.2, bord);
        teinte = mix(teinte, teinte_zone(t - 0.05) * 1.6, ligne * temps.vue.y);
        rude = mix(rude, 1.0, ligne);
    }

    // Repère du sol : x vers l'est, z vers le sud.
    let force = mix(1.0, 0.45, smoothstep(20.0, 90.0, loin));
    let T = normalize(vec3<f32>(1.0, 0.0, 0.0) - n0 * n0.x);
    let B = cross(T, n0);
    pbr.N = normalize(n0 + (T * plat.x + B * plat.y) * force);
    pbr.world_normal = n0;
    pbr.material.base_color = vec4<f32>(teinte, 1.0);
    pbr.material.perceptual_roughness = clamp(rude, 0.2, 1.0);
    pbr.material.reflectance = vec3<f32>(mix(0.25 - 0.1 * humide, 0.5, flaque * humide));
    pbr.diffuse_occlusion *= occ * in.color.b;
    // Seule l'eau stagnante reflète franchement le ciel ; la terre et l'herbe le cassent.
    pbr.specular_occlusion *= mix(0.12, 1.0, flaque);
    pbr.directional_shadow_factor = ombre_nuages(in.world_position.xz, temps.etat.z);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

/// Ombres des nuages qui passent.
fn ombre_nuages(p: vec2<f32>, couvert: f32) -> f32 {
    if (couvert < 0.02) {
        return 1.0;
    }
    let q = p * 0.017 + globals.time * vec2<f32>(0.018, 0.007);
    let s = 1.0 - couvert * 0.85;
    return 1.0 - 0.7 * smoothstep(s - 0.12, s + 0.12, nappe(q) * 1.25 - 0.1);
}
