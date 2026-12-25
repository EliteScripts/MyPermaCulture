//! Le sol vu de près : relief adouci, berges, fossés, terrasses, eau, herbe et cartes pour les shaders.

use crate::{matiere::Cartes, simulation::*, terrain::*};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

/// Points du relief fin par case.
pub const FIN: usize = 4;
/// Cases dessinées finement au-delà du bord.
const MARGE: usize = 4;
const LARGE: usize = N + 2 * MARGE;
const COTE: usize = LARGE * FIN + 1;

fn hasard(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}
/// Bruit doux, entre 0 et 1.
pub fn bruit(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v, i, j) = (s(x - i), s(y - j), i as i32, j as i32);
    let h = |a, b| hasard(i + a, j + b);
    (h(0, 0) * (1.0 - u) + h(1, 0) * u) * (1.0 - v) + (h(0, 1) * (1.0 - u) + h(1, 1) * u) * v
}
fn doux(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Relief dessiné, en points fins depuis le coin nord-ouest de la marge.
pub struct Relief {
    h: Vec<f32>,
    /// Altitude de la surface de l'eau au-dessus de chaque point, là où il y en a.
    eau: Vec<f32>,
}

const SEC: f32 = f32::MIN;

/// Part d'une nature de sol en un point, lissée entre les centres des cases.
fn part(cases: &[f32], x: f32, y: f32) -> f32 {
    let (x, y) = ((x - 0.5).clamp(0.0, N as f32 - 1.001), (y - 0.5).clamp(0.0, N as f32 - 1.001));
    let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
    let c = |a: usize, b: usize| cases[(j + b) * N + i + a];
    (c(0, 0) * (1.0 - u) + c(1, 0) * u) * (1.0 - v) + (c(0, 1) * (1.0 - u) + c(1, 1) * u) * v
}

/// Altitude lissée par des courbes de Catmull-Rom, qui passent par chaque coin.
fn courbe(t: &Terrain, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, N as f32 - 0.001), y.clamp(0.0, N as f32 - 0.001));
    let (i, j, u, v) = (x as i32, y as i32, x.fract(), y.fract());
    let p = |t: f32| {
        let (t2, t3) = (t * t, t * t * t);
        [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2]
    };
    let (a, b) = (p(u), p(v));
    let mut s = 0.0;
    for (l, b) in b.iter().enumerate() {
        for (k, a) in a.iter().enumerate() {
            let (c, l) = ((i + k as i32 - 1).clamp(0, N as i32), (j + l as i32 - 1).clamp(0, N as i32));
            s += a * b * t.coins[l as usize * (N + 1) + c as usize];
        }
    }
    s
}

/// Campagne au-delà du terrain : elle part du bord et s'élève vers des collines lointaines.
pub fn campagne(t: &Terrain, x: f32, y: f32) -> f32 {
    let n = N as f32;
    let (a, b) = (x.clamp(0.0, n), y.clamp(0.0, n));
    let d = (x - a).hypot(y - b);
    let bord = courbe(t, a, b);
    if d <= 0.0 {
        return bord;
    }
    let q = |e: f32| bruit(x * e + 91.7, y * e + 13.3) - 0.35;
    let vallons = 2.0 + 13.0 * q(0.021) + 5.0 * q(0.05) + 1.2 * q(0.16);
    let monts = doux(70.0, 420.0, d) * (26.0 + 95.0 * bruit(x * 0.0065 + 3.0, y * 0.0065 + 8.0) + 30.0 * bruit(x * 0.018, y * 0.018));
    let k = (-d / 22.0).exp();
    bord * k + (vallons * (1.0 - (-d / 60.0).exp()) + bord.min(6.0) * 0.6 + monts) * (1.0 - k)
}

