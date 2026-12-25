//! Le score : cinq axes sur vingt. Un jardin vaut autant par son équilibre que par son total.

use crate::simulation::*;

pub const AXES: [(&str, &str); 5] = [
    ("Nourriture", "Part des repas venue du jardin. Plein score à 90 %."),
    ("Terre", "Fertilité moyenne de tes bacs : compost, paillis, friches et rotations."),
    ("Eau", "Bacs qui se passent d'arrosage : paillis, fossés, mares et cuve."),
    ("Vivant", "Nombre d'espèces installées, sauvages et élevées. Plein score à huit."),
    ("Sobriété", "Rations par heure de travail. C'est là que les zones paient. Nul sous 20 % d'autonomie."),
];

const RANGS: [(f32, &str); 7] = [
    (0.0, "Touriste en tongs"),
    (20.0, "Stagiaire du râteau"),
    (32.0, "Copain des vers de terre"),
    (45.0, "Dompteur de courges"),
    (60.0, "Architecte du compost"),
    (72.0, "Grenouille honoraire"),
    (84.0, "Forêt à toi tout seul"),
];

pub fn rang(score: f32) -> &'static str {
    RANGS.iter().rev().find(|r| score >= r.0).map_or(RANGS[0].1, |r| r.1)
}

impl Jeu {
    /// Chaque axe, de 0 à 20.
    pub fn axes(&self) -> [f32; 5] {
        let bacs: Vec<&Lieu> = self.lieux.iter().filter(|b| b.fini() && b.genre.culture()).collect();
        let moyenne = |f: &dyn Fn(&Lieu) -> f32| if bacs.is_empty() { 0.0 } else { bacs.iter().map(|b| f(b)).sum::<f32>() / bacs.len() as f32 };
        let especes = Espece::TOUTES
            .iter()
            .filter(|e| self.faune.iter().any(|s| s.bete.espece == **e && s.bete.grand()) || self.lieux.iter().any(|b| b.grands(**e) > 0))
            .count();
        let heures = self.travail / 60.0;
        let sobre = if self.autonomie() < 20.0 || heures <= 0.0 { 0.0 } else { self.mange / heures / 30.0 };
        [
            self.autonomie() / 90.0,
            moyenne(&|b| 0.5 * b.richesse + 0.5 * b.azote / 100.0) / 0.85,
            // Sans aide, un bac réclame l'arrosoir environ un jour sur quatre.
            if self.annee.bacs < 4.0 { 0.0 } else { 1.0 - self.annee.arrosages / (self.annee.bacs * 0.3) },
            especes as f32 / 8.0,
            sobre,
        ]
        .map(|v| v.clamp(0.0, 1.0) * 20.0)
    }

    /// Sur 100 : moitié pour le total, moitié pour l'axe le plus faible, plus les défis de l'année.
    pub fn score(&self) -> f32 {
        let a = self.axes();
        let faible = a.iter().copied().fold(20.0, f32::min);
        ((a.iter().sum::<f32>() + faible * 5.0) * 0.46 + self.annee.defis.min(4) as f32 * 2.0).min(100.0)
    }
}
