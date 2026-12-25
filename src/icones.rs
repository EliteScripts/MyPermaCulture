//! Icônes de l'interface : formes vectorielles sur une grille de 24, tracées une fois
//! au lancement dans une seule texture blanche, puis teintées à l'affichage.

use crate::simulation::*;
use crate::terrain::Geste;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::{PI, TAU};

/// Élément de dessin ; les coordonnées vont de 0 à 24, y vers le bas.
enum Forme {
    /// Trait à bouts ronds : départ, arrivée, épaisseur.
    Trait([f32; 4], f32),
    Disque(f32, f32, f32),
    /// Centre, rayon, épaisseur, angle médian, demi-ouverture.
    Arc(f32, f32, f32, f32, f32, f32),
    /// x, y, largeur, hauteur, arrondi.
    Pave(f32, f32, f32, f32, f32),
    Poly(&'static [(f32, f32)]),
    /// Retire la forme de ce qui est déjà dessiné.
    Moins(Box<Forme>),
}
use Forme::*;

fn moins(f: Forme) -> Forme {
    Moins(Box::new(f))
}
fn t(x1: f32, y1: f32, x2: f32, y2: f32, e: f32) -> Forme {
    Trait([x1, y1, x2, y2], e)
}
fn anneau(x: f32, y: f32, r: f32, e: f32) -> Forme {
    Arc(x, y, r, e, 0.0, PI)
}
/// Soleil : disque et rayons.
fn soleil(x: f32, y: f32, r: f32, e: f32) -> Vec<Forme> {
    let rayon = |k: i32| {
        let d = Vec2::from_angle(k as f32 * TAU / 8.0);
        t(x + d.x * r * 1.55, y + d.y * r * 1.55, x + d.x * r * 2.05, y + d.y * r * 2.05, e)
    };
    std::iter::once(Disque(x, y, r)).chain((0..8).map(rayon)).collect()
}
fn nuage(y: f32) -> [Forme; 4] {
    [Disque(8.0, y, 4.0), Disque(13.4, y - 2.2, 5.2), Disque(18.0, y + 0.6, 3.4), Pave(6.0, y, 13.0, 4.0, 1.8)]
}
/// Colline vue de côté.
fn colline() -> Forme {
    Poly(&[(2.0, 21.0), (6.4, 16.4), (10.0, 14.6), (14.0, 14.6), (17.6, 16.4), (22.0, 21.0)])
}
fn fleche(x: f32, y1: f32, y2: f32) -> [Forme; 3] {
    let s = (y2 - y1).signum() * -3.6;
    [t(x, y1, x, y2, 2.4), t(x - 3.6, y2 + s, x, y2, 2.4), t(x + 3.6, y2 + s, x, y2, 2.4)]
}
fn vague(y: f32) -> [Forme; 4] {
    let a = |x: f32, haut: bool| Arc(x, y, 2.6, 2.0, if haut { -PI / 2.0 } else { PI / 2.0 }, PI / 2.0);
    [a(4.2, true), a(9.4, false), a(14.6, true), a(19.8, false)]
}
/// Feuille en amande entre deux points, avec sa nervure en creux.
fn feuille(x1: f32, y1: f32, x2: f32, y2: f32, l: f32) -> [Forme; 4] {
    let m = |k: f32| (x1 + (x2 - x1) * k, y1 + (y2 - y1) * k);
    let (a, b, c) = (m(0.2), m(0.52), m(0.8));
    [t(a.0, a.1, c.0, c.1, l * 0.7), Disque(b.0, b.1, l * 0.52), t(x1, y1, x2, y2, l * 0.2), moins(t(a.0, a.1, m(0.75).0, m(0.75).1, 0.9))]
}

impl Forme {
    /// Distance signée au contour, négative à l'intérieur.
    fn distance(&self, p: Vec2) -> f32 {
        match self {
            Trait([x1, y1, x2, y2], e) => {
                let (a, d) = (Vec2::new(*x1, *y1), Vec2::new(x2 - x1, y2 - y1));
                let k = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                p.distance(a + d * k) - e / 2.0
            }
            Disque(x, y, r) => p.distance(Vec2::new(*x, *y)) - r,
            Arc(x, y, r, e, milieu, demi) => {
                let v = p - Vec2::new(*x, *y);
                let ecart = (v.to_angle() - milieu + PI).rem_euclid(TAU) - PI;
                let a = milieu + ecart.clamp(-demi, *demi);
                v.distance(Vec2::from_angle(a) * *r) - e / 2.0
            }
            Pave(x, y, l, h, r) => {
                let demi = Vec2::new(*l, *h) / 2.0;
                let q = (p - Vec2::new(*x, *y) - demi).abs() - demi + *r;
                q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - r
            }
            Poly(points) => {
                let (mut d, mut dedans) = (f32::MAX, false);
                for i in 0..points.len() {
                    let (a, b) = (Vec2::from(points[i]), Vec2::from(points[(i + 1) % points.len()]));
                    let k = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                    d = d.min(p.distance(a.lerp(b, k)));
                    if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                        dedans = !dedans;
                    }
                }
                if dedans { -d } else { d }
            }
            Moins(f) => f.distance(p),
        }
    }
}

macro_rules! icones {
    ($($nom:ident => [$($groupe:expr),* $(,)?]),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum Icone { $($nom),* }

        impl Icone {
            const TOUTES: &[Self] = &[$(Self::$nom),*];
            fn dessin(self) -> Vec<Forme> {
                let mut v: Vec<Forme> = vec![];
                match self { $(Self::$nom => { $(v.extend($groupe);)* })* }
                v
            }
        }
    };
}

