//! MyPermaCulture : apprendre la permaculture en soignant un carré de terre.
//! La ressource rare est le temps de marche, qui dessine les cercles.

// Les systèmes Bevy reçoivent leurs dépendances en paramètres.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod animaux;
mod betes;
mod biomes;
mod ciel;
mod defis;
#[cfg(feature = "demo")]
mod demo;
mod faune;
mod flore;
mod forme;
mod icones;
mod interface;
mod lecons;
mod matiere;
mod ouvrages;
mod plantes;
#[cfg(any(test, feature = "demo"))]
mod robot;
mod sauvegarde;
mod scene;
mod score;
mod simulation;
mod sol;
mod terrain;

use bevy::{picking::hover::Hovered, prelude::*, window::PresentMode};
use interface::Action;
use simulation::*;
use terrain::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ecran {
    Menu,
    Editeur,
    Jeu,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outil {
    Observer,
    Sentier,
    Batir(Genre),
    Abri(Abri),
    Terrain(Geste),
}

/// Rayons du pinceau de l'éditeur.
pub const PINCEAUX: [f32; 3] = [0.0, 1.6, 3.6];

/// Ce que le joueur regarde et tient en main.
#[derive(Resource)]
pub struct Vue {
    pub ecran: Ecran,
    pub outil: Outil,
    pub lieu: Option<usize>,
    pub pinceau: Option<Projet>,
    /// Quarts de tour du prochain bâtiment.
    pub rot: u8,
    /// Taille du pinceau de l'éditeur, dans `PINCEAUX`.
    pub taille: usize,
    /// Case de terrain sous la souris.
    pub case: Option<usize>,
    /// Porte de l'abri à l'essai, pour montrer ses cercles.
    pub essai: Option<usize>,
    pub message: Option<&'static str>,
    pub partie: u64,
    pub pause: bool,
    /// Montrer le soir, la nuit et l'aube entre deux jours.
    pub nuits: bool,
    /// Carnet de leçons ouvert.
    pub carnet: bool,
    /// Terrain coloré par zone, avec leur légende.
    pub zones: bool,
    pub aide: bool,
    /// Démontage à confirmer.
    pub confirmer: bool,
    /// Leçon tout juste acquise, à lire.
    pub acquise: Option<usize>,
    /// Une vraie partie est en mémoire, derrière le menu.
    pub vivante: bool,
    /// Une partie peut être reprise.
    pub reprise: bool,
    /// Sans lissage des bords, pour les machines modestes.
    pub rapide: bool,
    /// Point de vue imposé pour une photo : x, z, distance, tour.
    #[cfg(feature = "demo")]
    pub cadre: Option<[f32; 4]>,
    /// Heure imposée pour une photo.
    #[cfg(feature = "demo")]
    pub heure: Option<f32>,
}

impl Vue {
    fn nouvelle(partie: u64) -> Self {
        Self {
            ecran: Ecran::Jeu,
            outil: Outil::Abri(Abri::Maison),
            lieu: None,
            pinceau: Some(Projet::Semer(Plante::Salade)),
            rot: 0,
            taille: 1,
            case: None,
            essai: None,
            message: None,
            partie,
            pause: false,
            nuits: true,
            carnet: false,
            zones: false,
            aide: false,
            confirmer: false,
            acquise: None,
            vivante: true,
            reprise: false,
            rapide: false,
            #[cfg(feature = "demo")]
            cadre: None,
            #[cfg(feature = "demo")]
            heure: None,
        }
    }
    /// Change d'écran ou de partie en gardant les réglages.
    fn vers(&self, ecran: Ecran, partie: u64) -> Self {
        Self { ecran, nuits: self.nuits, rapide: self.rapide, taille: self.taille, reprise: self.reprise, vivante: false, ..Self::nouvelle(partie) }
    }
    /// Un volet couvre le terrain.
    fn couverte(&self) -> bool {
        self.ecran == Ecran::Menu || self.carnet || self.aide
    }
}

/// Terrains précédents de l'éditeur, le plus récent en dernier.
#[derive(Resource, Default)]
struct Passe(Vec<Terrain>);

impl Passe {
    fn garder(&mut self, t: &Terrain) {
        if self.0.len() >= 40 {
            self.0.remove(0);
        }
        self.0.push(t.clone());
    }
}

/// Tournée en cours d'exécution.
#[derive(Resource, Default)]
pub struct Marche {
    pub en_cours: bool,
    pub troncons: Vec<Vec<usize>>,
    /// Ouvrages à visiter, le prochain en dernier.
    pub visites: Vec<usize>,
    pub pas: usize,
    pub pause: f32,
    /// Pas faits et pas prévus : ils donnent l'heure.
    pub faits: usize,
    pub total: usize,
    /// Passage de la porte, de 0 (dehors) à 1 (dedans).
    pub entree: f32,
    /// Avancement de la nuit, de 0 à 1, une fois rentré.
    pub nuit: Option<f32>,
    pub animer: bool,
}

/// La démonstration ne doit pas attendre l'écran, même fenêtre cachée.
const CADENCE: PresentMode = if cfg!(feature = "demo") { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync };

fn main() -> AppExit {
    sauvegarde::adopter();
    let graine = tirage();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: "MyPermaCulture".into(), resolution: (1440, 810).into(), present_mode: CADENCE, ..default() }),
        ..default()
    }).set(AssetPlugin { file_path: matiere::dossier().to_string_lossy().into_owned(), ..default() }));
    app.add_plugins(matiere::Matieres)
        .insert_resource(ClearColor(scene::rgb(0x2B3D33)))
        .insert_resource(Jeu::nouveau(graine))
        .insert_resource(Vue { reprise: sauvegarde::existe(), ..Vue::nouvelle(graine).vers(Ecran::Menu, graine) })
        .init_resource::<Marche>()
        .init_resource::<Passe>()
        .init_resource::<scene::Fin>()
        .init_resource::<scene::Cible>()
        .init_resource::<interface::Police>()
        .init_resource::<icones::Icones>()
        .add_systems(Startup, (scene::installer, interface::installer_bulle))
        .add_systems(
            Update,
            (
                (scene::camera, pointer, agir, suspendre, jardiner, sculpter, scene::marcher, enseigner, garder).chain(),
                (scene::eclairer, scene::ouvrir, scene::dessiner, scene::peindre_ciel, scene::animer, scene::gesticuler, flore::effacer, scene::lisser, scene::lever).chain(),
                (interface::construire, interface::accrocher, interface::survoler).chain(),
            )
                .chain(),
        )
        .add_systems(Last, quitter);
    scene::guetter(&mut app);
    #[cfg(feature = "demo")]
    if std::env::var("CERCLES_DEMO_PASSES").is_ok() {
        app.add_plugins((bevy::render::diagnostic::RenderDiagnosticsPlugin, bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(), bevy::diagnostic::EntityCountDiagnosticsPlugin::default(), bevy::diagnostic::LogDiagnosticsPlugin { wait_duration: std::time::Duration::from_secs(4), ..default() }));
    }
    #[cfg(feature = "demo")]
    app.add_systems(Update, (demo::piloter.before(scene::marcher).after(agir), scene::couper.after(scene::lisser), scene::exposer));
    let fin = app.run();
    // La partie est écrite et la fenêtre fermée. Les fils de Bevy, eux, tournent encore : si le pilote graphique
    // se démonte sous leurs pieds, le processus plante. On sort donc sans passer par les destructeurs globaux.
    #[cfg(unix)]
    {
        use std::io::Write;
        unsafe extern "C" {
            fn _exit(code: i32) -> !;
        }
        let _ = std::io::stdout().flush();
        let code = if let AppExit::Error(n) = fin { n.get() as i32 } else { 0 };
        // SAFETY : `_exit` est toujours permis ; plus rien n'est à écrire.
        unsafe { _exit(code) }
    }
    #[cfg(not(unix))]
    fin
}

