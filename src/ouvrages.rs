//! Ce que l'on bâtit et ce que l'on cultive : abris, bacs, serre, grange, clôtures et légumes.

use crate::{Vue, forme::*, matiere::couche::*, scene::{centre, milieu}, simulation::*};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Bois neuf, bois grisé, et la marque de l'ouvrage choisi.
const BOIS: u32 = 0x9C7850;
const GRIS: u32 = 0x857767;
const CHOIX: u32 = 0xE0A030;

/// Largeur, hauteur et recul de la porte de chaque abri.
pub fn embrasure(a: Abri) -> (f32, f32, f32) {
    match a {
        Abri::Cabane => (0.5, 0.98, 0.83),
        Abri::Maison => (0.56, 1.12, 1.18),
        Abri::Conteneur => (0.55, 1.1, 0.9),
    }
}

/// L'abri, son chantier et la tente où l'on dort en attendant.
fn chez_soi(f: &mut Forme, jeu: &Jeu) {
    let Some((a, coin, rot)) = jeu.abri else { return };
    let o = milieu(coin, tourner(a.plan().taille, rot)) + Vec3::Y * jeu.niveau_abri;
    let debut = f.p.len();
    let part = 1.0 - jeu.abri_reste / a.plan().prix;
    if part >= 1.0 {
        match a {
            Abri::Maison => maison(f, o),
            Abri::Cabane => cabane(f, o),
            Abri::Conteneur => conteneur(f, o),
        }
    } else {
        // Les murs montent autour de la tente ; le toit vient à la fin.
        let (l, p) = (a.plan().taille.0 as f32 - 0.3, a.plan().taille.1 as f32 - 0.3);
        let h = 0.12 + 1.2 * part;
        let mur = [0x8E6E4C, 0xA59C8C, 0x4E6E74][a as usize];
        f.en([BARDAGE, PIERRE, TOLE][a as usize]);
        for (x, z, lx, lz) in [(0.0, -p / 2.0, l, 0.14), (-l / 2.0, 0.0, 0.14, p), (l / 2.0, 0.0, 0.14, p), (-l / 2.0 + l / 6.0, p / 2.0, l / 3.0, 0.14), (l / 2.0 - l / 6.0, p / 2.0, l / 3.0, 0.14)] {
            f.bloc(mur, o + Vec3::new(x, 0.0, z), Vec3::new(lx, h, lz));
        }
        poteaux(f, o, l + 0.3, p + 0.3, 1.5);
        f.en(UNI);
        let t = |x: f32, y: f32, z: f32| o + Vec3::new(x * 0.7, y * 0.95, z * 0.75);
        for s in [-1.0, 1.0] {
            // La toile se creuse entre les mâts.
            for k in 0..6 {
                let (z0, z1) = (k as f32 / 3.0 - 1.0, (k + 1) as f32 / 3.0 - 1.0);
                let creux = |z: f32| 1.0 - 0.07 * (1.0 - z * z);
                f.face(if s > 0.0 { 0xA08A5C } else { 0x94805A }, &[t(s, 0.0, z0), t(s, 0.0, z1), t(0.0, creux(z1), z1), t(0.0, creux(z0), z0)], Vec3::new(0.8 * s, 0.6, 0.0));
            }
        }
        f.face(0x3A2E20, &[t(-1.0, 0.0, 0.98), t(1.0, 0.0, 0.98), t(0.0, 1.0, 0.98)], Vec3::Z);
        f.face(0x94805A, &[t(-1.0, 0.0, -1.0), t(1.0, 0.0, -1.0), t(0.0, 1.0, -1.0)], Vec3::NEG_Z);
    }
    f.tourner(debut, o, rot);
}

/// Piquets et cordeau d'un chantier, avec son tas de planches.
fn poteaux(f: &mut Forme, o: Vec3, l: f32, p: f32, h: f32) {
    let (x, z) = (l / 2.0 - 0.06, p / 2.0 - 0.06);
    f.en(PLANCHE);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        f.bloc(BOIS, o + Vec3::new(x * sx, 0.0, z * sz), Vec3::new(0.05, h, 0.05));
    }
    for k in 0..5 {
        f.poutre(mixe(BOIS, 0xC9A576, grain(k)), o + Vec3::new(0.03 * k as f32, 0.04 + (k / 2) as f32 * 0.045, z - 0.25 + 0.17 * (k % 2) as f32), Quat::from_rotation_y(0.05 * k as f32), Vec3::new(0.9, 0.04, 0.15));
    }
    f.en(UNI);
    for s in [-1.0, 1.0] {
        f.bloc(0xE8E0CC, o + Vec3::new(0.0, h * 0.8, z * s), Vec3::new(2.0 * x, 0.012, 0.012));
        f.bloc(0xE8E0CC, o + Vec3::new(x * s, h * 0.8, 0.0), Vec3::new(0.012, 0.012, 2.0 * z));
    }
}

/// Fenêtre à croisillons et volets, sur une façade tournée vers `n`.
fn fenetre(f: &mut Forme, o: Vec3, n: Vec3, l: f32, h: f32, volets: Option<u32>) {
    let u = Vec3::Y.cross(n);
    let q = Quat::from_mat3(&Mat3::from_cols(u, Vec3::Y, n));
    let mut b = |hex: u32, c: u8, x: f32, y: f32, z: f32, t: Vec3| f.en(c).poutre(hex, o + q * Vec3::new(x, y, z), q, t);
    b(0x24303A, VITRE, 0.0, 0.0, 0.0, Vec3::new(l, h, 0.02));
    let blanc = 0xCFC7B5;
    for s in [-1.0, 1.0] {
        b(blanc, PLANCHE, s * l / 2.0, 0.0, 0.02, Vec3::new(0.045, h + 0.045, 0.05));
        b(blanc, PLANCHE, 0.0, s * h / 2.0, 0.02, Vec3::new(l + 0.045, 0.045, 0.05));
        if let Some(v) = volets {
            b(v, PLANCHE, s * (l * 0.77 + 0.02), 0.0, 0.025, Vec3::new(l * 0.5, h + 0.03, 0.025));
        }
    }
    b(blanc, PLANCHE, 0.0, 0.0, 0.015, Vec3::new(0.025, h, 0.03));
    b(blanc, PLANCHE, 0.0, h * 0.12, 0.015, Vec3::new(l, 0.02, 0.03));
    b(0x9A9284, PIERRE, 0.0, -h / 2.0 - 0.05, 0.05, Vec3::new(l + 0.16, 0.05, 0.12));
}

