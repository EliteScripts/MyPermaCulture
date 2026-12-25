//! Interface. Le cercle sert à agir et à se repérer, le carré à cultiver. Le détail est dans les infobulles.

use crate::{Ecran, Marche, Outil, PINCEAUX, Vue, icones::*, scene::*, simulation::*, terrain::*};
use bevy::{picking::hover::Hovered, prelude::*};

const FOND: Color = Color::srgba(0.075, 0.105, 0.085, 0.92);
/// Liseré clair des panneaux : il les détache d'un décor chargé.
const LISERE: Color = Color::srgba(0.95, 0.92, 0.84, 0.13);
const CASE: u32 = 0x26332A;
const SURVOL: u32 = 0x4A5E4F;
const PAPIER: u32 = 0xF3EBD6;
const DOUX: u32 = 0xA9B5A3;
const ETEINT: u32 = 0x66736A;
const OCRE: u32 = 0xF2B33D;
const ENCRE: u32 = 0x1A221B;
const ALERTE: u32 = 0xF07A5A;
const VERT: u32 = 0x86D05A;
const EAU: u32 = 0x5FB4DC;
const VIOLET: u32 = 0xB497E0;

#[derive(Resource)]
pub struct Police(Handle<Font>);

impl FromWorld for Police {
    fn from_world(world: &mut World) -> Self {
        let octets = include_bytes!("../assets/polices/BarlowCondensed-SemiBold.ttf").to_vec();
        Self(world.resource_mut::<Assets<Font>>().add(Font::from_bytes(octets)))
    }
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Action {
    // Menu
    Reprendre,
    Nouveau,
    Aide,
    Qualite,
    Quitter,
    Menu,
    /// Ferme ce qui est ouvert, sinon va au menu.
    Echap,
    // Éditeur
    /// Revenir à l'éditeur tant que l'abri n'est pas posé.
    Editer,
    Biome(Biome),
    Hasard,
    Vider,
    Annuler,
    Taille(usize),
    Commencer,
    // Partie
    Outil(Outil),
    Tourner,
    /// Rien : efface les projets.
    Pinceau(Option<Projet>),
    Case(usize),
    Remplir,
    Etape(usize),
    Introduire(Espece),
    /// Case du calendrier : explication seulement.
    Jour(u32),
    /// Chiffre du tableau de bord : explication seulement.
    Mesure(Mesure),
    CommeHier,
    Partir,
    /// Finir la tournée et la nuit tout de suite.
    Passer,
    Pause,
    Nuits,
    Cloturer,
    Pailler,
    Aerer,
    Demonter,
    Carnet,
    /// Colorer le terrain par zone.
    Zones,
    /// Nuage du jour : explication seulement.
    Ciel,
    /// Deviner le temps de demain.
    Pari(Meteo),
    /// Leçon lue.
    Compris,
    /// Année suivante.
    Suivante,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mesure {
    Score,
    Paille,
    Autonomie,
    Cave,
    Compost,
    Effort,
    Vie,
    Faune,
}

/// Racine reconstruite à chaque changement.
#[derive(Component)]
pub struct Racine;
/// Bloque les clics vers le terrain.
#[derive(Component)]
pub struct Panneau;
/// Texte accroché à un point du monde.
#[derive(Component)]
pub struct Repere(Vec3);
#[derive(Component)]
pub struct Bulle;
#[derive(Component)]
pub struct Repos(Color);

struct Style<'a>(&'a Police, &'a Icones);

impl Style<'_> {
    fn t(&self, s: impl Into<String>, taille: f32, hex: u32) -> (Text, TextFont, TextColor, Pickable) {
        (Text::new(s), TextFont { font: self.0.0.clone().into(), font_size: FontSize::Px(taille), ..default() }, TextColor(rgb(hex)), Pickable::IGNORE)
    }
    fn i(&self, i: impl Into<Icone>, cote: f32, hex: u32) -> (ImageNode, Node, Pickable) {
        (self.1.image(i.into(), rgb(hex)), Node { width: px(cote), height: px(cote), flex_shrink: 0.0, ..default() }, Pickable::IGNORE)
    }
}

type Enfants<'a> = ChildSpawnerCommands<'a>;

fn colonne(ecart: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(ecart), ..default() }
}
fn ligne(ecart: f32) -> Node {
    Node { column_gap: px(ecart), align_items: AlignItems::Center, ..default() }
}
fn a(top: Val, bottom: Val, left: Val, right: Val, n: Node) -> Node {
    Node { position_type: PositionType::Absolute, top, bottom, left, right, ..n }
}
/// Bande qui centre son contenu, sans gêner les clics.
fn centree(top: Val, bottom: Val) -> (Node, Pickable) {
    (Node { width: percent(100), justify_content: JustifyContent::Center, ..a(top, bottom, Val::Auto, Val::Auto, default()) }, Pickable::IGNORE)
}
fn panneau(n: Node) -> impl Bundle {
    let padding = if n.padding == UiRect::DEFAULT { UiRect::all(px(10)) } else { n.padding };
    let border_radius = if n.border_radius == BorderRadius::DEFAULT { BorderRadius::all(px(14)) } else { n.border_radius };
    (Panneau, Hovered::default(), Node { padding, border: UiRect::all(px(1)), border_radius, ..n }, BackgroundColor(FOND), BorderColor::all(LISERE))
}
fn bouton(act: Action, fond: u32, n: Node) -> impl Bundle {
    (act, Hovered::default(), Repos(rgb(fond)), Node { border_radius: BorderRadius::all(px(8)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..n }, BackgroundColor(rgb(fond)))
}
fn rond(act: Action, fond: u32, n: Node) -> impl Bundle {
    (act, Hovered::default(), Repos(rgb(fond)), Node { border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..n }, BackgroundColor(rgb(fond)))
}
/// Bouton rond : l'icône seule. Allumé, il passe en ocre.
fn touche(p: &mut Enfants, s: &Style, act: Action, i: impl Into<Icone>, actif: bool) {
    teinte(p, s, act, i, actif, PAPIER);
}
fn teinte(p: &mut Enfants, s: &Style, act: Action, i: impl Into<Icone>, actif: bool, encre: u32) {
    let (fond, encre) = if actif { (OCRE, ENCRE) } else { (CASE, encre) };
    p.spawn(rond(act, fond, Node { width: px(44), height: px(44), flex_shrink: 0.0, ..default() })).with_child(s.i(i, 26.0, encre));
}
/// Tuile : icône, nom et détail.
fn tuile(p: &mut Enfants, s: &Style, act: Action, i: impl Into<Icone>, textes: (&str, &str), etat: (bool, bool), large: f32) {
    let (actif, possible) = etat;
    let (fond, encre, second) = match (actif, possible) {
        (true, _) => (OCRE, ENCRE, ENCRE),
        (_, true) => (CASE, PAPIER, DOUX),
        _ => (CASE, ETEINT, ETEINT),
    };
    p.spawn(bouton(act, fond, Node { width: px(large), padding: UiRect::axes(px(4), px(7)), align_items: AlignItems::Center, ..colonne(1.0) })).with_children(|p| {
        p.spawn(s.i(i, 30.0, encre));
        p.spawn(s.t(textes.0, 15.0, encre));
        if !textes.1.is_empty() {
            p.spawn(s.t(textes.1, 13.0, second));
        }
    });
}
/// Bouton d'action principal, icône et mot.
fn principal(p: &mut Enfants, s: &Style, act: Action, i: Icone, nom: &str, vif: bool) {
    let (fond, encre) = if vif { (OCRE, ENCRE) } else { (CASE, PAPIER) };
    p.spawn(rond(act, fond, Node { height: px(44), padding: UiRect::axes(px(18), px(0)), ..ligne(9.0) })).with_children(|p| {
        p.spawn(s.i(i, 24.0, encre));
        p.spawn(s.t(nom, 20.0, encre));
    });
}
fn jauge(p: &mut Enfants, s: &Style, i: Icone, part: f32, hex: u32) {
    p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
        p.spawn(s.i(i, 18.0, hex));
        barre(p, part, hex, 7.0);
    });
}
fn barre(p: &mut Enfants, part: f32, hex: u32, h: f32) {
    p.spawn((Node { flex_grow: 1.0, height: px(h), border_radius: BorderRadius::MAX, overflow: Overflow::clip(), ..default() }, BackgroundColor(rgb(CASE)), Pickable::IGNORE))
        .with_child((Node { width: percent(part.clamp(0.0, 1.0) * 100.0), height: percent(100), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(rgb(hex)), Pickable::IGNORE));
}

pub fn construire(mut commands: Commands, jeu: Res<Jeu>, vue: Res<Vue>, marche: Res<Marche>, police: Res<Police>, icones: Res<Icones>, racines: Query<Entity, With<Racine>>, mut avant: Local<bool>) {
    if !jeu.is_changed() && !vue.is_changed() && *avant == marche.en_cours {
        return;
    }
    *avant = marche.en_cours;
    for e in &racines {
        commands.entity(e).despawn();
    }
    let s = Style(&police, &icones);
    if vue.ecran == Ecran::Jeu {
        reperes(&mut commands, &jeu, &vue, &s);
    }
    let plein = a(px(0), px(0), px(0), px(0), Node::default());
    commands.spawn((Racine, plein, Pickable::IGNORE)).with_children(|p| {
        match vue.ecran {
            Ecran::Menu => menu(p, &jeu, &vue, &s),
            Ecran::Editeur => editeur(p, &jeu, &vue, &s),
            Ecran::Jeu if jeu.bilan => bilan(p, &jeu, &s),
            Ecran::Jeu => partie(p, &jeu, &vue, &marche, &s),
        }
        if vue.aide {
            aide(p, &s);
        } else if vue.carnet {
            carnet(p, &jeu, &s);
        }
    });
}

// --- Menu et éditeur --------------------------------------------------------

/// Le grand disque du menu : son diamètre, et ce qui en dépasse à gauche.
const DISQUE: (f32, f32) = (1080.0, 450.0);

fn menu(p: &mut Enfants, jeu: &Jeu, vue: &Vue, s: &Style) {
    let auto = Val::Auto;
    // Les cercles du jeu, à l'échelle de l'écran : la maison au centre, le sauvage au bord.
    for k in 0..5 {
        let d = DISQUE.0 + 26.0 * (4 - k) as f32 * 2.0;
        let n = Node { width: px(d), height: px(d), margin: UiRect::top(px(-d / 2.0)), border: UiRect::all(px(5)), border_radius: BorderRadius::MAX, ..a(percent(50), auto, px(-DISQUE.1 - (d - DISQUE.0) / 2.0), auto, default()) };
        let fond = if k == 4 { Color::srgba(0.06, 0.09, 0.07, 0.94) } else { Color::NONE };
        p.spawn((n, BackgroundColor(fond), BorderColor::all(rgb(TEINTES[4 - k])), Pickable::IGNORE));
    }
    let n = Node { width: px(486), padding: UiRect::left(px(64)), justify_content: JustifyContent::Center, ..a(px(0), px(0), px(0), auto, colonne(6.0)) };
    p.spawn((n, Pickable::IGNORE)).with_children(|p| {
        p.spawn((s.t("Cercles\n& Carrés", 84.0, PAPIER), bevy::text::LineHeight::RelativeToFont(0.92)));
        p.spawn((s.t("Un carré de terre épuisé, une année, tes deux bottes. Fais-y revenir la vie.", 21.0, DOUX), Node { max_width: px(380), margin: UiRect::vertical(px(12)), ..default() }));
        let peut = vue.reprise || vue.vivante;
        if peut {
            let nom = if vue.vivante && jeu.abri.is_some() { format!("Continuer, {} an {}", jeu.saison().nom().to_lowercase(), jeu.jour / ANNEE + 1) } else { "Continuer".into() };
            entree(p, s, Action::Reprendre, Icone::Jouer, &nom, true);
        }
        entree(p, s, Action::Nouveau, Icone::Terrain, "Nouveau terrain", !peut);
        entree(p, s, Action::Aide, Icone::Aide, "Commandes", false);
        entree(p, s, Action::Qualite, Icone::Qualite, if vue.rapide { "Image : rapide" } else { "Image : belle" }, false);
        entree(p, s, Action::Quitter, Icone::Quitter, "Quitter", false);
        if let Some(m) = vue.message {
            p.spawn((s.t(m, 17.0, ALERTE), Node { max_width: px(380), ..default() }));
        }
    });
}

/// Une ligne du menu : seule la première action est pleine, les autres attendent la souris.
fn entree(p: &mut Enfants, s: &Style, act: Action, i: Icone, nom: &str, vif: bool) {
    let (fond, encre) = if vif { (rgb(OCRE), ENCRE) } else { (Color::NONE, PAPIER) };
    let n = Node { height: px(if vif { 56 } else { 46 }), padding: UiRect::axes(px(20), px(0)), align_self: AlignSelf::Start, border_radius: BorderRadius::MAX, ..ligne(14.0) };
    p.spawn((act, Hovered::default(), Repos(fond), n, BackgroundColor(fond))).with_children(|p| {
        p.spawn(s.i(i, 26.0, encre));
        p.spawn(s.t(nom, if vif { 26.0 } else { 23.0 }, encre));
    });
}

fn nom_geste(g: Geste) -> &'static str {
    ["Monter", "Creuser", "Lisser", "Aplanir", "Fossé", "Prairie", "Friche", "Arbre", "Rocher", "Eau", "Sable", "Terre nue"][g as usize]
}

