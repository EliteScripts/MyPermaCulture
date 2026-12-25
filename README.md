# MyPermaCulture

**Un jeu pour apprendre la permaculture en faisant renaître un carré de terre épuisée.**
Écrit en Rust avec Bevy 0.20, en 3D, en français.

![Le potager en été, autour d'une maison de pierre](docs/images/jardin-ete.jpg)

La ressource rare n'est pas l'argent, c'est le temps de marche. Ce que tu visites chaque jour va près de la porte,
ce qui se débrouille seul part au loin : ce sont les **cercles**. Tes cultures, elles, tiennent dans des **carrés**.

- **Un écosystème simulé** : l'eau ruisselle selon la pente, le sol vit ou s'épuise, la mousse gagne l'ombre,
  les friches deviennent bois.
- **Des bêtes suivies une par une** : lapins, renards, hérissons, oiseaux, abeilles, poules, canards, poissons et
  grenouilles naissent, mangent, vieillissent et meurent.
- **Un ciel à lire** : dix genres de nuages annoncent le temps du lendemain, et tu peux parier dessus.
- **Quinze leçons à éprouver**, un défi par saison, un score sur cinq axes chaque année.
- **Quatre biomes** à sculpter ou à tirer au hasard : tempéré, méditerranée, montagne, tropical humide.

| | |
|---|---|
| ![Le menu](docs/images/menu.jpg) | ![Les zones colorées selon le temps de marche](docs/images/zones.jpg) |
| ![La fiche d'un bac et la journée à composer](docs/images/potager.jpg) | ![L'automne en climat tempéré](docs/images/automne.jpg) |
| ![L'hiver en montagne](docs/images/montagne-hiver.jpg) | ![La nuit, lanterne allumée](docs/images/nuit.jpg) |

## Jouer

Il faut [Rust](https://rustup.rs) (édition 2024) et, sous Linux, les
[bibliothèques demandées par Bevy](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

```sh
git clone https://github.com/EliteScripts/MyPermaCulture
cd MyPermaCulture
cargo run
```

La première compilation prend plusieurs minutes. Au lancement, le décor met quelques secondes à se préparer.
Sur une GTX 1060 en 1920 × 1040, compter 30 à 40 images par seconde ; si l'image saccade ou si la machine chauffe,
le menu propose « Image : rapide ». Le jeu n'a été essayé que sous Linux, et il n'a pas encore de son.

## Déroulé

1. **Menu** : continuer, nouveau terrain, commandes, qualité d'image.
2. **Éditeur** : quatre biomes, un carré de 96 cases de côté à sculpter (relief, prairie, friche, arbres, rochers, eau) ou à tirer au hasard.
3. **Partie** : poser son abri, ouvrir des chantiers, cultiver. Quinze leçons, chacune un principe à
   éprouver, un défi par saison et un score chaque année.

Une partie commencée sur l'ancien petit terrain (44 cases) est agrandie à l'ouverture, ouvrages compris.

La partie est écrite chaque matin et en quittant, dans `~/.local/share/mypermaculture/partie.json`.
Une partie commencée sous l'ancien nom du jeu, « Cercles & Carrés », y est recopiée au premier lancement.
En commencer une autre garde l'ancienne sous `partie-precedente.json`.

## Principe

- **Chantiers** : tout prend du temps à construire. Un ouvrage avance à chaque visite, l'abri avec le temps
  libre ; d'ici là, on campe.
- **Vie du sol** : la terre nue est brune et stérile. Elle verdit de proche en proche depuis l'eau, les arbres,
  les friches et les engrais verts ; les animaux suivent.
- **Abri** : cabane, maison ou conteneur. Il fixe les minutes disponibles, la cave et le centre des cercles.
- **Cercles** : les zones 1 à 5 suivent le temps de marche depuis la porte. Un sentier les étire,
  une friche ou un lac les resserre.
- **Relief** : monter coûte du temps, un sentier divise l'effort par deux. Les hauteurs sèchent, les creux
  restent frais. Un ouvrage se pose en terrasse si la pente est modérée.
- **Dilemme** : la terre des prés est épuisée, celle des friches est vivante mais lente à atteindre.
- **Calendrier** : 12 mois de 4 jours, de mars à février, en roue : une perle par jour, mars en haut.
  Point ocre au dehors : récolte prévue. Point rose au dedans : éclosion.

| Ouvrage | Minutes | Rôle |
|---|---|---|
| Bac au sol | 20 | 4 × 4 cases à même la terre : garde l'eau, plaît aux limaces |
| Bac surélevé | 45 | 4 × 4 cases, chauffe tôt au printemps, sèche plus vite |
| Butte ronde | 55 | 12 cases en cercle, se nourrit seule, sèche un quart moins vite hors climat méditerranéen |
| Serre | 120 | 6 × 2 cases, prolonge la saison ; à arroser, et à ouvrir quand il fait chaud. Une seule |
| Grange | 120 | Cave et paille au sec, cuve de toit qui arrose les bacs voisins. Une seule |
| Mare | 70 | Grenouilles contre les limaces, fraîcheur, quelques poissons et canards |
| Lac | 240 | Grand vivier autonome, mais il faut le contourner |
| Aquaculture | 100 | Poissons à nourrir, eau qui enrichit les bacs voisins |
| Poulailler | 90 | Œufs et fumier, à nourrir |

Chaque ouvrage a une zone conseillée, sans pénalité : le temps de marche s'en charge.

## Écosystème

- **Eau du sol** : la pluie ruisselle selon la pente. Un sol vivant la freine, un fossé la retient et la rend
  à ses voisines, le sable la laisse filer.
- **Mousse** : elle pousse à l'ombre et au frais, garde l'eau et prépare la terre.
- **Paillis** : la paille vient du maïs et des friches fauchées. Elle limite la soif et nourrit le bac.
- **Ciel** : les dix genres de nuages. Celui du jour annonce le lendemain, juste cinq fois sur six ; on peut parier.
- **Orage** : il remplit fossés et cuve, mais sa grêle hache quelques plants.

## Score

Cinq axes sur vingt : nourriture, terre, eau, vivant, sobriété. L'axe le plus faible compte pour moitié, et
les défis ajoutent jusqu'à 8 points. Le détail est dans `score.rs`.

## Cycles de vie

- **Plantes** : graine, levée, feuilles, fleur, fruit, semence, mort. Semer coûte une semence ; un pied
  gardé en graine en rend 24. Un pied oublié meurt, nourrit le sol et peut se ressemer.
- **Animaux** : suivis un par un, avec sexe, âge et durée de vie. Œuf, jeune, adulte, vieux, mort.
  Il faut un couple adulte, nourri, au printemps ou en été. La pêche laisse six reproducteurs.
- **Lapins** (friches) : broutent les jeunes plants ; une clôture à 12 minutes les arrête.
- **Renard** (friches) : seul, il régule les lapins et vole des poules sans clôture.
- **Hérissons** (friches) : sortent la nuit, mangent les limaces, dorment l'hiver.
- **Abeilles sauvages** (arbres) : grossissent les courges.
- **Oiseaux** (arbres) : mangent les limaces, picorent parfois un semis.
- **Végétation sauvage** : l'herbe s'embroussaille, la friche devient bois, les vieux arbres tombent.

## Commandes

| Commande | Effet |
|---|---|
| 1, 2, 3, 4 | Au début : choisir l'abri. Ensuite : jardiner, tracer un sentier, construire, terrain |
| T | Tourner le bâtiment à poser |
| Clic gauche | Poser, ouvrir un ouvrage, peindre les cases |
| Clic droit | Ajouter à la tournée ; retirer un sentier du jour ou un chantier neuf ; dans l'éditeur, faire l'inverse |
| Espace | Partir en tournée ; pendant la marche, finir tout de suite |
| V | Colorer le terrain par zone, avec la légende |
| P | Pause : fige la marche, les bêtes et le soleil |
| J | Nuits animées ou passées |
| R | Reprendre la tournée d'hier |
| C, Échap | Carnet ; fermer, puis menu |
| ZQSD, A et E, molette | Déplacer la vue, la tourner, zoomer |

Les règles, sans rendu, sont dans `simulation.rs`, `biomes.rs`, `lecons.rs`, `plantes.rs`,
`animaux.rs`, `faune.rs`, `ciel.rs`, `score.rs`, `defis.rs` et `terrain.rs`.

Le rendu : `scene.rs` (caméra, lumière, animation), `sol.rs` (relief fin, eau, herbe), `flore.rs` (arbres et
plantes), `ouvrages.rs` (bâtiments et légumes), `betes.rs` (animaux et jardinier), `matiere.rs` et `nuanceurs/`
(matières et shaders), `icones.rs`. Les photos et modèles d'`assets/nature` viennent de Poly Haven (CC0, voir
`ORIGINE.md`) et sont préparés par `outils/forge.py`, dans Blender. Le dossier `assets` doit rester à côté du programme.


`cargo run --features demo` joue une année seul (`CERCLES_DEMO_DIR` : dossier des captures ;
autres réglages en tête de `demo.rs`).

## Crédits

Photos et modèles de nature : [Poly Haven](https://polyhaven.com), CC0 (liste dans `assets/nature/ORIGINE.md`).
Police : Barlow Condensed, sous licence SIL OFL (`assets/polices/OFL.txt`).

## Licence

Code sous licence [MIT](LICENSE). Les images, modèles et polices gardent leur propre licence, indiquée ci-dessus.