/// Un pan de toit épais, avec sa sous-face et sa rive.
fn versant(f: &mut Forme, couche: u8, hex: u32, bas: [Vec3; 2], haut: [Vec3; 2], e: f32) {
    let n = (bas[1] - bas[0]).cross(haut[0] - bas[0]).normalize();
    let n = if n.y < 0.0 { -n } else { n };
    let d = n * e;
    f.en(couche).face(hex, &[bas[0] + d, bas[1] + d, haut[1] + d, haut[0] + d], n);
    f.en(PLANCHE).face(0x6F5A44, &[bas[0], bas[1], haut[1], haut[0]], -n);
    let dehors = (bas[0] - haut[0]).with_y(0.0).normalize();
    let cote = (bas[1] - bas[0]).normalize();
    f.face(0x7A644C, &[bas[0], bas[1], bas[1] + d, bas[0] + d], dehors);
    f.face(0x7A644C, &[bas[0], haut[0], haut[0] + d, bas[0] + d], -cote);
    f.face(0x7A644C, &[bas[1], haut[1], haut[1] + d, bas[1] + d], cote);
}

/// Longère enduite, soubassement de pierre, tuiles et volets.
fn maison(f: &mut Forme, o: Vec3) {
    let c = |x: f32, y: f32, z: f32| o + Vec3::new(x, y, z);
    f.en(ENDUIT).bloc(0xC4BDAF, o, Vec3::new(2.7, 1.55, 2.3));
    f.en(PIERRE).bloc(0xA0968A, o - Vec3::Y * 0.15, Vec3::new(2.78, 0.42, 2.38));
    // Chaînes d'angle.
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        f.bloc(0xA89E90, c(1.32 * x, 0.0, 1.12 * z), Vec3::new(0.16, 1.55, 0.16));
    }
    let (l, bas, haut) = (1.56, 1.42, 2.52);
    for s in [-1.0, 1.0] {
        versant(f, TUILE, 0x96543A, [c(-l, bas, 1.4 * s), c(l, bas, 1.4 * s)], [c(-l, haut, 0.0), c(l, haut, 0.0)], 0.07);
        let x = 1.35 * s;
        f.en(ENDUIT).face(0xC4BDAF, &[c(x, 1.5, -1.15), c(x, 1.5, 1.15), c(x, 2.42, 0.0)], Vec3::X * s);
        // Gouttière et sa descente.
        f.en(UNI).barre(0x5F6466, c(-l, bas + 0.02, 1.44 * s), c(l, bas + 0.02, 1.44 * s), 0.05);
        f.barre(0x5F6466, c(1.3, bas, 1.42 * s), c(1.3, 0.0, 1.2 * s), 0.035);
        for k in 0..9 {
            f.en(PLANCHE).barre(0x6A523C, c(-l + 0.12 + k as f32 * 0.36, bas - 0.03, 1.38 * s), c(-l + 0.12 + k as f32 * 0.36, bas + 0.2, 1.1 * s), 0.045);
        }
    }
    // Faîtage arrondi.
    f.en(TUILE);
    for k in 0..14 {
        f.barre(mixe(0x96543A, 0x7A3E2A, grain(k)), c(-l + k as f32 * l / 7.0, haut + 0.075, 0.0), c(-l + (k + 1) as f32 * l / 7.0 - 0.01, haut + 0.085, 0.0), 0.1);
    }
    f.en(PIERRE).bloc(0x968A7C, c(0.85, 1.9, -0.5), Vec3::new(0.32, 0.95, 0.32));
    f.bloc(0x857A6E, c(0.85, 2.85, -0.5), Vec3::new(0.4, 0.06, 0.4));
    f.en(TUILE).cone(0x96543A, c(0.85, 2.91, -0.5), 0.09, 0.075, 0.16);
    // Porte dans son cadre, seuil et marquise.
    f.en(UNI).bloc(0x120D09, c(0.0, 0.0, 1.13), Vec3::new(0.56, 1.12, 0.06));
    f.en(PLANCHE);
    for s in [-1.0, 1.0] {
        f.bloc(0x6E583F, c(0.31 * s, 0.0, 1.17), Vec3::new(0.07, 1.18, 0.09));
        fenetre(f, c(0.86 * s, 0.86, 1.16), Vec3::Z, 0.42, 0.52, Some(0x5D7568));
        fenetre(f, c(1.36 * s, 0.86, 0.1), Vec3::X * s, 0.42, 0.52, Some(0x5D7568));
    }
    fenetre(f, c(1.36, 1.85, 0.0), Vec3::X, 0.28, 0.3, None);
    fenetre(f, c(-0.5, 0.86, -1.16), Vec3::NEG_Z, 0.42, 0.52, Some(0x5D7568));
    f.en(PLANCHE).bloc(0x6E583F, c(0.0, 1.12, 1.17), Vec3::new(0.72, 0.09, 0.1));
    f.en(PIERRE).bloc(0x9A9084, c(0.0, 0.0, 1.32), Vec3::new(0.8, 0.07, 0.3));
    versant(f, TUILE, 0x8C4E36, [c(-0.5, 1.24, 1.62), c(0.5, 1.24, 1.62)], [c(-0.5, 1.4, 1.17), c(0.5, 1.4, 1.17)], 0.035);
}

/// Cabane de bois au toit planté.
fn cabane(f: &mut Forme, o: Vec3) {
    let c = |x: f32, y: f32, z: f32| o + Vec3::new(x, y, z);
    f.en(PIERRE).bloc(0x8F877B, o - Vec3::Y * 0.15, Vec3::new(1.82, 0.27, 1.68));
    f.en(BARDAGE).bloc(0x8A6846, c(0.0, 0.1, 0.0), Vec3::new(1.75, 1.15, 1.6));
    f.en(BARDAGE);
    for s in [-1.0, 1.0] {
        f.face(0x8A6846, &[c(0.875 * s, 1.24, 0.8), c(0.875 * s, 1.24, -0.8), c(0.875 * s, 1.72, -0.8)], Vec3::X * s);
    }
    f.face(0x8A6846, &[c(-0.875, 1.2, -0.8), c(0.875, 1.2, -0.8), c(0.875, 1.72, -0.8), c(-0.875, 1.72, -0.8)], Vec3::NEG_Z);
    f.en(PLANCHE);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        f.bloc(0x6A5038, c(0.87 * x, 0.0, 0.8 * z), Vec3::new(0.1, if z < 0.0 { 1.72 } else { 1.27 }, 0.1));
    }
    versant(f, MOUSSE, 0x5E7038, [c(-1.08, 1.22, 1.08), c(1.08, 1.22, 1.08)], [c(-1.08, 1.8, -1.05), c(1.08, 1.8, -1.05)], 0.09);
    f.en(UNI);
    for k in 0..70 {
        // Orpins et herbes du toit.
        let (x, z) = (grain(k * 3 + 1) * 2.0 - 1.0, grain(k * 7 + 2) * 2.0 - 1.0);
        let y = 1.22 + 0.58 * (1.0 - z) / 2.0 + 0.09;
        f.feuille(mixe(0x6F8740, 0x9A9A50, grain(k)), c(x, y, z * 1.02), grain(k * 5) * TAU, 1.3, 0.1 + 0.1 * grain(k * 11), 0.02, 0.5, 0.4);
    }
    f.bloc(0x120D09, c(0.0, 0.0, 0.78), Vec3::new(0.5, 0.98, 0.05));
    f.en(PLANCHE);
    for s in [-1.0, 1.0] {
        f.bloc(0x6A5038, c(0.28 * s, 0.0, 0.81), Vec3::new(0.06, 1.03, 0.07));
    }
    f.bloc(0x6A5038, c(0.0, 0.98, 0.81), Vec3::new(0.62, 0.07, 0.07));
    fenetre(f, c(0.59, 0.72, 0.81), Vec3::Z, 0.3, 0.32, None);
    fenetre(f, c(-0.885, 0.75, 0.0), Vec3::NEG_X, 0.5, 0.36, None);
    // Tas de bûches sous l'avancée.
    for k in 0..12 {
        let (x, y) = (-0.74 + (k % 4) as f32 * 0.11 + (k / 4 % 2) as f32 * 0.05, 0.06 + (k / 4) as f32 * 0.095);
        f.en(PLANCHE).barre(mixe(0x8A6F50, 0xB59468, grain(k)), c(x, y, 0.84), c(x, y, 1.12), 0.09);
    }
}

