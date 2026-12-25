//! Maillages construits à la main : chaque face porte sa teinte et sa photo.

use crate::matiere::couche;
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use std::f32::consts::TAU;

pub fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub fn mixe(a: u32, b: u32, t: f32) -> u32 {
    let c = |d: u32| {
        let (a, b) = ((a >> d & 255) as f32, (b >> d & 255) as f32);
        ((a + (b - a) * t.clamp(0.0, 1.0)) as u32) << d
    };
    c(16) | c(8) | c(0)
}
/// Bruit fixe par rang, pour varier sans clignoter.
pub fn grain(i: usize) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).fract().abs()
}

pub struct Forme {
    pub p: Vec<[f32; 3]>,
    pub n: Vec<[f32; 3]>,
    pub c: Vec<[f32; 4]>,
    /// Photo des prochaines faces.
    pub couche: u8,
    /// Côtés des prochains cônes.
    pub cotes: usize,
}

impl Default for Forme {
    fn default() -> Self {
        Self { p: Vec::new(), n: Vec::new(), c: Vec::new(), couche: couche::UNI, cotes: 12 }
    }
}

impl Forme {
    /// Change de matériau pour la suite.
    pub fn en(&mut self, couche: u8) -> &mut Self {
        self.couche = couche;
        self
    }
    pub fn sommet(&mut self, hex: u32, p: Vec3, n: Vec3) {
        let mut c = rgb(hex).to_linear().to_f32_array();
        c[3] = self.couche as f32 / 32.0;
        self.p.push(p.into());
        self.n.push(n.into());
        self.c.push(c);
    }
    pub fn face(&mut self, hex: u32, coins: &[Vec3], normale: Vec3) {
        for k in 1..coins.len() - 1 {
            for v in [coins[0], coins[k], coins[k + 1]] {
                self.sommet(hex, v, normale);
            }
        }
    }
    /// Quadrilatère aux normales et couleurs propres à chaque coin.
    pub fn pan(&mut self, q: [(u32, Vec3, Vec3); 4]) {
        for k in [0, 1, 2, 0, 2, 3] {
            self.sommet(q[k].0, q[k].1, q[k].2);
        }
    }
    pub fn dalle(&mut self, hex: u32, o: Vec3, l: f32, p: f32) {
        let (x, z) = (Vec3::X * l / 2.0, Vec3::Z * p / 2.0);
        self.face(hex, &[o - x - z, o - x + z, o + x + z, o + x - z], Vec3::Y);
    }
    /// Boîte posée sur `o`.
    pub fn bloc(&mut self, hex: u32, o: Vec3, t: Vec3) {
        self.poutre(hex, o + Vec3::Y * t.y / 2.0, Quat::IDENTITY, t);
    }
    /// Boîte centrée sur `o`, tournée.
    pub fn poutre(&mut self, hex: u32, o: Vec3, q: Quat, t: Vec3) {
        let d = t / 2.0;
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let u = if n.y != 0.0 { Vec3::X } else { Vec3::Y };
            let v = n.cross(u);
            let coin = |a: f32, b: f32| o + q * ((n + u * a + v * b) * d);
            self.face(hex, &[coin(-1.0, -1.0), coin(1.0, -1.0), coin(1.0, 1.0), coin(-1.0, 1.0)], q * n);
        }
    }
    /// Chevron ou tasseau tendu entre deux points.
    pub fn barre(&mut self, hex: u32, a: Vec3, b: Vec3, e: f32) {
        let d = b - a;
        if d.length() > 1e-4 {
            self.poutre(hex, (a + b) / 2.0, Quat::from_rotation_arc(Vec3::Y, d.normalize()), Vec3::new(e, d.length(), e));
        }
    }
    /// Tronc de cône vertical, de rayon `r` en bas et `s` en haut, aux flancs lisses.
    pub fn cone(&mut self, hex: u32, o: Vec3, r: f32, s: f32, h: f32) {
        let n_cotes = self.cotes;
        let d = |k: usize| Vec3::from((Vec2::from_angle(k as f32 / n_cotes as f32 * TAU), 0.0)).xzy();
        let haut = o + Vec3::Y * h;
        for k in 0..n_cotes {
            let (a, b) = (d(k), d(k + 1));
            let n = |v: Vec3| (v * h + Vec3::Y * (r - s)).normalize_or(Vec3::Y);
            self.pan([(hex, o + a * r, n(a)), (hex, o + b * r, n(b)), (hex, haut + b * s, n(b)), (hex, haut + a * s, n(a))]);
        }
        if s > 0.0 {
            self.face(hex, &(0..n_cotes).map(|k| haut + d(k) * s).collect::<Vec<_>>(), Vec3::Y);
        }
    }
    /// Ellipsoïde lisse, cabossé de `bosse`.
    pub fn galet(&mut self, hex: u32, o: Vec3, r: Vec3, bosse: f32) {
        let (m, l) = (10, 6);
        let g = |i: usize, j: usize| {
            let (a, b) = ((i % m) as f32 / m as f32 * TAU, j as f32 / l as f32 * TAU / 2.0);
            let d = Vec3::new(a.cos() * b.sin(), b.cos(), a.sin() * b.sin());
            let k = if j == 0 || j == l { 1.0 } else { 1.0 + bosse * (grain((o.x * 97.0 + o.z * 31.0).abs() as usize + i % m * 7 + j * 13) - 0.5) };
            (hex, o + d * r * k, (d / r).normalize())
        };
        for j in 0..l {
            for i in 0..m {
                self.pan([g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1)]);
            }
        }
    }
    pub fn ruban(&mut self, hex: u32, a: Vec3, b: Vec3, l: f32) {
        let u = (b - a).normalize_or_zero() * l / 2.0;
        let v = Vec3::new(-u.z, 0.0, u.x);
        self.face(hex, &[a - u - v, a - u + v, b + u + v, b + u - v], Vec3::Y);
    }
    /// Une feuille courbe, pliée le long de sa nervure. `dos` : part de la longueur où elle est la plus large.
    #[allow(clippy::too_many_arguments)]
    pub fn feuille(&mut self, hex: u32, o: Vec3, tour: f32, leve: f32, long: f32, large: f32, chute: f32, dos: f32) {
        const S: usize = 5;
        let (plan, cote) = (Vec3::new(tour.cos(), 0.0, tour.sin()), Vec3::new(-tour.sin(), 0.0, tour.cos()));
        let (mut q, mut rang) = (o, Vec::with_capacity(S + 1));
        let pale = mixe(hex, 0xD8E2A8, 0.22);
        for k in 0..=S {
            let t = k as f32 / S as f32;
            let e = leve - chute * t;
            let d = plan * e.cos() + Vec3::Y * e.sin();
            let n = d.cross(cote).normalize() * -1.0;
            let n = if n.y < 0.0 { -n } else { n };
            let l = large * (if t < dos { (t / dos).powf(0.6) } else { (1.0 - (t - dos) / (1.0 - dos)).max(0.0).powf(0.75) }).max(0.04);
            let c = mixe(mixe(hex, 0x1C3012, 0.35), hex, 0.3 + 0.7 * t);
            rang.push([(c, q - cote * l / 2.0 + n * l * 0.16, (n - cote * 0.45).normalize()), (mixe(pale, c, 0.3), q, n), (c, q + cote * l / 2.0 + n * l * 0.16, (n + cote * 0.45).normalize())]);
            q += d * long / S as f32;
        }
        for k in 0..S {
            for m in 0..2 {
                self.pan([rang[k][m], rang[k][m + 1], rang[k + 1][m + 1], rang[k + 1][m]]);
            }
        }
    }
    /// Fait tourner de `rot` quarts de tour ce qui a été dessiné depuis `debut`.
    pub fn tourner(&mut self, debut: usize, pivot: Vec3, rot: u8) {
        let q = quart(rot);
        for (p, n) in self.p[debut..].iter_mut().zip(&mut self.n[debut..]) {
            *p = (pivot + q * (Vec3::from(*p) - pivot)).into();
            *n = (q * Vec3::from(*n)).into();
        }
    }
    /// Étire ce qui a été dessiné depuis `debut`, pour montrer un chantier qui avance.
    pub fn etirer(&mut self, debut: usize, pivot: Vec3, k: Vec3) {
        for p in &mut self.p[debut..] {
            *p = (pivot + (Vec3::from(*p) - pivot) * k).into();
        }
    }
    pub fn maillage(mut self) -> Mesh {
        if self.p.is_empty() {
            // Un maillage sans sommet déclenche un avertissement du moteur.
            self.face(0, &[Vec3::ZERO; 3], Vec3::Y);
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c)
    }
}

/// Quarts de tour : le sud passe à l'est, puis au nord, puis à l'ouest.
pub fn quart(rot: u8) -> Quat {
    Quat::from_rotation_y(rot as f32 * std::f32::consts::FRAC_PI_2)
}