icones! {
    // Plantes, dans l'ordre de `Plante`
    Salade => [[
        Disque(12.0, 13.0, 7.6), Disque(6.6, 11.0, 4.4), Disque(17.4, 11.0, 4.4), Disque(12.0, 7.4, 4.8),
        moins(t(12.0, 9.0, 12.0, 19.0, 1.3)), moins(t(12.0, 13.4, 8.0, 10.0, 1.2)), moins(t(12.0, 13.4, 16.0, 10.0, 1.2)),
    ]],
    Radis => [[Disque(12.0, 15.0, 5.6), t(12.0, 19.0, 12.0, 22.4, 1.4), t(12.0, 9.4, 12.0, 4.0, 1.8), t(11.4, 9.0, 6.6, 3.6, 2.8), t(12.6, 9.0, 17.4, 3.6, 2.8), moins(Disque(9.8, 13.6, 1.2))]],
    Basilic => [feuille(12.0, 13.0, 4.0, 5.0, 8.0), feuille(12.0, 13.0, 20.0, 5.0, 8.0), [t(12.0, 11.0, 12.0, 21.6, 2.0)]],
    Haricot => [[Arc(6.0, 4.0, 14.0, 5.6, PI * 0.27, 0.62), moins(Disque(19.0, 9.0, 1.3)), moins(Disque(15.8, 13.9, 1.3)), moins(Disque(11.0, 17.0, 1.3)), t(20.4, 5.0, 21.0, 2.6, 1.4)]],
    Mais => [[
        Pave(8.4, 2.4, 7.2, 15.0, 3.6), moins(t(12.0, 3.6, 12.0, 15.0, 0.9)), moins(t(8.8, 7.0, 15.2, 7.0, 0.9)), moins(t(8.8, 10.6, 15.2, 10.6, 0.9)),
        moins(t(4.6, 9.4, 11.0, 20.6, 5.0)), moins(t(19.4, 9.4, 13.0, 20.6, 5.0)), t(5.0, 10.0, 11.2, 20.4, 2.8), t(19.0, 10.0, 12.8, 20.4, 2.8),
    ]],
    Courge => [[
        Disque(7.4, 14.0, 5.6), Disque(16.6, 14.0, 5.6), Pave(7.6, 7.8, 8.8, 12.6, 4.4),
        moins(Arc(16.4, 14.0, 7.6, 1.0, PI, 0.7)), moins(Arc(7.6, 14.0, 7.6, 1.0, 0.0, 0.7)), t(12.0, 8.0, 13.6, 3.6, 2.4),
    ]],
    Patate => [[Disque(9.0, 13.6, 6.4), Disque(15.2, 11.0, 6.0), t(9.0, 14.0, 15.0, 11.4, 11.0), moins(Disque(8.0, 12.4, 1.0)), moins(Disque(13.0, 15.0, 1.0)), moins(Disque(16.6, 9.0, 1.0))]],
    Poireau => [[
        Pave(9.8, 10.0, 4.4, 10.0, 1.6), t(11.0, 11.0, 5.0, 3.0, 2.8), t(13.0, 11.0, 19.0, 3.0, 2.8), t(12.0, 11.0, 12.0, 2.8, 2.6),
        moins(t(9.0, 14.4, 15.0, 14.4, 0.9)), t(10.4, 19.6, 9.4, 22.2, 0.9), t(12.0, 19.6, 12.0, 22.4, 0.9), t(13.6, 19.6, 14.6, 22.2, 0.9),
    ]],
    // Outils
    Jardiner => [[t(4.0, 4.0, 10.0, 10.0, 3.6), Poly(&[(8.6, 13.0), (13.0, 8.6), (18.6, 12.4), (21.2, 21.2), (12.4, 18.6)]), moins(t(12.4, 12.4, 17.4, 17.4, 1.1))]],
    Sentier => [[Pave(8.6, 17.0, 10.4, 4.6, 2.2), Pave(4.6, 10.6, 8.0, 4.0, 1.9), Pave(11.6, 5.4, 6.0, 3.2, 1.5), Pave(9.0, 1.8, 3.8, 2.0, 0.9)]],
    Construire => [[t(5.0, 19.8, 13.0, 10.2, 3.0), t(9.6, 5.6, 17.0, 11.8, 5.0), Poly(&[(16.0, 7.0), (21.4, 11.8), (17.6, 16.0), (13.0, 12.0)])]],
    Pelle => [[t(9.0, 3.0, 15.0, 3.0, 2.2), t(12.0, 3.0, 12.0, 13.0, 2.2), Poly(&[(7.0, 11.6), (17.0, 11.6), (16.6, 17.6), (12.0, 22.0), (7.4, 17.6)])]],
    // Gestes, dans l'ordre de `Geste`
    Monter => [[colline()], fleche(12.0, 11.6, 2.6)],
    Creuser => [[Poly(&[(2.0, 13.0), (6.0, 13.0), (9.6, 17.4), (14.4, 17.4), (18.0, 13.0), (22.0, 13.0), (22.0, 21.0), (2.0, 21.0)])], fleche(12.0, 3.0, 13.0)],
    Lisser => [vague(8.0), vague(16.0)],
    Aplanir => [[Pave(2.0, 14.4, 20.0, 5.0, 0.6), t(12.0, 11.4, 5.0, 11.4, 1.8), t(12.0, 11.4, 19.0, 11.4, 1.8), t(5.0, 6.0, 5.0, 11.4, 2.4), t(19.0, 6.0, 19.0, 11.4, 2.4)]],
    Fosse => [[Poly(&[(2.0, 8.0), (7.0, 8.0), (9.6, 17.0), (14.4, 17.0), (17.0, 8.0), (22.0, 8.0), (22.0, 21.4), (2.0, 21.4)]), t(10.4, 12.6, 13.6, 12.6, 2.0), t(12.0, 3.0, 12.0, 8.0, 2.0)]],
    Herbe => [[t(12.0, 20.4, 12.0, 5.0, 2.4), t(8.4, 20.4, 4.4, 8.0, 2.4), t(15.6, 20.4, 19.6, 8.0, 2.4), t(3.0, 20.6, 21.0, 20.6, 1.8)]],
    Friche => [[Disque(7.4, 14.6, 5.0), Disque(16.6, 14.6, 5.0), Disque(12.0, 9.6, 5.6), Pave(5.0, 14.0, 14.0, 5.8, 1.6), moins(Disque(9.6, 10.6, 1.3)), moins(Disque(15.4, 13.6, 1.3)), moins(Disque(8.4, 16.0, 1.3))]],
    Arbre => [[Disque(12.0, 8.4, 6.2), Disque(7.4, 11.4, 4.2), Disque(16.6, 11.4, 4.2), t(12.0, 13.0, 12.0, 21.4, 3.0), t(8.6, 21.4, 15.4, 21.4, 1.8)]],
    Rocher => [[Poly(&[(2.4, 19.6), (5.0, 10.8), (10.6, 5.4), (16.6, 7.6), (21.6, 15.0), (20.6, 19.6)]), moins(t(10.6, 6.0, 12.4, 12.4, 1.2)), moins(t(12.4, 12.4, 19.6, 14.4, 1.2)), moins(t(12.4, 12.4, 9.4, 19.6, 1.2))]],
    Eau => [[Disque(12.0, 14.6, 6.0), Poly(&[(12.0, 2.6), (17.2, 11.6), (6.8, 11.6)]), moins(Arc(12.0, 14.6, 3.4, 1.5, 0.6, 0.7))]],
    Sable => [[Poly(&[(2.0, 20.0), (9.0, 10.0), (14.0, 16.0), (17.0, 13.0), (22.0, 20.0)]), Disque(5.0, 7.0, 1.2), Disque(11.0, 5.0, 1.2), Disque(17.0, 7.6, 1.2), moins(Disque(9.0, 15.6, 1.0)), moins(Disque(13.0, 18.0, 1.0)), moins(Disque(17.6, 17.0, 1.0))]],
    Nu => [[Pave(3.0, 6.0, 18.0, 13.0, 1.6), moins(t(9.0, 5.0, 10.6, 11.0, 1.3)), moins(t(10.6, 11.0, 6.0, 20.0, 1.3)), moins(t(10.6, 11.0, 16.4, 13.4, 1.3)), moins(t(16.4, 13.4, 15.0, 20.0, 1.3)), moins(t(16.4, 13.4, 22.0, 10.0, 1.3))]],
    // Ouvrages, dans l'ordre de `Genre`
    Carre => [[
        Pave(3.0, 3.0, 18.0, 18.0, 1.6), moins(Pave(5.4, 5.4, 5.6, 5.6, 0.4)), moins(Pave(13.0, 5.4, 5.6, 5.6, 0.4)),
        moins(Pave(5.4, 13.0, 5.6, 5.6, 0.4)), moins(Pave(13.0, 13.0, 5.6, 5.6, 0.4)), Disque(8.2, 8.2, 1.7), Disque(15.8, 15.8, 1.7),
    ]],
    Butte => [[Poly(&[(1.6, 20.6), (6.0, 13.8), (18.0, 13.8), (22.4, 20.6)]), t(8.0, 13.0, 8.0, 8.0, 1.8), t(16.0, 13.0, 16.0, 8.0, 1.8), t(12.0, 13.0, 12.0, 5.6, 1.8), Disque(8.0, 7.0, 2.2), Disque(16.0, 7.0, 2.2), Disque(12.0, 4.4, 2.4)]],
    Mare => [[Pave(2.0, 12.4, 16.0, 8.0, 4.0), moins(t(6.0, 16.4, 11.0, 16.4, 1.3)), t(19.8, 20.4, 19.8, 8.0, 1.4), Pave(18.4, 3.4, 2.8, 6.4, 1.4)]],
    Lac => [vague(7.0), vague(12.2), vague(17.4)],
    Bassin => [[Pave(2.0, 5.0, 20.0, 15.0, 1.6), moins(Pave(4.2, 7.2, 15.6, 10.6, 0.6)), Disque(10.8, 12.6, 3.0), t(8.4, 12.6, 13.4, 12.6, 3.0), Poly(&[(13.0, 12.6), (17.2, 9.6), (17.2, 15.6)])]],
    Poulailler => [[Poly(&[(1.8, 11.0), (12.0, 3.2), (22.2, 11.0)]), Pave(4.4, 11.0, 15.2, 9.6, 0.4), moins(Disque(12.0, 14.6, 2.8)), moins(Pave(9.2, 14.6, 5.6, 6.4, 0.0))]],
    Planche => [[
        Pave(3.0, 5.0, 18.0, 14.0, 1.0), moins(t(5.0, 9.6, 19.0, 9.6, 1.2)), moins(t(5.0, 14.4, 19.0, 14.4, 1.2)),
        moins(Disque(8.0, 7.2, 0.9)), moins(Disque(12.0, 7.2, 0.9)), moins(Disque(16.0, 7.2, 0.9)), moins(Disque(8.0, 12.0, 0.9)), moins(Disque(12.0, 12.0, 0.9)), moins(Disque(16.0, 12.0, 0.9)),
    ]],
    Ronde => [[anneau(12.0, 12.0, 8.6, 2.0), Disque(12.0, 12.0, 2.4)], (0..8).map(|k| { let d = Vec2::from_angle(k as f32 * TAU / 8.0) * 5.4; Disque(12.0 + d.x, 12.0 + d.y, 1.3) }).collect::<Vec<_>>()],
    Serre => [[
        Poly(&[(2.4, 11.0), (12.0, 3.4), (21.6, 11.0), (21.6, 20.6), (2.4, 20.6)]), moins(Poly(&[(4.4, 11.8), (11.0, 6.6), (11.0, 18.8), (4.4, 18.8)])), moins(Poly(&[(13.0, 6.6), (19.6, 11.8), (19.6, 18.8), (13.0, 18.8)])),
        t(4.0, 14.6, 20.0, 14.6, 1.2), t(7.6, 18.8, 7.6, 16.6, 1.6), t(16.4, 18.8, 16.4, 16.6, 1.6),
    ]],
    Grange => [[
        Poly(&[(2.4, 11.0), (5.6, 5.4), (12.0, 2.6), (18.4, 5.4), (21.6, 11.0), (20.0, 11.0), (20.0, 21.0), (4.0, 21.0), (4.0, 11.0)]),
        moins(Pave(7.6, 12.0, 8.8, 9.6, 0.2)), t(8.4, 12.8, 15.6, 20.4, 1.5), t(15.6, 12.8, 8.4, 20.4, 1.5), moins(Disque(12.0, 7.6, 1.6)),
    ]],
    // Abris, dans l'ordre de `Abri`
    Cabane => [[Poly(&[(2.4, 9.8), (21.6, 4.8), (21.6, 8.0), (2.4, 13.0)]), Pave(4.4, 10.0, 15.2, 10.6, 0.4), moins(Pave(7.0, 13.6, 4.0, 7.4, 0.2)), moins(Pave(13.4, 12.6, 3.8, 3.6, 0.2))]],
    Maison => [[Poly(&[(1.6, 12.2), (12.0, 3.0), (22.4, 12.2)]), Pave(4.6, 11.6, 14.8, 9.2, 0.4), Pave(16.2, 3.6, 2.8, 5.0, 0.2), moins(Pave(10.0, 14.0, 4.0, 7.2, 0.2))]],
    Conteneur => [[Pave(2.0, 6.4, 20.0, 12.4, 0.8), moins(t(6.0, 8.6, 6.0, 16.6, 1.2)), moins(t(9.2, 8.6, 9.2, 16.6, 1.2)), moins(t(12.4, 8.6, 12.4, 16.6, 1.2)), moins(Pave(15.2, 8.8, 4.4, 7.6, 0.2))]],
    // Biomes, dans l'ordre de `Biome`
    Tempere => [[
        Poly(&[(5.0, 18.6), (4.2, 12.4), (6.4, 7.6), (11.6, 4.6), (20.6, 3.4), (19.6, 12.2), (16.6, 17.2), (11.6, 19.8)]),
        moins(t(4.0, 20.0, 15.0, 9.0, 1.4)), moins(t(10.4, 13.6, 10.4, 9.0, 1.1)), moins(t(10.4, 13.6, 15.2, 13.6, 1.1)), t(2.8, 21.2, 6.0, 18.0, 1.7),
    ]],
    Mediterranee => [soleil(7.0, 7.4, 2.8, 1.3), [Poly(&[(17.0, 2.4), (20.4, 11.0), (19.4, 18.4), (14.6, 18.4), (13.6, 11.0)]), t(17.0, 18.0, 17.0, 21.6, 1.6), t(3.0, 21.4, 21.0, 21.4, 1.4)]],
    Montagne => [[Poly(&[(1.4, 20.0), (9.0, 5.0), (13.4, 13.0), (15.8, 9.4), (22.6, 20.0)]), moins(Poly(&[(9.0, 8.4), (11.0, 12.0), (9.2, 11.0), (7.4, 12.4), (7.0, 11.8)]))]],
    Tropical => [[
        Arc(20.0, 20.0, 9.0, 2.2, PI * 1.12, 0.42), Arc(7.6, 11.6, 5.0, 2.4, -PI * 0.42, 0.95), Arc(18.0, 11.6, 5.4, 2.4, -PI * 0.62, 0.95),
        Arc(8.6, 6.0, 5.4, 2.2, 0.0, 0.62), Arc(17.6, 4.0, 5.4, 2.2, PI * 0.86, 0.5), t(5.0, 21.4, 17.0, 21.4, 1.6),
    ]],
    // Météo, dans l'ordre de `Meteo`
    Doux => [soleil(9.0, 8.4, 3.0, 1.4), nuage(15.6).into_iter().map(|f| moins(gonfler(f))).collect::<Vec<_>>(), nuage(15.6)],
    Pluie => [nuage(9.0), [t(7.0, 16.6, 5.6, 20.6, 1.8), t(12.6, 16.6, 11.2, 20.6, 1.8), t(18.2, 16.6, 16.8, 20.6, 1.8)]],
    Canicule => [soleil(12.0, 12.0, 4.8, 2.0)],
    Gel => [
        (0..3).flat_map(|k| {
            let d = Vec2::from_angle(PI / 2.0 + k as f32 * PI / 3.0);
            let n = d.perp();
            let br = |s: f32, c: f32| { let (a, b) = (d * 5.4 * s, d * 8.4 * s + n * 2.8 * c); t(12.0 + a.x, 12.0 + a.y, 12.0 + b.x, 12.0 + b.y, 1.5) };
            [t(12.0 - d.x * 9.4, 12.0 - d.y * 9.4, 12.0 + d.x * 9.4, 12.0 + d.y * 9.4, 1.7), br(1.0, 1.0), br(1.0, -1.0), br(-1.0, 1.0), br(-1.0, -1.0)]
        }),
    ],
    Couvert => [nuage(13.6)],
    Orage => [nuage(8.4), [Poly(&[(12.6, 11.0), (7.6, 17.0), (11.2, 17.0), (9.6, 22.0), (16.4, 15.2), (12.6, 15.2), (15.0, 11.0)])]],
    // Animaux, dans l'ordre de `Espece`
    Poule => [[
        Disque(11.0, 14.0, 6.0), Disque(16.4, 7.6, 3.2), t(15.4, 9.0, 13.0, 13.0, 4.4), Poly(&[(19.0, 6.6), (22.4, 8.0), (19.0, 9.4)]), Poly(&[(2.0, 6.4), (8.0, 10.0), (6.0, 16.0)]),
        Disque(15.4, 4.2, 1.2), Disque(17.4, 4.2, 1.2), moins(Disque(17.2, 7.4, 0.8)), t(9.6, 19.0, 9.6, 22.0, 1.4), t(13.0, 19.0, 13.0, 22.0, 1.4),
    ]],
    Canard => [[
        Disque(16.0, 6.8, 3.4), t(15.0, 8.0, 13.4, 13.0, 3.6), Pave(3.6, 11.4, 14.4, 7.0, 3.5), Poly(&[(1.6, 8.6), (7.4, 12.0), (4.4, 16.0)]), t(18.4, 7.6, 21.6, 7.6, 2.0),
        moins(Disque(16.8, 6.2, 0.8)), moins(Arc(10.0, 13.0, 3.0, 1.1, PI / 2.0, 1.2)), t(2.4, 21.0, 21.6, 21.0, 1.5),
    ]],
    Poisson => [[Disque(9.4, 12.0, 5.4), t(6.0, 12.0, 14.0, 12.0, 6.4), Poly(&[(14.0, 12.0), (21.6, 6.4), (21.6, 17.6)]), moins(Disque(6.8, 11.0, 1.0)), moins(Arc(6.6, 12.0, 4.4, 1.1, 0.0, 0.7))]],
    Grenouille => [[Disque(12.0, 14.2, 6.6), Pave(3.4, 12.6, 17.2, 7.0, 3.5), Disque(7.0, 7.4, 3.2), Disque(17.0, 7.4, 3.2), moins(Disque(7.0, 7.2, 1.4)), moins(Disque(17.0, 7.2, 1.4)), moins(Arc(12.0, 11.0, 4.6, 1.3, PI / 2.0, 0.9))]],
    Lapin => [[Disque(12.0, 15.2, 5.8), t(8.6, 10.6, 7.4, 4.0, 3.4), t(15.4, 10.6, 16.6, 4.0, 3.4), moins(Disque(9.6, 14.2, 1.0)), moins(Disque(14.4, 14.2, 1.0)), moins(t(12.0, 17.0, 12.0, 18.6, 1.0)), moins(Disque(12.0, 16.8, 1.0))]],
    Oiseau => [[
        Disque(9.0, 9.6, 4.0), Disque(12.6, 13.2, 5.0), t(12.6, 13.6, 20.6, 17.6, 3.0), Poly(&[(5.6, 8.4), (2.0, 10.2), (5.6, 11.4)]), moins(Disque(8.2, 8.8, 0.9)),
        moins(Arc(14.4, 10.4, 4.0, 1.2, PI * 0.5, 0.8)), t(11.0, 18.0, 11.0, 21.4, 1.2), t(13.8, 18.0, 13.8, 21.4, 1.2),
    ]],
    Herisson => [[
        Disque(13.0, 14.0, 6.0), Pave(4.0, 14.6, 14.0, 5.4, 2.4), Disque(3.6, 17.4, 1.3), moins(Disque(7.4, 16.0, 0.9)),
        t(9.0, 9.6, 7.4, 5.6, 1.6), t(12.4, 8.4, 12.4, 4.0, 1.6), t(16.0, 9.4, 18.0, 5.6, 1.6), t(18.4, 12.0, 21.8, 9.8, 1.6), t(19.0, 15.6, 22.2, 15.6, 1.6),
    ]],
    Renard => [[Poly(&[(3.0, 3.4), (9.0, 7.4), (15.0, 7.4), (21.0, 3.4), (20.4, 12.4), (12.0, 21.4), (3.6, 12.4)]), moins(Disque(8.4, 11.6, 1.2)), moins(Disque(15.6, 11.6, 1.2)), moins(Disque(12.0, 18.4, 1.2))]],
    Abeille => [[t(10.0, 15.0, 15.0, 15.0, 8.0), Disque(5.0, 14.6, 2.6), Disque(10.0, 7.4, 3.8), Disque(15.6, 7.0, 3.4), moins(t(9.4, 11.0, 9.4, 19.4, 1.4)), moins(t(13.4, 11.0, 13.4, 19.4, 1.4)), t(18.6, 15.0, 21.8, 15.0, 1.5)]],
    // Nuages, dans l'ordre de `Nuage`
    Pur => [[anneau(12.0, 12.0, 4.4, 2.2)], soleil(12.0, 12.0, 4.6, 1.5).into_iter().skip(1).collect::<Vec<_>>()],
    Cirrus => [[t(3.0, 8.0, 15.0, 8.0, 1.6), Arc(15.0, 5.6, 2.4, 1.6, 0.2, 1.3), t(6.0, 13.0, 18.0, 13.0, 1.6), Arc(18.0, 10.6, 2.4, 1.6, 0.2, 1.3), t(3.0, 18.0, 13.0, 18.0, 1.6), Arc(13.0, 15.6, 2.4, 1.6, 0.2, 1.3)]],
    Cirrocumulus => [(0..12).map(|k| Disque(5.0 + (k % 4) as f32 * 4.6 + (k / 4 % 2) as f32, 7.0 + (k / 4) as f32 * 5.0, 1.5)).collect::<Vec<_>>()],
    Cirrostratus => [[anneau(12.0, 9.6, 6.6, 1.2), Disque(12.0, 9.6, 2.8), t(3.0, 19.0, 21.0, 19.0, 1.4), t(5.0, 21.6, 19.0, 21.6, 1.0)]],
    Altocumulus => [(0..6).map(|k| t(5.4 + (k % 3) as f32 * 6.0, 9.0 + (k / 3) as f32 * 6.4, 7.0 + (k % 3) as f32 * 6.0, 9.0 + (k / 3) as f32 * 6.4, 4.0)).collect::<Vec<_>>()],
    Altostratus => [[Arc(12.0, 9.0, 4.0, 1.8, -PI / 2.0, PI / 2.0), t(3.0, 11.6, 21.0, 11.6, 2.6), t(3.6, 16.0, 20.4, 16.0, 2.6), t(3.0, 20.2, 21.0, 20.2, 2.0)]],
    Nimbostratus => [[Pave(2.6, 4.0, 18.8, 9.0, 4.0), t(6.0, 15.6, 5.0, 20.6, 1.6), t(10.4, 15.6, 9.4, 20.6, 1.6), t(14.8, 15.6, 13.8, 20.6, 1.6), t(19.2, 15.6, 18.2, 20.6, 1.6)]],
    Stratocumulus => [[Disque(6.4, 12.0, 3.6), Disque(12.0, 11.0, 4.0), Disque(17.8, 12.0, 3.4), Pave(3.4, 12.6, 17.4, 3.4, 1.6), t(5.0, 19.4, 19.0, 19.4, 1.6)]],
    Stratus => [[t(4.0, 7.0, 20.0, 7.0, 3.0), t(3.0, 12.2, 17.0, 12.2, 3.0), t(7.0, 17.4, 21.0, 17.4, 3.0)]],
    Cumulus => [[Disque(12.0, 9.0, 5.4), Disque(7.0, 13.4, 4.2), Disque(17.2, 13.4, 4.2), Pave(4.0, 13.4, 16.4, 4.6, 1.6)]],
    Cumulonimbus => [[Poly(&[(1.8, 3.4), (22.2, 3.4), (17.0, 7.6), (7.0, 7.6)]), Pave(7.4, 6.0, 9.2, 9.0, 1.0), Disque(7.4, 14.4, 3.8), Disque(16.6, 14.4, 3.8), Pave(6.0, 12.0, 12.0, 6.2, 1.0), t(12.6, 18.6, 11.0, 22.0, 1.6)]],
    // État du jardin
    Score => [[Poly(&[(6.0, 3.0), (18.0, 3.0), (17.0, 11.0), (12.0, 14.6), (7.0, 11.0)]), t(12.0, 13.0, 12.0, 19.0, 2.2), Pave(7.4, 18.6, 9.2, 2.8, 0.6), Arc(6.2, 6.8, 2.8, 1.6, PI, 1.4), Arc(17.8, 6.8, 2.8, 1.6, 0.0, 1.4)]],
    Paille => [[Pave(2.6, 6.6, 18.8, 11.6, 2.0), moins(t(8.2, 6.0, 8.2, 19.0, 1.4)), moins(t(15.8, 6.0, 15.8, 19.0, 1.4)), moins(t(10.4, 10.4, 13.6, 10.4, 1.0)), moins(t(10.4, 14.4, 13.6, 14.4, 1.0))]],
    Zones => [[anneau(12.0, 12.0, 9.0, 1.7), anneau(12.0, 12.0, 5.4, 1.7), Pave(10.2, 10.2, 3.6, 3.6, 0.4)]],
    Aerer => [[t(3.0, 9.0, 14.0, 9.0, 2.0), Arc(14.0, 6.2, 2.8, 2.0, 0.1, 1.5), t(3.0, 13.6, 18.0, 13.6, 2.0), Arc(18.0, 16.4, 2.8, 2.0, -0.1, 1.5), t(3.0, 18.2, 11.0, 18.2, 2.0)]],
    Repas => [[t(6.0, 3.4, 6.0, 20.6, 2.0), t(3.4, 3.4, 3.4, 8.0, 1.5), t(8.6, 3.4, 8.6, 8.0, 1.5), t(3.4, 9.0, 8.6, 9.0, 2.0), t(17.6, 12.0, 17.6, 20.6, 2.2), Disque(17.6, 7.6, 3.6), Pave(14.0, 3.6, 7.2, 4.0, 1.0)]],
    Bocal => [[Pave(5.0, 7.0, 14.0, 14.0, 2.6), Pave(6.4, 2.8, 11.2, 3.0, 0.8), moins(Pave(7.2, 9.4, 9.6, 3.0, 0.8))]],
    Compost => [[Poly(&[(3.4, 8.6), (20.6, 8.6), (18.6, 21.0), (5.4, 21.0)]), moins(t(9.0, 11.0, 9.6, 18.6, 1.3)), moins(t(15.0, 11.0, 14.4, 18.6, 1.3)), t(12.0, 7.0, 12.0, 4.6, 1.6), t(11.6, 4.8, 7.6, 2.8, 2.6), t(12.4, 4.8, 16.4, 2.8, 2.6)]],
    Vie => [[t(12.0, 20.8, 12.0, 10.0, 2.0), t(4.0, 21.0, 20.0, 21.0, 2.0)], feuille(12.0, 12.0, 4.0, 6.4, 6.6), feuille(12.0, 10.4, 20.0, 3.6, 7.0)],
    Horloge => [[anneau(12.0, 12.0, 8.8, 2.2), t(12.0, 12.0, 12.0, 7.0, 2.0), t(12.0, 12.0, 15.6, 14.2, 2.0)]],
    Oeuf => [[Disque(12.0, 14.0, 6.8), Pave(7.2, 3.6, 9.6, 13.0, 4.8), moins(Arc(12.0, 14.0, 4.2, 1.3, PI * 0.85, 0.5))]],
    // Actions
    Pause => [[Pave(5.6, 4.6, 4.6, 14.8, 1.0), Pave(13.8, 4.6, 4.6, 14.8, 1.0)]],
    Jouer => [[Poly(&[(6.4, 3.4), (20.6, 12.0), (6.4, 20.6)])]],
    Passer => [[Poly(&[(3.4, 5.0), (10.6, 12.0), (3.4, 19.0)]), Poly(&[(10.6, 5.0), (17.8, 12.0), (10.6, 19.0)]), Pave(18.0, 5.0, 2.8, 14.0, 0.8)]],
    Lune => [[Disque(11.4, 12.6, 8.8), moins(Disque(15.6, 9.2, 7.6))]],
    Carnet => [[Pave(4.0, 2.6, 16.0, 18.8, 1.8), moins(t(7.8, 3.6, 7.8, 20.4, 1.2)), moins(t(11.0, 8.0, 17.0, 8.0, 1.6)), moins(t(11.0, 12.0, 15.4, 12.0, 1.6))]],
    Menu => [[t(4.0, 6.0, 20.0, 6.0, 2.6), t(4.0, 12.0, 20.0, 12.0, 2.6), t(4.0, 18.0, 20.0, 18.0, 2.6)]],
    De => [[Pave(3.4, 3.4, 17.2, 17.2, 3.4), moins(Disque(8.2, 8.2, 1.8)), moins(Disque(15.8, 8.2, 1.8)), moins(Disque(12.0, 12.0, 1.8)), moins(Disque(8.2, 15.8, 1.8)), moins(Disque(15.8, 15.8, 1.8))]],
    Tourner => [[Arc(12.0, 12.6, 7.4, 2.6, PI * 0.62, PI * 0.72), Poly(&[(12.6, 1.4), (19.4, 5.6), (12.6, 9.8)])]],
    Annuler => [[Arc(12.6, 14.0, 6.0, 2.6, 0.0, PI / 2.0), t(12.6, 8.0, 6.0, 8.0, 2.6), t(12.6, 20.0, 7.0, 20.0, 2.6), Poly(&[(8.0, 2.8), (8.0, 13.2), (2.0, 8.0)])]],
    Cloture => [[
        Poly(&[(3.0, 7.0), (5.2, 3.6), (7.4, 7.0), (7.4, 21.0), (3.0, 21.0)]), Poly(&[(9.8, 7.0), (12.0, 3.6), (14.2, 7.0), (14.2, 21.0), (9.8, 21.0)]),
        Poly(&[(16.6, 7.0), (18.8, 3.6), (21.0, 7.0), (21.0, 21.0), (16.6, 21.0)]), t(2.8, 10.6, 21.2, 10.6, 1.8), t(2.8, 16.6, 21.2, 16.6, 1.8),
    ]],
    Demonter => [[Pave(5.6, 8.0, 12.8, 13.2, 1.6), t(4.0, 5.8, 20.0, 5.8, 2.0), t(9.8, 3.2, 14.2, 3.2, 2.0), moins(t(9.8, 11.0, 9.8, 18.2, 1.4)), moins(t(14.2, 11.0, 14.2, 18.2, 1.4))]],
    Graine => [[Disque(7.0, 15.8, 3.4), Disque(16.4, 17.0, 3.4), Disque(12.4, 7.4, 3.4), t(7.6, 14.0, 9.4, 11.4, 2.4), t(17.0, 15.0, 18.4, 12.2, 2.4), t(13.0, 5.6, 14.6, 3.0, 2.4)]],
    Arracher => [[t(5.4, 5.4, 18.6, 18.6, 3.2), t(18.6, 5.4, 5.4, 18.6, 3.2)]],
    Gomme => [[t(8.4, 15.0, 15.6, 7.8, 8.0), moins(t(8.0, 8.4, 15.2, 15.6, 1.4)), t(9.0, 21.2, 21.0, 21.2, 1.6)]],
    Remplir => [[Pave(3.0, 3.0, 8.0, 8.0, 1.2), Pave(13.0, 3.0, 8.0, 8.0, 1.2), Pave(3.0, 13.0, 8.0, 8.0, 1.2), Pave(13.0, 13.0, 8.0, 8.0, 1.2)]],
    Oui => [[t(4.0, 12.8, 9.8, 18.2, 3.2), t(9.8, 18.2, 20.2, 6.2, 3.2)]],
    Quitter => [[Arc(12.0, 13.0, 7.6, 2.6, PI / 2.0, PI * 0.78), t(12.0, 3.4, 12.0, 11.6, 2.6)]],
    Aide => [[Arc(12.0, 8.4, 4.8, 2.8, -PI * 0.36, PI * 0.72), t(12.0, 13.0, 12.0, 15.4, 2.8), Disque(12.0, 20.0, 1.7)]],
    Qualite => [[Poly(&[(6.6, 4.0), (17.4, 4.0), (22.0, 9.6), (12.0, 21.0), (2.0, 9.6)]), moins(t(3.6, 9.8, 20.4, 9.8, 1.2)), moins(t(9.0, 10.0, 12.0, 19.0, 1.0)), moins(t(15.0, 10.0, 12.0, 19.0, 1.0))]],
    Botte => [[Pave(6.4, 2.8, 7.0, 14.0, 1.2), Pave(6.4, 11.6, 13.8, 6.4, 2.6), Pave(5.8, 19.0, 14.8, 2.4, 0.6), moins(t(6.0, 6.6, 13.6, 6.6, 1.1))]],
    Hier => [[anneau(13.0, 12.0, 8.0, 2.4), moins(t(1.0, 12.4, 7.0, 12.4, 4.6)), Poly(&[(1.0, 9.6), (9.2, 9.6), (5.1, 15.6)]), t(13.0, 12.0, 13.0, 7.6, 1.9), t(13.0, 12.0, 16.2, 13.8, 1.9)]],
    Terrain => [[Poly(&[(12.0, 5.0), (22.0, 10.4), (12.0, 15.8), (2.0, 10.4)]), Poly(&[(2.0, 12.6), (11.3, 17.8), (11.3, 21.0), (2.0, 15.8)]), Poly(&[(22.0, 12.6), (12.7, 17.8), (12.7, 21.0), (22.0, 15.8)])]],
}

