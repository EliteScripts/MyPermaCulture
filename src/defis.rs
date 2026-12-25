//! Un défi par saison, et l'humeur du matin.

use crate::simulation::*;
use Saison::*;

/// Défi en cours, avec les compteurs relevés à son début.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct EnCours {
    pub rang: usize,
    depart: Faits,
    pub gagne: bool,
}

pub struct Defi {
    pub titre: &'static str,
    pub but: &'static str,
    /// Dit une fois gagné.
    pub bravo: &'static str,
    saisons: &'static [Saison],
    fait: fn(&Faits) -> f32,
    pub cible: f32,
}

const DOUCES: &[Saison] = &[Printemps, Ete, Automne];
const TOUTES: &[Saison] = &[Printemps, Ete, Automne, Hiver];

pub const DEFIS: [Defi; 12] = [
    Defi { titre: "Speed dating", but: "Sème 20 cases entre plantes amies", bravo: "Le maïs et le haricot emménagent ensemble.", saisons: &[Printemps, Ete], fait: |f| f.associations as f32, cible: 20.0 },
    Defi { titre: "Couette d'hiver", but: "Paille 2 bacs", bravo: "Tes bacs ronflent déjà.", saisons: TOUTES, fait: |f| f.paillages as f32, cible: 2.0 },
    Defi { titre: "Taupe diplômée", but: "Creuse 6 cases de fossé", bravo: "La pluie a enfin trouvé où s'asseoir.", saisons: TOUTES, fait: |f| f.fosses as f32, cible: 6.0 },
    Defi { titre: "Madame Irma", but: "Devine 4 fois le temps du lendemain", bravo: "Les cirrus t'appellent par ton prénom.", saisons: TOUTES, fait: |f| f.flair as f32, cible: 4.0 },
    Defi { titre: "L'homme et la femme qui plantaient", but: "Plante 3 arbres", bravo: "Rendez-vous dans dix ans pour la sieste à l'ombre.", saisons: &[Automne, Hiver], fait: |f| f.arbres as f32, cible: 3.0 },
    Defi { titre: "Coffre-fort à graines", but: "Récolte 24 semences", bravo: "La banque, c'est toi.", saisons: DOUCES, fait: |f| f.semences as f32, cible: 24.0 },
    Defi { titre: "Chaises musicales", but: "Change de famille sur 12 cases", bravo: "Les maladies cherchent encore leur place.", saisons: DOUCES, fait: |f| f.rotations as f32, cible: 12.0 },
    Defi { titre: "Omelette party", but: "Ramasse 12 rations d'œufs", bravo: "Les poules demandent des droits d'auteur.", saisons: DOUCES, fait: |f| f.oeufs, cible: 12.0 },
    Defi { titre: "Carrosses en vue", but: "Récolte 4 courges", bravo: "Cendrillon a appelé, elle passe à minuit.", saisons: &[Ete, Automne], fait: |f| f.courges as f32, cible: 4.0 },
    Defi { titre: "Tapis vert", but: "Sème 10 cases d'engrais vert", bravo: "La terre s'est rhabillée.", saisons: DOUCES, fait: |f| f.couverts as f32, cible: 10.0 },
    Defi { titre: "Panier plein", but: "Récolte 30 plants", bravo: "Ton dos proteste, ton ventre applaudit.", saisons: DOUCES, fait: |f| f.recoltes as f32, cible: 30.0 },
    Defi { titre: "Autoroute à brouette", but: "Trace 10 cases de sentier", bravo: "Tes zones viennent de s'étirer, tes mollets te remercient.", saisons: TOUTES, fait: |f| f.sentiers as f32, cible: 10.0 },
];

impl Jeu {
    /// Défi de la saison, avec son avancement.
    pub fn avancement(&self) -> Option<(&'static Defi, f32, bool)> {
        let e = self.defi.as_ref()?;
        let d = DEFIS.get(e.rang)?;
        Some((d, ((d.fait)(&self.faits) - (d.fait)(&e.depart)).max(0.0), e.gagne))
    }

    pub(crate) fn proposer_defi(&mut self) {
        if self.defi.is_some() {
            return;
        }
        let saison = self.saison();
        // Pas d'œufs à demander à qui n'a pas de poules.
        let poules = self.lieux.iter().any(|b| b.compte(Espece::Poule) > 0);
        let choix: Vec<usize> = (0..DEFIS.len()).filter(|i| DEFIS[*i].saisons.contains(&saison) && (poules || DEFIS[*i].titre != "Omelette party")).collect();
        let rang = choix[(self.hasard.f() * choix.len() as f32) as usize];
        self.defi = Some(EnCours { rang, depart: self.faits.clone(), gagne: false });
    }

    pub(crate) fn suivre_defi(&mut self) {
        let Some((d, fait, false)) = self.avancement() else { return };
        if fait < d.cible {
            return;
        }
        if let Some(e) = &mut self.defi {
            e.gagne = true;
        }
        self.annee.defis += 1;
        self.compost += 1.0;
        self.paille = (self.paille + 1.0).min(self.paille_max());
        self.journal.push(format!("Défi réussi ! {} +1 compost, +1 paille.", d.bravo));
    }

    /// Une phrase par matin, tirée de ce qui se passe vraiment au jardin.
    pub(crate) fn humeur(&self) -> String {
        let mut v: Vec<&str> = match self.meteo {
            Meteo::Doux => vec!["Temps parfait pour parler aux salades.", "Un ver de terre a dit bonjour. Ou au revoir, difficile à savoir."],
            Meteo::Pluie => vec!["Il pleut : ton arrosoir prend un jour de congé.", "Les limaces ont sorti leurs bottes. Enfin, leur botte."],
            Meteo::Canicule => vec!["Il fait si chaud que les poules pondent des œufs durs.", "Même l'ombre cherche de l'ombre."],
            Meteo::Gel => vec!["Il gèle. Le poireau, lui, fait semblant de rien.", "Le sol dort. Chut."],
            Meteo::Couvert => vec!["Ciel gris : la terre sèche moins, le moral aussi.", "Le soleil a pris un RTT."],
            Meteo::Orage => vec!["Ça gronde. Ce n'est pas ton ventre, pour une fois.", "Orage : tes fossés vont enfin servir à quelque chose."],
        };
        if self.faune.iter().any(|s| s.bete.espece == Espece::Renard) {
            v.push("Un renard rôde. Il dit qu'il est végétarien.");
        }
        if self.lieux.iter().any(|b| b.ravageurs > 60.0) {
            v.push("Les limaces ont laissé un avis cinq étoiles sur tes bacs.");
        }
        if self.compost > 8.0 {
            v.push("Ton compost est si beau qu'il mériterait un prénom.");
        }
        if self.cave < BESOIN {
            v.push("La cave résonne. Ce n'est pas bon signe.");
        }
        v[self.jour as usize * 7 % v.len()].into()
    }
}