fn grille_gestes(p: &mut Enfants, s: &Style, vue: &Vue, prix: Option<&Jeu>) {
    // Trois colonnes en jeu, où la leçon occupe le bas de l'écran.
    let n = Node { width: px(if prix.is_some() { 270 } else { 178 }), flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..ligne(6.0) };
    p.spawn((n, Pickable::IGNORE)).with_children(|p| {
        for g in Geste::TOUS.into_iter().filter(|g| prix.is_none() || *g != Geste::Nu) {
            let cout = g.prix(Sol::Herbe);
            let detail = if prix.is_some() { format!("{cout:.0} min") } else { String::new() };
            tuile(p, s, Action::Outil(Outil::Terrain(g)), g, (nom_geste(g), &detail), (vue.outil == Outil::Terrain(g), prix.is_none_or(|j| j.reste() >= cout)), 86.0);
        }
    });
}

fn editeur(p: &mut Enfants, jeu: &Jeu, vue: &Vue, s: &Style) {
    let auto = Val::Auto;
    p.spawn(centree(px(14), auto)).with_children(|p| {
        p.spawn(panneau(Node { align_items: AlignItems::Center, ..colonne(8.0) })).with_children(|p| {
            p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                for b in Biome::TOUS {
                    tuile(p, s, Action::Biome(b), b, (b.climat().nom, ""), (jeu.terrain.biome == b, true), 128.0);
                }
            });
            p.spawn(s.t(jeu.terrain.biome.climat().conseil, 17.0, DOUX));
        });
    });
    p.spawn((Node { justify_content: JustifyContent::Center, ..a(px(0), px(0), px(14), auto, colonne(0.0)) }, Pickable::IGNORE)).with_children(|p| {
        p.spawn(panneau(colonne(10.0))).with_children(|p| {
            grille_gestes(p, s, vue, None);
            p.spawn((ligne(6.0), Pickable::IGNORE)).with_children(|p| {
                for (n, r) in PINCEAUX.iter().enumerate() {
                    let actif = vue.taille == n;
                    let d = 8.0 + r * 4.0;
                    p.spawn(bouton(Action::Taille(n), if actif { OCRE } else { CASE }, Node { width: px(55), height: px(38), ..default() }))
                        .with_child((Node { width: px(d), height: px(d), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(rgb(if actif { ENCRE } else { PAPIER })), Pickable::IGNORE));
                }
            });
        });
    });
    p.spawn(centree(auto, px(14))).with_children(|p| {
        p.spawn(panneau(ligne(8.0))).with_children(|p| {
            touche(p, s, Action::Menu, Icone::Menu, false);
            touche(p, s, Action::Annuler, Icone::Annuler, false);
            touche(p, s, Action::Vider, Icone::Nu, false);
            principal(p, s, Action::Hasard, Icone::De, "Au hasard", false);
            principal(p, s, Action::Commencer, Icone::Oui, "Commencer ici", true);
        });
    });
    if let Some(m) = vue.message {
        p.spawn(centree(auto, px(92))).with_children(|p| {
            p.spawn(panneau(default())).with_child(s.t(m, 18.0, ALERTE));
        });
    }
}

// --- Partie -----------------------------------------------------------------

fn partie(p: &mut Enfants, jeu: &Jeu, vue: &Vue, marche: &Marche, s: &Style) {
    let auto = Val::Auto;
    roue(p, jeu, s);
    if jeu.abri.is_none() {
        choix_abri(p, vue, s);
        return;
    }
    // En haut à droite : les mesures, puis ce qui règle la vue.
    p.spawn((Node { align_items: AlignItems::Stretch, ..a(px(BORD), auto, auto, px(BORD), ligne(8.0)) }, Pickable::IGNORE)).with_children(|p| {
        p.spawn(panneau(Node { padding: UiRect::axes(px(8), px(4)), ..ligne(2.0) })).with_children(|p| tableau(p, jeu, s));
        p.spawn(panneau(Node { padding: UiRect::all(px(5)), border_radius: BorderRadius::MAX, ..ligne(4.0) })).with_children(|p| {
            touche(p, s, Action::Zones, Icone::Zones, vue.zones);
            touche(p, s, Action::Carnet, Icone::Carnet, vue.carnet);
            touche(p, s, Action::Pause, if vue.pause { Icone::Jouer } else { Icone::Pause }, vue.pause);
            teinte(p, s, Action::Nuits, Icone::Lune, false, if vue.nuits { PAPIER } else { ETEINT });
            touche(p, s, Action::Menu, Icone::Menu, false);
        });
    });
    // Le journal passe sans cadre, il ne sert qu'un instant.
    p.spawn((Node { max_width: px(420), ..a(px(BORD + 62.0), auto, px(BORD + ROUE + 16.0), auto, colonne(2.0)) }, Pickable::IGNORE)).with_children(|p| {
        if !jeu.mot.is_empty() && !marche.en_cours {
            p.spawn((s.t(&jeu.mot, 17.0, 0xFFE9B0), TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) }));
        }
        for l in jeu.journal.iter().rev().take(3).rev() {
            p.spawn((s.t(l, 15.0, PAPIER), TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) }));
        }
    });
    pari(p, jeu, s);
    // Les outils, sous la roue ; leur volet s'ouvre à côté.
    let (batit, terrain) = (matches!(vue.outil, Outil::Batir(_)), matches!(vue.outil, Outil::Terrain(_)));
    p.spawn((Node { align_items: AlignItems::Start, ..a(px(BORD + ROUE + 12.0), auto, px(BORD), auto, colonne(0.0)) }, Pickable::IGNORE)).with_children(|p| {
        p.spawn((Node { align_items: AlignItems::Start, ..ligne(8.0) }, Pickable::IGNORE)).with_children(|p| {
            p.spawn(panneau(Node { padding: UiRect::all(px(5)), border_radius: BorderRadius::MAX, ..colonne(4.0) })).with_children(|p| {
                touche(p, s, Action::Outil(Outil::Observer), Icone::Jardiner, vue.outil == Outil::Observer);
                touche(p, s, Action::Outil(Outil::Sentier), Icone::Sentier, vue.outil == Outil::Sentier);
                touche(p, s, Action::Outil(Outil::Batir(Genre::Carre)), Icone::Construire, batit);
                touche(p, s, Action::Outil(Outil::Terrain(Geste::Herbe)), Icone::Pelle, terrain);
            });
            if marche.en_cours || !(batit || terrain) {
                if vue.zones {
                    legende(p, s);
                }
                return;
            }
            p.spawn(panneau(colonne(8.0))).with_children(|p| {
                if terrain {
                    grille_gestes(p, s, vue, Some(jeu));
                    return;
                }
                let n = Node { width: px(312), flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..ligne(6.0) };
                p.spawn((n, Pickable::IGNORE)).with_children(|p| {
                    for g in Genre::TOUS {
                        let nom = if g == Genre::Bassin { "Aquaculture" } else { g.plan().nom };
                        tuile(p, s, Action::Outil(Outil::Batir(g)), g, (nom, &format!("{:.0} min, {}", g.plan().prix, conseil_zone(g))), (vue.outil == Outil::Batir(g), true), 100.0);
                    }
                });
                principal(p, s, Action::Tourner, Icone::Tourner, "Tourner", false);
            });
        });
    });
    lecon(p, jeu, vue, s);
    defi(p, jeu, s);
    p.spawn(centree(auto, px(14))).with_children(|p| {
        p.spawn(panneau(Node { padding: UiRect::axes(px(12), px(10)), ..ligne(12.0) })).with_children(|p| {
            if marche.en_cours {
                p.spawn(s.t(if vue.pause { "En pause" } else { "La journée s'écoule" }, 19.0, DOUX));
                principal(p, s, Action::Passer, Icone::Passer, "Au matin", true);
            } else {
                journee(p, jeu, s);
            }
        });
    });
    if let Some(k) = vue.lieu.filter(|k| *k < jeu.lieux.len() && !marche.en_cours) {
        p.spawn(panneau(a(auto, px(14), auto, px(14), Node { width: px(282), padding: UiRect::all(px(12)), ..colonne(8.0) }))).with_children(|p| fiche(p, jeu, vue, k, s));
    }
}