impl Relief {
    pub fn de(jeu: &Jeu) -> Self {
        let t = &jeu.terrain;
        let est = |f: fn(Sol) -> bool| t.cases.iter().map(|c| f(c.sol) as u8 as f32).collect::<Vec<_>>();
        let (etang, fosse) = (est(|s| s == Sol::Eau), est(|s| s == Sol::Fosse));
        let mut r = Self { h: vec![0.0; COTE * COTE], eau: vec![SEC; COTE * COTE] };
        let point = |k: usize| {
            let mut eau = SEC;
            let (x, y) = Self::ou(k);
            let dehors = x < 0.0 || y < 0.0 || x > N as f32 || y > N as f32;
            let mut h = if dehors { campagne(t, x, y) } else { courbe(t, x, y) };
            // Le bruit fait onduler les berges.
            let (dx, dy) = ((bruit(x * 1.3, y * 1.3) - 0.5) * 0.7, (bruit(x * 1.3 + 40.0, y * 1.3) - 0.5) * 0.7);
            // Une rive ferme toujours l'étang avant le bord du terrain.
            let bord = x.min(y).min(N as f32 - x).min(N as f32 - y);
            let e = part(&etang, x + dx, y + dy) * doux(0.2, 2.6, bord + dx);
            if e > 0.02 {
                // Niveau de l'étang le plus proche.
                let (i, j) = (x.clamp(0.0, N as f32 - 1.0) as i32, y.clamp(0.0, N as f32 - 1.0) as i32);
                let mut niveau = f32::MAX;
                for b in (j - 2).max(0)..=(j + 2).min(N as i32 - 1) {
                    for a in (i - 2).max(0)..=(i + 2).min(N as i32 - 1) {
                        if etang[b as usize * N + a as usize] > 0.0 {
                            niveau = niveau.min(t.hauteur(b as usize * N + a as usize));
                        }
                    }
                }
                if niveau < f32::MAX {
                    h = h - 0.10 * doux(0.05, 0.4, e) - 0.95 * doux(0.36, 0.95, e);
                    eau = niveau - 0.12;
                }
            }
            let f = part(&fosse, x + dx * 0.3, y + dy * 0.3);
            if f > 0.02 {
                h -= 0.42 * doux(0.15, 0.85, f);
                let c = t.cases[(y.clamp(0.0, N as f32 - 1.0) as usize) * N + x.clamp(0.0, N as f32 - 1.0) as usize];
                if c.sol == Sol::Fosse && c.eau > 0.7 {
                    eau = courbe(t, x, y) - 0.38 + 0.09 * c.eau.min(2.5);
                }
            }
            (h, eau)
        };
        // Chaque point est indépendant : on se partage les lignes entre les cœurs.
        let part = COTE * COTE / std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) + 1;
        std::thread::scope(|s| {
            for (n, (h, eau)) in r.h.chunks_mut(part).zip(r.eau.chunks_mut(part)).enumerate() {
                let point = &point;
                s.spawn(move || {
                    for (k, (h, eau)) in h.iter_mut().zip(eau).enumerate() {
                        (*h, *eau) = point(n * part + k);
                    }
                });
            }
        });
        // Terrasses des ouvrages, avec un talus autour.
        let abri = jeu.abri.map(|(a, coin, rot)| (coin, tourner(a.plan().taille, rot), jeu.niveau_abri));
        for (coin, taille, niveau) in abri.into_iter().chain(jeu.lieux.iter().map(|b| (b.coin, b.taille(), b.niveau))) {
            r.autour(coin, taille, |r, k, x, y| {
                let d = (coin.0 as f32 - x).max(x - (coin.0 + taille.0) as f32).max(0.0).hypot((coin.1 as f32 - y).max(y - (coin.1 + taille.1) as f32).max(0.0));
                let w = 1.0 - doux(0.1, 1.1, d);
                r.h[k] += (niveau - 0.01 - r.h[k]) * w;
                if w > 0.5 {
                    r.eau[k] = SEC;
                }
            });
        }
        // Mares et lacs creusés : une cuvette ronde qui se remplit.
        for b in jeu.lieux.iter().filter(|b| matches!(b.genre, Genre::Mare | Genre::Lac)) {
            let (coin, taille) = (b.coin, b.taille());
            let (cx, cy, l, p) = (coin.0 as f32 + taille.0 as f32 / 2.0, coin.1 as f32 + taille.1 as f32 / 2.0, taille.0 as f32 / 2.0, taille.1 as f32 / 2.0);
            let fait = (1.0 - b.reste / b.genre.plan().prix).clamp(0.05, 1.0);
            let fond = if b.genre == Genre::Lac { 1.3 } else { 0.8 } * fait;
            r.autour(coin, taille, |r, k, x, y| {
                let d = ((x - cx) / l).hypot((y - cy) / p) + (bruit(x * 1.1, y * 1.1) - 0.5) * 0.22;
                if d < 1.05 {
                    r.h[k] = b.niveau + 0.03 - fond * doux(1.0, 0.35, d);
                    if b.fini() {
                        r.eau[k] = b.niveau - 0.10 - fond * 0.6 * (1.0 - b.eau / 100.0).clamp(0.0, 1.0);
                    }
                }
            });
        }
        r
    }

    fn ou(k: usize) -> (f32, f32) {
        ((k % COTE) as f32 / FIN as f32 - MARGE as f32, (k / COTE) as f32 / FIN as f32 - MARGE as f32)
    }

    fn autour(&mut self, coin: (usize, usize), taille: (usize, usize), mut f: impl FnMut(&mut Self, usize, f32, f32)) {
        let b = |v: usize| (v + MARGE) * FIN;
        for y in b(coin.1) - 2 * FIN..=(b(coin.1 + taille.1) + 2 * FIN).min(COTE - 1) {
            for x in b(coin.0) - 2 * FIN..=(b(coin.0 + taille.0) + 2 * FIN).min(COTE - 1) {
                let k = y * COTE + x;
                let (a, b) = Self::ou(k);
                f(self, k, a, b);
            }
        }
    }

    /// Altitude du sol dessiné, en cases depuis le coin nord-ouest du terrain.
    pub fn altitude(&self, x: f32, y: f32) -> f32 {
        let q = |v: f32| ((v + MARGE as f32) * FIN as f32).clamp(0.0, COTE as f32 - 1.001);
        let (x, y) = (q(x), q(y));
        let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
        let c = |a: usize, b: usize| self.h[(j + b) * COTE + i + a];
        (c(0, 0) * (1.0 - u) + c(1, 0) * u) * (1.0 - v) + (c(0, 1) * (1.0 - u) + c(1, 1) * u) * v
    }

    pub fn maillage(&self) -> Mesh {
        let m = N as f32 / 2.0;
        let c = |x: usize, y: usize| self.h[y.min(COTE - 1) * COTE + x.min(COTE - 1)];
        let (mut p, mut n, mut t) = (Vec::with_capacity(COTE * COTE), Vec::with_capacity(COTE * COTE), Vec::with_capacity(COTE * COTE));
        for k in 0..COTE * COTE {
            let ((x, y), (i, j)) = (Self::ou(k), (k % COTE, k / COTE));
            let h = self.h[k];
            p.push([x - m, h, y - m]);
            let e = 1.0 / FIN as f32;
            let d = |a: f32, b: f32| (a - b) / e;
            let gx = if i == 0 || i == COTE - 1 { 0.0 } else { d(c(i - 1, j), c(i + 1, j)) / 2.0 };
            let gy = if j == 0 || j == COTE - 1 { 0.0 } else { d(c(i, j - 1), c(i, j + 1)) / 2.0 };
            n.push(Vec3::new(gx, 1.0, gy).normalize().to_array());
            // Creux assombris : la lumière du ciel y entre moins.
            let loin = 3.min(i).min(j).min(COTE - 1 - i).min(COTE - 1 - j);
            let moy = if loin == 0 { h } else { (c(i - loin, j) + c(i + loin, j) + c(i, j - loin) + c(i, j + loin)) / 4.0 };
            let eau = self.eau[k];
            let fond = if eau > SEC { doux(-0.05, 0.12, eau - h) } else { 0.0 };
            let rive = if eau > SEC { doux(-0.22, 0.0, eau - h) } else { 0.0 };
            t.push([fond, rive * 0.7, (1.0 - (moy - h) * 1.6).clamp(0.45, 1.0), 1.0]);
        }
        let mut i = Vec::with_capacity((COTE - 1) * (COTE - 1) * 6);
        for y in 0..COTE - 1 {
            for x in 0..COTE - 1 {
                let a = (y * COTE + x) as u32;
                let l = COTE as u32;
                i.extend([a, a + l, a + 1, a + 1, a + l, a + l + 1]);
            }
        }
        maille(p, n, None, t, i)
    }

    /// Surface de l'eau ; la profondeur, dans le rouge, décide de la transparence.
    pub fn eaux(&self, jeu: &Jeu) -> Mesh {
        let m = N as f32 / 2.0;
        let (mut p, mut n, mut t, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut carre = |q: [[f32; 4]; 4]| {
            let b = p.len() as u32;
            for [x, y, z, fond] in q {
                p.push([x, y, z]);
                n.push([0.0, 1.0, 0.0]);
                t.push([fond, 0.0, 0.0, 1.0]);
            }
            i.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
        };
        for y in 0..COTE - 1 {
            for x in 0..COTE - 1 {
                let q = [y * COTE + x, (y + 1) * COTE + x, (y + 1) * COTE + x + 1, y * COTE + x + 1];
                let niveau = q.iter().map(|k| self.eau[*k]).filter(|e| *e > SEC).fold(f32::MAX, f32::min);
                if niveau == f32::MAX || q.iter().all(|k| self.h[*k] > niveau) {
                    continue;
                }
                carre(q.map(|k| {
                    let (a, b) = Self::ou(k);
                    [a - m, if self.eau[k] > SEC { self.eau[k] } else { niveau }, b - m, (niveau - self.h[k]).max(0.0)]
                }));
            }
        }
        for b in jeu.lieux.iter().filter(|b| b.genre == Genre::Bassin && b.fini()) {
            let (l, h) = (b.taille(), b.niveau + 0.1 + b.eau * 0.0045);
            let (x0, y0, x1, y1) = (b.coin.0 as f32 - m + 0.12, b.coin.1 as f32 - m + 0.12, (b.coin.0 + l.0) as f32 - m - 0.12, (b.coin.1 + l.1) as f32 - m - 0.12);
            carre([[x0, h, y0, 0.6], [x0, h, y1, 0.6], [x1, h, y1, 0.6], [x1, h, y0, 0.6]]);
        }
        if p.is_empty() {
            // Un maillage vide déclenche un avertissement du moteur.
            (p, n, t, i) = (vec![[0.0; 3]; 3], vec![[0.0, 1.0, 0.0]; 3], vec![[0.0; 4]; 3], vec![0, 1, 2]);
        }
        maille(p, n, None, t, i)
    }

    /// Remplit les cartes lues par les shaders.
    pub fn cartographier(&self, jeu: &Jeu, minutes: &[f32], c: &Cartes, images: &mut Assets<Image>) {
        let o = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let cases = &jeu.terrain.cases;
        let mut ecrire = |h: &Handle<Image>, d: Vec<u8>| {
            if let Some(mut i) = images.get_mut(h) {
                i.data = Some(d);
            }
        };
        ecrire(&c.usage, cases.iter().flat_map(|c| [o(c.sentier.is_some() as u8 as f32), o(c.sable), o(c.mousse), o(c.eau)]).collect());
        ecrire(&c.vivant, cases.iter().flat_map(|c| [o(c.vie), o(if c.sol == Sol::Friche { 0.55 + 0.45 * (c.age / 50.0).min(1.0) } else { 0.0 }), o((c.sol == Sol::Arbre) as u8 as f32 * (0.4 + c.age / 200.0)), o(matches!(c.sol, Sol::Abri | Sol::Lieu(_)) as u8 as f32)]).collect());
        ecrire(&c.marche, minutes.iter().flat_map(|m| m.to_le_bytes()).collect());
        let (g, cote) = (MARGE * FIN, N * FIN + 1);
        ecrire(&c.relief, (0..cote * cote).flat_map(|k| self.h[(k / cote + g) * COTE + k % cote + g].to_le_bytes()).collect());
    }
}