fn tirage() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

/// Case visée, et surbrillance de ce que l'outil toucherait.
fn pointer(
    fenetre: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    panneaux: Query<&Hovered, With<interface::Panneau>>,
    (jeu, fin): (Res<Jeu>, Res<scene::Fin>),
    mut vue: ResMut<Vue>,
    curseur: Single<(&mut Mesh3d, &mut Visibility), With<scene::Curseur>>,
    mut mailles: ResMut<Assets<Mesh>>,
    mut trace_connue: Local<Option<(Vec3, Vec2, bool)>>,
) {
    let (camera, lieu) = *camera;
    let vise = fenetre
        .cursor_position()
        .filter(|_| !panneaux.iter().any(|h| h.get()) && !jeu.bilan && !vue.couverte())
        .and_then(|c| camera.viewport_to_world(lieu, c).ok())
        .and_then(|r| {
            // Le rayon avance jusqu'à passer sous le relief, puis on resserre.
            let sous = |d: f32| {
                let p = r.get_point(d);
                p.y < fin.altitude(&jeu.terrain, p.x + N as f32 / 2.0, p.z + N as f32 / 2.0)
            };
            let loin = (1..900).map(|k| k as f32 * 0.35).find(|d| sous(*d))?;
            let (mut a, mut b) = (loin - 0.35, loin);
            for _ in 0..8 {
                let m = (a + b) / 2.0;
                if sous(m) { b = m } else { a = m }
            }
            let p = r.get_point(b);
            Some(p)
        })
        .map(|p| (p.x + N as f32 / 2.0, p.z + N as f32 / 2.0))
        .filter(|(x, y)| (0.0..N as f32).contains(x) && (0.0..N as f32).contains(y))
        .map(|(x, y)| y as usize * N + x as usize);
    if vue.case != vise {
        // Le survol ne doit pas faire reconstruire l'interface.
        let v = vue.bypass_change_detection();
        v.case = vise;
        v.message = None;
        v.essai = match (v.outil, vise) {
            (Outil::Abri(a), Some(i)) if v.ecran == Ecran::Jeu && jeu.abri.is_none() => jeu.porte_abri(a, (i % N, i / N), v.rot),
            _ => None,
        };
    }
    let (mut maille, mut visible) = curseur.into_inner();
    *visible = Visibility::Hidden;
    let Some(i) = vise else { return };
    let coin = (i % N, i / N);
    let sur = |coin, taille: (usize, usize)| (scene::milieu(coin, taille), taille.0 as f32, taille.1 as f32);
    let (centre, l, p) = match (vue.outil, jeu.terrain.cases[i].sol) {
        (Outil::Terrain(g), _) => {
            let l = if vue.ecran == Ecran::Editeur { PINCEAUX[vue.taille] * 2.0 + 1.0 } else if g.relief() { 3.0 } else { 1.0 };
            (scene::place(i), l, l)
        }
        (Outil::Abri(a), _) if vue.essai.is_some() => sur(coin, tourner(a.plan().taille, vue.rot)),
        (Outil::Batir(g), _) if jeu.peut_batir(g, coin, vue.rot).is_ok() => sur(coin, tourner(g.plan().taille, vue.rot)),
        (Outil::Sentier, _) if jeu.terrain.cases[i].libre() => sur(coin, (1, 1)),
        (Outil::Observer, Sol::Lieu(k)) => {
            let (c, l, p) = sur(jeu.lieux[k].coin, jeu.lieux[k].taille());
            (c, l + 0.5, p + 0.5)
        }
        _ => return,
    };
    *visible = Visibility::Visible;
    let trace = (centre, Vec2::new(l, p), matches!(vue.outil, Outil::Terrain(_)) && l > 1.0);
    // Le contour épouse le relief : on ne le refait que s'il bouge ou si le sol change.
    if *trace_connue != Some(trace) || fin.is_changed() {
        *trace_connue = Some(trace);
        maille.0 = mailles.add(fin.contour(&jeu.terrain, trace.0, trace.1, trace.2));
    }
}