/// Marge des panneaux, et diamètre de la roue de l'année.
const BORD: f32 = 14.0;
const ROUE: f32 = 214.0;
const SAISONS: [u32; 4] = [0x86B84E, 0xE0B23A, 0xC9702F, 0x8FB4C9];
const METEOS: [u32; 6] = [0xE8D27A, 0x4E9BD1, 0xF0803C, 0xDDEBF2, 0xA9B4B8, 0x9A86D6];

/// La roue de l'année : une perle par jour, mars en haut. Passé, présent, et ce qui s'annonce.
fn roue(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    let (jour, auto, centre) = (jeu.jour % ANNEE, Val::Auto, ROUE / 2.0);
    let previsions = jeu.previsions();
    // Place d'un rond de diamètre `d`, à `r` du centre, au jour `j`.
    let rond_a = |j: f32, r: f32, d: f32| {
        let t = j / ANNEE as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let (x, y) = (centre + r * t.cos() - d / 2.0 - 1.0, centre + r * t.sin() - d / 2.0 - 1.0);
        Node { width: px(d), height: px(d), border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..a(px(y), auto, px(x), auto, default()) }
    };
    let cadre = Node { width: px(ROUE), height: px(ROUE), border_radius: BorderRadius::MAX, padding: UiRect::all(px(1)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..a(px(BORD), auto, px(BORD), auto, colonne(0.0)) };
    p.spawn(panneau(cadre)).with_children(|p| {
        for j in 0..ANNEE {
            let absolu = jeu.jour - jour + j;
            let m = (j / JOURS_MOIS) as usize;
            // Le passé garde la couleur de son ciel, l'avenir celle de sa saison.
            let (d, c) = match meteo_du(jeu, absolu) {
                Some(_) if j == jour => (18.0, rgb(OCRE)),
                Some(t) => (9.0, rgb(METEOS[t as usize])),
                None if j < jour => (6.0, rgb(ETEINT)),
                None => (7.0, rgb(SAISONS[m / 3]).with_alpha(0.62)),
            };
            // Le premier jour du mois laisse un léger vide avant lui.
            let ecart = (j % JOURS_MOIS) as f32 * 0.94 + (j / JOURS_MOIS * JOURS_MOIS) as f32;
            p.spawn((Action::Jour(absolu), Hovered::default(), Repos(c), rond_a(ecart, centre - 21.0, d), BackgroundColor(c)));
            for (naissance, c, r) in [(false, OCRE, centre - 9.0), (true, 0xF08FB0, centre - 33.0)] {
                if j > jour && previsions.iter().any(|v| v.0 == absolu && v.2 == naissance) {
                    p.spawn((rond_a(ecart, r, 5.0), BackgroundColor(rgb(c)), Pickable::IGNORE));
                }
            }
        }
        for (m, nom) in MOIS.iter().enumerate() {
            let courant = m as u32 == jour / JOURS_MOIS;
            let milieu = m as f32 * JOURS_MOIS as f32 + 1.4;
            p.spawn((rond_a(milieu, centre - 42.0, 18.0), Pickable::IGNORE)).with_child(s.t(nom.chars().take(1).collect::<String>(), 13.0, if courant { PAPIER } else { ETEINT }));
        }
        p.spawn((Action::Jour(jeu.jour), Hovered::default(), Repos(Color::NONE), Node { padding: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::NONE))).with_child(s.i(jeu.meteo, 36.0, METEOS[jeu.meteo as usize]));
        p.spawn(s.t(format!("{} {}", MOIS[(jour / JOURS_MOIS) as usize], jour % JOURS_MOIS + 1), 27.0, PAPIER));
        p.spawn(s.t(format!("{}, an {}", jeu.saison().nom(), jeu.jour / ANNEE + 1), 15.0, mixe_clair(SAISONS[(jour / JOURS_SAISON) as usize % 4])));
    });
}

/// Le ciel à lire, et le pari sur demain.
fn pari(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    let n = Node { padding: UiRect::new(px(8), px(5), px(4), px(4)), border_radius: BorderRadius::MAX, ..a(px(BORD + ROUE - 42.0), Val::Auto, px(BORD + ROUE - 4.0), Val::Auto, ligne(5.0)) };
    p.spawn(panneau(n)).with_children(|p| {
        p.spawn((Action::Ciel, Hovered::default(), Repos(Color::NONE), Node { border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::NONE))).with_child(s.i(jeu.nuage(), 28.0, PAPIER));
        p.spawn((s.t("Demain ?", 16.0, DOUX), Node { margin: UiRect::right(px(3)), ..default() }));
        for m in PARIS {
            let actif = jeu.pari == Some(m);
            p.spawn(rond(Action::Pari(m), if actif { OCRE } else { CASE }, Node { width: px(32), height: px(32), ..default() })).with_child(s.i(m, 21.0, if actif { ENCRE } else { METEOS[m as usize] }));
        }
    });
}

fn meteo_du(jeu: &Jeu, jour: u32) -> Option<Meteo> {
    match jour as i64 - jeu.jour as i64 {
        0 => Some(jeu.meteo),
        d if d < 0 => jeu.passe.get((jour % ANNEE) as usize).copied(),
        _ => None,
    }
}

/// Quelques mesures : une icône, un nombre et son nom.
fn tableau(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    let jours = (jeu.frais.min(BESOIN) + jeu.cave) / BESOIN;
    let effort = if jeu.besoin > 0.0 { jeu.travail / jeu.jours_comptes() } else { 0.0 };
    let faune = jeu.faune.iter().filter(|a| a.bete.stade() != Age::Oeuf).count();
    let mesures = [
        (Mesure::Score, "score", Icone::Score, format!("{:.0}", jeu.score()), OCRE),
        (Mesure::Autonomie, "repas", Icone::Repas, format!("{:.0} %", jeu.autonomie()), OCRE),
        (Mesure::Cave, "réserves", Icone::Bocal, format!("{jours:.1} j"), if jours < 1.0 { ALERTE } else { PAPIER }),
        (Mesure::Compost, "compost", Icone::Compost, format!("{:.0}", jeu.compost.floor()), if jeu.compost < 1.0 { ALERTE } else { PAPIER }),
        (Mesure::Paille, "paille", Icone::Paille, format!("{:.0}", jeu.paille.floor()), 0xE3C15F),
        (Mesure::Effort, "par jour", Icone::Horloge, format!("{effort:.0} min"), PAPIER),
        (Mesure::Vie, "sol vivant", Icone::Vie, format!("{:.0} %", jeu.terrain.vie_moyenne() * 100.0), VERT),
        (Mesure::Faune, "sauvages", Icone::Lapin, faune.to_string(), PAPIER),
    ];
    for (m, nom, i, v, c) in mesures {
        let n = Node { padding: UiRect::axes(px(8), px(4)), border_radius: BorderRadius::all(px(8)), ..ligne(6.0) };
        p.spawn((Action::Mesure(m), Hovered::default(), Repos(Color::NONE), n, BackgroundColor(Color::NONE))).with_children(|p| {
            p.spawn(s.i(i, 24.0, c));
            p.spawn((colonne(0.0), Pickable::IGNORE)).with_children(|p| {
                p.spawn((s.t(v, 20.0, PAPIER), bevy::text::LineHeight::RelativeToFont(1.0)));
                p.spawn((s.t(nom, 13.0, DOUX), bevy::text::LineHeight::RelativeToFont(1.05)));
            });
        });
    }
}

fn choix_abri(p: &mut Enfants, vue: &Vue, s: &Style) {
    p.spawn(centree(Val::Auto, px(14))).with_children(|p| {
        p.spawn(panneau(Node { align_items: AlignItems::Center, padding: UiRect::all(px(14)), ..colonne(10.0) })).with_children(|p| {
            p.spawn(s.t("Où vas-tu vivre ?", 26.0, OCRE));
            p.spawn(s.t("Les cercles montrent tes futures zones : plus une case est loin en temps de marche, moins tu iras.", 16.0, PAPIER));
            p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                for ab in Abri::TOUS {
                    let plan = ab.plan();
                    tuile(p, s, Action::Outil(Outil::Abri(ab)), ab, (plan.nom, &format!("{:.0} min", plan.prix)), (vue.outil == Outil::Abri(ab), true), 108.0);
                }
                p.spawn((Node { width: px(1), height: px(54), ..default() }, BackgroundColor(rgb(SURVOL)), Pickable::IGNORE));
                touche(p, s, Action::Tourner, Icone::Tourner, false);
                touche(p, s, Action::Editer, Icone::Terrain, false);
                touche(p, s, Action::Menu, Icone::Menu, false);
            });
        });
    });
}