/// Même forme, un peu plus large : le liseré qui la détache du fond.
fn gonfler(f: Forme) -> Forme {
    const M: f32 = 1.4;
    match f {
        Disque(x, y, r) => Disque(x, y, r + M),
        Pave(x, y, l, h, r) => Pave(x - M, y - M, l + 2.0 * M, h + 2.0 * M, r + M),
        f => f,
    }
}

macro_rules! rangs {
    ($($type:ty : $premier:ident),*) => {
        // Les icônes d'une famille se suivent dans l'ordre de son énumération.
        $(impl From<$type> for Icone {
            fn from(v: $type) -> Self {
                Self::TOUTES[Self::$premier as usize + v as usize]
            }
        })*
    };
}
rangs!(Plante: Salade, Geste: Monter, Genre: Carre, Abri: Cabane, Biome: Tempere, Meteo: Doux, Espece: Poule, Nuage: Pur);

/// Pixels par icône : le double de la taille affichée, pour rester nette.
const COTE: usize = 56;
const COLONNES: usize = 8;

/// Couverture d'une icône, de 0 à 255, ligne par ligne.
fn tracer(i: Icone) -> Vec<u8> {
    let formes = i.dessin();
    let echelle = COTE as f32 / 24.0;
    let mut v = Vec::with_capacity(COTE * COTE);
    for y in 0..COTE {
        for x in 0..COTE {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / echelle;
            let mut a = 0.0f32;
            for f in &formes {
                // Bord adouci sur un pixel et demi, à cause de la réduction à l'affichage.
                let c = (0.5 - f.distance(p) * echelle / 1.5).clamp(0.0, 1.0);
                a = if matches!(f, Moins(_)) { a.min(1.0 - c) } else { a.max(c) };
            }
            v.push((a * 255.0) as u8);
        }
    }
    v
}

