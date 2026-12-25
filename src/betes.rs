//! Corps des animaux et du jardinier : des volumes fondus les uns dans les autres, puis maillés sans arête.

use crate::{forme::*, simulation::Espece};
use bevy::{mesh::Indices, mesh::PrimitiveTopology, asset::RenderAssetUsages, prelude::*};

/// Un os : deux rayons, une couleur, et la force avec laquelle il se fond aux autres.
#[derive(Clone, Copy)]
struct Os {
    a: Vec3,
    b: Vec3,
    r: f32,
    s: f32,
    c: u32,
}
fn os(a: [f32; 3], b: [f32; 3], r: f32, s: f32, c: u32) -> Os {
    Os { a: a.into(), b: b.into(), r, s, c }
}

impl Os {
    fn distance(&self, p: Vec3) -> f32 {
        let d = self.b - self.a;
        let t = ((p - self.a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        p.distance(self.a + d * t) - (self.r + (self.s - self.r) * t)
    }
    /// Rayon à la hauteur de `p`.
    fn rayon(&self, p: Vec3) -> f32 {
        let d = self.b - self.a;
        self.r + (self.s - self.r) * ((p - self.a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0)
    }
}

/// Un morceau du corps : son maillage, son point d'attache, et l'ampleur et la phase de son balancement.
pub struct Morceau {
    pub maille: Mesh,
    /// Poils ou plumes, dessinés de près seulement.
    pub poils: Option<Mesh>,
    pub pivot: Vec3,
    pub ampleur: f32,
    pub phase: f32,
    /// Une aile bat autour de l'axe du corps ; une patte, autour de l'axe des hanches.
    pub aile: bool,
}

/// Poils ou plumes : longueur, demi-largeur, redressement, nombre.
#[derive(Clone, Copy)]
struct Pelage {
    long: f32,
    large: f32,
    leve: f32,
    nombre: usize,
    plume: bool,
}
const fn fourrure(long: f32, nombre: usize) -> Pelage {
    Pelage { long, large: 0.0034, leve: 0.2, nombre, plume: false }
}
const fn plume(long: f32, large: f32, nombre: usize) -> Pelage {
    Pelage { long, large, leve: 0.16, nombre, plume: true }
}

/// Sème des poils couchés vers l'arrière sur la peau. Becs, crêtes et pattes fines restent nus.
fn vetir(peau: &Mesh, os: &[Os], g: Pelage) -> Option<Mesh> {
    let lire = |a| peau.attribute(a).and_then(|v| v.as_float3());
    let (p, n) = (lire(Mesh::ATTRIBUTE_POSITION)?, lire(Mesh::ATTRIBUTE_NORMAL)?);
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) = peau.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
    let i: Vec<usize> = peau.indices()?.iter().collect();
    let yeux: Vec<&Os> = os.iter().filter(|o| oeil(o)).collect();
    // Aires cumulées : les poils se répartissent selon la surface.
    let mut cumul = Vec::with_capacity(i.len() / 3);
    let mut somme = 0.0;
    for t in i.as_chunks::<3>().0 {
        let [a, b, d] = t.map(|k| Vec3::from(p[k]));
        somme += (b - a).cross(d - a).length();
        cumul.push(somme);
    }
    let mut f = Forme::default();
    for k in 0..g.nombre {
        let r = |s: usize| grain(k * 7 + s);
        let t = cumul.partition_point(|a| *a < (k as f32 + r(0)) / g.nombre as f32 * somme).min(cumul.len() - 1) * 3;
        let (mut u, mut v) = (r(1), r(2));
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let mele = |q: &[[f32; 3]]| Vec3::from(q[i[t]]) * (1.0 - u - v) + Vec3::from(q[i[t + 1]]) * u + Vec3::from(q[i[t + 2]]) * v;
        let (o, nn) = (mele(p), mele(n).normalize_or(Vec3::Y));
        let proche = os.iter().filter(|o| !oeil(o)).map(|q| (q.distance(o), q.rayon(o))).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.0, |d| d.1);
        let regard = yeux.iter().map(|y| y.b.distance(o) - y.s).fold(f32::MAX, f32::min);
        let l = g.long * ((proche - 0.012) / 0.05).clamp(0.0, 1.0) * ((regard - 0.004) / 0.05).clamp(0.0, 1.0) * (0.7 + 0.6 * r(3));
        if l < 0.003 {
            continue;
        }
        let couche = Vec3::new((r(4) - 0.5) * 0.7, -0.35 + (r(5) - 0.5) * 0.3, -1.0);
        let dos = (couche - nn * couche.dot(nn)).normalize_or(nn.any_orthonormal_vector());
        let d = (dos + nn * g.leve * (0.5 + r(6))).normalize();
        let cote = d.cross(nn).normalize_or(Vec3::X);
        let e = cote * g.large * (0.7 + 0.6 * r(4));
        let base = Vec4::from(c[i[t]]);
        // Racine sombre, pointe claire, et quelques poils de garde plus foncés.
        let ton = if g.plume { 0.82 + 0.3 * r(5) } else if r(5) < 0.1 { 0.55 } else { 0.78 + 0.45 * r(6) };
        let teinte = |k: f32| (base.truncate() * ton * k).extend(base.w).to_array();
        let o = o - nn * 0.002;
        let mut pose = |q: Vec3, m: Vec3, k: f32| {
            f.p.push(q.into());
            f.n.push(m.normalize().into());
            f.c.push(teinte(k));
        };
        let bout = o + d * l - nn * l * 0.12;
        if g.plume {
            let m = o + d * l * 0.62;
            for (q, s, k) in [(o, 0.0, 0.6), (m - e, -0.35, 1.0), (bout, 0.0, 0.72), (o, 0.0, 0.6), (bout, 0.0, 0.72), (m + e, 0.35, 1.0)] {
                pose(q, nn + cote * s, k);
            }
        } else {
            pose(o - e, nn - cote * 0.3, 0.7);
            pose(o + e, nn + cote * 0.3, 0.7);
            pose(bout, nn + d * 0.3, 1.3);
        }
    }
    (!f.p.is_empty()).then(|| f.maillage())
}

/// Les yeux restent des billes nettes, posées sur la peau.
fn oeil(o: &Os) -> bool {
    o.a.distance(o.b) < 0.004 && (o.c >> 16) < 0x20
}

/// Surface lisse autour des os. `fondu` : largeur des raccords ; `poil` : irrégularité de la peau.
fn chair(tous: &[Os], fondu: f32, poil: f32, finesse: usize) -> Mesh {
    let os: Vec<Os> = tous.iter().filter(|o| !oeil(o)).copied().collect();
    let os = &os[..];
    let (mut bas, mut haut) = (Vec3::MAX, Vec3::MIN);
    for o in os {
        let e = Vec3::splat(o.r.max(o.s) * 1.25 + fondu * 0.3);
        (bas, haut) = (bas.min(o.a.min(o.b) - e), haut.max(o.a.max(o.b) + e));
    }
    let pas = (haut - bas).max_element() / finesse as f32;
    let n = ((haut - bas) / pas).ceil().as_uvec3() + UVec3::splat(2);
    let bruit = |p: Vec3| {
        let q = p * 46.0;
        (q.x + 1.7 * (q.y * 0.7).sin()).sin() * (q.y * 1.1 + (q.z * 0.9).sin()).sin() * (q.z * 1.2 + 0.8 * q.x.sin()).cos()
    };
    let champ = |p: Vec3| {
        let mut d = f32::MAX;
        for o in os {
            let e = o.distance(p);
            // Minimum adouci : les volumes se soudent.
            let h = (fondu - (d - e).abs()).max(0.0) / fondu;
            d = d.min(e) - h * h * fondu * 0.25;
        }
        d + bruit(p) * poil
    };
    let teinte = |p: Vec3| {
        let (mut s, mut c) = (0.0, Vec3::ZERO);
        for o in os {
            let w = (-(o.distance(p).max(0.0) / (fondu * 0.22))).exp().powi(2) + 1e-6;
            let l = rgb(o.c).to_linear();
            c += Vec3::new(l.red, l.green, l.blue) * w;
            s += w;
        }
        c / s * (0.86 + 0.28 * grain((p.x * 4001.0 + p.y * 1777.0 + p.z * 977.0).abs() as usize))
    };
    let k = |x: u32, y: u32, z: u32| (x + n.x * (y + n.y * z)) as usize;
    let v: Vec<f32> = (0..n.x * n.y * n.z).map(|i| champ(bas + Vec3::new((i % n.x) as f32, (i / n.x % n.y) as f32, (i / n.x / n.y) as f32) * pas)).collect();
    // Un sommet par cellule traversée, au milieu des passages de la surface.
    let mut rang = vec![u32::MAX; v.len()];
    let (mut p, mut c, mut nn, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let coin = |m: u32| (x + (m & 1), y + (m >> 1 & 1), z + (m >> 2));
                let val = |m: u32| { let (a, b, c) = coin(m); v[k(a, b, c)] };
                let (mut s, mut q) = (Vec3::ZERO, 0.0);
                for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                    let (u, w) = (val(a), val(b));
                    if (u < 0.0) != (w < 0.0) {
                        let f = |m: u32| { let (a, b, c) = coin(m); Vec3::new(a as f32, b as f32, c as f32) };
                        s += f(a).lerp(f(b), u / (u - w));
                        q += 1.0;
                    }
                }
                if q > 0.0 {
                    rang[k(x, y, z)] = p.len() as u32;
                    let pt = bas + s / q * pas;
                    let e = pas * 0.6;
                    let d = |a: Vec3| champ(pt + a * e) - champ(pt - a * e);
                    nn.push(Vec3::new(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)).normalize_or(Vec3::Y).to_array());
                    let t = teinte(pt);
                    c.push([t.x, t.y, t.z, crate::matiere::couche::UNI as f32 / 32.0]);
                    p.push(pt.to_array());
                }
            }
        }
    }
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let ici = v[k(x, y, z)] < 0.0;
                for (la, quatre) in [(v[k(x + 1, y, z)], [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)]), (v[k(x, y + 1, z)], [(0, 0, 0), (0, 0, 1), (1, 0, 1), (1, 0, 0)]), (v[k(x, y, z + 1)], [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)])] {
                    if ici == (la < 0.0) {
                        continue;
                    }
                    let q = quatre.map(|(a, b, c)| rang[k(x - a, y - b, z - c)]);
                    i.extend(if ici { [q[0], q[1], q[2], q[0], q[2], q[3]] } else { [q[0], q[2], q[1], q[0], q[3], q[2]] });
                }
            }
        }
    }
    let mut f = Forme::default();
    for o in tous.iter().filter(|o| oeil(o)) {
        f.galet(o.c, o.b, Vec3::splat(o.s * 1.2), 0.0);
        // Un reflet donne vie au regard.
        if o.b.x != 0.0 {
            f.galet(0xF4F4EE, o.b + Vec3::new(o.b.x.signum() * 0.75, 0.75, 0.45) * o.s, Vec3::splat(o.s * 0.3), 0.0);
        }
    }
    i.extend(p.len() as u32..(p.len() + f.p.len()) as u32);
    p.extend(f.p);
    nn.extend(f.n);
    c.extend(f.c);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nn)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
        .with_inserted_indices(Indices::U32(i))
}