/// La leçon en cours, ou le principe qu'on vient de découvrir.
fn lecon(p: &mut Enfants, jeu: &Jeu, vue: &Vue, s: &Style) {
    let cadre = || a(Val::Auto, px(14), px(14), Val::Auto, Node { width: px(276), padding: UiRect::all(px(12)), ..colonne(6.0) });
    if let Some(l) = vue.acquise.and_then(|n| LECONS.get(n)) {
        p.spawn((panneau(cadre()), Outline::new(px(2), px(0), rgb(OCRE)))).with_children(|p| {
            p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                p.spawn(s.i(Icone::Oui, 22.0, VERT));
                p.spawn(s.t(l.titre, 21.0, OCRE));
            });
            // Hauteur réservée : la mesure du texte perd parfois sa dernière ligne.
            let lignes = l.principe.chars().count().div_ceil(34) as f32;
            p.spawn((s.t(l.principe, 17.0, PAPIER), Node { width: px(252), min_height: px(lignes * 20.4), flex_shrink: 0.0, ..default() }));
            principal(p, s, Action::Compris, Icone::Oui, "Compris", true);
        });
    } else if let Some(l) = LECONS.get(jeu.lecon) {
        let (fait, cible) = (l.mesure)(jeu);
        p.spawn(panneau(cadre())).with_children(|p| {
            p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                p.spawn(s.i(Icone::Carnet, 20.0, OCRE));
                p.spawn(s.t(l.titre, 20.0, OCRE));
            });
            p.spawn((s.t(l.but, 16.0, PAPIER), Node { width: px(252), flex_shrink: 0.0, ..default() }));
            p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                barre(p, fait / cible, VERT, 7.0);
                p.spawn(s.t(format!("{:.0} / {cible:.0}", fait.min(cible).floor()), 15.0, DOUX));
            });
        });
    }
}

/// Le défi de la saison, sous le tableau de bord.
fn defi(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    let Some((d, fait, gagne)) = jeu.avancement() else { return };
    p.spawn(panneau(a(px(BORD + 64.0), Val::Auto, Val::Auto, px(BORD), Node { width: px(282), padding: UiRect::all(px(10)), ..colonne(4.0) }))).with_children(|p| {
        p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
            p.spawn(s.i(if gagne { Icone::Oui } else { Icone::Score }, 18.0, if gagne { VERT } else { OCRE }));
            p.spawn(s.t(d.titre, 18.0, if gagne { VERT } else { OCRE }));
        });
        p.spawn((s.t(if gagne { d.bravo } else { d.but }, 15.0, PAPIER), Node { width: px(262), flex_shrink: 0.0, ..default() }));
        if !gagne {
            p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                barre(p, fait / d.cible, OCRE, 6.0);
                p.spawn(s.t(format!("{:.0} / {:.0}", fait.min(d.cible).floor(), d.cible), 14.0, DOUX));
            });
        }
    });
}

/// Ce que veut dire chaque couleur du terrain.
fn legende(p: &mut Enfants, s: &Style) {
    p.spawn(panneau(Node { width: px(330), ..colonne(7.0) })).with_children(|p| {
        p.spawn(s.t("Les zones : plus tu y vas, plus c'est près", 19.0, OCRE));
        for (z, (nom, quand, quoi)) in ZONES.iter().enumerate() {
            p.spawn((ligne(9.0), Pickable::IGNORE)).with_children(|p| {
                let n = Node { width: px(30), height: px(30), flex_shrink: 0.0, border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
                p.spawn((n, BackgroundColor(rgb(TEINTES[z])), Pickable::IGNORE)).with_child(s.t((z + 1).to_string(), 18.0, if z > 2 { PAPIER } else { ENCRE }));
                p.spawn((colonne(0.0), Pickable::IGNORE)).with_children(|p| {
                    p.spawn(s.t(format!("{nom}, {quand}"), 16.0, PAPIER));
                    p.spawn(s.t(*quoi, 14.0, DOUX));
                });
            });
        }
        p.spawn((s.t("Les cercles suivent tes minutes de marche : un sentier les étire, une friche ou une côte les resserre.", 14.0, DOUX), Node { width: px(308), flex_shrink: 0.0, ..default() }));
    });
}

fn conseil_zone(g: Genre) -> String {
    match g.zones() {
        (a, b) if a == b => format!("z{a}"),
        (a, b) => format!("z{a} à {b}"),
    }
}
/// Avis sur l'emplacement, sans pénalité : le temps de marche s'en charge.
fn avis_zone(g: Genre, z: usize) -> String {
    let (a, b) = g.zones();
    let ideal = if a == b { format!("zone {a}") } else { format!("zones {a} à {b}") };
    match z {
        z if z < a => format!("Place précieuse : il se contente des {ideal}"),
        z if z > b => format!("Un peu loin : idéal en {ideal}"),
        _ => format!("Bien placé : idéal en {ideal}"),
    }
}

/// La ressource rare : une journée de minutes, découpée à l'échelle, et la tournée.
fn journee(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    let (marche, duree, reste) = (jeu.marche(), jeu.duree(), jeu.reste());
    p.spawn((Node { width: px(400), ..colonne(7.0) }, Pickable::IGNORE)).with_children(|p| {
        p.spawn((ligne(10.0), Pickable::IGNORE)).with_children(|p| {
            p.spawn(s.t(if reste >= 0.0 { format!("{reste:.0} min") } else { format!("{:.0} min de trop", -reste) }, 24.0, if reste >= 0.0 { PAPIER } else { ALERTE }));
            for (i, v, c) in [(Icone::Construire, jeu.chantier, VIOLET), (Icone::Botte, marche, EAU), (Icone::Jardiner, duree - marche, VERT)] {
                if v > 0.0 {
                    p.spawn((ligne(4.0), Pickable::IGNORE)).with_children(|p| {
                        p.spawn(s.i(i, 16.0, c));
                        p.spawn(s.t(format!("{v:.0}"), 16.0, c));
                    });
                }
            }
        });
        let total = (jeu.chantier + duree).max(jeu.journee());
        p.spawn((Node { height: px(10), border_radius: BorderRadius::MAX, overflow: Overflow::clip(), ..default() }, BackgroundColor(rgb(CASE)), Pickable::IGNORE)).with_children(|p| {
            for (v, c) in [(jeu.chantier, VIOLET), (marche, EAU), (duree - marche, VERT)] {
                p.spawn((Node { width: percent(v / total * 100.0), height: percent(100), ..default() }, BackgroundColor(rgb(c)), Pickable::IGNORE));
            }
        });
        if jeu.tournee.is_empty() {
            p.spawn(s.t("Clic droit sur un ouvrage pour l'ajouter à ta tournée.", 15.0, DOUX));
            return;
        }
        p.spawn((Node { flex_wrap: FlexWrap::Wrap, row_gap: px(5), ..ligne(5.0) }, Pickable::IGNORE)).with_children(|p| {
            for k in &jeu.tournee {
                let i: Icone = if jeu.lieux[*k].fini() { jeu.lieux[*k].genre.into() } else { Icone::Construire };
                p.spawn(bouton(Action::Etape(*k), CASE, Node { padding: UiRect::axes(px(7), px(3)), ..ligne(4.0) })).with_children(|p| {
                    p.spawn(s.i(i, 17.0, PAPIER));
                    p.spawn(s.t(format!("{:.0}", jeu.travaux(*k).minutes()), 15.0, DOUX));
                });
            }
        });
    });
    if !jeu.hier.is_empty() && jeu.tournee.is_empty() {
        touche(p, s, Action::CommeHier, Icone::Hier, false);
    }
    let (i, nom) = if jeu.tournee.is_empty() { (Icone::Lune, "Se reposer") } else { (Icone::Botte, "Partir") };
    principal(p, s, Action::Partir, i, nom, reste >= 0.0);
}

fn court(jeu: &Jeu, k: usize) -> String {
    let nom = match jeu.lieux[k].genre {
        Genre::Carre => "Surélevé",
        Genre::Planche => "Au sol",
        Genre::Ronde => "Butte",
        Genre::Bassin => "Bassin",
        g => g.plan().nom,
    };
    format!("{nom} {}", k + 1)
}

// --- Fiche d'un ouvrage -----------------------------------------------------

fn fiche(p: &mut Enfants, jeu: &Jeu, vue: &Vue, k: usize, s: &Style) {
    let b = &jeu.lieux[k];
    let minutes = jeu.maison.minutes(b.acces).unwrap_or(0.0);
    let z = zone(minutes);
    p.spawn((ligne(9.0), Pickable::IGNORE)).with_children(|p| {
        p.spawn(s.i(b.genre, 28.0, OCRE));
        p.spawn(s.t(court(jeu, k), 24.0, PAPIER));
        p.spawn(Node { flex_grow: 1.0, ..default() });
        p.spawn((Node { padding: UiRect::axes(px(8), px(1)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(rgb(TEINTES[z - 1])), Pickable::IGNORE)).with_child(s.t(format!("Zone {z}"), 15.0, if z > 3 { PAPIER } else { ENCRE }));
    });
    if !b.fini() {
        let prix = b.genre.plan().prix;
        p.spawn(s.t(format!("Chantier : encore {:.0} min sur {prix:.0}", b.reste), 16.0, PAPIER));
        jauge(p, s, Icone::Construire, 1.0 - b.reste / prix, VIOLET);
    } else {
        p.spawn(s.t(b.indices().join(". "), 16.0, PAPIER));
        if b.genre.culture() {
            p.spawn(s.t(terre(b.richesse), 14.0, DOUX));
        } else {
            elevage(p, jeu, k, s);
        }
    }
    p.spawn(s.t(avis_zone(b.genre, z), 14.0, DOUX));
    if b.genre.culture() {
        culture(p, jeu, vue, k, s);
    }
    if b.fini() && b.genre.culture() {
        if b.paillis > 0.0 {
            jauge(p, s, Icone::Paille, b.paillis, 0xE3C15F);
        }
        p.spawn((ligne(6.0), Pickable::IGNORE)).with_children(|p| {
            if b.paillis <= 0.5 {
                petit(p, s, Action::Pailler, Icone::Paille, "Pailler", jeu.paille >= 1.0 && jeu.reste() >= PRIX_PAILLAGE);
            }
            if b.genre == Genre::Serre {
                petit(p, s, Action::Aerer, Icone::Aerer, if b.ouvert { "Fermer" } else { "Ouvrir" }, true);
            }
        });
    }
    p.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..ligne(6.0) }, Pickable::IGNORE)).with_children(|p| {
        let dedans = jeu.tournee.contains(&k);
        principal(p, s, Action::Etape(k), if dedans { Icone::Arracher } else { Icone::Botte }, if dedans { "Retirer" } else { "Visiter" }, !dedans);
        p.spawn((ligne(6.0), Pickable::IGNORE)).with_children(|p| {
            if (b.genre.culture() && b.genre != Genre::Serre || b.genre == Genre::Poulailler) && b.fini() && !b.cloture {
                teinte(p, s, Action::Cloturer, Icone::Cloture, false, if jeu.reste() >= PRIX_CLOTURE { PAPIER } else { ETEINT });
            }
            if vue.confirmer {
                p.spawn(bouton(Action::Demonter, 0xC4452E, Node { height: px(44), padding: UiRect::axes(px(10), px(0)), ..ligne(5.0) })).with_children(|p| {
                    p.spawn(s.i(Icone::Demonter, 22.0, PAPIER));
                    p.spawn(s.t("Démonter ?", 17.0, PAPIER));
                });
            } else {
                touche(p, s, Action::Demonter, Icone::Demonter, false);
            }
        });
    });
}