/// Conteneur aménagé : tôle, baie vitrée et panneaux solaires.
fn conteneur(f: &mut Forme, o: Vec3) {
    let c = |x: f32, y: f32, z: f32| o + Vec3::new(x, y, z);
    f.en(PIERRE).bloc(0x8F877B, o - Vec3::Y * 0.15, Vec3::new(3.7, 0.25, 1.6));
    f.en(TOLE).bloc(0x3F646C, c(0.0, 0.1, 0.0), Vec3::new(3.8, 1.3, 1.7));
    f.en(UNI);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        f.bloc(0x35545B, c(1.88 * x, 0.08, 0.83 * z), Vec3::new(0.09, 1.36, 0.09));
    }
    for s in [-1.0, 1.0] {
        for y in [0.12, 1.4] {
            f.barre(0x35545B, c(-1.9, y, 0.83 * s), c(1.9, y, 0.83 * s), 0.08);
        }
    }
    f.bloc(0x120D09, c(0.0, 0.0, 0.84), Vec3::new(0.55, 1.1, 0.05));
    fenetre(f, c(-1.1, 0.78, 0.86), Vec3::Z, 0.95, 0.62, None);
    fenetre(f, c(1.1, 0.8, 0.86), Vec3::Z, 0.6, 0.45, None);
    // Terrasse de bois et panneaux inclinés vers le sud.
    f.en(PLANCHE);
    for k in 0..4 {
        f.poutre(mixe(BOIS, GRIS, grain(k)), c(0.0, 0.03, 0.97 + k as f32 * 0.13), Quat::from_rotation_y(TAU / 4.0), Vec3::new(0.12, 0.05, 1.5));
    }
    for k in 0..3 {
        let q = Quat::from_rotation_x(0.45);
        let m = c(0.35 + k as f32 * 0.55, 1.62, 0.0);
        f.en(VITRE).poutre(0x101B33, m, q, Vec3::new(0.5, 0.025, 0.9));
        f.en(UNI).poutre(0xB9BEC0, m - Vec3::Y * 0.02, q, Vec3::new(0.53, 0.02, 0.93));
        f.bloc(0x8D9294, m - Vec3::Y * 0.22, Vec3::new(0.03, 0.22, 0.6));
    }
}

/// Planches d'un bac, avec ses poteaux d'angle.
fn cadre(f: &mut Forme, hex: u32, o: Vec3, l: f32, p: f32, h: f32) {
    let rangs = (h / 0.2).ceil().max(1.0) as usize;
    let e = h / rangs as f32;
    f.en(PLANCHE);
    for r in 0..rangs {
        let y = Vec3::Y * (r as f32 * e);
        for s in [-1.0, 1.0] {
            let t = mixe(hex, 0x6A5A48, 0.45 * grain(r * 3 + (s > 0.0) as usize + (o.x * 7.0).abs() as usize));
            // Couchées, les planches gardent leur fil dans la longueur.
            f.poutre(t, o + y + Vec3::new((l / 2.0 - 0.035) * s, e / 2.0, 0.0), Quat::IDENTITY, Vec3::new(0.06, e - 0.012, p - 0.02));
            f.poutre(mixe(t, 0x5F4E3C, 0.2), o + y + Vec3::new(0.0, e / 2.0, (p / 2.0 - 0.035) * s), Quat::IDENTITY, Vec3::new(l - 0.02, e - 0.012, 0.06));
        }
    }
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        f.bloc(mixe(hex, 0x4F3F2E, 0.3), o + Vec3::new((l / 2.0 - 0.045) * x, -0.05, (p / 2.0 - 0.045) * z), Vec3::new(0.09, h + 0.09, 0.09));
    }
}

/// Lit de terre un peu bombé, et ses mottes.
fn terreau(f: &mut Forme, teinte: u32, o: Vec3, l: f32, p: f32, rond: bool, sel: usize) {
    f.en(LABOUR);
    let (m, r) = (if rond { 24 } else { 16 }, 5);
    let point = |i: usize, j: usize| {
        let (a, t) = (i as f32 / m as f32 * TAU, j as f32 / r as f32);
        let v = Vec2::from_angle(a);
        let v = if rond { v } else { v / v.x.abs().max(v.y.abs()) };
        let bosse = 0.05 * (1.0 - t * t) + 0.03 * (grain(sel * 31 + i % m * 7 + j * 3) - 0.5) * (1.0 - t);
        (teinte, o + Vec3::new(v.x * t * l / 2.0, bosse, v.y * t * p / 2.0), Vec3::new(v.x * t * 0.2, 1.0, v.y * t * 0.2).normalize())
    };
    for i in 0..m {
        for j in 0..r {
            f.pan([point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)]);
        }
    }
}