fn corps(m: Mesh) -> Morceau {
    Morceau { maille: m, poils: None, pivot: Vec3::ZERO, ampleur: 0.0, phase: 0.0, aile: false }
}
/// Un corps et son pelage.
fn velu(os: &[Os], fondu: f32, grain: f32, finesse: usize, g: Pelage) -> Morceau {
    let maille = chair(os, fondu, grain, finesse);
    Morceau { poils: vetir(&maille, os, g), ..corps(maille) }
}
fn patte(x: f32, y: f32, z: f32, phase: f32, ampleur: f32, os: &[Os]) -> Morceau {
    Morceau { pivot: Vec3::new(x, y, z), ampleur, phase, ..velu(os, 0.02, 0.0, 16, fourrure(0.02, 700)) }
}

pub fn oeuf() -> Mesh {
    chair(&[os([0.0, 0.05, 0.0], [0.0, 0.085, 0.0], 0.05, 0.036, 0xE6D8C0)], 0.03, 0.0, 14)
}

/// Corps d'un animal adulte, tourné vers +Z.
pub fn silhouette(e: Espece) -> Vec<Morceau> {
    let pi = std::f32::consts::PI;
    match e {
        Espece::Poule => {
            let (roux, sombre, crete, bec) = (0x74452A, 0x3A281E, 0xA02A20, 0xB8924A);
            let mut v = vec![velu(&[
                os([0.0, 0.24, -0.04], [0.0, 0.26, 0.08], 0.115, 0.105, roux),
                os([0.0, 0.28, 0.12], [0.0, 0.42, 0.17], 0.07, 0.042, 0x8E5A36),
                os([0.0, 0.445, 0.175], [0.0, 0.45, 0.19], 0.043, 0.036, 0x8E5A36),
                os([0.0, 0.44, 0.225], [0.0, 0.43, 0.255], 0.014, 0.004, bec),
                os([0.0, 0.49, 0.15], [0.0, 0.50, 0.205], 0.012, 0.014, crete),
                os([0.0, 0.405, 0.215], [0.0, 0.385, 0.215], 0.012, 0.013, crete),
                os([0.0, 0.30, -0.12], [0.0, 0.45, -0.25], 0.06, 0.028, sombre),
                os([0.05, 0.27, 0.05], [0.075, 0.25, -0.13], 0.07, 0.035, 0x6A3E26),
                os([-0.05, 0.27, 0.05], [-0.075, 0.25, -0.13], 0.07, 0.035, 0x6A3E26),
                os([0.030, 0.456, 0.20], [0.033, 0.456, 0.20], 0.008, 0.008, 0x0A0806),
                os([-0.030, 0.456, 0.20], [-0.033, 0.456, 0.20], 0.008, 0.008, 0x0A0806),
            ], 0.035, 0.0025, 44, plume(0.045, 0.0085, 2600))];
            for (s, f) in [(-1.0, 0.0), (1.0, pi)] {
                v.push(patte(0.05 * s, 0.16, 0.0, f, 0.6, &[os([0.0, 0.0, 0.0], [0.0, -0.05, 0.0], 0.03, 0.016, roux), os([0.0, -0.05, 0.0], [0.0, -0.155, 0.01], 0.010, 0.009, bec), os([0.0, -0.155, 0.0], [0.0, -0.157, 0.06], 0.008, 0.005, bec), os([0.0, -0.155, 0.01], [0.03, -0.157, 0.045], 0.007, 0.004, bec), os([0.0, -0.155, 0.01], [-0.03, -0.157, 0.045], 0.007, 0.004, bec)]));
            }
            v
        }
        Espece::Canard => {
            let (blanc, bec) = (0xDAD6CA, 0xD08A2C);
            vec![velu(&[
                os([0.0, 0.17, -0.10], [0.0, 0.18, 0.08], 0.10, 0.10, blanc),
                os([0.0, 0.20, -0.16], [0.0, 0.26, -0.25], 0.06, 0.015, blanc),
                os([0.0, 0.22, 0.13], [0.0, 0.38, 0.15], 0.05, 0.034, blanc),
                os([0.0, 0.40, 0.16], [0.0, 0.405, 0.18], 0.044, 0.038, blanc),
                os([0.0, 0.39, 0.215], [0.0, 0.383, 0.27], 0.018, 0.014, bec),
                os([0.06, 0.20, 0.06], [0.07, 0.21, -0.16], 0.055, 0.02, 0xCBC6B8),
                os([-0.06, 0.20, 0.06], [-0.07, 0.21, -0.16], 0.055, 0.02, 0xCBC6B8),
                os([0.034, 0.415, 0.185], [0.036, 0.415, 0.185], 0.008, 0.008, 0x0A0806),
                os([-0.034, 0.415, 0.185], [-0.036, 0.415, 0.185], 0.008, 0.008, 0x0A0806),
                os([0.04, 0.09, 0.0], [0.04, 0.01, 0.01], 0.012, 0.010, bec),
                os([-0.04, 0.09, 0.0], [-0.04, 0.01, 0.01], 0.012, 0.010, bec),
                os([0.04, 0.01, 0.0], [0.045, 0.008, 0.06], 0.010, 0.016, bec),
                os([-0.04, 0.01, 0.0], [-0.045, 0.008, 0.06], 0.010, 0.016, bec),
            ], 0.035, 0.0015, 42, plume(0.045, 0.009, 2600))]
        }
        Espece::Poisson => vec![corps(chair(&[
            os([0.0, 0.0, -0.08], [0.0, 0.0, 0.06], 0.022, 0.036, 0xB86A34),
            os([0.0, 0.0, 0.06], [0.0, 0.0, 0.12], 0.036, 0.018, 0xC98A54),
            os([0.0, 0.012, -0.10], [0.0, 0.035, -0.17], 0.010, 0.008, 0xCFA070),
            os([0.0, -0.012, -0.10], [0.0, -0.03, -0.16], 0.010, 0.008, 0xCFA070),
            os([0.0, 0.03, 0.03], [0.0, 0.05, -0.03], 0.010, 0.006, 0xC98A54),
        ], 0.02, 0.001, 30))],
        Espece::Lapin => {
            let (poil, clair) = (0x7E6A54, 0xB3A591);
            let mut v = vec![velu(&[
                os([0.0, 0.14, -0.10], [0.0, 0.13, 0.05], 0.092, 0.072, poil),
                os([0.0, 0.17, 0.08], [0.0, 0.225, 0.13], 0.055, 0.052, poil),
                os([0.0, 0.225, 0.14], [0.0, 0.205, 0.195], 0.050, 0.030, poil),
                os([0.0, 0.20, 0.21], [0.0, 0.20, 0.215], 0.014, 0.012, 0x9A7A6A),
                os([0.024, 0.27, 0.115], [0.036, 0.385, 0.07], 0.018, 0.013, 0x8E7862),
                os([-0.024, 0.27, 0.115], [-0.036, 0.385, 0.07], 0.018, 0.013, 0x8E7862),
                os([0.0, 0.16, -0.20], [0.0, 0.17, -0.215], 0.032, 0.030, 0xE4DED2),
                os([0.0, 0.10, 0.10], [0.0, 0.09, -0.04], 0.05, 0.05, clair),
                os([0.055, 0.10, -0.11], [0.06, 0.03, -0.05], 0.055, 0.026, poil),
                os([-0.055, 0.10, -0.11], [-0.06, 0.03, -0.05], 0.055, 0.026, poil),
                os([0.060, 0.018, -0.09], [0.060, 0.016, 0.0], 0.020, 0.017, poil),
                os([-0.060, 0.018, -0.09], [-0.060, 0.016, 0.0], 0.020, 0.017, poil),
                os([0.044, 0.235, 0.155], [0.047, 0.235, 0.155], 0.011, 0.011, 0x0E0A08),
                os([-0.044, 0.235, 0.155], [-0.047, 0.235, 0.155], 0.011, 0.011, 0x0E0A08),
            ], 0.04, 0.002, 46, fourrure(0.03, 8000))];
            for (s, f) in [(-1.0, 0.0), (1.0, 0.5)] {
                v.push(patte(0.035 * s, 0.10, 0.07, f, 0.5, &[os([0.0, 0.0, 0.0], [0.0, -0.085, 0.01], 0.022, 0.014, poil), os([0.0, -0.088, 0.01], [0.0, -0.09, 0.035], 0.014, 0.012, clair)]));
            }
            v
        }
        Espece::Oiseau => {
            let (dos, gorge) = (0x54483A, 0xB55A2C);
            let mut v = vec![velu(&[
                os([0.0, 0.0, -0.04], [0.0, 0.012, 0.045], 0.044, 0.046, dos),
                os([0.0, -0.012, 0.03], [0.0, 0.03, 0.075], 0.040, 0.026, gorge),
                os([0.0, 0.052, 0.07], [0.0, 0.054, 0.08], 0.033, 0.028, 0x5E5040),
                os([0.0, 0.050, 0.105], [0.0, 0.046, 0.13], 0.007, 0.002, 0x2E2822),
                os([0.0, 0.0, -0.08], [0.0, 0.006, -0.17], 0.020, 0.012, 0x453A2E),
                os([0.0, -0.028, -0.02], [0.0, -0.022, 0.02], 0.026, 0.028, 0xBDB19C),
                os([0.024, 0.062, 0.092], [0.026, 0.062, 0.092], 0.006, 0.006, 0x080604),
                os([-0.024, 0.062, 0.092], [-0.026, 0.062, 0.092], 0.006, 0.006, 0x080604),
            ], 0.022, 0.001, 36, plume(0.022, 0.0045, 900))];
            for s in [-1.0, 1.0] {
                let mut f = Forme::default();
                for k in 0..8 {
                    // Des rémiges en éventail.
                    let t = k as f32 / 7.0;
                    f.feuille(mixe(dos, 0x2E2720, t), Vec3::new(s * 0.09 * t, 0.0, 0.025 - 0.01 * t), if s > 0.0 { -1.4 * (1.0 - t) } else { pi + 1.4 * (1.0 - t) }, 0.05, 0.09 + 0.03 * t, 0.034, 0.1, 0.5);
                }
                v.push(Morceau { maille: f.maillage(), poils: None, pivot: Vec3::new(0.035 * s, 0.02, 0.02), ampleur: s, phase: 0.0, aile: true });
            }
            v
        }
        Espece::Herisson => {
            let mut f = Forme::default();
            // Des piquants couchés vers l'arrière.
            for n in 0..520 {
                let (a, b) = (n as f32 * 2.399, (n as f32 / 520.0).sqrt() * 1.75);
                let d = Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
                if d.z > 0.72 || d.y < -0.1 {
                    continue;
                }
                let o = Vec3::new(0.0, 0.10, -0.02) + d * Vec3::new(0.095, 0.095, 0.125);
                let v = (d + Vec3::new(0.0, 0.15, -0.55)).normalize() * 0.05;
                let l = v.cross(d).normalize_or(Vec3::X) * 0.0032;
                for (h, q, r, w) in [(0x3A2C20, 0.0, 0.7, 1.0), (0xB9A684, 0.7, 1.0, 0.5)] {
                    f.face(h, &[o + v * q - l * w, o + v * q + l * w, o + v * r + l * w * 0.3, o + v * r - l * w * 0.3], d);
                }
            }
            vec![
                velu(&[
                    os([0.0, 0.10, -0.07], [0.0, 0.095, 0.04], 0.085, 0.078, 0x4A3828),
                    os([0.0, 0.075, 0.08], [0.0, 0.062, 0.145], 0.052, 0.018, 0x9A7E60),
                    os([0.0, 0.066, 0.165], [0.0, 0.066, 0.168], 0.010, 0.010, 0x120C08),
                    os([0.026, 0.09, 0.115], [0.028, 0.09, 0.115], 0.008, 0.008, 0x080604),
                    os([-0.026, 0.09, 0.115], [-0.028, 0.09, 0.115], 0.008, 0.008, 0x080604),
                    os([0.045, 0.03, 0.05], [0.05, 0.006, 0.065], 0.016, 0.012, 0x7A6048),
                    os([-0.045, 0.03, 0.05], [-0.05, 0.006, 0.065], 0.016, 0.012, 0x7A6048),
                    os([0.05, 0.03, -0.07], [0.055, 0.006, -0.06], 0.016, 0.012, 0x7A6048),
                    os([-0.05, 0.03, -0.07], [-0.055, 0.006, -0.06], 0.016, 0.012, 0x7A6048),
                ], 0.03, 0.001, 34, fourrure(0.018, 1500)),
                corps(f.maillage()),
            ]
        }
        Espece::Renard => {
            let (roux, blanc, noir) = (0x80502E, 0xD8CCB8, 0x221A14);
            let mut v = vec![velu(&[
                os([0.0, 0.33, -0.22], [0.0, 0.34, 0.12], 0.080, 0.088, roux),
                os([0.0, 0.29, 0.10], [0.0, 0.31, 0.19], 0.060, 0.045, blanc),
                os([0.0, 0.37, 0.16], [0.0, 0.46, 0.25], 0.065, 0.052, roux),
                os([0.0, 0.475, 0.27], [0.0, 0.470, 0.30], 0.058, 0.048, roux),
                os([0.0, 0.455, 0.33], [0.0, 0.440, 0.41], 0.030, 0.014, roux),
                os([0.0, 0.440, 0.31], [0.0, 0.430, 0.39], 0.026, 0.010, blanc),
                os([0.0, 0.447, 0.425], [0.0, 0.447, 0.428], 0.011, 0.011, noir),
                os([0.034, 0.52, 0.26], [0.046, 0.585, 0.25], 0.024, 0.006, roux),
                os([-0.034, 0.52, 0.26], [-0.046, 0.585, 0.25], 0.024, 0.006, roux),
                os([0.032, 0.487, 0.325], [0.034, 0.487, 0.325], 0.008, 0.008, 0x0A0603),
                os([-0.032, 0.487, 0.325], [-0.034, 0.487, 0.325], 0.008, 0.008, 0x0A0603),
                os([0.0, 0.33, -0.28], [0.0, 0.24, -0.42], 0.034, 0.060, roux),
                os([0.0, 0.24, -0.42], [0.0, 0.22, -0.56], 0.062, 0.045, roux),
                os([0.0, 0.22, -0.60], [0.0, 0.225, -0.65], 0.036, 0.010, blanc),
            ], 0.045, 0.0028, 62, fourrure(0.05, 15000))];
            for (x, z, f) in [(-1.0, 0.13, 0.0), (1.0, 0.13, pi), (-1.0, -0.2, pi), (1.0, -0.2, 0.0)] {
                v.push(patte(0.048 * x, 0.30, z, f, 0.55, &[os([0.0, 0.0, 0.0], [0.0, -0.12, 0.0], 0.040, 0.022, roux), os([0.0, -0.12, 0.0], [0.0, -0.275, 0.008], 0.018, 0.013, noir), os([0.0, -0.283, 0.005], [0.0, -0.285, 0.035], 0.015, 0.013, noir)]));
            }
            v
        }
        Espece::Abeille => {
            // Un petit essaim, à l'échelle où l'on peut encore le voir.
            let mut f = Forme { cotes: 8, ..default() };
            for k in 0..9 {
                let g = |s: usize| grain(k * 31 + s * 7) - 0.5;
                let p = Vec3::new(g(1) * 0.7, g(2) * 0.4 + 0.1, g(3) * 0.7);
                f.galet(0xA87420, p, Vec3::new(0.012, 0.012, 0.018), 0.0);
                f.galet(0x241A10, p - Vec3::Z * 0.016, Vec3::new(0.011, 0.011, 0.016), 0.0);
                for s in [0.0, pi] {
                    f.feuille(0xD8DDDC, p + Vec3::Y * 0.010, s, 0.35, 0.034, 0.014, 0.1, 0.6);
                }
            }
            vec![corps(f.maillage())]
        }
        Espece::Grenouille => {
            let (dos, ventre) = (0x4E6E2A, 0xA8AC74);
            vec![corps(chair(&[
                os([0.0, 0.045, -0.05], [0.0, 0.06, 0.03], 0.042, 0.038, dos),
                os([0.0, 0.062, 0.05], [0.0, 0.055, 0.075], 0.034, 0.022, dos),
                os([0.0, 0.035, 0.0], [0.0, 0.045, 0.05], 0.036, 0.026, ventre),
                os([0.022, 0.092, 0.052], [0.024, 0.093, 0.052], 0.013, 0.013, 0x8A7A2A),
                os([-0.022, 0.092, 0.052], [-0.024, 0.093, 0.052], 0.013, 0.013, 0x8A7A2A),
                os([0.03, 0.095, 0.058], [0.032, 0.095, 0.058], 0.007, 0.007, 0x080804),
                os([-0.03, 0.095, 0.058], [-0.032, 0.095, 0.058], 0.007, 0.007, 0x080804),
                os([0.035, 0.035, -0.05], [0.075, 0.03, 0.015], 0.020, 0.014, dos),
                os([-0.035, 0.035, -0.05], [-0.075, 0.03, 0.015], 0.020, 0.014, dos),
                os([0.075, 0.025, 0.015], [0.07, 0.006, -0.05], 0.013, 0.008, dos),
                os([-0.075, 0.025, 0.015], [-0.07, 0.006, -0.05], 0.013, 0.008, dos),
                os([0.070, 0.006, -0.05], [0.085, 0.005, 0.01], 0.007, 0.008, dos),
                os([-0.070, 0.006, -0.05], [-0.085, 0.005, 0.01], 0.007, 0.008, dos),
                os([0.030, 0.04, 0.04], [0.045, 0.006, 0.055], 0.012, 0.007, dos),
                os([-0.030, 0.04, 0.04], [-0.045, 0.006, 0.055], 0.012, 0.007, dos),
            ], 0.018, 0.001, 40))]
        }
    }
}