fn petit(p: &mut Enfants, s: &Style, act: Action, i: Icone, nom: &str, possible: bool) {
    let encre = if possible { PAPIER } else { ETEINT };
    p.spawn(bouton(act, CASE, Node { height: px(34), padding: UiRect::axes(px(10), px(0)), ..ligne(6.0) })).with_children(|p| {
        p.spawn(s.i(i, 20.0, encre));
        p.spawn(s.t(nom, 16.0, encre));
    });
}

/// Qui vit là, et à quel âge.
fn elevage(p: &mut Enfants, jeu: &Jeu, k: usize, s: &Style) {
    let b = &jeu.lieux[k];
    if b.genre == Genre::Grange {
        jauge(p, s, Icone::Eau, b.eau / 100.0, EAU);
        jauge(p, s, Icone::Paille, jeu.paille / jeu.paille_max(), 0xE3C15F);
        return;
    }
    if b.genre.eau() {
        jauge(p, s, Icone::Eau, b.eau / 100.0, EAU);
    }
    jauge(p, s, Icone::Graine, b.nourriture / 100.0, if b.nourriture < 30.0 { ALERTE } else { VERT });
    for e in Espece::TOUTES {
        let place = e.place(b.genre);
        if place == 0 {
            continue;
        }
        let m = e.moeurs();
        p.spawn((ligne(6.0), Pickable::IGNORE)).with_children(|p| {
            p.spawn(s.i(e, 24.0, OCRE));
            p.spawn(s.t(format!("{} / {place}", b.compte(e)), 18.0, PAPIER));
            p.spawn(Node { flex_grow: 1.0, ..default() });
            for (g, nom, c) in [(Age::Oeuf, "œufs", 0xF6EEDC), (Age::Jeune, m.petit[1], 0xF08FB0), (Age::Adulte, "adultes", VERT), (Age::Vieux, "âgés", DOUX)] {
                let n = b.animaux.iter().filter(|x| x.espece == e && x.stade() == g).count();
                if n > 0 {
                    p.spawn(s.t(format!("{n} {nom}"), 14.0, c));
                }
            }
        });
        if matches!(e, Espece::Canard | Espece::Poisson) && b.compte(e) < 2 || e == Espece::Poule && b.compte(e) == 0 {
            p.spawn(bouton(Action::Introduire(e), CASE, Node { padding: UiRect::axes(px(8), px(6)), ..ligne(7.0) })).with_children(|p| {
                let encre = if jeu.cave >= e.troc() { PAPIER } else { ETEINT };
                p.spawn(s.t(format!("Accueillir des {}", m.noms[1]), 16.0, encre));
                p.spawn(s.i(Icone::Bocal, 16.0, encre));
                p.spawn(s.t(format!("{:.0}", e.troc()), 16.0, encre));
            });
        }
    }
}

fn culture(p: &mut Enfants, jeu: &Jeu, vue: &Vue, k: usize, s: &Style) {
    let b = &jeu.lieux[k];
    let (cols, ligs) = b.grille();
    let cote = ((258.0 - 4.0 * (cols - 1) as f32) / cols as f32).min(if ligs > 4 { 40.0 } else { 58.0 });
    p.spawn((Node { align_items: AlignItems::Center, ..colonne(4.0) }, Pickable::IGNORE)).with_children(|p| {
        for l in 0..ligs {
            p.spawn((ligne(4.0), Pickable::IGNORE)).with_children(|p| {
                for i in l * cols..(l + 1) * cols {
                    if b.utile(i) {
                        case(p, b, i, cote, s);
                    } else {
                        p.spawn((Node { width: px(cote), height: px(cote.min(46.0)), ..default() }, Pickable::IGNORE));
                    }
                }
            });
        }
    });
    p.spawn((Node { flex_wrap: FlexWrap::Wrap, row_gap: px(5), ..ligne(5.0) }, Pickable::IGNORE)).with_children(|p| {
        for q in Plante::TOUTES {
            let (f, libres) = (q.fiche(), jeu.semences_libres(q));
            let actif = vue.pinceau == Some(Projet::Semer(q));
            let ok = libres > 0 && jeu.semable_ici(k, q);
            let (fond, encre, texte) = if actif { (OCRE, ENCRE, ENCRE) } else if ok { (CASE, f.couleur, PAPIER) } else { (CASE, 0x4A554C, ETEINT) };
            p.spawn(bouton(Action::Pinceau(Some(Projet::Semer(q))), fond, Node { width: px(60), height: px(40), ..ligne(4.0) })).with_children(|p| {
                p.spawn(s.i(q, 25.0, encre));
                p.spawn(s.t(libres.to_string(), 15.0, texte));
            });
        }
        for (act, i, c) in [(Action::Pinceau(Some(Projet::Grainer)), Icone::Graine, VIOLET), (Action::Pinceau(Some(Projet::Arracher)), Icone::Arracher, ALERTE), (Action::Pinceau(None), Icone::Gomme, PAPIER), (Action::Remplir, Icone::Remplir, PAPIER)] {
            let actif = act == Action::Pinceau(vue.pinceau);
            p.spawn(bouton(act, if actif { OCRE } else { CASE }, Node { width: px(60), height: px(40), ..default() })).with_child(s.i(i, 24.0, if actif { ENCRE } else { c }));
        }
    });
}

fn case(p: &mut Enfants, b: &Lieu, i: usize, cote: f32, s: &Style) {
    let c = &b.cases[i];
    let bord = match b.voisinage(i) {
        e if e > 0 => rgb(VERT),
        e if e < 0 => rgb(ALERTE),
        _ => Color::NONE,
    };
    let mur = c.pied.is_some_and(|q| q.mur() && !c.porte);
    let fond = if mur { 0x6B5320 } else if c.pied.is_some() { 0x34452E } else { 0x45362A };
    let n = Node { width: px(cote), height: px(cote.min(46.0)), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(6)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
    p.spawn((Action::Case(i), Hovered::default(), Repos(rgb(fond)), n, BackgroundColor(rgb(fond)), BorderColor::all(bord))).with_children(|p| {
        let marque = match c.projet {
            Some(Projet::Arracher) => Some((Icone::Arracher, ALERTE)),
            Some(Projet::Semer(_)) => Some((Icone::Graine, PAPIER)),
            _ if c.porte => Some((Icone::Graine, VIOLET)),
            _ if mur => Some((Icone::Oui, OCRE)),
            _ => None,
        };
        if let Some(q) = b.plante(i).or(c.pied.map(|q| q.plante)) {
            // Un semis prévu reste pâle ; une plante prend sa taille en poussant.
            let part = if c.projet.is_some() { 0.7 } else { c.pied.map_or(0.7, |q| 0.55 + 0.45 * q.progres()) };
            let (mut image, node, z) = s.i(q, (cote.min(46.0) - 12.0) * part, q.fiche().couleur);
            if matches!(c.projet, Some(Projet::Semer(_))) {
                image.color.set_alpha(0.55);
            }
            p.spawn((image, node, z));
        }
        if let Some((i, c)) = marque {
            let (image, node, z) = s.i(i, 14.0, c);
            p.spawn((image, a(px(0), Val::Auto, Val::Auto, px(0), node), z));
        }
        if let Some(q) = c.pied {
            let n = Node { height: px(3), ..a(Val::Auto, px(1), px(3), px(3), default()) };
            p.spawn((n, BackgroundColor(rgb(ENCRE)), Pickable::IGNORE)).with_child((Node { width: percent(q.progres() * 100.0), height: percent(100), ..default() }, BackgroundColor(rgb(if mur { OCRE } else { VERT })), Pickable::IGNORE));
        }
    });
}

// --- Volets plein écran -----------------------------------------------------

/// Voile sombre avec un panneau au centre.
fn volet(p: &mut Enfants, n: Node, f: impl FnOnce(&mut Enfants)) {
    let plein = Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..a(px(0), px(0), px(0), px(0), default()) };
    p.spawn((Panneau, Hovered::default(), plein, BackgroundColor(Color::srgba(0.02, 0.04, 0.03, 0.62)))).with_children(|p| {
        p.spawn(panneau(Node { padding: UiRect::all(px(24)), ..n })).with_children(f);
    });
}