fn maille(p: Vec<[f32; 3]>, n: Vec<[f32; 3]>, uv: Option<Vec<[f32; 2]>>, c: Vec<[f32; 4]>, i: Vec<u32>) -> Mesh {
    let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
        .with_inserted_indices(Indices::U32(i));
    if let Some(uv) = uv { m.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv) } else { m }
}

/// Anneau de campagne autour du terrain, de plus en plus grossier vers l'horizon.
pub fn horizon(t: &Terrain) -> Mesh {
    let m = N as f32 / 2.0;
    // Coordonnées serrées près du terrain, larges au loin.
    let mut axe: Vec<f32> = (0..=N / 2).map(|k| k as f32 * 2.0).collect();
    let (mut pas, mut d) = (1.5, 0.0);
    let mut dehors = Vec::new();
    while d < 900.0 {
        d += pas;
        pas *= 1.075;
        dehors.push(d);
    }
    axe = dehors.iter().rev().map(|d| -d).chain(axe).chain(dehors.iter().map(|d| N as f32 + d)).collect();
    let l = axe.len();
    let dedans = |x: f32, y: f32| x > -(MARGE as f32) + 0.9 && y > -(MARGE as f32) + 0.9 && x < (N + MARGE) as f32 - 0.9 && y < (N + MARGE) as f32 - 0.9;
    let (mut p, mut n, mut c, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in &axe {
        for x in &axe {
            let h = |x, y| campagne(t, x, y);
            let (x, y) = (*x, *y);
            // Sous le terrain fin, l'anneau s'enfonce pour ne pas le percer.
            p.push([x - m, h(x, y) - if dedans(x, y) { 3.0 } else { 0.03 }, y - m]);
            let e = 1.0 + ((x - x.clamp(0.0, N as f32)).hypot(y - y.clamp(0.0, N as f32)) * 0.03);
            n.push(Vec3::new(h(x - e, y) - h(x + e, y), 2.0 * e, h(x, y - e) - h(x, y + e)).normalize().to_array());
            c.push([0.0, 0.0, 1.0, 1.0]);
        }
    }
    for y in 0..l - 1 {
        for x in 0..l - 1 {
            if [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(a, b)| axe[x + a] >= 0.0 && axe[x + a] <= N as f32 && axe[y + b] >= 0.0 && axe[y + b] <= N as f32) {
                continue;
            }
            let a = (y * l + x) as u32;
            i.extend([a, a + l as u32, a + 1, a + 1, a + l as u32, a + l as u32 + 1]);
        }
    }
    maille(p, n, None, c, i)
}

/// Côté d'un carré d'herbe, en cases.
pub const TUILE: usize = 8;

/// Un carré d'herbe : `brins` brins répartis sans alignement, chacun large de `large` fois un vrai brin.
pub fn herbe(brins: usize, large: f32, plis: usize) -> Mesh {
    let mut h = Hasard::graine(31 + brins as u64);
    let (mut p, mut n, mut uv, mut c, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let cote = (brins as f32).sqrt().ceil() as usize;
    for k in 0..cote * cote {
        let place = |k: usize, a: f32| (k as f32 + a) / cote as f32 * TUILE as f32 - TUILE as f32 / 2.0;
        // Les brins poussent en touffes : chacun est attiré par le centre de la sienne.
        let (x, y) = (place(k % cote, h.f()), place(k / cote, h.f()));
        let touffe = |v: f32| (v * 3.0).round() / 3.0;
        let (x, y) = (x + (touffe(x) - x) * 0.35, y + (touffe(y) - y) * 0.35);
        let (r1, r2) = (h.f(), h.f());
        let a = h.f() * std::f32::consts::TAU;
        let (cote_b, avant) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
        let (penche, courbe) = (0.04 + 0.10 * h.f(), 0.05 + 0.16 * h.f());
        let l = 0.0115 * large * (0.7 + 0.6 * h.f());
        let b = p.len() as u32;
        for s in 0..=plis {
            let t = s as f32 / plis as f32;
            // Le shader multiplie x et z par quatre hauteurs : la forme est donnée pour une hauteur de 1.
            let axe = avant * (penche * t + courbe * t * t) + Vec3::Y * (t - 0.35 * courbe * t * t);
            let normale = (avant * -1.0 + Vec3::Y * 0.4).normalize();
            let epais = l * (1.0 - t.powi(2));
            for s in if t < 1.0 { &[-1.0, 1.0][..] } else { &[0.0][..] } {
                let q = axe + cote_b * *s * epais;
                p.push(q.to_array());
                n.push((normale + cote_b * *s * 0.5).normalize().to_array());
                uv.push([x, y]);
                // L'angle permet au shader de régler la largeur sans toucher à la courbure.
                c.push([r1, r2, t, a / std::f32::consts::TAU]);
            }
        }
        for s in 0..plis as u32 {
            let q = b + 2 * s;
            i.extend(if s + 1 < plis as u32 { vec![q, q + 1, q + 2, q + 1, q + 3, q + 2] } else { vec![q, q + 1, q + 2] });
        }
    }
    maille(p, n, Some(uv), c, i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_relief_dessine_suit_les_regles() {
        let jeu = Jeu::nouveau(3);
        let r = Relief::de(&jeu);
        // À sec, le sol dessiné et celui des règles ne s'écartent pas : les pieds touchent terre.
        let mut pire: f32 = 0.0;
        for i in (0..N * N).filter(|i| !matches!(jeu.terrain.cases[*i].sol, Sol::Eau | Sol::Fosse)) {
            let (x, y) = ((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
            pire = pire.max((r.altitude(x, y) - jeu.terrain.hauteur(i)).abs());
        }
        assert!(pire < 0.6, "écart de {pire}");
        // L'eau recouvre son lit au milieu des étangs.
        let noyees = (0..N * N).filter(|i| jeu.terrain.cases[*i].sol == Sol::Eau).filter(|i| r.altitude((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) < jeu.terrain.hauteur(*i) - 0.12).count();
        let eaux = jeu.terrain.cases.iter().filter(|c| c.sol == Sol::Eau).count();
        assert!(noyees * 10 > eaux * 7, "{noyees} sur {eaux}");
    }
}
