//! Le carnet : quinze leçons, chacune un principe de permaculture à éprouver soi-même.

use crate::{simulation::*, terrain::*};

pub struct Lecon {
    pub titre: &'static str,
    /// Ce qu'il faut faire, en une ligne.
    pub but: &'static str,
    /// Le principe, dévoilé une fois l'objectif atteint.
    pub principe: &'static str,
    /// Avancement et cible.
    pub mesure: fn(&Jeu) -> (f32, f32),
}

/// Paires d'ouvrages finis vérifiant une condition.
fn paires(j: &Jeu, f: impl Fn(&Lieu, &Lieu) -> bool) -> f32 {
    j.lieux.iter().filter(|a| a.fini() && a.genre.culture() && j.lieux.iter().any(|b| b.fini() && f(a, b))).count() as f32
}

pub const LECONS: [Lecon; 15] = [
    Lecon {
        titre: "Observer d'abord",
        but: "Choisis où poser ton abri",
        principe: "On observe avant d'agir : pente, eau, ombre, passages. L'emplacement du premier abri décide de tous les trajets à venir.",
        mesure: |j| (j.abri.is_some() as u8 as f32, 1.0),
    },
    Lecon {
        titre: "Les zones",
        but: "Termine deux bacs en zone 1",
        principe: "Ce qu'on visite chaque jour va près de la porte, ce qui se débrouille seul va loin. Les cercles mesurent ton effort, pas la distance.",
        mesure: |j| (j.lieux.iter().filter(|b| b.fini() && b.genre.culture() && j.maison.minutes(b.acces).is_some_and(|m| zone(m) == 1)).count() as f32, 2.0),
    },
    Lecon {
        titre: "Les associations",
        but: "Sème 12 cases entre plantes amies",
        principe: "Maïs, haricot et courge se complètent : un tuteur, un apport d'azote, un sol couvert. Mélanger freine aussi les ravageurs.",
        mesure: |j| (j.faits.associations as f32, 12.0),
    },
    Lecon {
        titre: "Nourrir le sol",
        but: "Apporte 2 fois du compost",
        principe: "On nourrit la terre, pas la plante. Le compost rend ce que la récolte a pris et fait vivre vers, champignons et bactéries.",
        mesure: |j| (j.faits.composts as f32, 2.0),
    },
    Lecon {
        titre: "Couvrir la terre",
        but: "Sème 8 cases d'engrais vert",
        principe: "Un sol nu s'érode, sèche et meurt. Une couverture végétale garde l'eau et relance la vie, qui gagne ensuite de proche en proche.",
        mesure: |j| (j.faits.couverts as f32, 8.0),
    },
    Lecon {
        titre: "Garder l'eau",
        but: "Termine un point d'eau près d'un bac",
        principe: "L'eau se ralentit, s'étale et s'infiltre. Une mare tempère l'air autour d'elle et abrite la vie.",
        mesure: |j| (paires(j, |a, b| b.genre.eau() && a.ecart(b) < 4.0), 1.0),
    },
    Lecon {
        titre: "Les auxiliaires",
        but: "4 grenouilles ou oiseaux près d'un bac",
        principe: "Un ravageur est un repas qui attend son prédateur. Offre le gîte, et l'équilibre se fait sans traitement.",
        mesure: |j| {
            let aides = |b: &Lieu| {
                let grenouilles: usize = j.lieux.iter().filter(|v| b.ecart(v) < 7.0).map(|v| v.grands(Espece::Grenouille)).sum();
                grenouilles + oiseaux_pres(&j.faune, b, 8.0)
            };
            (j.lieux.iter().filter(|b| b.fini() && b.genre.culture()).map(aides).max().unwrap_or(0) as f32, 4.0)
        },
    },
    Lecon {
        titre: "Les semences",
        but: "Récolte 16 semences",
        principe: "Laisser quelques pieds finir leur cycle, c'est l'indépendance. D'année en année, la lignée s'adapte à ton terrain.",
        mesure: |j| (j.faits.semences as f32, 16.0),
    },
    Lecon {
        titre: "La rotation",
        but: "Change de famille sur 10 cases",
        principe: "Chaque famille puise à sa façon et attire ses propres maladies. Tourner repose la terre et brouille les pistes.",
        mesure: |j| (j.faits.rotations as f32, 10.0),
    },
    Lecon {
        titre: "Penser en étages",
        but: "Plante 6 arbres",
        principe: "Une forêt produit sans labour ni engrais : arbres, arbustes, herbes et racines partagent la lumière. On plante pour dans dix ans.",
        mesure: |j| (j.faits.arbres as f32, 6.0),
    },
    Lecon {
        titre: "Boucler les cycles",
        but: "Poulailler ou bassin contre un bac",
        principe: "Le déchet de l'un est la ressource de l'autre : le fumier et l'eau des poissons nourrissent le bac voisin, sans transport.",
        mesure: |j| (paires(j, |a, b| matches!(b.genre, Genre::Poulailler | Genre::Bassin) && !b.animaux.is_empty() && a.ecart(b) < 4.0), 1.0),
    },
    // Les trois suivantes ont été glissées avant la dernière : les vieilles parties gardent leur rang.
    Lecon {
        titre: "Creuser pour garder l'eau",
        but: "Creuse 6 cases de fossé",
        principe: "Une baissière suit la courbe de niveau : elle arrête le ruissellement et laisse l'eau s'infiltrer. Son effet dépend beaucoup du sol.",
        mesure: |j| (j.faits.fosses as f32, 6.0),
    },
    Lecon {
        titre: "Le paillis",
        but: "Paille 2 bacs",
        principe: "En forêt, le sol n'est jamais nu. Le paillis limite l'évaporation et nourrit la terre en se décomposant.",
        mesure: |j| (j.faits.paillages as f32, 2.0),
    },
    Lecon {
        titre: "Lire le ciel",
        but: "Devine 3 fois le temps du lendemain",
        principe: "Cirrus, puis voile, puis gris : un front chaud s'annonce par étages. Le ciel donne des indices, jamais des promesses.",
        mesure: |j| (j.faits.flair as f32, 3.0),
    },
    Lecon {
        titre: "L'autonomie",
        but: "Couvre 60 % des repas sur une année",
        principe: "Un bon système donne plus et demande moins chaque année. Le jardinier devient surtout un observateur.",
        mesure: |j| (if j.bilan { j.autonomie() } else { j.autonomie() * j.jours_comptes() / ANNEE as f32 }, 60.0),
    },
];

impl Jeu {
    /// Valide les leçons acquises, dans l'ordre. Rend `true` si l'une vient de l'être.
    pub fn apprendre(&mut self) -> bool {
        let Some(l) = LECONS.get(self.lecon) else { return false };
        let (fait, cible) = (l.mesure)(self);
        if fait < cible {
            return false;
        }
        self.lecon += 1;
        self.compost += 1.0;
        self.semences.iter_mut().for_each(|s| *s += 3);
        self.journal.push(format!("Leçon acquise : {}. +3 semences de chaque, +1 compost.", l.titre));
        true
    }
}