fn carnet(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    volet(p, Node { width: px(1300), ..colonne(12.0) }, |p| {
        p.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..ligne(10.0) }, Pickable::IGNORE)).with_children(|p| {
            p.spawn(s.t(format!("Carnet, {} leçons sur {}", jeu.lecon, LECONS.len()), 30.0, OCRE));
            touche(p, s, Action::Carnet, Icone::Arracher, false);
        });
        p.spawn((Node { flex_wrap: FlexWrap::Wrap, row_gap: px(10), column_gap: px(12), ..default() }, Pickable::IGNORE)).with_children(|p| {
            for (n, l) in LECONS.iter().enumerate() {
                let boite = Node { width: px(408), padding: UiRect::axes(px(12), px(8)), border_radius: BorderRadius::all(px(8)), ..colonne(2.0) };
                p.spawn((boite, BackgroundColor(rgb(CASE)), Pickable::IGNORE)).with_children(|p| {
                    let (i, titre, texte, encre) = match n {
                        n if n < jeu.lecon => (Icone::Oui, VERT, l.principe, PAPIER),
                        n if n == jeu.lecon => (Icone::Jouer, OCRE, l.but, PAPIER),
                        _ => (Icone::Carnet, ETEINT, l.but, ETEINT),
                    };
                    p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
                        p.spawn(s.i(i, 16.0, titre));
                        p.spawn(s.t(l.titre, 19.0, titre));
                    });
                    p.spawn(s.t(texte, 15.0, encre));
                });
            }
        });
    });
}

fn aide(p: &mut Enfants, s: &Style) {
    const TOUCHES: [(&str, &str); 13] = [
        ("Clic gauche", "ouvrir, poser, semer"),
        ("Clic droit", "ajouter à la tournée ; dans l'éditeur, faire l'inverse"),
        ("Z Q S D, flèches", "se déplacer"),
        ("A et E", "tourner la vue"),
        ("Molette", "zoomer"),
        ("1 2 3 4", "jardiner, sentier, construire, terrain"),
        ("T", "tourner le bâtiment"),
        ("Espace", "partir en tournée, puis passer au matin"),
        ("V", "voir les zones et leur légende"),
        ("P", "pause"),
        ("J", "montrer ou sauter les nuits"),
        ("R et C", "refaire la tournée d'hier, ouvrir le carnet"),
        ("Échap", "fermer, puis menu"),
    ];
    volet(p, Node { width: px(620), ..colonne(9.0) }, |p| {
        p.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..ligne(10.0) }, Pickable::IGNORE)).with_children(|p| {
            p.spawn(s.t("Commandes", 30.0, OCRE));
            touche(p, s, Action::Aide, Icone::Arracher, false);
        });
        for (t, quoi) in TOUCHES {
            p.spawn((ligne(12.0), Pickable::IGNORE)).with_children(|p| {
                p.spawn((Node { width: px(160), ..default() }, Pickable::IGNORE)).with_child(s.t(t, 19.0, PAPIER));
                p.spawn(s.t(quoi, 18.0, DOUX));
            });
        }
    });
}

fn bilan(p: &mut Enfants, jeu: &Jeu, s: &Style) {
    volet(p, Node { width: px(520), ..colonne(11.0) }, |p| {
        p.spawn(s.t(format!("Année {} au jardin", jeu.jour / ANNEE), 34.0, OCRE));
        let (score, axes) = (jeu.score(), jeu.axes());
        p.spawn(s.t(format!("{score:.0} / 100 : {}", rang(score)), 26.0, PAPIER));
        let faible = axes.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |a| a.0);
        for (n, ((nom, _), v)) in AXES.iter().zip(axes).enumerate() {
            p.spawn((ligne(10.0), Pickable::IGNORE)).with_children(|p| {
                p.spawn((Node { width: px(90), ..default() }, Pickable::IGNORE)).with_child(s.t(*nom, 17.0, PAPIER));
                barre(p, v / 20.0, if n == faible { ALERTE } else { VERT }, 9.0);
                p.spawn(s.t(format!("{v:.0} / 20"), 16.0, DOUX));
            });
        }
        p.spawn((s.t(format!("Ton point faible compte pour moitié. À soigner : {}. {}", AXES[faible].0.to_lowercase(), AXES[faible].1), 15.0, DOUX), Node { width: px(470), flex_shrink: 0.0, ..default() }));
        p.spawn(s.t(format!("Défis réussis : {}. Record : {:.0}.", jeu.annee.defis, jeu.record), 16.0, OCRE));
        let lignes = [
            (Icone::Repas, OCRE, format!("{:.0} % des repas viennent du jardin", jeu.autonomie())),
            (Icone::Horloge, EAU, format!("{:.0} minutes de travail par jour", jeu.travail / jeu.jours_comptes())),
            (Icone::Vie, VERT, format!("{:.0} % de vie dans la terre", jeu.terrain.vie_moyenne() * 100.0)),
            (Icone::Oiseau, PAPIER, format!("{} animaux sauvages installés", jeu.faune.len())),
        ];
        for (i, c, t) in lignes {
            p.spawn((ligne(12.0), Pickable::IGNORE)).with_children(|p| {
                p.spawn(s.i(i, 28.0, c));
                p.spawn(s.t(t, 21.0, PAPIER));
            });
        }
        p.spawn(s.t("Nourrir plus en marchant moins : c'est tout l'art des cercles.", 17.0, DOUX));
        p.spawn((ligne(8.0), Pickable::IGNORE)).with_children(|p| {
            principal(p, s, Action::Suivante, Icone::Jouer, "Année suivante", true);
            principal(p, s, Action::Menu, Icone::Menu, "Menu", false);
        });
    });
}

// --- Repères dans le monde --------------------------------------------------

fn reperes(commands: &mut Commands, jeu: &Jeu, vue: &Vue, s: &Style) {
    let libre = Node { position_type: PositionType::Absolute, ..default() };
    let ombre = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.75) };
    let Some((ab, coin, rot)) = jeu.abri.filter(|_| !jeu.bilan) else { return };
    // Nom de chaque zone, là où sa couleur est la plus étalée.
    let zones: Vec<usize> = (0..N * N).map(|i| if jeu.terrain.cases[i].libre() { jeu.maison.minutes(i).map_or(0, zone) } else { 0 }).collect();
    let etale = |i: &usize| {
        let (x, y) = (i % N, i / N);
        let autour = (y.saturating_sub(2)..(y + 3).min(N)).flat_map(|b| (x.saturating_sub(2)..(x + 3).min(N)).map(move |a| b * N + a));
        let loin = (x as f32 - (jeu.porte % N) as f32).hypot(y as f32 - (jeu.porte / N) as f32);
        autour.filter(|j| zones[*j] == zones[*i]).count() as f32 - loin * 0.4
    };
    // Hors de la vue des zones, les noms encombreraient le jardin.
    for z in (1..=5).filter(|_| vue.zones) {
        if let Some(i) = (0..N * N).filter(|i| zones[*i] == z).max_by(|a, b| etale(a).total_cmp(&etale(b))) {
            commands.spawn((Racine, Repere(place(i) + Vec3::Y * jeu.terrain.hauteur(i)), libre.clone(), s.t(format!("Zone {z}, {}", ZONES[z - 1].1), 19.0, mixe_clair(TEINTES[z - 1])), ombre, GlobalZIndex(-1), Visibility::Hidden));
        }
    }
    // Avancement des chantiers, et rang dans la tournée : une étiquette ronde plantée sur l'ouvrage.
    let mut planter = |lieu: Vec3, rang: Option<usize>, part: Option<f32>| {
        let n = Node { padding: UiRect::all(px(3)), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..ligne(5.0) };
        commands.spawn((Racine, Repere(lieu), Node { position_type: PositionType::Absolute, ..n }, BackgroundColor(FOND), BorderColor::all(LISERE), GlobalZIndex(-1), Visibility::Hidden, Pickable::IGNORE)).with_children(|p| {
            if let Some(r) = rang {
                let n = Node { width: px(26), height: px(26), border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
                p.spawn((n, BackgroundColor(rgb(OCRE)), Pickable::IGNORE)).with_child(s.t(r.to_string(), 18.0, ENCRE));
            }
            if let Some(v) = part {
                p.spawn((Node { padding: UiRect::axes(px(6), px(2)), ..ligne(5.0) }, Pickable::IGNORE)).with_children(|p| {
                    p.spawn(s.i(Icone::Construire, 15.0, VIOLET));
                    p.spawn(s.t(format!("{:.0} %", v * 100.0), 16.0, PAPIER));
                });
            }
        });
    };
    if jeu.abri_reste > 0.0 {
        planter(milieu(coin, tourner(ab.plan().taille, rot)) + Vec3::Y * (jeu.niveau_abri + 1.9), None, Some(1.0 - jeu.abri_reste / ab.plan().prix));
    }
    for (k, b) in jeu.lieux.iter().enumerate() {
        let rang = jeu.tournee.iter().position(|v| *v == k).map(|n| n + 1);
        let part = (!b.fini()).then(|| 1.0 - b.reste / b.genre.plan().prix);
        if rang.is_some() || part.is_some() {
            planter(centre(b) + Vec3::Y * 1.3, rang, part);
        }
    }
}

