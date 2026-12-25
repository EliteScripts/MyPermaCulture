//! Biomes : climat, végétation et couleurs.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Biome {
    Tempere,
    Mediterranee,
    Montagne,
    Tropical,
}

pub struct Climat {
    pub nom: &'static str,
    pub conseil: &'static str,
    /// Par saison : part de jours de canicule, de pluie, de gel.
    pub meteo: [[f32; 3]; 4],
    pub soif: f32,
    /// Vitesse de croissance par saison.
    pub croissance: [f32; 4],
    /// Le premier gel tue les plantes fragiles.
    pub gel: bool,
    /// Hauteur des collines, puis abondance de friche, d'arbres et de rochers.
    pub relief: f32,
    pub taches: [f32; 3],
    /// Bancs de sable.
    pub sable: usize,
}

impl Biome {
    pub const TOUS: [Self; 4] = [Self::Tempere, Self::Mediterranee, Self::Montagne, Self::Tropical];

    pub fn climat(self) -> Climat {
        match self {
            Self::Tempere => Climat {
                nom: "Tempéré",
                conseil: "Quatre vraies saisons. Il faut des réserves pour l'hiver.",
                meteo: [[0.0, 0.3, 0.0], [0.35, 0.15, 0.0], [0.0, 0.4, 0.0], [0.0, 0.1, 0.5]],
                soif: 1.0,
                croissance: [1.0, 1.0, 1.0, 0.3],
                gel: true,
                relief: 1.0,
                taches: [1.0, 1.0, 1.0],
                sable: 2,
            },
            Self::Mediterranee => Climat {
                nom: "Méditerranée",
                conseil: "Été brûlant et sec, hiver doux. L'eau et l'ombre d'abord.",
                meteo: [[0.1, 0.25, 0.0], [0.65, 0.03, 0.0], [0.1, 0.35, 0.0], [0.0, 0.35, 0.0]],
                soif: 1.25,
                croissance: [1.0, 0.9, 1.0, 0.65],
                gel: false,
                relief: 1.1,
                taches: [1.1, 0.7, 1.5],
                sable: 7,
            },
            Self::Montagne => Climat {
                nom: "Montagne",
                conseil: "Fortes pentes, saison courte. Terrasses et réserves.",
                meteo: [[0.0, 0.35, 0.0], [0.1, 0.35, 0.0], [0.0, 0.4, 0.0], [0.0, 0.05, 0.75]],
                soif: 0.8,
                croissance: [0.9, 1.05, 0.85, 0.1],
                gel: true,
                relief: 1.8,
                taches: [0.8, 1.4, 1.7],
                sable: 1,
            },
            Self::Tropical => Climat {
                nom: "Tropical humide",
                conseil: "On sème toute l'année, mais la pluie lessive et les limaces pullulent.",
                meteo: [[0.15, 0.45, 0.0], [0.15, 0.55, 0.0], [0.15, 0.45, 0.0], [0.25, 0.25, 0.0]],
                soif: 1.05,
                croissance: [1.1, 1.1, 1.1, 1.0],
                gel: false,
                relief: 0.9,
                taches: [1.3, 1.6, 0.6],
                sable: 4,
            },
        }
    }
}
