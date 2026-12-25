//! La partie en cours, dans `~/.local/share/mypermaculture/partie.json`.

use crate::{simulation::Jeu, terrain::N};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}};

/// À augmenter quand le format change : une vieille partie est alors refusée proprement.
const VERSION: u32 = 1;

#[derive(Serialize)]
struct Ecrite<'a> {
    version: u32,
    partie: u64,
    jeu: &'a Jeu,
}
#[derive(Deserialize)]
struct Relue {
    version: u32,
    partie: u64,
    jeu: Jeu,
}

/// Les tests et la démonstration ne touchent jamais à la partie du joueur.
fn dossier() -> Option<PathBuf> {
    if cfg!(any(test, feature = "demo")) {
        return None;
    }
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share"))).map(|b| b.join("mypermaculture"))
}

/// Le jeu s'appelait « Cercles & Carrés » : au premier lancement, la partie d'alors est recopiée.
pub fn adopter() {
    if let Some(d) = dossier()
        && let Err(e) = adopter_de(&d.with_file_name("cercles-et-carres"), &d)
    {
        eprintln!("ancienne partie non reprise : {e}");
    }
}

/// L'original reste en place. Un dossier déjà créé n'est jamais touché.
fn adopter_de(ancien: &Path, d: &Path) -> io::Result<()> {
    if d.exists() || !ancien.join("partie.json").is_file() {
        return Ok(());
    }
    // Le dossier n'apparaît qu'une fois complet : une copie coupée sera refaite.
    let neuf = d.with_extension("neuf");
    fs::create_dir_all(&neuf)?;
    fs::copy(ancien.join("partie.json"), neuf.join("partie.json"))?;
    fs::File::open(neuf.join("partie.json"))?.sync_all()?;
    fs::rename(neuf, d)
}

pub fn existe() -> bool {
    dossier().is_some_and(|d| d.join("partie.json").is_file())
}

/// Écrit à côté puis renomme : une coupure ne laisse jamais une partie tronquée.
pub fn ecrire(jeu: &Jeu, partie: u64) -> io::Result<()> {
    dossier().map_or(Ok(()), |d| ecrire_dans(&d, jeu, partie))
}

fn ecrire_dans(d: &Path, jeu: &Jeu, partie: u64) -> io::Result<()> {
    fs::create_dir_all(d)?;
    let neuf = d.join("partie.json.neuf");
    fs::write(&neuf, serde_json::to_vec(&Ecrite { version: VERSION, partie, jeu })?)?;
    fs::File::open(&neuf)?.sync_all()?;
    fs::rename(neuf, d.join("partie.json"))
}

pub fn relire() -> Result<(Jeu, u64), String> {
    relire_dans(&dossier().ok_or("aucune sauvegarde")?)
}

fn relire_dans(d: &Path) -> Result<(Jeu, u64), String> {
    let octets = fs::read(d.join("partie.json")).map_err(|e| e.to_string())?;
    decoder(&octets)
}

fn decoder(octets: &[u8]) -> Result<(Jeu, u64), String> {
    let r: Relue = serde_json::from_slice(octets).map_err(|e| e.to_string())?;
    let mut jeu = r.jeu;
    // Une partie d'avant l'agrandissement est posée au milieu du nouveau terrain.
    const PETIT: usize = 44;
    let t = &jeu.terrain;
    if r.version == VERSION && t.cases.len() == PETIT * PETIT && t.coins.len() == (PETIT + 1) * (PETIT + 1) && jeu.porte < PETIT * PETIT {
        jeu.agrandir(PETIT);
    }
    if r.version != VERSION || jeu.terrain.cases.len() != N * N || jeu.terrain.coins.len() != (N + 1) * (N + 1) || jeu.porte >= N * N {
        return Err("format inconnu".into());
    }
    jeu.reprendre();
    Ok((jeu, r.partie))
}

/// Une nouvelle partie commence : l'ancienne est mise de côté.
pub fn archiver() -> io::Result<()> {
    match dossier() {
        Some(d) if existe() => fs::rename(d.join("partie.json"), d.join("partie-precedente.json")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_partie_survit_au_disque() {
        let d = std::env::temp_dir().join(format!("cercles-test-{}", std::process::id()));
        for graine in [5, 6] {
            let mut jeu = Jeu::nouveau(graine);
            crate::robot::installer(&mut jeu, crate::simulation::Abri::Cabane);
            ecrire_dans(&d, &jeu, graine).unwrap();
            let (relu, partie) = relire_dans(&d).unwrap();
            assert!(partie == graine && relu.porte == jeu.porte && relu.lieux.len() == 2);
            assert_eq!(relu.maison.minutes(relu.lieux[1].acces), jeu.maison.minutes(jeu.lieux[1].acces));
        }
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "aucun fichier temporaire oublié");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn la_partie_de_l_ancien_nom_est_reprise_une_fois() {
        let racine = std::env::temp_dir().join(format!("adopter-test-{}", std::process::id()));
        let (ancien, neuf) = (racine.join("ancien"), racine.join("nouveau"));
        adopter_de(&ancien, &neuf).unwrap();
        assert!(!neuf.exists(), "rien à reprendre");
        fs::create_dir_all(&ancien).unwrap();
        fs::write(ancien.join("partie.json"), "une").unwrap();
        adopter_de(&ancien, &neuf).unwrap();
        fs::write(ancien.join("partie.json"), "deux").unwrap();
        adopter_de(&ancien, &neuf).unwrap();
        assert_eq!(fs::read_to_string(neuf.join("partie.json")).unwrap(), "une");
        assert_eq!(fs::read_to_string(ancien.join("partie.json")).unwrap(), "deux");
        assert_eq!(fs::read_dir(&racine).unwrap().count(), 2, "aucun dossier temporaire oublié");
        fs::remove_dir_all(racine).unwrap();
    }

    #[test]
    fn une_partie_sur_petit_terrain_s_agrandit() {
        // La vraie partie du joueur, si elle est là, n'est que lue.
        let fichier = std::env::var("CERCLES_VIEILLE_PARTIE").unwrap_or_default();
        let Ok(octets) = fs::read(fichier) else { return };
        let avant: serde_json::Value = serde_json::from_slice(&octets).unwrap();
        let (mut jeu, _) = decoder(&octets).unwrap();
        assert_eq!(jeu.terrain.cases.len(), N * N);
        let lieux = avant["jeu"]["lieux"].as_array().unwrap();
        assert_eq!(jeu.lieux.len(), lieux.len());
        for (k, b) in jeu.lieux.iter().enumerate() {
            assert_eq!(jeu.terrain.cases[b.coin.1 * N + b.coin.0].sol, crate::terrain::Sol::Lieu(k));
            println!("{:?} à {:?} minutes", b.genre, jeu.maison.minutes(b.acces));
        }
        (0..60).for_each(|_| jeu.finir_jour());
    }

    #[test]
    fn une_partie_abimee_est_refusee() {
        let jeu = Jeu::nouveau(5);
        let bon = serde_json::to_vec(&Ecrite { version: VERSION, partie: 5, jeu: &jeu }).unwrap();
        assert_eq!(decoder(&bon).ok().map(|r| r.1), Some(5));
        assert!(decoder(&bon[..bon.len() / 2]).is_err());
        assert!(decoder(&serde_json::to_vec(&Ecrite { version: VERSION + 1, partie: 5, jeu: &jeu }).unwrap()).is_err());
    }
}