fn terre(richesse: f32) -> &'static str {
    match richesse {
        r if r > 0.55 => "Terre vivante, se nourrit seule",
        r if r > 0.2 => "Terre correcte",
        _ => "Terre épuisée, demande du compost",
    }
}

fn mixe_clair(hex: u32) -> u32 {
    let c = |d: u32| (((hex >> d & 255) + 255) / 2) << d;
    c(16) | c(8) | c(0)
}

pub fn accrocher(camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>, mut q: Query<(&Repere, &mut Node, &ComputedNode, &mut Visibility)>) {
    let (camera, place) = *camera;
    for (r, mut n, taille, mut v) in &mut q {
        let demi = taille.size() * taille.inverse_scale_factor() / 2.0;
        if let Ok(p) = camera.world_to_viewport(place, r.0) {
            (n.left, n.top) = (px(p.x - demi.x), px(p.y - demi.y));
            // Taille encore inconnue à la première image : on attend pour ne pas sauter.
            *v = if demi.x > 0.0 { Visibility::Visible } else { Visibility::Hidden };
        }
    }
}

pub fn installer_bulle(mut commands: Commands, police: Res<Police>, icones: Res<Icones>) {
    commands.spawn((Bulle, Style(&police, &icones).t("", 16.0, PAPIER), Node { position_type: PositionType::Absolute, max_width: px(300), padding: UiRect::axes(px(11), px(8)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(10)), ..default() }, BorderColor::all(LISERE), BackgroundColor(Color::srgba(0.05, 0.07, 0.05, 0.96)), GlobalZIndex(10), Visibility::Hidden));
    // Derrière le menu, un voile uni le temps que le décor se prépare.
    let plein = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::End, padding: UiRect::all(px(28)), ..default() };
    commands.spawn((crate::scene::Voile, plein, BackgroundColor(crate::scene::rgb(0x2B3D33)), GlobalZIndex(-1), Pickable::IGNORE)).with_child(Style(&police, &icones).t("Le jardin s'éveille…", 20.0, PAPIER));
}

/// Éclaire le bouton survolé et explique ce qui est sous la souris.
pub fn survoler(
    jeu: Res<Jeu>,
    vue: Res<Vue>,
    marche: Res<Marche>,
    fenetre: Single<&Window>,
    mut boutons: Query<(&Action, &Hovered, &Repos, &mut BackgroundColor)>,
    bulle: Single<(&mut Text, &mut Node, &mut Visibility, &ComputedNode), With<Bulle>>,
) {
    let mut texte = String::new();
    for (a, h, repos, mut fond) in &mut boutons {
        fond.0 = if h.get() { repos.0.mix(&rgb(SURVOL), 0.5) } else { repos.0 };
        if h.get() {
            texte = expliquer(*a, &jeu, &vue);
        }
    }
    if texte.is_empty() && !marche.en_cours && !jeu.bilan && vue.ecran == Ecran::Jeu {
        texte = vue.message.map(String::from).unwrap_or_else(|| sous_la_souris(&jeu, &vue));
    }
    let (mut t, mut n, mut v, taille) = bulle.into_inner();
    let Some(c) = fenetre.cursor_position().filter(|_| !texte.is_empty()) else {
        *v = Visibility::Hidden;
        return;
    };
    t.set_if_neq(Text::new(texte));
    let place = taille.size() * taille.inverse_scale_factor();
    n.left = px((c.x + 18.0).min(fenetre.width() - place.x - 8.0));
    n.top = px((c.y + 18.0).min(fenetre.height() - place.y - 8.0));
    *v = Visibility::Visible;
}

fn sous_la_souris(jeu: &Jeu, vue: &Vue) -> String {
    let Some(i) = vue.case else { return String::new() };
    let (coin, case) = ((i % N, i / N), &jeu.terrain.cases[i]);
    match vue.outil {
        Outil::Batir(g) => {
            let taille = tourner(g.plan().taille, vue.rot);
            return match jeu.peut_batir(g, coin, vue.rot) {
                Ok(()) => jeu.maison.minutes(i).map_or(String::new(), |m| {
                    let sol = if g.culture() { terre(jeu.richesse(coin, taille)) } else { "" };
                    let haut = jeu.terrain.bornes(coin, taille).1;
                    let expose = if haut > 2.4 { "Hauteur : sèche plus vite" } else if haut < 1.0 { "Creux : reste frais" } else { "Mi-pente" };
                    format!("{} en zone {} ({m:.1} min)\n{}\n{sol}\n{expose}", g.plan().nom, zone(m), avis_zone(g, zone(m)))
                }),
                Err(e) => e.into(),
            };
        }
        Outil::Abri(ab) => {
            return if vue.essai.is_some() { format!("Poser {} ici", ["la cabane", "la maison", "le conteneur"][ab as usize]) } else { "Il faut une place dégagée et presque plate, porte comprise".into() };
        }
        Outil::Terrain(g) => {
            let prix = g.prix(case.sol);
            return format!("{} : {prix:.0} min. Vie du sol {:.0} %", nom_geste(g), case.vie * 100.0);
        }
        _ => {}
    }
    match (case.sol, jeu.maison.minutes(i)) {
        (Sol::Lieu(k), _) => format!("{} : {}\n{}", court(jeu, k), jeu.lieux[k].indices().join(". "), jeu.travaux(k).texte()),
        (Sol::Abri, _) if jeu.abri_reste > 0.0 => format!("Chantier de l'abri : encore {:.0} min.\nIl avance avec le temps libre de tes journées. D'ici là, tu campes.", jeu.abri_reste),
        (Sol::Abri, _) => "Chez toi, zone 0. Tout part d'ici.".into(),
        (Sol::Arbre, _) => {
            let ans = case.age / ANNEE as f32;
            format!("Arbre de {ans:.0} ans{}{}", if ans > 8.0 { ", en fin de vie" } else { "" }, habitants(jeu, i))
        }
        (Sol::Eau, _) => "Étang naturel : il garde l'air humide et la terre vivante autour de lui.".into(),
        (_, Some(m)) if vue.outil == Outil::Sentier => format!("Zone {}, à {m:.1} min. Glisser pour tracer.", zone(m)),
        (Sol::Fosse, _) => "Fossé : il arrête la pluie qui dévale et la rend au sol voisin.".into(),
        _ if vue.zones && jeu.maison.minutes(i).is_some() => {
            let m = jeu.maison.minutes(i).unwrap_or(0.0);
            let (nom, quand, quoi) = ZONES[zone(m) - 1];
            format!("Zone {} : {nom}, à {m:.1} min\nOn y va {quand}. {quoi}", zone(m))
        }
        (Sol::Friche, _) => format!("Friche : lente à traverser, mais sa terre est vivante.{}", habitants(jeu, i)),
        (Sol::Herbe, _) if case.vie < 0.15 => "Terre nue : sans couvert, rien n'y revient. Sème de la prairie.".into(),
        _ if case.mousse > 0.35 => "Mousse : signe d'ombre et d'humidité. Elle garde l'eau et prépare la terre.".into(),
        _ if case.sable > 0.5 => "Sol sableux : l'eau file au travers. Prairie et compost l'aident à la retenir.".into(),
        _ => String::new(),
    }
}

/// Qui niche dans cette case, et à quel âge.
fn habitants(jeu: &Jeu, i: usize) -> String {
    let mut t = String::new();
    for s in jeu.faune.iter().filter(|s| s.gite == i) {
        let (m, a) = (s.bete.espece.moeurs(), &s.bete);
        t += &match a.stade() {
            Age::Oeuf if a.espece == Espece::Lapin => "\nUne portée au terrier".to_string(),
            Age::Oeuf => "\nUn œuf au nid".to_string(),
            Age::Jeune => format!("\nUn {} de {:.0} jours", m.petit[0], a.age),
            Age::Adulte => format!("\nUn {} adulte de {:.0} jours", m.noms[0], a.age),
            Age::Vieux => format!("\nUn vieux {} de {:.0} jours", m.noms[0], a.age),
        };
    }
    t
}