/// Raccourcis de l'écran courant.
fn raccourci(touches: &ButtonInput<KeyCode>, jeu: &Jeu, vue: &Vue) -> Option<Action> {
    use KeyCode::*;
    const CHIFFRES: [KeyCode; 10] = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0];
    if touches.just_pressed(Escape) {
        return Some(Action::Echap);
    }
    if vue.carnet || vue.aide {
        return None;
    }
    let chiffre = CHIFFRES.iter().position(|t| touches.just_pressed(*t));
    let lettres: &[(KeyCode, Action)] = match vue.ecran {
        Ecran::Menu => &[(Enter, if vue.reprise || vue.vivante { Action::Reprendre } else { Action::Nouveau })],
        Ecran::Editeur => &[(Enter, Action::Commencer), (Space, Action::Hasard), (Backspace, Action::Annuler)],
        Ecran::Jeu => &[
            (KeyR, Action::CommeHier),
            (Space, Action::Partir),
            (KeyT, Action::Tourner),
            (KeyC, Action::Carnet),
            (KeyV, Action::Zones),
            (KeyP, Action::Pause),
            (KeyJ, Action::Nuits),
        ],
    };
    lettres.iter().find(|(t, _)| touches.just_pressed(*t)).map(|(_, a)| *a).or_else(|| match (vue.ecran, chiffre?) {
        (Ecran::Editeur, n) => Some(Action::Outil(Outil::Terrain(Geste::TOUS[n]))),
        (Ecran::Jeu, n) if jeu.abri.is_none() => Abri::TOUS.get(n).map(|a| Action::Outil(Outil::Abri(*a))),
        (Ecran::Jeu, n) => {
            [Outil::Observer, Outil::Sentier, Outil::Batir(Genre::Carre), Outil::Terrain(Geste::Herbe)].get(n).map(|o| Action::Outil(*o))
        }
        _ => None,
    })
}