/// Le jardinier : bottes, salopette de toile, chapeau de paille.
pub fn jardinier() -> Vec<Morceau> {
    let pi = std::f32::consts::PI;
    let (toile, chemise, peau, botte) = (0x3E5266, 0xA6906A, 0xB98A68, 0x34402E);
    let mut v = vec![corps(chair(&[
        os([0.0, 0.50, 0.0], [0.0, 0.60, 0.0], 0.088, 0.085, toile),
        os([0.0, 0.62, 0.0], [0.0, 0.78, -0.005], 0.088, 0.10, toile),
        os([0.075, 0.80, 0.0], [-0.075, 0.80, 0.0], 0.060, 0.060, chemise),
        os([0.0, 0.86, 0.0], [0.0, 0.91, 0.005], 0.036, 0.034, peau),
        os([0.0, 0.97, 0.012], [0.0, 1.005, 0.008], 0.066, 0.068, peau),
        os([0.0, 0.965, 0.075], [0.0, 0.955, 0.082], 0.014, 0.013, peau),
        os([0.0, 1.0, -0.03], [0.0, 0.94, -0.045], 0.060, 0.036, 0x4A3424),
        os([0.026, 0.985, 0.071], [0.027, 0.985, 0.071], 0.007, 0.007, 0x100C0A),
        os([-0.026, 0.985, 0.071], [-0.027, 0.985, 0.071], 0.007, 0.007, 0x100C0A),
    ], 0.035, 0.0, 60))];
    for (s, f) in [(-1.0, 0.0), (1.0, pi)] {
        v.push(patte(0.05 * s, 0.50, 0.0, f, 0.55, &[os([0.0, 0.0, 0.0], [0.0, -0.22, 0.0], 0.058, 0.046, toile), os([0.0, -0.22, 0.0], [0.0, -0.30, 0.0], 0.046, 0.044, toile), os([0.0, -0.30, 0.0], [0.0, -0.45, 0.0], 0.050, 0.042, botte), os([0.0, -0.465, 0.0], [0.0, -0.468, 0.075], 0.034, 0.030, botte)]));
        v.push(patte(0.128 * s, 0.80, 0.0, f + pi, 0.45, &[os([0.0, 0.0, 0.0], [0.02 * s, -0.15, 0.0], 0.044, 0.036, chemise), os([0.02 * s, -0.15, 0.0], [0.02 * s, -0.28, 0.04], 0.033, 0.024, peau), os([0.02 * s, -0.30, 0.045], [0.02 * s, -0.325, 0.055], 0.026, 0.020, peau)]));
    }
    let mut c = Forme { cotes: 24, couche: crate::matiere::couche::CHAUME, ..default() };
    c.cone(0xB79A5C, Vec3::Y * 1.02, 0.15, 0.13, 0.012);
    c.cone(0xB79A5C, Vec3::Y * 1.03, 0.078, 0.062, 0.075);
    c.couche = crate::matiere::couche::UNI;
    c.cone(0x6A3A2A, Vec3::Y * 1.032, 0.081, 0.078, 0.016);
    v.push(corps(c.maillage()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_bete_a_un_corps_ferme_de_taille_raisonnable() {
        for e in Espece::TOUTES {
            for m in silhouette(e) {
                let n = m.maille.count_vertices();
                assert!((20..14_000).contains(&n), "{e:?} : {n} sommets");
            }
        }
        assert_eq!(jardinier().len(), 6);
    }
}
