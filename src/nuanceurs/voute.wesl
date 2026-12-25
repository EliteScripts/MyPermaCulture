// La voûte des nuages : une nappe de bruit vue en perspective, éclairée par le soleil.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::{globals, view}};

struct Voute {
    forme: vec4<f32>,
    soleil: vec4<f32>,
    ciel: vec4<f32>,
    vers: vec4<f32>,
};
@group(3) @binding(0) var<uniform> voute: Voute;

fn hasard(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1130));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x * 7.13);
}
fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hasard(i), hasard(i + vec2(1.0, 0.0)), u.x), mix(hasard(i + vec2(0.0, 1.0)), hasard(i + vec2(1.0, 1.0)), u.x), u.y);
}
fn nappe(p0: vec2<f32>) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var k = 0; k < 6; k++) {
        s += a * bruit(p);
        p = vec2<f32>(p.x * 1.62 + p.y * 1.21, -p.x * 1.21 + p.y * 1.62) + 11.3;
        a *= 0.5;
    }
    return s;
}
fn dense(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(p.x / voute.forme.w, p.y) * voute.forme.y;
    let t = globals.time * 0.004;
    let tord = vec2<f32>(nappe(q * 0.7 + t), nappe(q * 0.7 + 5.2)) - 0.5;
    let n = nappe(q + tord * 1.4 + vec2<f32>(t * 2.0, t * 0.6));
    let seuil = 0.78 - 0.62 * voute.forme.x;
    return smoothstep(seuil, seuil + voute.forme.z, n);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position.xyz);
    if (d.y < 0.004) {
        discard;
    }
    // Une nappe courbe : elle se tasse vers l'horizon.
    let p = d.xz / (d.y + 0.09) * voute.ciel.w;
    let a = dense(p);
    if (a < 0.003) {
        discard;
    }
    let s = voute.vers.xyz;
    // Épaisseur traversée vers le soleil : elle modèle les volumes.
    let o = dense(p + s.xz / (s.y + 0.35) * 0.16) * 0.6 + dense(p + s.xz / (s.y + 0.35) * 0.36) * 0.4;
    let jour = exp(-(o * 1.1 + a * 0.5) * voute.soleil.w);
    let halo = pow(max(dot(d, s), 0.0), 12.0) * (1.0 - a) * 1.6;
    let c = voute.soleil.rgb * (jour + halo * jour) + voute.ciel.rgb * mix(1.0, 0.55, a * min(voute.soleil.w * 0.5, 1.0)) * (1.0 + voute.vers.w * 6.0);
    // Les nuages se fondent dans la brume au loin.
    let brume = smoothstep(0.004, 0.13, d.y);
    return vec4<f32>(c * view.exposure, a * brume * min(voute.forme.x * 6.0, 1.0) * 0.97);
}