/// Boutons et raccourcis.
fn agir(
    souris: Res<ButtonInput<MouseButton>>,
    touches: Res<ButtonInput<KeyCode>>,
    boutons: Query<(&Action, &Hovered)>,
    mut jeu: ResMut<Jeu>,
    mut vue: ResMut<Vue>,
    mut marche: ResMut<Marche>,
    mut passe: ResMut<Passe>,
    mut sortie: MessageWriter<AppExit>,
) {
    let survole = boutons.iter().find(|(_, h)| h.get()).map(|(a, _)| *a);
    let clic = survole.filter(|a| souris.just_pressed(MouseButton::Left) || souris.pressed(MouseButton::Left) && matches!(a, Action::Case(_)));
    let Some(action) = clic.or_else(|| raccourci(&touches, &jeu, &vue)) else { return };
    match action {
        Action::Case(_) | Action::Jour(_) | Action::Ciel => {}
        // Toute autre action annule un démontage non confirmé.
        _ => vue.confirmer &= action == Action::Demonter,
    }
    match action {
        Action::Echap if vue.aide => vue.aide = false,
        Action::Echap if vue.carnet => vue.carnet = false,
        Action::Echap if vue.ecran == Ecran::Jeu && jeu.abri.is_some() && (vue.outil != Outil::Observer || vue.lieu.is_some()) => {
            vue.outil = Outil::Observer;
            vue.lieu = None;
        }
        Action::Echap if vue.ecran == Ecran::Menu => {}
        Action::Echap | Action::Menu => {
            if vue.ecran == Ecran::Jeu {
                abreger(&mut jeu, &mut marche);
                if marche.nuit.is_none_or(|n| n < 0.5) && marche.en_cours {
                    jeu.finir_jour();
                }
                *marche = Marche::default();
                vue.reprise |= sauvegarde::ecrire(&jeu, vue.partie).inspect_err(|e| error!("sauvegarde impossible : {e}")).is_ok();
            }
            let vivante = vue.ecran == Ecran::Jeu;
            *vue = Vue { vivante, ..vue.vers(Ecran::Menu, vue.partie) };
        }
        Action::Aide => vue.aide = !vue.aide,
        Action::Carnet => vue.carnet = !vue.carnet,
        Action::Zones => vue.zones = !vue.zones,
        Action::Compris => vue.acquise = None,
        Action::Qualite => vue.rapide = !vue.rapide,
        Action::Pause => vue.pause = !vue.pause,
        Action::Nuits => {
            vue.nuits = !vue.nuits;
            marche.animer = vue.nuits;
        }
        Action::Quitter => {
            sortie.write(AppExit::Success);
        }
        Action::Tourner => {
            vue.rot = (vue.rot + 1) % 4;
            // La case sera visée de nouveau, avec la nouvelle orientation.
            vue.case = None;
        }
        Action::Reprendre => {
            if vue.vivante {
                *vue = Vue { vivante: true, ..vue.vers(Ecran::Jeu, vue.partie) };
            } else {
                match sauvegarde::relire() {
                    Ok((relu, partie)) => {
                        *jeu = relu;
                        *vue = Vue { vivante: true, ..vue.vers(Ecran::Jeu, partie) };
                    }
                    Err(e) => {
                        error!("sauvegarde illisible : {e}");
                        vue.reprise = false;
                        vue.message = Some("Partie illisible : elle est restée sur le disque");
                    }
                }
            }
            if jeu.abri.is_some() {
                vue.outil = Outil::Observer;
            }
        }
        Action::Nouveau | Action::Editer => {
            if action == Action::Nouveau {
                let biome = jeu.terrain.biome;
                *jeu = Jeu::sur(Terrain::nu(biome), tirage());
                passe.0.clear();
            }
            *vue = Vue { outil: Outil::Terrain(Geste::Monter), ..vue.vers(Ecran::Editeur, tirage()) };
        }
        Action::Biome(b) => {
            jeu.terrain.biome = b;
            jeu.trace += 1;
        }
        Action::Hasard | Action::Vider => {
            passe.garder(&jeu.terrain);
            let (biome, trace) = (jeu.terrain.biome, jeu.trace + 1);
            let terrain = if action == Action::Vider { Terrain::nu(biome) } else { Terrain::aleatoire(biome, &mut Hasard::graine(tirage())) };
            *jeu = Jeu::sur(terrain, tirage());
            jeu.trace = trace;
        }
        Action::Annuler => {
            if let Some(t) = passe.0.pop() {
                jeu.terrain = t;
                jeu.trace += 1;
            }
        }
        Action::Taille(n) => vue.taille = n,
        Action::Commencer => {
            let partie = tirage();
            let neuf = Jeu::sur(jeu.terrain.clone(), partie);
            if !(0..N * N).any(|i| neuf.porte_abri(Abri::Cabane, (i % N, i / N), 0).is_some()) {
                vue.message = Some("Garde au moins une place plate pour un abri");
                return;
            }
            if let Err(e) = sauvegarde::archiver() {
                error!("ancienne partie non archivée : {e}");
            }
            *jeu = neuf;
            *vue = Vue { vivante: true, ..vue.vers(Ecran::Jeu, partie) };
        }
        _ if vue.ecran == Ecran::Jeu => jouer(action, &mut jeu, &mut vue, &mut marche),
        Action::Outil(o) => vue.outil = o,
        _ => {}
    }
}

/// Finit la tournée d'un coup, sans attendre la marche.
fn abreger(jeu: &mut Jeu, marche: &mut Marche) {
    marche.animer = false;
    while let Some(k) = marche.visites.pop() {
        jeu.visiter(k);
    }
    marche.troncons.clear();
    marche.pause = 0.0;
}