pub fn ouvrages(jeu: &Jeu, vue: &Vue) -> Mesh {
    let mut f = Forme::default();
    chez_soi(&mut f, jeu);
    for (k, b) in jeu.lieux.iter().enumerate() {
        let (o, plan, choisi, debut) = (centre(b), b.genre.plan(), vue.lieu == Some(k), f.p.len());
        let pivote = matches!(b.genre, Genre::Poulailler | Genre::Grange);
        let taille = if pivote { plan.taille } else { b.taille() };
        let (l, p) = (taille.0 as f32, taille.1 as f32);
        let bois = |c: u32| if choisi { CHOIX } else { c };
        match b.genre {
            // Haut sur pattes : on jardine sans se baisser.
            Genre::Carre => cadre(&mut f, bois(BOIS), o, l, p, 0.62),
            Genre::Planche => {
                f.en(PIERRE);
                let tour = 2.0 * (l + p);
                let n = (tour * 4.5) as usize;
                for s in 0..n {
                    let v = Vec2::from_angle(s as f32 / n as f32 * TAU);
                    let v = v / v.x.abs().max(v.y.abs()) * 0.96;
                    let g = grain(k * 7 + s);
                    f.galet(if choisi { CHOIX } else { mixe(0xA59C8E, 0x756D62, g) }, o + Vec3::new(v.x * l / 2.0, 0.02, v.y * p / 2.0), Vec3::new(0.10 + 0.05 * g, 0.075 + 0.04 * g, 0.09), 0.5);
                }
            }
            Genre::Ronde => {
                f.en(HERBE).cotes = 28;
                f.cone(if choisi { CHOIX } else { 0x5C5A32 }, o - Vec3::Y * 0.02, l / 2.0 - 0.02, l / 2.0 - 0.3, 0.46);
                // Panier de compost au cœur de la butte, en osier tressé.
                f.cotes = 14;
                f.en(CHAUME).cone(0x8A6B45, o + Vec3::Y * 0.44, 0.14, 0.17, 0.22);
                f.en(LABOUR).cone(0x3B2C20, o + Vec3::Y * 0.6, 0.15, 0.03, 0.12);
                f.cotes = 12;
            }
            Genre::Serre => {
                f.en(PIERRE);
                for s in [-1.0, 1.0] {
                    f.bloc(bois(0x9A8F82), o + Vec3::new((l / 2.0 - 0.06) * s, -0.05, 0.0), Vec3::new(0.12, 0.31, p));
                    f.bloc(bois(0x9A8F82), o + Vec3::new(0.0, -0.05, (p / 2.0 - 0.06) * s), Vec3::new(l, 0.31, 0.12));
                }
                charpente(&mut f, o, l, p);
            }
            Genre::Grange => grange(&mut f, o, b.eau, choisi),
            Genre::Butte => {
                let c = |x: f32, y: f32, z: f32| o + Vec3::new(x, y, z);
                let (x, z, h) = (l / 2.0, p / 2.0, 0.44);
                f.en(HERBE);
                for s in [-1.0, 1.0] {
                    f.face(bois(0x5C5A32), &[c(-x, 0.0, z * s), c(x, 0.0, z * s), c(x - 0.25, h, (z - 0.25) * s), c(0.25 - x, h, (z - 0.25) * s)], Vec3::new(0.0, 0.5, 0.86 * s));
                    f.face(bois(0x5C5A32), &[c(x * s, 0.0, -z), c(x * s, 0.0, z), c((x - 0.25) * s, h, z - 0.25), c((x - 0.25) * s, h, 0.25 - z)], Vec3::new(0.86 * s, 0.5, 0.0));
                }
            }
            Genre::Poulailler => poulailler(&mut f, o, l, p, choisi),
            Genre::Bassin => {
                f.en(PIERRE);
                for s in [-1.0, 1.0] {
                    f.bloc(bois(0xA39A8C), o + Vec3::new((l / 2.0 - 0.08) * s, -0.05, 0.0), Vec3::new(0.16, 0.6, p));
                    f.bloc(bois(0xA39A8C), o + Vec3::new(0.0, -0.05, (p / 2.0 - 0.08) * s), Vec3::new(l, 0.6, 0.16));
                }
                f.en(GALET).dalle(0x4A4A3A, o + Vec3::Y * 0.02, l - 0.2, p - 0.2);
            }
            Genre::Mare | Genre::Lac => {
                // La cuvette est creusée dans le sol ; ici, la rive : galets, joncs et massettes.
                let n = ((l + p) * 5.0) as usize;
                for s in 0..n {
                    let (g, a) = (grain(k * 13 + s), s as f32 / n as f32 * TAU + grain(k * 5 + s * 3) * 0.2);
                    let v = Vec2::from_angle(a) * Vec2::new(l, p) * (0.47 + 0.03 * g);
                    let q = o + Vec3::new(v.x, 0.0, v.y);
                    f.en(PIERRE).galet(bois(mixe(0x9A9284, 0x6E675C, g)), q, Vec3::new(0.08 + 0.09 * g, 0.05 + 0.05 * g, 0.08 + 0.05 * grain(s)), 0.4);
                    if g > 0.35 {
                        let touffe = o + Vec3::new(v.x * 0.88, -0.12, v.y * 0.88);
                        f.en(UNI);
                        for j in 0..7 {
                            let h = 0.4 + 0.45 * grain(s * 11 + j * 3);
                            f.feuille(mixe(0x5E7A3C, 0x8C9A58, grain(s + j)), touffe + Vec3::new(grain(s + j * 5) - 0.5, 0.0, grain(s * 3 + j) - 0.5) * 0.16, grain(s * 7 + j) * TAU, 1.45, h, 0.022, 0.55, 0.25);
                        }
                        if g > 0.7 {
                            f.cotes = 8;
                            f.cone(0x7A8A4E, touffe, 0.006, 0.006, 0.8);
                            f.cone(0x5A3A22, touffe + Vec3::Y * 0.62, 0.022, 0.02, 0.15);
                            f.cotes = 12;
                        }
                    }
                }
            }
        }
        if pivote {
            f.tourner(debut, o, b.rot);
        }
        if !b.fini() {
            // L'ouvrage sort de terre à mesure du travail ; l'eau gagne en largeur.
            let part = (1.0 - b.reste / plan.prix).max(0.06);
            f.etirer(debut, o, if b.genre.eau() && b.genre != Genre::Bassin { Vec3::new(part.sqrt(), 1.0, part.sqrt()) } else { Vec3::new(1.0, part, 1.0) });
            let (l, p) = b.taille();
            poteaux(&mut f, o, l as f32, p as f32, 0.55);
            continue;
        }
        if b.cloture {
            let (l, p) = b.taille();
            cloture(&mut f, o, l as f32, p as f32);
        }
        if b.genre.culture() {
            cultiver(&mut f, b, k, o, l, p);
        }
    }
    f.maillage()
}