#[derive(Resource)]
pub struct Icones(Handle<Image>);

impl Icones {
    pub fn image(&self, i: Icone, couleur: Color) -> ImageNode {
        let coin = Vec2::new((i as usize % COLONNES) as f32, (i as usize / COLONNES) as f32) * COTE as f32;
        ImageNode {
            color: couleur,
            image: self.0.clone(),
            rect: Some(Rect::from_corners(coin, coin + COTE as f32)),
            ..default()
        }
    }
}

impl FromWorld for Icones {
    fn from_world(world: &mut World) -> Self {
        let (l, h) = (COLONNES * COTE, Icone::TOUTES.len().div_ceil(COLONNES) * COTE);
        let mut octets = vec![255u8; l * h * 4];
        octets.iter_mut().skip(3).step_by(4).for_each(|a| *a = 0);
        for (n, i) in Icone::TOUTES.iter().enumerate() {
            let (cx, cy) = (n % COLONNES * COTE, n / COLONNES * COTE);
            for (k, a) in tracer(*i).into_iter().enumerate() {
                octets[((cy + k / COTE) * l + cx + k % COTE) * 4 + 3] = a;
            }
        }
        let taille = Extent3d { width: l as u32, height: h as u32, depth_or_array_layers: 1 };
        let image = Image::new(taille, TextureDimension::D2, octets, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        Self(world.resource_mut::<Assets<Image>>().add(image))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_icone_est_lisible_et_unique() {
        let traces: Vec<Vec<u8>> = Icone::TOUTES.iter().map(|i| tracer(*i)).collect();
        for (n, a) in traces.iter().enumerate() {
            let nom = Icone::TOUTES[n];
            let plein = a.iter().map(|v| *v as f32 / 255.0).sum::<f32>() / a.len() as f32;
            // Ni vide, ni pâté.
            assert!((0.05..0.75).contains(&plein), "{nom:?} couvre {plein}");
            // Rien ne doit être coupé par le bord de sa case, ni baver sur la voisine.
            let bord = (0..COTE).any(|i| a[i] > 128 || a[(COTE - 1) * COTE + i] > 128 || a[i * COTE] > 128 || a[i * COTE + COTE - 1] > 128);
            assert!(!bord, "{nom:?} touche le bord");
            assert!(traces[..n].iter().all(|b| a != b), "{nom:?} est en double");
        }
    }

    #[test]
    fn chaque_famille_suit_son_enumeration() {
        assert!(Icone::from(Plante::Poireau) == Icone::Poireau && Icone::from(Geste::Nu) == Icone::Nu);
        assert!(Icone::from(Genre::Grange) == Icone::Grange && Icone::from(Abri::Conteneur) == Icone::Conteneur);
        assert!(Icone::from(Biome::Tropical) == Icone::Tropical && Icone::from(Meteo::Orage) == Icone::Orage && Icone::from(Espece::Abeille) == Icone::Abeille && Icone::from(Nuage::Cumulonimbus) == Icone::Cumulonimbus);
    }

    /// Planche de contrôle : `ICONES_PLANCHE=/chemin/x.pgm cargo test planche`.
    #[test]
    fn planche() {
        let Ok(chemin) = std::env::var("ICONES_PLANCHE") else { return };
        let (l, h) = (COLONNES * COTE, Icone::TOUTES.len().div_ceil(COLONNES) * COTE);
        let mut v = vec![20u8; l * h];
        for (n, i) in Icone::TOUTES.iter().enumerate() {
            for (k, a) in tracer(*i).into_iter().enumerate() {
                v[(n / COLONNES * COTE + k / COTE) * l + n % COLONNES * COTE + k % COTE] = a.max(20);
            }
        }
        let mut sortie = format!("P5\n{l} {h}\n255\n").into_bytes();
        sortie.extend(v);
        std::fs::write(chemin, sortie).unwrap();
    }
}