/// Actions de la partie elle-même.
fn jouer(action: Action, jeu: &mut ResMut<Jeu>, vue: &mut ResMut<Vue>, marche: &mut Marche) {
    if jeu.abri.is_none() {
        if let Action::Outil(o @ Outil::Abri(_)) = action {
            vue.outil = o;
        }
        return;
    }
    if matches!(action, Action::Partir | Action::Passer) {
        // Agir relance le temps.
        vue.pause = false;
        if marche.en_cours {
            abreger(jeu, marche);
            return;
        }
    }
    if marche.en_cours {
        return;
    }
    if jeu.bilan {
        if matches!(action, Action::Suivante | Action::Partir) {
            jeu.nouvelle_annee();
        }
        return;
    }
    let refus = match action {
        Action::Outil(o) => {
            vue.outil = o;
            None
        }
        Action::Pinceau(p) => {
            vue.pinceau = p;
            None
        }
        Action::Case(i) => {
            if let Some(k) = vue.lieu {
                // Le bouton reste enfoncé : ne signaler que les vrais changements.
                if i < jeu.lieux[k].cases.len() && jeu.bypass_change_detection().projeter(k, i, vue.pinceau) {
                    jeu.set_changed();
                }
            }
            None
        }
        Action::Remplir => {
            if let Some(k) = vue.lieu {
                for i in 0..jeu.lieux[k].cases.len() {
                    let c = jeu.lieux[k].cases[i];
                    let libre = c.pied.is_none_or(|p| !c.porte && p.progres() >= 1.0 && p.plante.fiche().repousse.is_none());
                    if jeu.lieux[k].utile(i) && libre || !matches!(vue.pinceau, Some(Projet::Semer(_))) {
                        jeu.projeter(k, i, vue.pinceau);
                    }
                }
            }
            None
        }
        Action::Etape(k) => {
            jeu.basculer_etape(k);
            None
        }
        Action::Introduire(e) => vue.lieu.and_then(|k| jeu.introduire(k, e).err()),
        Action::Cloturer => vue.lieu.and_then(|k| jeu.cloturer(k).err()),
        Action::Pailler => vue.lieu.and_then(|k| jeu.pailler(k).err()),
        Action::Aerer => {
            if let Some(k) = vue.lieu.filter(|k| *k < jeu.lieux.len()) {
                jeu.aerer(k);
            }
            None
        }
        Action::Pari(m) => {
            jeu.parier(m);
            None
        }
        Action::Demonter => {
            if let Some(k) = vue.lieu.filter(|_| vue.confirmer) {
                jeu.demonter(k);
                vue.lieu = None;
                vue.confirmer = false;
            } else {
                vue.confirmer = vue.lieu.is_some();
            }
            None
        }
        Action::CommeHier => {
            if jeu.tournee.is_empty() {
                jeu.tournee = jeu.hier.clone();
            }
            None
        }
        Action::Partir if jeu.reste() >= 0.0 => {
            partir(jeu, marche, vue.nuits);
            None
        }
        _ => None,
    };
    if let Some(m) = refus {
        jeu.journal.push(format!("{m}."));
    }
}

fn partir(jeu: &mut Jeu, marche: &mut Marche, animer: bool) {
    let troncons = jeu.troncons();
    let total = troncons.iter().map(|t| t.len().saturating_sub(1)).sum();
    *marche = Marche { en_cours: true, animer, total, troncons, visites: jeu.tournee.iter().rev().copied().collect(), ..default() };
    jeu.partir();
}

/// La pause fige la marche, les bêtes et le soleil ; la vue et l'interface restent libres.
fn suspendre(vue: Res<Vue>, mut temps: ResMut<Time<Virtual>>) {
    let fige = vue.pause || vue.ecran == Ecran::Jeu && vue.couverte();
    if fige != temps.is_paused() {
        if fige { temps.pause() } else { temps.unpause() }
    }
}