fn cultiver(f: &mut Forme, b: &Lieu, k: usize, o: Vec3, l: f32, p: f32) {
    let (haut, cote) = match b.genre {
        Genre::Butte => (0.45, 0.4),
        Genre::Ronde => (0.45, 0.62),
        Genre::Carre => (0.55, 0.12),
        Genre::Planche => (0.07, 0.2),
        _ => (0.18, 0.22),
    };
    let ronde = b.genre == Genre::Ronde;
    // La terre pâlit en séchant ; le paillis la couvre d'or.
    let terre = mixe(mixe(0x8A6E50, 0x3A291C, b.eau / 80.0), 0x9A8252, b.paillis * 0.5);
    terreau(f, terre, o + Vec3::Y * haut, l - cote, p - cote, ronde, k);
    f.en(UNI);
    for s in 0..(b.paillis * 60.0 * l * p) as usize {
        let v = Vec2::new(grain(k * 19 + s) - 0.5, grain(k * 23 + s * 3) - 0.5);
        if ronde && v.length() > 0.46 {
            continue;
        }
        let q = o + Vec3::new(v.x * (l - cote), haut + 0.045 + 0.02 * grain(s * 9), v.y * (p - cote));
        let d = Vec2::from_angle(grain(s * 5 + k) * TAU) * (0.06 + 0.07 * grain(s * 13));
        f.ruban(mixe(0xC9AE6A, 0x9A8048, grain(s)), q, q + Vec3::new(d.x, 0.02 * (grain(s * 17) - 0.3), d.y), 0.009);
    }
    let (cols, ligs) = b.grille();
    let (dx, dz) = ((l - cote) / cols as f32, (p - cote) / ligs as f32);
    // Cordeaux tendus entre les cases, comme sur un vrai carré potager.
    if !ronde && b.genre != Genre::Butte {
        for c in 1..cols {
            let x = c as f32 * dx - (l - cote) / 2.0;
            f.barre(0xBFB190, o + Vec3::new(x, haut + 0.06, -(p - cote) / 2.0), o + Vec3::new(x, haut + 0.06, (p - cote) / 2.0), 0.008);
        }
        for r in 1..ligs {
            let z = r as f32 * dz - (p - cote) / 2.0;
            f.barre(0xBFB190, o + Vec3::new(-(l - cote) / 2.0, haut + 0.06, z), o + Vec3::new((l - cote) / 2.0, haut + 0.06, z), 0.008);
        }
    }
    for (i, c) in b.cases.iter().enumerate() {
        let q = o + Vec3::new(((i % cols) as f32 + 0.5) * dx - (l - cote) / 2.0, haut + 0.03, ((i / cols) as f32 + 0.5) * dz - (p - cote) / 2.0);
        if let Some(pied) = c.pied {
            plante(f, q, &pied, 1.0 - b.azote / 35.0, k * 41 + i * 7);
        }
        let piquet = q + Vec3::new(0.12, 0.0, 0.12);
        match c.projet {
            Some(Projet::Semer(s)) => {
                f.en(PLANCHE).bloc(0xC9B48E, piquet, Vec3::new(0.02, 0.26, 0.012));
                f.en(UNI).bloc(s.fiche().couleur, piquet + Vec3::Y * 0.2, Vec3::new(0.13, 0.09, 0.016));
            }
            Some(Projet::Arracher) => f.en(UNI).bloc(0xC04A30, piquet, Vec3::new(0.03, 0.32, 0.03)),
            _ if c.porte => f.en(UNI).bloc(0x8A70B0, piquet, Vec3::new(0.03, 0.4, 0.03)),
            _ => {}
        }
    }
    // Une limace par palier de ravageurs.
    f.en(UNI);
    for s in 0..(b.ravageurs / 18.0) as usize {
        let (x, z) = (grain(k * 31 + s * 7 + 1) - 0.5, grain(k * 17 + s * 5 + 2) - 0.5);
        f.galet(0x7A4526, o + Vec3::new(x * (l - 0.4), haut + 0.06, z * (p - 0.4)), Vec3::new(0.075, 0.022, 0.022), 0.1);
        f.galet(0x5E331B, o + Vec3::new(x * (l - 0.4) + 0.02, haut + 0.075, z * (p - 0.4)), Vec3::new(0.035, 0.018, 0.02), 0.0);
    }
}

/// Poulailler de bois sur pieds, son échelle et sa cour paillée.
fn poulailler(f: &mut Forme, o: Vec3, l: f32, p: f32, choisi: bool) {
    f.en(CHAUME).dalle(0x8E7A52, o + Vec3::Y * 0.02, l - 0.1, p - 0.1);
    let c = if choisi { CHOIX } else { GRIS };
    f.en(PLANCHE);
    for (x, z) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)] {
        f.bloc(c, o + Vec3::new((l / 2.0 - 0.05) * x, 0.0, (p / 2.0 - 0.05) * z), Vec3::new(0.06, 0.5, 0.06));
    }
    for s in [-1.0, 1.0] {
        for h in [0.12, 0.44] {
            f.barre(c, o + Vec3::new(-l / 2.0 + 0.05, h, (p / 2.0 - 0.05) * s), o + Vec3::new(l / 2.0 - 0.05, h, (p / 2.0 - 0.05) * s), 0.03);
            f.barre(c, o + Vec3::new((l / 2.0 - 0.05) * s, h, -p / 2.0 + 0.05), o + Vec3::new((l / 2.0 - 0.05) * s, h, p / 2.0 - 0.05), 0.03);
        }
    }
    let n = o + Vec3::new(-0.8, 0.0, -0.25);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        f.bloc(0x6A5038, n + Vec3::new(0.42 * x, 0.0, 0.4 * z), Vec3::new(0.07, 0.3, 0.07));
    }
    f.en(BARDAGE).bloc(0x8E4A38, n + Vec3::Y * 0.25, Vec3::new(0.95, 0.55, 0.9));
    for s in [-1.0, 1.0] {
        f.face(0x8E4A38, &[n + Vec3::new(0.475 * s, 0.8, -0.45), n + Vec3::new(0.475 * s, 0.8, 0.45), n + Vec3::new(0.475 * s, 1.08, 0.0)], Vec3::X * s);
        versant(f, PLANCHE, 0x5C5148, [n + Vec3::new(-0.58, 0.76, 0.56 * s), n + Vec3::new(0.58, 0.76, 0.56 * s)], [n + Vec3::new(-0.58, 1.1, 0.0), n + Vec3::new(0.58, 1.1, 0.0)], 0.03);
    }
    f.en(UNI).bloc(0x17110B, n + Vec3::new(0.0, 0.3, 0.44), Vec3::new(0.26, 0.32, 0.03));
    f.en(PLANCHE).poutre(BOIS, n + Vec3::new(0.0, 0.16, 0.68), Quat::from_rotation_x(0.56), Vec3::new(0.24, 0.025, 0.56));
    for k in 0..5 {
        f.poutre(0x6A5038, n + Vec3::new(0.0, 0.28 - k as f32 * 0.06, 0.5 + k as f32 * 0.095), Quat::from_rotation_x(0.56), Vec3::new(0.22, 0.02, 0.02));
    }
}