fn expliquer(act: Action, jeu: &Jeu, vue: &Vue) -> String {
    match act {
        Action::Outil(Outil::Abri(ab)) => {
            let p = ab.plan();
            format!("{}\n{:.0} min par jour, cave de {:.0} rations.", p.conseil, p.journee, p.cave)
        }
        Action::Outil(Outil::Observer) => "Jardiner (1)\nOuvrir les ouvrages et composer la tournée.".into(),
        Action::Outil(Outil::Sentier) => "Sentier (2)\nDeux minutes par case. On y marche presque trois fois plus vite. Clic droit : retirer un sentier du jour.".into(),
        Action::Outil(Outil::Batir(g)) if vue.outil == Outil::Observer && g == Genre::Carre => "Construire (3)\nChaque ouvrage est un chantier : il avance au fil de tes visites.".into(),
        Action::Outil(Outil::Batir(g)) => g.plan().conseil.into(),
        Action::Outil(Outil::Terrain(g)) => {
            let quoi = [
                "Élever une butte. Les hauteurs sèchent plus vite.",
                "Creuser. Les creux gardent la fraîcheur.",
                "Adoucir les pentes, plus faciles à marcher.",
                "Une terrasse à la hauteur de la case visée.",
                "Une baissière. Creuse-la en travers de la pente, au-dessus de tes bacs : elle retient la pluie.",
                "Un engrais vert : il couvre la terre nue et réveille le sol.",
                "Laisser la nature revenir. Lent à traverser, très fertile.",
                "Ombre, vie du sol et nid pour les oiseaux. Il pousse en trois ans.",
                "Garde la chaleur, barre le passage.",
                "Un trou d'eau. À partir de quatre cases, il rafraîchit les bacs voisins.",
                "Du sable : draine vite, mais retient peu l'eau et la vie.",
                "Retirer tout ce qui pousse.",
            ][g as usize];
            format!("{}\n{quoi}", nom_geste(g))
        }
        Action::Tourner => "Tourner le bâtiment d'un quart de tour (T).".into(),
        Action::Introduire(_) => "Un petit groupe échangé avec un voisin contre des rations. À lui de fonder une lignée.".into(),
        Action::Jour(j) => expliquer_jour(jeu, j),
        Action::Mesure(m) => mesure(m, jeu),
        Action::Pinceau(Some(Projet::Grainer)) => format!("Garder en graine\nLaisser ces pieds finir leur cycle. Chacun donne {SEMENCES} semences, au prix de sa récolte."),
        Action::Pinceau(Some(Projet::Semer(p))) => {
            let f = p.fiche();
            let saisons: Vec<_> = f.semis.iter().map(|s| s.nom().to_lowercase()).collect();
            let saisons = match jeu.terrain.biome {
                Biome::Tropical => "toute l'année".to_string(),
                b if !b.climat().gel && f.semis.contains(&Saison::Automne) => format!("{}, hiver", saisons.join(", ")),
                _ => saisons.join(", "),
            };
            let liste = |signe: i32| Plante::TOUTES.into_iter().filter(|q| p.entente(*q) == signe).map(|q| q.fiche().nom.to_lowercase()).collect::<Vec<_>>().join(", ");
            let mut t = format!("{} ({})\n{}\nSemis : {}. Pousse en {:.0} jours, attend {} jours.\n{:.1} rations{}.", f.nom, f.famille, f.conseil, saisons, f.croissance, f.tenue, f.rations, if f.garde { ", se garde à la cave" } else { "" });
            for (nom, l) in [("Aime", liste(1)), ("Craint", liste(-1))] {
                if !l.is_empty() {
                    t += &format!("\n{nom} : {l}.");
                }
            }
            t
        }
        Action::Pinceau(Some(Projet::Arracher)) => "Arracher\nLibérer une case à la prochaine visite. La plante part au compost.".into(),
        Action::Pinceau(None) => "Effacer ce qui était prévu dans une case.".into(),
        Action::Case(i) => {
            let Some(b) = vue.lieu.and_then(|k| jeu.lieux.get(k)).filter(|b| i < b.cases.len()) else { return String::new() };
            let mut l = Vec::new();
            let cycle = b.cases[i].pied.map(|p| {
                let etapes: Vec<_> = Stade::TOUS.iter().map(|s| if *s == p.stade() { s.nom().to_uppercase() } else { s.nom().into() }).collect();
                format!("Semée il y a {:.0} jours\n{}", p.vecu, etapes.join(" > "))
            });
            if b.cases[i].porte {
                l.push("Porte-graine : ne sera pas cueillie.");
            }
            match b.voisinage(i) {
                e if e > 0 => l.push("Ses voisines l'aident."),
                e if e < 0 => l.push("Ses voisines la gênent."),
                _ => {}
            }
            if b.ombre(i) {
                l.push("À l'ombre de la plante au sud.");
            }
            if b.plante(i).is_some() && b.plante(i) == b.cases[i].precedent {
                l.push("Même culture que la précédente : sol fatigué.");
            }
            cycle.into_iter().chain(l.into_iter().map(String::from)).collect::<Vec<_>>().join("\n")
        }
        Action::Remplir => "Remplir\nAppliquer le choix à toutes les cases libres ou mûres.".into(),
        Action::Etape(k) => format!("{}\n{}", court(jeu, k), jeu.travaux(k).texte()),
        Action::Pause => "Pause (P)\nFige la marche, les bêtes et le soleil. Tu peux continuer à préparer ta journée.".into(),
        Action::Nuits if vue.nuits => "Nuits animées (J)\nCliquer pour passer directement au matin.".into(),
        Action::Nuits => "Nuits passées (J)\nCliquer pour revoir le soir, la nuit et l'aube.".into(),
        Action::Passer => "Finir la tournée et la nuit tout de suite (Espace).".into(),
        Action::Cloturer => format!("Clôturer : {PRIX_CLOTURE:.0} min\nNi lapin ni renard ne passeront. Les oiseaux, si."),
        Action::Pailler => format!("Pailler : {PRIX_PAILLAGE:.0} min et 1 paille\nLa terre sèche moins et se nourrit en le décomposant. La paille vient du maïs et des friches fauchées."),
        Action::Aerer => "Aérer la serre\nFermée, elle allonge printemps et automne. En été, ouvre-la, sinon tout cuit.".into(),
        Action::Zones => "Les zones (V)\nColorer le terrain selon ton temps de marche, avec l'explication de chaque zone.".into(),
        Action::Ciel => {
            let n = jeu.nuage();
            format!("{}\n{}\n{}", n.nom(), n.portrait(), n.etage()).trim_end().into()
        }
        Action::Pari(m) => format!("Parier sur demain : {}\n{} Regarde le nuage du jour, il dit vrai cinq fois sur six.", m.nom(), match m {
            Meteo::Doux => "Sec, avec ou sans nuages.",
            Meteo::Pluie => "Pluie ou orage.",
            Meteo::Canicule => "Chaleur écrasante.",
            _ => "Il gèlera.",
        }),
        Action::Demonter => "Démonter\nLa terre est rendue à la nature. Les cultures et les bêtes sont perdues.".into(),
        Action::CommeHier => "Reprendre la tournée d'hier (R).".into(),
        Action::Partir if jeu.reste() < 0.0 => "La tournée dépasse la journée : retire une étape.".into(),
        Action::Partir => "Espace. Le temps libre avance le chantier de l'abri.".into(),
        Action::Carnet => "Carnet (C)\nQuinze principes de permaculture, à éprouver un par un.".into(),
        Action::Menu => "Menu (Échap)\nLa partie est sauvegardée.".into(),
        Action::Editer => "Retoucher le terrain dans l'éditeur.".into(),
        Action::Annuler => "Annuler le dernier geste (Retour arrière).".into(),
        Action::Vider => "Repartir d'un carré de terre nue.".into(),
        Action::Hasard => "Laisser la nature dessiner le terrain (Espace).".into(),
        Action::Commencer => "Entrée. Ton ancienne partie est mise de côté dès maintenant.".into(),
        Action::Taille(_) => "Largeur du pinceau.".into(),
        Action::Biome(b) => b.climat().conseil.into(),
        Action::Qualite => "Rapide : bords moins lisses, plus d'images par seconde.".into(),
        Action::Nouveau => "Sculpter un carré de terre, ou le tirer au hasard.".into(),
        _ => String::new(),
    }
}

fn mesure(m: Mesure, jeu: &Jeu) -> String {
    match m {
        Mesure::Score => {
            let mut t = format!("Score : {:.0} / 100, {}", jeu.score(), rang(jeu.score()));
            for ((nom, quoi), v) in AXES.iter().zip(jeu.axes()) {
                t += &format!("\n{nom} {v:.0} / 20. {quoi}");
            }
            t + "\nTon point le plus faible compte pour moitié."
        }
        Mesure::Paille => format!("Paille\n{:.1} bottes sur {:.0}. Elle vient du maïs et des friches fauchées ; une grange en garde plus.", jeu.paille, jeu.paille_max()),
        Mesure::Autonomie => "Autonomie\nPart des repas de l'année venue du jardin.".into(),
        Mesure::Cave => format!("Réserves\n{:.0} rations fraîches, {:.0} à la cave sur {:.0}. Il en faut {BESOIN:.0} par jour.", jeu.frais, jeu.cave, jeu.cave_max()),
        Mesure::Compost => "Compost\nDoses prêtes. Une dose nourrit un bac affamé.".into(),
        Mesure::Effort => "Effort\nTravail moyen par jour. Un bon jardin en demande de moins en moins.".into(),
        Mesure::Vie => "Vie du sol\nMoyenne du terrain. Elle gagne de proche en proche depuis l'eau, les arbres et les friches.".into(),
        Mesure::Faune => {
            let n = |e| jeu.faune.iter().filter(|x| x.bete.espece == e && x.bete.stade() != Age::Oeuf).count();
            let liste: Vec<String> = [Espece::Lapin, Espece::Oiseau, Espece::Herisson, Espece::Abeille, Espece::Renard].into_iter().map(|e| (n(e), e.moeurs().noms)).filter(|c| c.0 > 0).map(|(c, noms)| format!("{c} {}", noms[(c > 1) as usize])).collect();
            format!("Faune sauvage\n{}.\nElle s'installe où elle trouve gîte et couvert.", liste.join(", "))
        }
    }
}

fn expliquer_jour(jeu: &Jeu, j: u32) -> String {
    let d = j % ANNEE;
    let mut l = vec![format!("{}, jour {}. {}", MOIS[(d / JOURS_MOIS) as usize], d % JOURS_MOIS + 1, Saison::du_jour(j).nom())];
    if let Some(m) = meteo_du(jeu, j) {
        l.push(format!("Météo : {}", m.nom()));
    }
    if d == JOURS_SAISON * 3 && jeu.terrain.biome.climat().gel {
        l.push("Premier gel : tout meurt dehors, sauf le poireau.".into());
    }
    if j > jeu.jour {
        l.extend(jeu.previsions().into_iter().filter(|p| p.0 == j).map(|p| p.1));
    }
    l.join("\n")
}