/// Clics sur le terrain, selon l'outil.
fn jardiner(souris: Res<ButtonInput<MouseButton>>, mut jeu: ResMut<Jeu>, mut vue: ResMut<Vue>, marche: Res<Marche>, mut trace: Local<bool>, mut derniere: Local<Option<usize>>) {
    let (gauche, droite) = (souris.just_pressed(MouseButton::Left), souris.just_pressed(MouseButton::Right));
    // Un tracé ne commence que sur le terrain, pas en glissant hors d'un panneau.
    if gauche || droite {
        *trace = vue.case.is_some();
        *derniere = None;
    }
    let Some(i) = vue.case.filter(|_| !marche.en_cours && vue.ecran == Ecran::Jeu) else { return };
    let (sol, coin) = (jeu.terrain.cases[i].sol, (i % N, i / N));
    match (vue.outil, sol) {
        (Outil::Sentier, _) if *trace && souris.pressed(MouseButton::Left) && jeu.terrain.cases[i].libre() => {
            if jeu.reste() < PRIX_SENTIER {
                if vue.message.is_none() {
                    vue.message = Some("Plus assez de temps aujourd'hui");
                }
            } else {
                jeu.poser_sentier(i);
            }
        }
        (Outil::Sentier, _) if *trace && souris.pressed(MouseButton::Right) && jeu.terrain.cases[i].sentier == Some(jeu.jour) => {
            jeu.retirer_sentier(i);
        }
        // Un seul coup par case traversée : chaque geste coûte du temps.
        (Outil::Terrain(g), _) if *trace && souris.pressed(MouseButton::Left) && *derniere != Some(i) => {
            *derniere = Some(i);
            if let Err(e) = jeu.gester(g, i) {
                vue.message = Some(e);
            }
        }
        (Outil::Abri(a), _) if gauche => {
            let rot = vue.rot;
            match jeu.poser_abri(a, coin, rot) {
                Ok(()) => {
                    vue.outil = Outil::Batir(Genre::Carre);
                    vue.essai = None;
                    vue.rot = 0;
                    jeu.apprendre();
                }
                Err(e) => vue.message = Some(e),
            }
        }
        // Un chantier pas encore commencé se retire d'un clic.
        (Outil::Batir(_), Sol::Lieu(k)) if droite && jeu.lieux[k].reste >= jeu.lieux[k].genre.plan().prix => {
            jeu.demonter(k);
            vue.lieu = None;
        }
        (Outil::Batir(g), _) if gauche => {
            let rot = vue.rot;
            match jeu.batir(g, coin, rot) {
                Ok(()) => {
                    vue.lieu = Some(jeu.lieux.len() - 1);
                    vue.outil = Outil::Observer;
                }
                Err(e) => vue.message = Some(e),
            }
        }
        (Outil::Observer, Sol::Lieu(k)) if droite => jeu.basculer_etape(k),
        (Outil::Observer, Sol::Lieu(k)) if gauche => (vue.lieu, vue.confirmer) = (Some(k), false),
        (Outil::Observer, _) if gauche => (vue.lieu, vue.confirmer) = (None, false),
        _ => {}
    }
}

/// Le pinceau de l'éditeur : libre et gratuit.
fn sculpter(souris: Res<ButtonInput<MouseButton>>, temps: Res<Time<Real>>, mut jeu: ResMut<Jeu>, vue: Res<Vue>, mut passe: ResMut<Passe>, mut hasard: Local<Option<Hasard>>, mut attente: Local<f32>, mut trace: Local<bool>, mut derniere: Local<Option<usize>>) {
    if vue.ecran != Ecran::Editeur {
        return;
    }
    if souris.any_just_pressed([MouseButton::Left, MouseButton::Right]) {
        *trace = vue.case.is_some();
        (*derniere, *attente) = (None, 0.0);
        if *trace {
            passe.garder(&jeu.terrain);
        }
    }
    *attente -= temps.delta_secs();
    let (Some(i), Outil::Terrain(g)) = (vue.case, vue.outil) else { return };
    let droite = souris.pressed(MouseButton::Right);
    if !*trace || !(droite || souris.pressed(MouseButton::Left)) || *attente > 0.0 {
        return;
    }
    // Le clic droit fait l'inverse.
    let g = match g {
        Geste::Monter if droite => Geste::Creuser,
        Geste::Creuser if droite => Geste::Monter,
        g if g.relief() => g,
        _ if droite => Geste::Nu,
        g => g,
    };
    if !g.relief() && *derniere == Some(i) {
        return;
    }
    (*derniere, *attente) = (Some(i), 0.05);
    let h = hasard.get_or_insert_with(|| Hasard::graine(tirage()));
    let age = 30.0 + 200.0 * h.f();
    if jeu.bypass_change_detection().terrain.appliquer(g, i, PINCEAUX[vue.taille], h, age) {
        jeu.trace += 1;
    }
}

/// Montre le principe d'une leçon dès qu'elle est acquise.
fn enseigner(jeu: Res<Jeu>, mut vue: ResMut<Vue>, mut connue: Local<(u64, usize)>) {
    if *connue == (vue.partie, jeu.lecon) {
        return;
    }
    if connue.0 == vue.partie && jeu.lecon > connue.1 && vue.ecran == Ecran::Jeu {
        vue.acquise = Some(jeu.lecon - 1);
    }
    *connue = (vue.partie, jeu.lecon);
}

/// Sauvegarde chaque matin.
fn garder(jeu: Res<Jeu>, mut vue: ResMut<Vue>, marche: Res<Marche>, mut connu: Local<Option<(u64, u32)>>) {
    let matin = Some((vue.partie, jeu.jour));
    if vue.ecran != Ecran::Jeu || marche.en_cours || jeu.abri.is_none() || *connu == matin {
        return;
    }
    *connu = matin;
    match sauvegarde::ecrire(&jeu, vue.partie) {
        Ok(()) => vue.reprise = true,
        Err(e) => error!("sauvegarde impossible : {e}"),
    }
}

/// Dernière sauvegarde à la fermeture. En pleine tournée, celle du matin suffit.
fn quitter(mut fin: MessageReader<AppExit>, jeu: Res<Jeu>, vue: Res<Vue>, marche: Res<Marche>) {
    if fin.read().next().is_some()
        && vue.vivante
        && !marche.en_cours
        && let Err(e) = sauvegarde::ecrire(&jeu, vue.partie)
    {
        error!("sauvegarde impossible : {e}");
    }
}