/// Châssis de la serre ; le vitrage est un maillage à part, qui ne fait pas d'ombre.
fn charpente(f: &mut Forme, o: Vec3, l: f32, p: f32) {
    // Le faîte suit le grand côté.
    let (long, large) = (l.max(p), l.min(p));
    let c = |a: f32, y: f32, b: f32| o + if l >= p { Vec3::new(a, y, b) } else { Vec3::new(b, y, a) };
    let (x, z) = (long / 2.0 - 0.05, large / 2.0 - 0.05);
    let fer = 0xB9BDB6;
    f.en(UNI);
    let n = (long * 2.0) as usize;
    for k in 0..=n {
        let a = -x + 2.0 * x * k as f32 / n as f32;
        for s in [-1.0, 1.0] {
            f.barre(fer, c(a, 0.2, z * s), c(a, 1.0, z * s), 0.028);
            f.barre(fer, c(a, 1.0, z * s), c(a, 1.55, 0.0), 0.028);
        }
    }
    f.barre(fer, c(-x, 1.55, 0.0), c(x, 1.55, 0.0), 0.05);
    for s in [-1.0, 1.0] {
        for y in [0.26, 0.62, 1.0] {
            f.barre(fer, c(-x, y, z * s), c(x, y, z * s), if y == 0.62 { 0.02 } else { 0.035 });
            f.barre(fer, c(x * s, y, -z), c(x * s, y, z), if y == 0.62 { 0.02 } else { 0.035 });
        }
        f.barre(fer, c(x * s, 0.2, 0.0), c(x * s, 1.55, 0.0), 0.03);
        f.barre(fer, c(-x, 1.28, z * s * 0.5), c(x, 1.28, z * s * 0.5), 0.02);
    }
}

pub fn verriere(jeu: &Jeu) -> Mesh {
    let mut f = Forme::default();
    for b in jeu.lieux.iter().filter(|b| b.genre == Genre::Serre && b.fini()) {
        let (o, (l, p)) = (centre(b), b.taille());
        let (long, large) = (l.max(p) as f32 / 2.0 - 0.05, l.min(p) as f32 / 2.0 - 0.05);
        let axe = |a: f32, y: f32, b: f32| if l >= p { Vec3::new(a, y, b) } else { Vec3::new(b, y, a) };
        let c = |a: f32, y: f32, b: f32| o + axe(a, y, b);
        for s in [-1.0, 1.0] {
            f.face(0xFFFFFF, &[c(-long, 0.24, large * s), c(long, 0.24, large * s), c(long, 1.0, large * s), c(-long, 1.0, large * s)], axe(0.0, 0.0, s));
            let pan = axe(0.0, 0.8, 0.6 * s).normalize();
            f.face(0xFFFFFF, &[c(-long, 1.0, large * s), c(long, 1.0, large * s), c(long, 1.28, large * s * 0.5), c(-long, 1.28, large * s * 0.5)], pan);
            // Ouverts, les châssis du faîte se relèvent.
            let bas = if b.ouvert { 1.62 } else { 1.28 };
            f.face(0xFFFFFF, &[c(-long, bas, large * s * 0.5), c(long, bas, large * s * 0.5), c(long, 1.55, 0.0), c(-long, 1.55, 0.0)], pan);
            f.face(0xFFFFFF, &[c(long * s, 0.24, -large), c(long * s, 0.24, large), c(long * s, 1.0, large), c(long * s, 1.55, 0.0), c(long * s, 1.0, -large)], axe(s, 0.0, 0.0));
        }
    }
    // La couleur vient du verre lui-même.
    f.c.iter_mut().for_each(|c| *c = [1.0; 4]);
    f.maillage()
}

/// Grange de bois rouge passé, toit de tôle, foin au grenier et cuve sous la gouttière.
fn grange(f: &mut Forme, o: Vec3, cuve: f32, choisi: bool) {
    let c = |x: f32, y: f32, z: f32| o + Vec3::new(x, y, z);
    let (mur, toit) = (0x5C2C24, 0x5E6262);
    f.en(PIERRE).bloc(if choisi { CHOIX } else { 0x948A7C }, c(-0.3, -0.15, 0.0), Vec3::new(3.24, 0.42, 2.54));
    f.en(PLANCHE).bloc(mur, c(-0.3, 0.2, 0.0), Vec3::new(3.1, 1.42, 2.4));
    for s in [-1.0, 1.0] {
        // Toit brisé : un pan raide, un pan doux.
        versant(f, TOLE, toit, [c(-2.05, 1.5, 1.42 * s), c(1.45, 1.5, 1.42 * s)], [c(-2.05, 2.2, 0.86 * s), c(1.45, 2.2, 0.86 * s)], 0.04);
        versant(f, TOLE, mixe(toit, 0x8E7A66, 0.2), [c(-2.05, 2.2, 0.86 * s), c(1.45, 2.2, 0.86 * s)], [c(-2.05, 2.62, 0.0), c(1.45, 2.62, 0.0)], 0.04);
        let x = if s > 0.0 { 1.25 } else { -1.85 };
        f.en(PLANCHE).face(mur, &[c(x, 1.6, -1.2), c(x, 1.6, 1.2), c(x, 2.2, 0.82), c(x, 2.58, 0.0), c(x, 2.2, -0.82)], Vec3::X * s);
        for z in [-1.0, 1.0] {
            f.bloc(0xB9AF9C, c(-0.3 + 1.54 * s, 0.1, 1.19 * z), Vec3::new(0.09, 1.5, 0.09));
        }
    }
    // Grande porte à croix blanche.
    f.bloc(0x6A2F24, c(-0.3, 0.12, 1.2), Vec3::new(1.2, 1.2, 0.05));
    for (a, b) in [((-0.88, 0.16), (0.28, 1.3)), ((0.28, 0.16), (-0.88, 1.3)), ((-0.9, 0.12), (-0.9, 1.34)), ((0.3, 0.12), (0.3, 1.34)), ((-0.92, 1.32), (0.32, 1.32)), ((-0.92, 0.14), (0.32, 0.14)), ((-0.3, 0.12), (-0.3, 1.32))] {
        f.barre(0xC2B8A4, c(a.0, a.1, 1.235), c(b.0, b.1, 1.235), 0.06);
    }
    fenetre(f, c(-1.4, 0.95, 1.21), Vec3::Z, 0.3, 0.3, None);
    fenetre(f, c(0.8, 0.95, 1.21), Vec3::Z, 0.3, 0.3, None);
    // Le foin dépasse du grenier.
    f.en(UNI).bloc(0x17110B, c(1.24, 1.66, 0.0), Vec3::new(0.03, 0.5, 0.7));
    f.en(CHAUME);
    for k in 0..3 {
        f.galet(0xB39A5A, c(1.24, 1.76 + 0.05 * grain(k), -0.2 + 0.2 * k as f32), Vec3::new(0.16, 0.12, 0.17), 0.35);
    }
    f.en(UNI).barre(0x5F6466, c(-2.05, 1.5, 1.47), c(1.45, 1.5, 1.47), 0.05);
    f.barre(0x5F6466, c(1.42, 1.48, 1.46), c(1.62, 1.02, 0.75), 0.035);
    // Cuve cerclée et son niveau.
    f.en(PLANCHE).cotes = 18;
    f.cone(0x8A6A48, c(1.62, 0.0, 0.7), 0.33, 0.35, 0.95);
    f.en(UNI);
    for y in [0.15, 0.48, 0.8] {
        f.cone(0x55524C, c(1.62, y, 0.7), 0.345 + 0.02 * y, 0.345 + 0.02 * y, 0.04);
    }
    f.en(VITRE).cone(0x1E2E30, c(1.62, 0.952, 0.7), 0.32 * (cuve / 100.0).clamp(0.05, 1.0), 0.0, 0.004);
    f.en(UNI).cotes = 12;
}