/// Le parcours d'un joueur, à travers les vrais systèmes de clic et de clavier.
#[cfg(test)]
mod tests {
    use super::*;

    fn monde() -> App {
        let mut app = App::new();
        app.insert_resource(Jeu::nouveau(1)).insert_resource(Vue::nouvelle(1)).init_resource::<Marche>().init_resource::<Passe>().add_message::<AppExit>();
        app.init_resource::<ButtonInput<MouseButton>>().init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<Time<Real>>().add_systems(Update, (agir, jardiner, sculpter).chain());
        app
    }
    /// Clique sur une case du terrain.
    fn clic(app: &mut App, bouton: MouseButton, i: usize) {
        app.world_mut().resource_mut::<Vue>().case = Some(i);
        appuyer(app, bouton);
        app.world_mut().resource_mut::<Vue>().case = None;
    }
    fn appuyer(app: &mut App, bouton: MouseButton) {
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(bouton);
        app.update();
        let mut b = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        b.release(bouton);
        b.clear();
    }
    fn touche(app: &mut App, t: KeyCode) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(t);
        app.update();
        let mut b = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        b.release(t);
        b.clear();
    }
    /// Clique sur un bouton de l'interface.
    fn bouton(app: &mut App, a: Action) {
        let e = app.world_mut().spawn((a, Hovered(true))).id();
        appuyer(app, MouseButton::Left);
        app.world_mut().despawn(e);
    }
    /// Places possibles, les plus proches d'abord.
    fn places(app: &App, g: Genre) -> Vec<usize> {
        let j = app.world().resource::<Jeu>();
        let mut v: Vec<usize> = (0..N * N).filter(|i| j.peut_batir(g, (i % N, i / N), 0).is_ok()).collect();
        let loin = |i: usize| j.maison.minutes(i).unwrap_or(99.0);
        v.sort_by(|a, b| loin(*a).total_cmp(&loin(*b)));
        v
    }

    #[test]
    fn un_debut_de_partie_a_la_souris() {
        let mut app = monde();
        touche(&mut app, KeyCode::Space);
        assert!(!app.world().resource::<Marche>().en_cours, "rien ne part sans abri");
        touche(&mut app, KeyCode::Digit3);
        assert_eq!(app.world().resource::<Vue>().outil, Outil::Abri(Abri::Conteneur));
        touche(&mut app, KeyCode::KeyT);
        let essais: Vec<usize> = { let j = app.world().resource::<Jeu>(); (0..N * N).filter(|i| j.porte_abri(Abri::Conteneur, (i % N, i / N), 1).is_some()).collect() };
        for i in essais {
            clic(&mut app, MouseButton::Left, i);
            if app.world().resource::<Jeu>().abri.is_some() {
                break;
            }
        }
        assert_eq!(app.world().resource::<Vue>().outil, Outil::Batir(Genre::Carre));
        assert_eq!(app.world().resource::<Jeu>().abri.unwrap().2, 1, "l'abri est tourné");
        assert_eq!(app.world().resource::<Jeu>().lecon, 1, "première leçon acquise");
        for n in 1..=2 {
            touche(&mut app, KeyCode::Digit3);
            // Une place libre peut encore être refusée si elle coupe un passage.
            for i in places(&app, Genre::Carre) {
                clic(&mut app, MouseButton::Left, i);
                if app.world().resource::<Jeu>().lieux.len() == n {
                    break;
                }
            }
        }
        assert_eq!(app.world().resource::<Jeu>().lieux.len(), 2);
        assert_eq!(app.world().resource::<Vue>().outil, Outil::Observer);

        bouton(&mut app, Action::Pinceau(Some(Projet::Semer(Plante::Radis))));
        bouton(&mut app, Action::Case(3));
        bouton(&mut app, Action::Remplir);
        let bac = { let j = app.world().resource::<Jeu>(); j.lieux[1].coin };
        assert_eq!(app.world().resource::<Jeu>().tournee, [0, 1], "un chantier entre seul dans la tournée");
        clic(&mut app, MouseButton::Right, bac.1 * N + bac.0);
        assert_eq!(app.world().resource::<Jeu>().tournee, [0]);
        touche(&mut app, KeyCode::Space);
        assert!(app.world().resource::<Marche>().en_cours);
        touche(&mut app, KeyCode::KeyP);
        assert!(app.world().resource::<Vue>().pause);
        bouton(&mut app, Action::Passer);
        assert!(!app.world().resource::<Vue>().pause, "passer relance le temps");
        assert!(!app.world().resource::<Marche>().animer);
    }

    #[test]
    fn la_nuit_s_anime_se_fige_et_se_passe() {
        use std::time::Duration;
        // Compte les images de 0,1 s jusqu'au matin, avec une action à la dixième.
        let essai = |action: Option<Action>| {
            let mut app = monde();
            robot::installer(&mut app.world_mut().resource_mut::<Jeu>(), Abri::Maison);
            app.init_resource::<Time>().init_resource::<scene::Fin>().add_systems(Update, scene::marcher.after(jardiner));
            app.world_mut().spawn((scene::Jardinier, Transform::default(), Visibility::Hidden));
            touche(&mut app, KeyCode::Space);
            for n in 1..200 {
                if n == 10
                    && let Some(a) = action
                {
                    bouton(&mut app, a);
                }
                app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(100));
                app.update();
                if !app.world().resource::<Marche>().en_cours {
                    assert_eq!(app.world().resource::<Jeu>().jour, 1, "un seul jour passe");
                    return n;
                }
            }
            panic!("la nuit ne finit pas");
        };
        assert!((48..=52).contains(&essai(None)));
        assert!(essai(Some(Action::Passer)) <= 12);
    }

    #[test]
    fn construire_puis_changer_d_avis() {
        let mut app = monde();
        robot::installer(&mut app.world_mut().resource_mut::<Jeu>(), Abri::Cabane);
        for g in [Genre::Planche, Genre::Ronde, Genre::Serre, Genre::Grange, Genre::Mare, Genre::Lac, Genre::Bassin, Genre::Poulailler] {
            bouton(&mut app, Action::Outil(Outil::Batir(g)));
            let i = places(&app, g).into_iter().find(|i| {
                clic(&mut app, MouseButton::Left, *i);
                app.world().resource::<Jeu>().lieux.len() == 3
            });
            let i = i.unwrap_or_else(|| panic!("{g:?} ne se pose nulle part"));
            bouton(&mut app, Action::Outil(Outil::Batir(g)));
            clic(&mut app, MouseButton::Right, i);
            assert_eq!(app.world().resource::<Jeu>().lieux.len(), 2);
        }
        let premier = { let c = app.world().resource::<Jeu>().lieux[0].coin; c.1 * N + c.0 };
        // Démonter demande confirmation, et tout autre geste l'annule.
        clic(&mut app, MouseButton::Left, premier);
        assert_eq!(app.world().resource::<Vue>().outil, Outil::Batir(Genre::Poulailler));
        touche(&mut app, KeyCode::Digit1);
        clic(&mut app, MouseButton::Left, premier);
        bouton(&mut app, Action::Demonter);
        bouton(&mut app, Action::Pinceau(None));
        bouton(&mut app, Action::Demonter);
        assert_eq!(app.world().resource::<Jeu>().lieux.len(), 2);
        bouton(&mut app, Action::Demonter);
        assert_eq!(app.world().resource::<Jeu>().lieux.len(), 1);
        let i = { let j = app.world().resource::<Jeu>(); (0..N * N).find(|i| j.terrain.cases[*i].libre()).unwrap() };
        touche(&mut app, KeyCode::Digit2);
        clic(&mut app, MouseButton::Left, i);
        assert_eq!(app.world().resource::<Jeu>().chantier, PRIX_SENTIER);
        clic(&mut app, MouseButton::Right, i);
        assert_eq!(app.world().resource::<Jeu>().chantier, 0.0);
    }

    #[test]
    fn du_menu_au_terrain_sculpte() {
        let mut app = monde();
        bouton(&mut app, Action::Menu);
        assert_eq!(app.world().resource::<Vue>().ecran, Ecran::Menu);
        clic(&mut app, MouseButton::Left, 900);
        assert!(app.world().resource::<Jeu>().abri.is_none(), "le menu ne touche pas au terrain");
        bouton(&mut app, Action::Nouveau);
        let sols = |app: &App| app.world().resource::<Jeu>().terrain.cases.iter().filter(|c| c.sol == Sol::Eau).count();
        assert!((app.world().resource::<Jeu>().terrain.vie_moyenne() - NU).abs() < 1e-4, "le carré est nu au départ");
        bouton(&mut app, Action::Biome(Biome::Montagne));
        bouton(&mut app, Action::Outil(Outil::Terrain(Geste::Eau)));
        clic(&mut app, MouseButton::Left, 22 * N + 22);
        assert!(sols(&app) > 1);
        bouton(&mut app, Action::Annuler);
        assert_eq!(sols(&app), 0);
        bouton(&mut app, Action::Outil(Outil::Terrain(Geste::Monter)));
        clic(&mut app, MouseButton::Left, 22 * N + 22);
        assert!(app.world().resource::<Jeu>().terrain.hauteur(22 * N + 22) > 1.0);
        clic(&mut app, MouseButton::Right, 22 * N + 22);
        bouton(&mut app, Action::Hasard);
        bouton(&mut app, Action::Commencer);
        let (v, j) = (app.world().resource::<Vue>(), app.world().resource::<Jeu>());
        assert!(v.ecran == Ecran::Jeu && j.terrain.biome == Biome::Montagne && j.terrain.vie_moyenne() > 0.2);
        // Le menu garde la partie, « Continuer » la rend.
        bouton(&mut app, Action::Menu);
        bouton(&mut app, Action::Reprendre);
        assert_eq!(app.world().resource::<Vue>().ecran, Ecran::Jeu);
    }
}