/// Ganivelle de châtaignier : échalas fendus et fil de fer.
fn cloture(f: &mut Forme, o: Vec3, l: f32, p: f32) {
    let (x, z) = (l / 2.0 + 0.14, p / 2.0 + 0.14);
    let tours = [(Vec3::new(-x, 0.0, -z), Vec3::new(x, 0.0, -z)), (Vec3::new(x, 0.0, -z), Vec3::new(x, 0.0, z)), (Vec3::new(x, 0.0, z), Vec3::new(-x, 0.0, z)), (Vec3::new(-x, 0.0, z), Vec3::new(-x, 0.0, -z))];
    for (m, (a, b)) in tours.into_iter().enumerate() {
        let long = a.distance(b);
        let n = (long / 0.13) as usize;
        for k in 0..n {
            let (g, h) = (grain(k * 17 + m * 5), grain(k * 7 + m * 11));
            let q = o + a.lerp(b, (k as f32 + 0.5 + 0.2 * (g - 0.5)) / n as f32) - Vec3::Y * 0.05;
            let e = if k % 8 == 0 { 0.055 } else { 0.03 };
            f.en(PLANCHE).poutre(mixe(0x857767, 0x9E8A70, g), q + Vec3::Y * 0.36, Quat::from_euler(EulerRot::XYZ, 0.06 * (g - 0.5), h * 3.0, 0.08 * (h - 0.5)), Vec3::new(e, 0.68 + 0.1 * h, e * 0.7));
        }
        f.en(UNI);
        for h in [0.18, 0.5] {
            f.barre(0x6E6A62, o + a + Vec3::Y * h, o + b + Vec3::Y * h, 0.01);
        }
    }
}

/// Un pied, du semis à la graine, tout en feuilles.
fn plante(f: &mut Forme, o: Vec3, pied: &Pied, jaune: f32, sel: usize) {
    let (t, mur, fiche) = (0.25 + 0.75 * pied.progres(), pied.mur(), pied.plante.fiche());
    let stade = pied.stade();
    let g = |k: usize| grain(sel + k * 13);
    if stade == Stade::Graine {
        // Un petit monticule, rien ne dépasse encore.
        f.en(LABOUR).galet(0x4A3626, o, Vec3::new(0.09, 0.03, 0.09), 0.3);
        f.en(UNI);
        return;
    }
    f.en(UNI).cotes = 7;
    if stade == Stade::Levee {
        for p in 0..3 {
            let q = o + Vec3::new(g(p) - 0.5, 0.0, g(p + 9) - 0.5) * 0.14;
            f.cone(0x9DB968, q, 0.004, 0.004, 0.05);
            for s in 0..2 {
                f.feuille(0x86B04A, q + Vec3::Y * 0.05, g(p) * 6.0 + s as f32 * PI, 0.4, 0.045, 0.024, 0.5, 0.6);
            }
        }
        f.cotes = 12;
        return;
    }
    // Montée en graine : la plante sèche et porte ses semences.
    let sec = if stade == Stade::Semence { 0.75 } else { 0.0 };
    let v = |hex| mixe(mixe(hex, 0xC2B245, jaune * 0.7), 0x9A8052, sec);
    let or = 2.399;
    let cime = [0.2, 0.24, 0.3, 0.64, 1.0, 0.24, 0.32, 0.5][pied.plante as usize] * t;
    match pied.plante {
        Plante::Salade => {
            // Une rosette pommée, feuilles ondulées serrées au cœur.
            for k in 0..22 {
                let d = k as f32 / 22.0;
                f.feuille(v(mixe(0x5E8E2E, 0xBBD080, d * 0.9)), o + Vec3::Y * 0.01, k as f32 * or, 0.25 + 1.15 * d, (0.17 - 0.07 * d) * t, (0.15 - 0.05 * d) * t, 0.5 - 1.3 * d, 0.7);
            }
        }
        Plante::Radis => {
            for p in 0..4 {
                let q = o + Vec3::new((p % 2) as f32 - 0.5, 0.0, (p / 2) as f32 - 0.5) * 0.15;
                for k in 0..6 {
                    f.feuille(v(mixe(0x4F7A2E, 0x7A9E48, g(k + p))), q, k as f32 * or + p as f32, 1.15 - 0.1 * k as f32, 0.17 * t, 0.06 * t, 0.9, 0.7);
                }
                if mur {
                    f.galet(fiche.couleur, q + Vec3::Y * 0.012, Vec3::new(0.034, 0.036, 0.034), 0.0);
                }
            }
        }
        Plante::Basilic => {
            for p in 0..5 {
                let a = p as f32 * 1.26 + g(p);
                let q = o + Vec3::new(a.cos(), 0.0, a.sin()) * 0.05 * t;
                f.cone(v(0x6F8E46), q, 0.006, 0.004, 0.26 * t);
                for k in 0..10 {
                    let y = (0.06 + 0.022 * k as f32) * t;
                    f.feuille(v(mixe(0x3D7A2C, 0x6CA048, g(k * 3 + p))), q + Vec3::Y * y, k as f32 * 1.57 + p as f32, 0.55, 0.085 * t, 0.05 * t, 0.9, 0.45);
                }
            }
        }
        Plante::Haricot => {
            // Il grimpe sur sa rame.
            f.en(PLANCHE).barre(0x9A8058, o, o + Vec3::new(0.02, 0.74, 0.01), 0.018);
            f.en(UNI);
            for k in 0..26 {
                let h = k as f32 / 26.0;
                let a = h * 22.0;
                let q = o + Vec3::new(a.cos() * 0.03, h * 0.7 * t, a.sin() * 0.03);
                for s in [-0.5, 0.0, 0.5] {
                    f.feuille(v(mixe(0x4A7A30, 0x7AA350, g(k))), q, a + s, 0.35, 0.10 * t, 0.055 * t, 1.1, 0.4);
                }
                if mur && k % 4 == 1 {
                    f.feuille(0x8FAE58, q, a + 1.6, -0.9, 0.15, 0.012, 0.5, 0.5);
                }
            }
        }
        Plante::Mais => {
            f.cone(v(0x7A9448), o, 0.022 * t, 0.010, 0.95 * t);
            for k in 0..11 {
                let y = (0.08 + 0.075 * k as f32) * t;
                f.feuille(v(mixe(0x4E7A2C, 0x7FA048, g(k))), o + Vec3::Y * y, k as f32 * PI + g(1) * 6.0 + 0.4 * (g(k) - 0.5), 1.15, (0.46 - 0.02 * k as f32) * t, 0.062 * t, 2.1, 0.35);
            }
            if t > 0.6 {
                for k in 0..7 {
                    f.feuille(v(0xBFA468), o + Vec3::Y * 0.93 * t, k as f32 * or, 1.3 - 0.06 * k as f32, 0.17, 0.012, 0.5, 0.4);
                }
            }
            if mur {
                for s in 0..2 {
                    let q = o + Vec3::new(0.035, 0.38 + 0.12 * s as f32, 0.03 - 0.06 * s as f32);
                    f.galet(fiche.couleur, q + Vec3::Y * 0.08, Vec3::new(0.03, 0.09, 0.03), 0.12);
                    for k in 0..4 {
                        f.feuille(0x9AAE62, q, k as f32 * 1.57, 1.45, 0.17, 0.05, 0.4, 0.4);
                    }
                }
            }
        }
        Plante::Courge => {
            // De grandes feuilles sur de longs pétioles, des coulants et le fruit dessous.
            for k in 0..11 {
                let (a, r) = (k as f32 * or + g(2) * 6.0, (0.05 + 0.017 * k as f32) * t);
                let (d, h) = (Vec3::new(a.cos(), 0.0, a.sin()), (0.24 - 0.012 * k as f32) * t);
                let bout = o + d * r + Vec3::Y * h;
                f.barre(v(0x8AA05A), o + d * r * 0.3, bout, 0.010);
                for s in -2..=2 {
                    f.feuille(v(mixe(0x3F6E2A, 0x6E9A48, g(k))), bout, a + s as f32 * 0.75, 0.2, 0.13 * t, 0.085 * t, 0.75, 0.45);
                }
            }
            if mur {
                let q = o + Vec3::new(0.09, 0.07, 0.10);
                for k in 0..9 {
                    let a = k as f32 / 9.0 * TAU;
                    f.galet(mixe(fiche.couleur, 0xB55A18, (k % 2) as f32 * 0.35), q + Vec3::new(a.cos(), 0.0, a.sin()) * 0.045, Vec3::new(0.06, 0.082, 0.06), 0.0);
                }
                f.barre(0x6E7A40, q + Vec3::Y * 0.07, q + Vec3::new(0.02, 0.13, 0.01), 0.018);
            }
        }
        Plante::Patate => {
            f.en(LABOUR).galet(0x5A4230, o, Vec3::new(0.2, 0.07, 0.2), 0.25);
            f.en(UNI);
            for k in 0..9 {
                let a = k as f32 * or;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                let bout = o + d * 0.11 * t + Vec3::Y * (0.10 + 0.17 * t * (1.0 - 0.06 * k as f32));
                f.barre(v(0x6E8E48), o + Vec3::Y * 0.04, bout, 0.010);
                for j in 0..5 {
                    let q = (o + Vec3::Y * 0.06).lerp(bout, 0.4 + 0.15 * j as f32);
                    f.feuille(v(mixe(if mur { 0x8A8A48 } else { 0x44722E }, 0x7A9A50, g(k + j))), q, a + (j as f32 - 2.0) * 0.8, 0.3, 0.10 * t, 0.05 * t, 0.8, 0.5);
                }
            }
            if mur {
                for k in 0..3 {
                    f.galet(fiche.couleur, o + Vec3::new(0.15 * (k as f32 * 2.1).cos(), 0.05, 0.15 * (k as f32 * 2.1).sin()), Vec3::new(0.045, 0.032, 0.036), 0.2);
                }
            }
        }
        Plante::Poireau => {
            for p in 0..4 {
                let q = o + Vec3::new((p % 2) as f32 - 0.5, 0.0, (p / 2) as f32 - 0.5) * 0.15;
                f.cone(mixe(0xE4E8D2, 0x9A8052, sec), q, 0.018, 0.016, 0.13 * t);
                for k in 0..7 {
                    f.feuille(v(mixe(0x4A7460, 0x7A9E80, g(k + p))), q + Vec3::Y * (0.10 + 0.012 * k as f32) * t, g(p) * 3.0 + k as f32 * PI, 1.35 - 0.05 * k as f32, 0.36 * t, 0.034 * t, 1.1, 0.3);
                }
            }
        }
    }
    if stade == Stade::Fleur {
        let petale = [0xE6CE4A, 0xE8E2EA, 0xECE6F0, 0xDDB0C8, 0xD8C47C, 0xE6961C, 0xD8CCE6, 0xC4AED6][pied.plante as usize];
        for k in 0..4 {
            let a = k as f32 * or + g(3);
            let q = o + Vec3::new(a.cos() * 0.05, cime + 0.02 + 0.03 * g(k), a.sin() * 0.05);
            f.cone(0x7A9448, q - Vec3::Y * 0.08, 0.004, 0.004, 0.08);
            let grand = if pied.plante == Plante::Courge { 0.075 } else { 0.03 };
            for s in 0..5 {
                f.feuille(petale, q, s as f32 * TAU / 5.0, 0.5, grand, grand * 0.6, 0.3, 0.6);
            }
            f.galet(0xC9921E, q, Vec3::splat(grand * 0.22), 0.0);
        }
    }
    if stade == Stade::Semence {
        f.cone(0x8A6B3C, o, 0.008, 0.006, cime + 0.22);
        for k in 0..9 {
            f.galet(0xB59A62, o + Vec3::new((k as f32 * or).cos() * 0.025, cime + 0.12 + 0.014 * k as f32, (k as f32 * or).sin() * 0.025), Vec3::new(0.014, 0.018, 0.014), 0.1);
        }
    }
    f.cotes = 12;
}
