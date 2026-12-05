//! Rencontres enregistrées : un dossier par rencontre dans Musique/Tour de table, tout reste en local.
//!
//! ```text
//! Musique/Tour de table/2026-10-30-rencontre-ca-mensuel/
//!   rencontre.json     transcription complète (sauvée après chaque segment)
//!   index-audio.json   blocs audio d'environ 2 minutes, par point (voir `audio::blocs`)
//!   00-hors-point/passage-01/bloc-001-salle.wav …
//! ```
//!
//! Les rencontres d'avant les blocs gardent salle.wav, distance.wav ou reunion.wav tels quels.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::agenda::Point;
use crate::nettoyage::Nettoyage;
use crate::stt::Segment;

/// Version du format des dossiers de rencontre (`rencontre.json` et `index-audio.json`), décrit dans
/// `docs/format-des-fichiers.md`. À augmenter dès que ce qu'on écrit change (champ ajouté, sens d'une valeur), avec
/// un exemple de l'ancien format dans les tests (`formats_precedents`) : une version plus ancienne de Tour de table
/// ignorerait le nouveau champ et l'effacerait en réécrivant le fichier. Elle laisse donc de côté tout fichier d'un
/// format plus récent que le sien (`list`, `blocs::lire_index`) et ne le réécrit jamais (`save`).
pub const FORMAT: u32 = 1;

/// Avis d'un fichier écrit par une version plus récente de Tour de table.
pub const PLUS_RECENTE: &str = "enregistrée par une version plus récente de Tour de table : mettez l'application à jour pour l'ouvrir";

/// Le numéro écrit est toujours celui de cette version : un fichier plus récent n'est jamais réécrit.
pub fn format_ecrit<S: serde::Serializer>(_: &u32, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_u32(FORMAT)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meeting {
    /// Format du fichier (`FORMAT`) : absent (0) des rencontres d'avant la 0.6.
    #[serde(default, serialize_with = "format_ecrit")]
    pub format: u32,
    pub id: String,
    /// Nom du dossier dans `config::meetings_dir()`, fixé à la création : renommer la rencontre ne
    /// renomme pas son dossier. Absent des rencontres d'avant la 0.1.2 ; `list` le complète.
    #[serde(default)]
    pub dossier: String,
    pub title: String,
    pub started_at: DateTime<Local>,
    pub duration_s: u64,
    pub model: String,
    pub segments: Vec<Segment>,
    /// Compte rendu (ou résumé, sans ordre du jour) rédigé par le modèle local.
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub agenda: Option<Agenda>,
    /// Découpage de la rencontre par point de l'ordre du jour, dans l'ordre chronologique.
    #[serde(default)]
    pub periodes: Vec<Periode>,
    /// Transcription nettoyée (voir `nettoyage`) ; `segments` reste la transcription brute.
    #[serde(default)]
    pub nettoyage: Option<Nettoyage>,
    /// Pauses de l'enregistrement, dans l'ordre chronologique.
    #[serde(default)]
    pub pauses: Vec<Pause>,
    /// Arrêtée par une panne (plantage, coupure de courant) : la fiche offre « Poursuivre la rencontre ».
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrompue: bool,
    /// Voix reconnues après la transcription (voir `voix`) : absentes des rencontres d'avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voix: Option<crate::voix::Voix>,
    /// Temps de traitement sur l'ordinateur, par étape : absents des rencontres d'avant.
    #[serde(default, skip_serializing_if = "Temps::vide")]
    pub temps: Temps,
}

/// Temps de traitement d'une rencontre, en secondes, par étape. La transcription d'un enregistrement ne compte que la
/// fin, après « Arrêter » (le reste se fait pendant la rencontre). Une étape interrompue puis reprise additionne ses
/// parties ; un compte rendu rédigé de nouveau remplace le temps du précédent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Temps {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcription_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nettoyage_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compte_rendu_s: Option<u64>,
    /// Reconnaissance des voix : faite quand l'ordinateur est libre, parfois bien plus tard ; hors du total.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voix_s: Option<u64>,
}

impl Temps {
    pub fn vide(&self) -> bool {
        *self == Self::default()
    }

    /// Ajoute `duree` à une étape.
    pub fn ajouter(etape: &mut Option<u64>, duree: std::time::Duration) {
        *etape = Some(etape.unwrap_or(0) + duree.as_secs_f64().round() as u64);
    }

    /// Total de la chaîne (transcription, nettoyage, compte rendu), sans les voix ; `None` si aucune étape n'est connue.
    pub fn total_s(&self) -> Option<u64> {
        let etapes = [self.transcription_s, self.nettoyage_s, self.compte_rendu_s];
        etapes.iter().any(Option::is_some).then(|| etapes.iter().flatten().sum())
    }
}

/// Ordre du jour déposé avant ou après la rencontre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Agenda {
    /// Nom du document d'origine (ou « Saisi à la main »).
    pub file: String,
    pub text: String,
    /// Points reconnus dans `text` à l'attachement, modifiables par l'utilisateur.
    #[serde(default)]
    pub points: Vec<Point>,
}

impl Agenda {
    pub fn new(file: String, text: String) -> Self {
        let points = crate::agenda::points(&text);
        Self { file, text, points }
    }
}

/// Intervalle de la rencontre consacré à un point. Les horodatages sont sur l'horloge des
/// segments (`Segment::start_ms`, échantillons alignés du recorder).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Periode {
    /// Indice dans `Agenda::points` ; `None` : hors point.
    pub point: Option<usize>,
    pub debut_ms: u64,
    /// `None` tant que la période est en cours.
    #[serde(default)]
    pub fin_ms: Option<u64>,
    #[serde(default)]
    pub declenchement: Declenchement,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Declenchement {
    /// Bouton ou raccourci.
    #[default]
    Manuel,
    /// Détecté dans la parole.
    Auto,
}

/// Pause de l'enregistrement : rien n'est capté, donc ni transcrit ni conservé, de `debut_ms` à
/// `fin_ms` (horloge des segments). L'audio de la pause est du silence : l'horloge ne s'arrête pas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pause {
    pub debut_ms: u64,
    /// `None` tant que la pause dure.
    #[serde(default)]
    pub fin_ms: Option<u64>,
}

/// Paragraphe d'export : début, source, voix (si les voix sont reconnues) et texte.
type Paragraphe = (u64, crate::audio::Source, Option<u16>, String);

/// Paragraphes coupés à chaque changement de voix (affichage, exports) ou seulement de source
/// (texte lu par le compte rendu, inchangé tant que les voix n'y ont pas été mesurées).
#[derive(Clone, Copy, PartialEq)]
pub enum Decoupe {
    ParVoix,
    ParSource,
}

/// Durée maximale d'un paragraphe de transcription : une seule voix (« Réunion ») donnerait sinon
/// un seul paragraphe, avec une seule heure, et le compte rendu n'aurait aucun repère de temps.
const PARAGRAPHE_MAX_MS: u64 = 60_000;

/// Titre donné à une rencontre qu'on n'a pas encore nommée.
const TITRE_PAR_DEFAUT: &str = "Rencontre du %Y-%m-%d à %H h %M";

impl Meeting {
    pub fn new(model: &str) -> Self {
        Self::nouvelle(model, None, Local::now())
    }

    /// Rencontre au titre et à la date donnés (import d'un enregistrement) ; le nom du dossier
    /// en découle et ne changera plus.
    pub fn nouvelle(model: &str, titre: Option<String>, started_at: DateTime<Local>) -> Self {
        Self::nouvelle_dans(&crate::config::meetings_dir(), model, titre, started_at)
    }

    fn nouvelle_dans(racine: &Path, model: &str, titre: Option<String>, started_at: DateTime<Local>) -> Self {
        let title = titre.unwrap_or_else(|| started_at.format(TITRE_PAR_DEFAUT).to_string());
        Self {
            format: FORMAT,
            id: Local::now().format("%Y-%m-%d_%H-%M-%S").to_string(),
            dossier: nom_dossier(racine, &started_at, &title),
            title,
            started_at,
            duration_s: 0,
            model: model.to_string(),
            segments: Vec::new(),
            summary: None,
            agenda: None,
            periodes: Vec::new(),
            nettoyage: None,
            pauses: Vec::new(),
            interrompue: false,
            voix: None,
            temps: Temps::default(),
        }
    }

    /// Dossier nommé d'après le fichier de l'ordre du jour, s'il y en a un : « 20260708-Oj-Comité
    /// économique.pdf » donne `AAAA-MM-JJ-rencontre-comite-economique`. À appeler avant que le
    /// dossier soit créé : son nom ne change plus ensuite.
    pub fn nommer_d_apres(&mut self, agenda: Option<&Agenda>) {
        self.nommer_dans(&crate::config::meetings_dir(), agenda);
    }

    fn nommer_dans(&mut self, racine: &Path, agenda: Option<&Agenda>) {
        if let Some(nom) = agenda.and_then(|a| nom_de_l_ordre_du_jour(&a.file)) {
            self.dossier = nom_dossier(racine, &self.started_at, &nom);
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.dir_dans(&crate::config::meetings_dir())
    }

    fn dir_dans(&self, racine: &Path) -> PathBuf {
        // Jamais la racine elle-même : on y supprime parfois le dossier de la rencontre.
        racine.join(if self.dossier.is_empty() { &self.id } else { &self.dossier })
    }

    pub fn save(&self) -> Result<()> {
        self.save_dans(&crate::config::meetings_dir())
    }

    fn save_dans(&self, racine: &Path) -> Result<()> {
        if self.format > FORMAT {
            anyhow::bail!("« {} » {PLUS_RECENTE}", self.title);
        }
        let dir = self.dir_dans(racine);
        std::fs::create_dir_all(&dir)?;
        ecrire_durable(&dir.join("rencontre.json"), &serde_json::to_vec_pretty(self)?).context("Sauvegarde de la rencontre")
    }

    /// Insère en gardant l'ordre chronologique (les deux sources sont
    /// transcrites dans l'ordre où leurs énoncés se terminent).
    pub fn insert(&mut self, seg: Segment) {
        let pos = self.segments.partition_point(|s| s.start_ms <= seg.start_ms);
        self.segments.insert(pos, seg);
    }

    /// Fin du texte transcrit, donnée comme contexte à Whisper.
    pub fn recent_text(&self) -> String {
        let mut v: Vec<&str> = self.segments.iter().rev().take(4).map(|s| s.text.as_str()).collect();
        v.reverse();
        v.join(" ")
    }

    /// Point de la période en cours, s'il y en a une.
    pub fn point_actif(&self) -> Option<usize> {
        self.periodes.last().filter(|p| p.fin_ms.is_none()).and_then(|p| p.point)
    }

    /// Ferme la période en cours et, pour `Some(point)`, en ouvre une nouvelle à `ms`.
    /// Revenir sur un point déjà traité ouvre une nouvelle période.
    pub fn debuter_point(&mut self, point: Option<usize>, ms: u64, declenchement: Declenchement) {
        if point.is_some() && point == self.point_actif() {
            return;
        }
        self.fermer_periode(ms);
        if point.is_some() {
            self.periodes.push(Periode { point, debut_ms: ms, fin_ms: None, declenchement });
        }
    }

    pub fn fermer_periode(&mut self, ms: u64) {
        if let Some(p) = self.periodes.last_mut().filter(|p| p.fin_ms.is_none()) {
            p.fin_ms = Some(ms.max(p.debut_ms));
        }
    }

    pub fn en_pause(&self) -> bool {
        self.pauses.last().is_some_and(|p| p.fin_ms.is_none())
    }

    pub fn debuter_pause(&mut self, ms: u64) {
        if !self.en_pause() {
            self.pauses.push(Pause { debut_ms: ms, fin_ms: None });
        }
    }

    pub fn fermer_pause(&mut self, ms: u64) {
        if let Some(p) = self.pauses.last_mut().filter(|p| p.fin_ms.is_none()) {
            p.fin_ms = Some(ms.max(p.debut_ms));
        }
    }

    /// « 00:45:10 à 00:52:00 » pour chaque pause, sur une ligne ; `None` sans pause.
    pub fn liste_pauses(&self) -> Option<String> {
        let v: Vec<String> = self
            .pauses
            .iter()
            .map(|p| match p.fin_ms {
                Some(f) => format!("{} à {}", clock(p.debut_ms), clock(f)),
                None => format!("à partir de {}", clock(p.debut_ms)),
            })
            .collect();
        (!v.is_empty()).then(|| v.join(", "))
    }

    /// Point dont la période contient `start_ms` (la plus récente, si elles se chevauchent).
    pub fn point_de(&self, start_ms: u64) -> Option<usize> {
        self.periodes
            .iter()
            .rev()
            .find(|p| p.debut_ms <= start_ms && p.fin_ms.is_none_or(|f| start_ms < f))
            .and_then(|p| p.point)
    }

    /// Temps passé sur un point, période en cours comprise (jusqu'à `maintenant_ms`).
    pub fn duree_point(&self, point: usize, maintenant_ms: u64) -> u64 {
        self.periodes
            .iter()
            .filter(|p| p.point == Some(point))
            .map(|p| p.fin_ms.unwrap_or(maintenant_ms).saturating_sub(p.debut_ms))
            .sum()
    }

    /// Segments regroupés par suites consécutives d'un même point, dans l'ordre chronologique :
    /// un point repris plus tard forme un nouveau groupe.
    pub fn segments_par_point(&self) -> Vec<(Option<usize>, Vec<&Segment>)> {
        let mut out: Vec<(Option<usize>, Vec<&Segment>)> = Vec::new();
        for s in &self.segments {
            let point = self.point_de(s.start_ms);
            match out.last_mut() {
                Some((p, v)) if *p == point => v.push(s),
                _ => out.push((point, vec![s])),
            }
        }
        out
    }

    /// Intertitre d'un point : « 2.1. Budget », ou « Hors point ».
    pub fn intertitre(&self, point: Option<usize>) -> String {
        match point {
            None => "Hors point".into(),
            Some(i) => match self.agenda.as_ref().and_then(|a| a.points.get(i)) {
                Some(p) => format!("{}. {}", p.numero, p.titre),
                None => format!("Point {}", i + 1),
            },
        }
    }

    /// Adapte les périodes à une modification des points : `f` donne le nouvel indice d'un
    /// point, ou `None` s'il a été supprimé (ses périodes passent hors point).
    pub fn renumeroter_periodes(&mut self, f: impl Fn(usize) -> Option<usize>) {
        for p in &mut self.periodes {
            p.point = p.point.and_then(&f);
        }
        for p in self.nettoyage.iter_mut().flat_map(|n| &mut n.phrases) {
            p.point = p.point.and_then(&f);
        }
    }

    /// Groupes à intertitrer (aucun tant que la rencontre n'est pas découpée par point).
    fn groupes(&self) -> Vec<(Option<String>, Vec<&Segment>)> {
        if self.periodes.is_empty() {
            return vec![(None, self.segments.iter().collect())];
        }
        self.segments_par_point().into_iter().map(|(p, v)| (Some(self.intertitre(p)), v)).collect()
    }

    /// Voix qui parle le plus entre `debut_ms` et `fin_ms`, si les voix sont reconnues.
    pub fn voix_entre(&self, debut_ms: u64, fin_ms: u64) -> Option<u16> {
        self.voix.as_ref().and_then(|v| v.voix_entre(debut_ms, fin_ms))
    }

    /// Nom affiché d'un paragraphe : la voix si elle est connue, sinon la source.
    pub fn locuteur(&self, source: crate::audio::Source, voix: Option<u16>) -> String {
        match (voix, &self.voix) {
            (Some(n), Some(v)) => v.nom(n),
            _ => source.label().to_string(),
        }
    }

    /// Regroupe les segments consécutifs d'une même source (et d'une même voix, selon
    /// `decoupe`) en paragraphes d'au plus [`PARAGRAPHE_MAX_MS`].
    fn paragraphs(&self, segments: &[&Segment], decoupe: Decoupe) -> Vec<Paragraphe> {
        let mut out: Vec<Paragraphe> = Vec::new();
        for s in segments {
            let voix = if decoupe == Decoupe::ParVoix { self.voix_entre(s.start_ms, s.end_ms) } else { None };
            match out.last_mut() {
                Some((debut, src, v, text)) if *src == s.source && *v == voix && s.start_ms < *debut + PARAGRAPHE_MAX_MS => {
                    text.push(' ');
                    text.push_str(&s.text);
                }
                _ => out.push((s.start_ms, s.source, voix, s.text.clone())),
            }
        }
        out
    }

    /// Paragraphes de la transcription nettoyée, par suites consécutives d'un même point : les
    /// phrases consécutives d'une même source sont réunies, en paragraphes d'au plus [`PARAGRAPHE_MAX_MS`].
    fn groupes_nettoyes(&self, decoupe: Decoupe) -> Vec<(Option<usize>, Vec<Paragraphe>)> {
        let mut out: Vec<(Option<usize>, Vec<Paragraphe>)> = Vec::new();
        for p in self.nettoyage.iter().flat_map(|n| &n.phrases) {
            if out.last().is_none_or(|(point, _)| *point != p.point) {
                out.push((p.point, Vec::new()));
            }
            let voix = if decoupe == Decoupe::ParVoix { self.voix_entre(p.debut_ms, p.fin_ms) } else { None };
            let paragraphes = &mut out.last_mut().expect("groupe ajouté").1;
            match paragraphes.last_mut() {
                Some((debut, src, v, text)) if *src == p.source && *v == voix && p.debut_ms < *debut + PARAGRAPHE_MAX_MS => {
                    text.push(' ');
                    text.push_str(&p.texte);
                }
                _ => paragraphes.push((p.debut_ms, p.source, voix, p.texte.clone())),
            }
        }
        out
    }

    /// Nettoyage terminé : c'est la version que lit le compte rendu.
    pub fn nettoyage_termine(&self) -> Option<&Nettoyage> {
        self.nettoyage.as_ref().filter(|n| n.termine() && !n.phrases.is_empty())
    }

    /// Texte donné au compte rendu : la version nettoyée quand elle existe, sinon la brute.
    pub fn texte_compte_rendu(&self) -> String {
        if self.nettoyage_termine().is_none() {
            return self.texte_brut(Decoupe::ParSource);
        }
        let mut blocs = Vec::new();
        for (point, paragraphes) in self.groupes_nettoyes(Decoupe::ParSource) {
            if !self.periodes.is_empty() {
                blocs.push(format!("— {} —", self.intertitre(point)));
            }
            blocs.extend(paragraphes.iter().map(|(t, src, _, text)| format!("[{}] {} : {text}", clock(*t), src.label())));
        }
        blocs.join("\n\n")
    }

    /// Transcription confiée à un assistant en ligne : nettoyée si le nettoyage est terminé, un paragraphe par voix
    /// avec son nom, et l'intertitre de chaque point si la rencontre est découpée.
    pub fn texte_assistant(&self) -> String {
        if self.nettoyage_termine().is_none() {
            return self.plain_text();
        }
        let mut blocs = Vec::new();
        for (point, paragraphes) in self.groupes_nettoyes(Decoupe::ParVoix) {
            if !self.periodes.is_empty() {
                blocs.push(format!("— {} —", self.intertitre(point)));
            }
            blocs.extend(paragraphes.into_iter().map(|(t, src, voix, text)| format!("[{}] {} : {text}", clock(t), self.locuteur(src, voix))));
        }
        blocs.join("\n\n")
    }

    /// transcription-nettoyee.md : même présentation que la transcription brute.
    pub fn to_markdown_nettoye(&self) -> String {
        let mut md = format!("# {} — transcription nettoyée\n\n- Date : {}\n\n", self.title, self.started_at.format("%Y-%m-%d %H h %M"));
        if self.nettoyage.as_ref().is_some_and(|n| !n.termine()) {
            md.push_str("> Nettoyage partiel : la fin de la rencontre n'est pas encore nettoyée.\n\n");
        }
        for (point, paragraphes) in self.groupes_nettoyes(Decoupe::ParVoix) {
            if !self.periodes.is_empty() {
                let _ = write!(md, "## {}\n\n", self.intertitre(point));
            }
            for (t, src, voix, text) in paragraphes {
                let _ = write!(md, "[{}] **{}** : {text}\n\n", clock(t), self.locuteur(src, voix));
            }
        }
        md
    }

    /// transcription.md d'un point (toutes ses périodes) : nettoyée si le nettoyage est terminé.
    fn paragraphes_du_point(&self, point: Option<usize>, decoupe: Decoupe) -> Vec<Paragraphe> {
        match self.nettoyage_termine() {
            Some(_) => self.groupes_nettoyes(decoupe).into_iter().filter(|(p, _)| *p == point).flat_map(|(_, v)| v).collect(),
            None => {
                self.segments_par_point().into_iter().filter(|(p, _)| *p == point).flat_map(|(_, v)| self.paragraphs(&v, decoupe)).collect()
            }
        }
    }

    /// Transcription d'un point (toutes ses périodes) pour le compte rendu, nettoyée si le
    /// nettoyage est terminé, en paragraphes sans horodatages (des jetons de plus à lire,
    /// inutiles au résumé) ; `None` s'il n'a pas été abordé.
    pub fn texte_du_point(&self, point: Option<usize>) -> Option<String> {
        let paragraphes = self.paragraphes_du_point(point, Decoupe::ParSource);
        // Ni horodatages ni sources : « Salle » finirait en responsable d'un suivi.
        let lignes: Vec<String> = paragraphes.into_iter().map(|(_, _, _, text)| text).collect();
        (!lignes.is_empty()).then(|| lignes.join("\n\n"))
    }

    /// Échanges hors point entre le début du premier point et la fin du dernier : ce qui précède
    /// (installation, conversations d'avant la rencontre) et ce qui suit n'est pas au compte rendu.
    pub fn texte_hors_point_pendant(&self) -> Option<String> {
        let points = self.periodes.iter().filter(|p| p.point.is_some());
        let debut = points.clone().map(|p| p.debut_ms).min()?;
        let fin = points.map(|p| p.fin_ms.unwrap_or(u64::MAX)).max()?;
        let lignes: Vec<String> =
            self.paragraphes_du_point(None, Decoupe::ParSource).into_iter().filter(|(t, ..)| (debut..fin).contains(t)).map(|(.., text)| text).collect();
        (!lignes.is_empty()).then(|| lignes.join("\n\n"))
    }

    /// Dossier d'un point (audio, transcription.md, resume.md).
    pub fn dossier_du_point(&self, point: Option<usize>) -> PathBuf {
        let titres: Vec<String> = self.agenda.iter().flat_map(|a| a.points.iter().map(|p| p.titre.clone())).collect();
        self.dir().join(crate::audio::blocs::prefixe(point, &titres))
    }

    fn markdown_du_point(&self, point: Option<usize>) -> Option<String> {
        let paragraphes = self.paragraphes_du_point(point, Decoupe::ParVoix);
        if paragraphes.is_empty() {
            return None;
        }
        let mut md = format!("# {}\n\n{}\n\n", self.intertitre(point), self.title);
        for (t, src, voix, text) in paragraphes {
            let _ = write!(md, "[{}] **{}** : {text}\n\n", clock(t), self.locuteur(src, voix));
        }
        Some(md)
    }

    /// Transcription brute en texte, avec les voix quand elles sont reconnues.
    pub fn plain_text(&self) -> String {
        self.texte_brut(Decoupe::ParVoix)
    }

    fn texte_brut(&self, decoupe: Decoupe) -> String {
        let mut blocs = Vec::new();
        for (titre, segs) in self.groupes() {
            if let Some(t) = titre {
                blocs.push(format!("— {t} —"));
            }
            blocs.extend(self.paragraphs(&segs, decoupe).iter().map(|(t, src, voix, text)| format!("[{}] {} : {text}", clock(*t), self.locuteur(*src, *voix))));
        }
        blocs.join("\n\n")
    }

    pub fn to_markdown(&self) -> String {
        let mut md = format!(
            "# {}\n\n- Date : {}\n- Durée : {}\n- Modèle : {}\n",
            self.title,
            self.started_at.format("%Y-%m-%d %H h %M"),
            clock(self.duration_s * 1000),
            self.model
        );
        if let Some(pauses) = self.liste_pauses() {
            let _ = writeln!(md, "- Pauses (rien n'est transcrit) : {pauses}");
        }
        md.push('\n');
        if let Some(a) = &self.agenda {
            let _ = write!(md, "## Ordre du jour\n\n{}\n\n", a.text);
        }
        if let Some(sum) = &self.summary {
            let heading = if self.agenda.is_some() { "Compte rendu" } else { "Résumé" };
            let _ = write!(md, "## {heading}\n\n{sum}\n\n");
        }
        md.push_str("## Transcription\n\n");
        for (titre, segs) in self.groupes() {
            if let Some(t) = titre {
                let _ = write!(md, "### {t}\n\n");
            }
            for (t, src, voix, text) in self.paragraphs(&segs, Decoupe::ParVoix) {
                let _ = write!(md, "[{}] **{}** : {text}\n\n", clock(t), self.locuteur(src, voix));
            }
        }
        md
    }

    /// Sous-titres ; le premier sous-titre de chaque point porte son intertitre sur une ligne.
    pub fn to_srt(&self) -> String {
        let mut out = String::new();
        let mut i = 0;
        for (titre, segs) in self.groupes() {
            for (j, s) in segs.iter().enumerate() {
                i += 1;
                let tete = titre.as_ref().filter(|_| j == 0).map(|t| format!("[{t}]\n")).unwrap_or_default();
                let _ = write!(
                    out,
                    "{i}\n{} --> {}\n{tete}{} : {}\n\n",
                    srt_time(s.start_ms),
                    srt_time(s.end_ms.max(s.start_ms + 500)),
                    self.locuteur(s.source, self.voix_entre(s.start_ms, s.end_ms)),
                    s.text
                );
            }
        }
        out
    }

    /// Écrit les exports à côté du JSON et retourne le dossier.
    pub fn export_all(&self) -> Result<PathBuf> {
        let dir = self.dir();
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("transcription.md"), self.to_markdown())?;
        std::fs::write(dir.join("transcription.txt"), self.plain_text())?;
        std::fs::write(dir.join("transcription.srt"), self.to_srt())?;
        if self.nettoyage.is_some() {
            std::fs::write(dir.join("transcription-nettoyee.md"), self.to_markdown_nettoye())?;
        }
        if !self.periodes.is_empty() {
            let n = self.agenda.as_ref().map_or(0, |a| a.points.len());
            for point in std::iter::once(None).chain((0..n).map(Some)) {
                if let Some(md) = self.markdown_du_point(point) {
                    let dossier = self.dossier_du_point(point);
                    std::fs::create_dir_all(&dossier)?;
                    std::fs::write(dossier.join("transcription.md"), md)?;
                }
            }
        }
        if let Some(sum) = &self.summary {
            std::fs::write(dir.join("compte-rendu.md"), sum)?;
            crate::docx::ecrire(sum, &dir.join("compte-rendu.docx"))?;
        }
        Ok(dir)
    }
}

/// Écriture atomique qui résiste à une coupure de courant : le fichier temporaire est forcé sur
/// le disque avant de remplacer l'ancien, puis le renommage lui-même (sinon le système peut
/// garder l'écriture en attente et laisser un fichier vide ou tronqué).
pub fn ecrire_durable(chemin: &Path, octets: &[u8]) -> Result<()> {
    let mut nom = chemin.file_name().unwrap_or_default().to_os_string();
    nom.push(".tmp");
    let tmp = chemin.with_file_name(nom);
    {
        use std::io::Write as _;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(octets)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, chemin)?;
    // Sous Windows, le renommage est déjà journalisé ; sous Linux et macOS, c'est le dossier qui
    // le garde.
    #[cfg(unix)]
    if let Some(dir) = chemin.parent() {
        std::fs::File::open(dir)?.sync_all()?;
    }
    Ok(())
}

/// Force sur le disque ce qui a déjà été écrit dans un fichier (ouvert ailleurs).
pub fn synchroniser(chemin: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).open(chemin)?.sync_data()
}

/// Rencontres du dossier, les plus récentes d'abord, et celles qu'on ne peut pas montrer.
#[derive(Default)]
pub struct Historique {
    pub rencontres: Vec<Meeting>,
    /// Dossiers dont `rencontre.json` vient d'une version plus récente de Tour de table : ni affichés ni réécrits.
    pub plus_recentes: Vec<PathBuf>,
    /// Dossiers dont `rencontre.json` ne se lit pas : laissés tels quels, jamais réécrits.
    pub illisibles: Vec<PathBuf>,
}

impl Historique {
    /// Avis à montrer au démarrage pour les rencontres laissées de côté.
    pub fn avis(&self) -> Vec<String> {
        let mut v = Vec::new();
        match self.plus_recentes.len() {
            0 => {}
            1 => v.push(format!("Une rencontre a été {PLUS_RECENTE}.")),
            n => v.push(format!("{n} rencontres ont été {}.", PLUS_RECENTE.replacen("enregistrée", "enregistrées", 1))),
        }
        let noms = |d: &[PathBuf]| d.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect::<Vec<_>>().join(", ");
        if !self.illisibles.is_empty() {
            v.push(format!("Rencontre illisible, laissée telle quelle dans le dossier Tour de table : {}.", noms(&self.illisibles)));
        }
        v
    }
}

pub fn list() -> Historique {
    list_dans(&crate::config::meetings_dir())
}

fn list_dans(racine: &Path) -> Historique {
    let mut h = Historique::default();
    let dossiers = std::fs::read_dir(racine).into_iter().flatten().flatten().map(|e| e.path()).filter(|dir| !finir_suppression(dir));
    for dir in dossiers {
        match charger(&dir) {
            Lecture::Rencontre(m) => h.rencontres.push(*m),
            Lecture::PlusRecente => h.plus_recentes.push(dir),
            Lecture::Illisible => h.illisibles.push(dir),
            Lecture::Aucune => {}
        }
    }
    h.rencontres.sort_by_key(|m| std::cmp::Reverse(m.started_at));
    h
}

/// Rencontre lue depuis un `rencontre.json` quelconque (ligne de commande) : son dossier reste
/// celui du fichier, même hors du dossier des rencontres (`dossier` absolu, que `dir` reprend tel quel).
pub fn charger_fichier(chemin: &Path) -> Result<Meeting> {
    let json = std::fs::read(chemin).with_context(|| format!("Lecture de {}", chemin.display()))?;
    let mut m: Meeting = serde_json::from_slice(&json).with_context(|| format!("{} illisible", chemin.display()))?;
    if m.format > FORMAT {
        anyhow::bail!("{} : rencontre {PLUS_RECENTE}", chemin.display());
    }
    let dir = std::path::absolute(chemin)?.parent().context("dossier de la rencontre")?.to_path_buf();
    m.dossier = dir.to_string_lossy().into_owned();
    Ok(m)
}

enum Lecture {
    Rencontre(Box<Meeting>),
    PlusRecente,
    Illisible,
    /// Pas un dossier de rencontre : l'utilisateur range ce qu'il veut dans Musique.
    Aucune,
}

/// Lit `rencontre.json`.
fn charger(dir: &Path) -> Lecture {
    let (Ok(json), Some(nom)) = (std::fs::read(dir.join("rencontre.json")), dir.file_name()) else { return Lecture::Aucune };
    match serde_json::from_slice::<Meeting>(&json) {
        Ok(m) if m.format > FORMAT => {
            log::warn!("{} : format {} (cette version lit jusqu'au {FORMAT})", dir.display(), m.format);
            Lecture::PlusRecente
        }
        Ok(mut m) => {
            // Le dossier fait foi : ancien format sans `dossier`, ou dossier renommé à la main.
            m.dossier = nom.to_string_lossy().into_owned();
            Lecture::Rencontre(Box::new(m))
        }
        // Un format plus récent peut aussi changer la forme d'un champ : son numéro se lit quand même.
        Err(_) if serde_json::from_slice::<serde_json::Value>(&json).ok().and_then(|v| v.get("format")?.as_u64()).is_some_and(|f| f > u64::from(FORMAT)) => {
            Lecture::PlusRecente
        }
        Err(e) => {
            log::warn!("{} illisible : {e}", dir.display());
            Lecture::Illisible
        }
    }
}

/// Marque d'un dossier de rencontre à supprimer, posée avant la suppression : si elle ne va pas au bout (application
/// fermée, fichier encore ouvert sous Windows), le dossier est retiré au prochain démarrage au lieu de revenir dans
/// l'historique à moitié vidé, ou d'être repris comme un import interrompu.
const A_SUPPRIMER: &str = "a-supprimer";

/// Marque le dossier d'une rencontre pour sa suppression ; seulement un dossier de rencontre (avec `rencontre.json` ou
/// déjà marqué), jamais la racine des rencontres.
pub fn marquer_a_supprimer(dir: &Path) -> Result<()> {
    let racine = std::path::absolute(crate::config::meetings_dir()).unwrap_or_else(|_| crate::config::meetings_dir());
    let absolu = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    anyhow::ensure!(absolu != racine && absolu.parent().is_some(), "{} n'est pas le dossier d'une rencontre", dir.display());
    marquer_dans(dir)
}

fn marquer_dans(dir: &Path) -> Result<()> {
    anyhow::ensure!(
        dir.join("rencontre.json").is_file() || dir.join(A_SUPPRIMER).is_file(),
        "{} n'est pas le dossier d'une rencontre",
        dir.display()
    );
    std::fs::write(dir.join(A_SUPPRIMER), b"").with_context(|| format!("Suppression de {}", dir.display()))
}

/// Supprime définitivement le dossier d'une rencontre, sans corbeille : marqué d'abord, puis retiré, avec quelques
/// essais si un fichier est encore ouvert (lecture audio qui se termine, antivirus). En cas d'échec, la marque reste
/// et le dossier sera retiré au prochain démarrage.
pub fn supprimer_dossier(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    marquer_a_supprimer(dir)?;
    retirer(dir)
}

fn retirer(dir: &Path) -> Result<()> {
    let mut essais = 0;
    loop {
        match std::fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) if essais < 5 => {
                essais += 1;
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            Err(e) => {
                // La marque a pu partir avec une partie des fichiers : reposée pour le prochain démarrage.
                let _ = std::fs::write(dir.join(A_SUPPRIMER), b"");
                return Err(anyhow::Error::new(e).context(format!("Suppression de {}", dir.display())));
            }
        }
    }
}

/// Dossier marqué pour sa suppression (voir `A_SUPPRIMER`) : retiré. Rend vrai s'il était marqué, même si le retrait
/// échoue encore : il ne revient jamais dans l'historique.
fn finir_suppression(dir: &Path) -> bool {
    if !dir.join(A_SUPPRIMER).exists() {
        return false;
    }
    match retirer(dir) {
        Ok(()) => log::info!("{} supprimé (suppression inachevée)", dir.display()),
        Err(e) => log::warn!("{e:#}"),
    }
    true
}

/// Nom du dossier d'une nouvelle rencontre : `AAAA-MM-JJ-rencontre-<slug du titre>`, ou
/// `AAAA-MM-JJ-rencontre` pour un titre par défaut, suivi de -2, -3… s'il est déjà pris.
fn nom_dossier(racine: &Path, date: &DateTime<Local>, titre: &str) -> String {
    let mut base = date.format("%Y-%m-%d-rencontre").to_string();
    if chrono::NaiveDateTime::parse_from_str(titre.trim(), TITRE_PAR_DEFAUT).is_err() {
        let slug = slug(titre);
        // « Rencontre du CA » donne …-rencontre-du-ca, pas …-rencontre-rencontre-du-ca.
        let slug = if slug == "rencontre" { "" } else { slug.strip_prefix("rencontre-").unwrap_or(&slug) };
        if !slug.is_empty() {
            base.push('-');
            base.push_str(slug);
        }
    }
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
        .find(|nom| !racine.join(nom).exists())
        .expect("suite infinie")
}

/// Nom de la rencontre tiré du fichier de l'ordre du jour, sans l'extension, la date, la mention
/// « Oj », « ODJ » ou « Ordre du jour » au début, ni le « (1) » d'une copie. `None` pour un ordre
/// du jour saisi à la main ou un nom qui ne contient rien d'autre.
fn nom_de_l_ordre_du_jour(fichier: &str) -> Option<String> {
    let chemin = Path::new(fichier);
    chemin.extension()?;
    let mut nom = chemin.file_stem()?.to_string_lossy().trim().to_string();
    // « (1) », « (2) » : copie téléchargée une seconde fois.
    if let Some(debut) = nom.rfind(" (").filter(|&i| nom.ends_with(')') && nom[i + 2..nom.len() - 1].chars().all(|c| c.is_ascii_digit())) {
        nom.truncate(debut);
    }
    const MENTIONS: [&str; 6] = ["projet d'ordre du jour", "ordre du jour", "ordre-du-jour", "projet", "odj", "oj"];
    let separateur = |c: char| c == '-' || c == '_' || c == '.' || c.is_whitespace();
    let mut reste = nom.as_str();
    loop {
        reste = reste.trim_start_matches(separateur);
        let mot = reste.split(separateur).next().unwrap_or_default();
        let bas = reste.to_lowercase().replace('’', "'");
        let mention = MENTIONS.iter().find(|m| bas.starts_with(*m) && bas[m.len()..].chars().next().is_none_or(separateur));
        if !mot.is_empty() && mot.chars().all(|c| c.is_ascii_digit()) {
            reste = &reste[mot.len()..];
        } else if let Some(m) = mention {
            // Même longueur en octets : les mentions sont en ASCII, sauf l'apostrophe remplacée.
            let longueur = reste.char_indices().nth(m.chars().count()).map_or(reste.len(), |(i, _)| i);
            reste = &reste[longueur..];
        } else {
            break;
        }
    }
    let reste = reste.trim_matches(separateur);
    (!reste.is_empty()).then(|| reste.to_string())
}

/// Titre réduit à des minuscules ASCII sans accents séparées par des tirets, 40 caractères au plus.
pub(crate) fn slug(titre: &str) -> String {
    let mut s = String::new();
    for c in titre.chars().flat_map(char::to_lowercase) {
        let lettre = match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => "a",
            'ç' => "c",
            'é' | 'è' | 'ê' | 'ë' => "e",
            'î' | 'ï' | 'í' | 'ì' => "i",
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' | 'ø' => "o",
            'ù' | 'û' | 'ü' | 'ú' => "u",
            'ÿ' | 'ý' => "y",
            'ñ' => "n",
            'œ' => "oe",
            'æ' => "ae",
            'ß' => "ss",
            c if c.is_ascii_alphanumeric() => {
                s.push(c);
                continue;
            }
            _ => "-",
        };
        s.push_str(lettre);
    }
    let mut slug = s.split('-').filter(|m| !m.is_empty()).collect::<Vec<_>>().join("-");
    if slug.len() > 40 {
        // Coupe au dernier mot entier qui tient, sauf s'il n'y en a qu'un.
        let coupe = if slug.as_bytes()[40] == b'-' { 40 } else { slug[..40].rfind('-').unwrap_or(40) };
        slug.truncate(coupe);
    }
    slug
}

/// Déplace les rencontres de l'ancien emplacement (`ancienne`) vers `racine`, chacune sous un
/// nom de dossier tiré de sa date et de son titre. Un échec laisse l'original en place.
pub fn migrer(ancienne: &Path, racine: &Path) {
    let Ok(dossiers) = std::fs::read_dir(ancienne) else { return };
    for dir in dossiers.flatten().map(|e| e.path()) {
        let Lecture::Rencontre(mut m) = charger(&dir) else {
            log::warn!("Migration : {} n'est pas une rencontre lisible, laissé en place", dir.display());
            continue;
        };
        if let Err(e) = std::fs::create_dir_all(racine) {
            log::error!("Migration des rencontres : impossible de créer {} : {e}", racine.display());
            return;
        }
        m.dossier = nom_dossier(racine, &m.started_at, &m.title);
        let dest = m.dir_dans(racine);
        match deplacer(&dir, &dest) {
            Ok(()) => {
                log::info!("Rencontre déplacée : {} → {}", dir.display(), dest.display());
                if let Err(e) = m.save_dans(racine) {
                    log::warn!("Migration : enregistrement de {} : {e:#}", dest.display());
                }
            }
            Err(e) => log::error!("Migration : rencontre laissée en place dans {} : {e:#}", dir.display()),
        }
    }
    // Retire l'ancien dossier s'il est vide (remove_dir échoue sinon).
    let _ = std::fs::remove_dir(ancienne);
}

/// `rename`, ou copie puis suppression quand la destination est sur un autre disque.
fn deplacer(de: &Path, vers: &Path) -> Result<()> {
    if std::fs::rename(de, vers).is_ok() {
        return Ok(());
    }
    deplacer_par_copie(de, vers)
}

/// En cas d'échec de la copie, la copie partielle est retirée et l'original reste intact.
fn deplacer_par_copie(de: &Path, vers: &Path) -> Result<()> {
    // Ne jamais nettoyer (donc supprimer) un dossier qu'on n'a pas créé.
    anyhow::ensure!(!vers.exists(), "{} existe déjà", vers.display());
    let copie = copier(de, vers).with_context(|| format!("Copie vers {}", vers.display()));
    // Sans son rencontre.json, un reste de l'original ne sera plus pris pour une rencontre.
    let copie = copie.and_then(|()| std::fs::remove_file(de.join("rencontre.json")).context("Suppression de l'original"));
    if let Err(e) = copie {
        let _ = std::fs::remove_dir_all(vers);
        return Err(e);
    }
    if let Err(e) = std::fs::remove_dir_all(de) {
        log::warn!("Copie faite, mais {} n'a pas pu être supprimé : {e}", de.display());
    }
    Ok(())
}

fn copier(de: &Path, vers: &Path) -> std::io::Result<()> {
    std::fs::create_dir(vers)?;
    for e in std::fs::read_dir(de)? {
        let e = e?;
        let cible = vers.join(e.file_name());
        if e.file_type()?.is_dir() {
            copier(&e.path(), &cible)?;
        } else {
            std::fs::copy(e.path(), &cible)?;
        }
    }
    Ok(())
}

/// Archive une rencontre : son dossier est comprimé dans `Archives/<dossier>.zip` (le dossier
/// en tête de l'archive, pour qu'une décompression le recrée tel quel), puis retiré. Rend le
/// chemin de l'archive. Écrite d'abord en `.part`, relue, puis renommée : le dossier n'est
/// retiré qu'une fois l'archive complète.
pub fn archiver(m: &Meeting) -> Result<PathBuf> {
    archiver_dossier(&m.dir(), &crate::config::archives_dir(), &m.dossier)
}

fn archiver_dossier(dir: &Path, archives: &Path, nom: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(archives).with_context(|| format!("Création de {}", archives.display()))?;
    let nom = Path::new(nom).file_name().map_or_else(|| "rencontre".into(), |n| n.to_string_lossy().into_owned());
    let mut cible = archives.join(format!("{nom}.zip"));
    for i in 2.. {
        if !cible.exists() {
            break;
        }
        cible = archives.join(format!("{nom}-{i}.zip"));
    }
    let part = cible.with_extension("zip.part");
    let ecrire = || -> Result<usize> {
        let fichier = std::fs::File::create(&part)?;
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(fichier));
        let mut n = 0;
        ajouter(&mut zip, dir, &nom, &mut n)?;
        zip.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        Ok(n)
    };
    let verifier = |n: usize| -> Result<()> {
        let lu = zip::ZipArchive::new(std::fs::File::open(&part)?)?;
        anyhow::ensure!(lu.len() == n, "archive incomplète ({} éléments sur {n})", lu.len());
        Ok(())
    };
    if let Err(e) = ecrire().and_then(verifier) {
        let _ = std::fs::remove_file(&part);
        return Err(e.context(format!("Archivage de « {nom} »")));
    }
    std::fs::rename(&part, &cible).with_context(|| format!("Archivage de « {nom} »"))?;
    if let Err(e) = std::fs::remove_dir_all(dir) {
        log::warn!("Archive {} écrite, mais {} n'a pas pu être retiré : {e}", cible.display(), dir.display());
    }
    Ok(cible)
}

/// Ajoute `dir` à l'archive sous le chemin `prefixe` ; `n` compte les éléments ajoutés.
fn ajouter<W: std::io::Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, dir: &Path, prefixe: &str, n: &mut usize) -> Result<()> {
    use zip::write::SimpleFileOptions;
    zip.add_directory(format!("{prefixe}/"), SimpleFileOptions::default())?;
    *n += 1;
    let mut entrees: Vec<_> = std::fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    entrees.sort_by_key(|e| e.file_name());
    for e in entrees {
        let chemin = format!("{prefixe}/{}", e.file_name().to_string_lossy());
        if e.file_type()?.is_dir() {
            ajouter(zip, &e.path(), &chemin, n)?;
        } else {
            // Au-delà de 4 Gio, un fichier demande le format zip64.
            let gros = e.metadata()?.len() >= (1 << 32) - (1 << 20);
            let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(gros);
            zip.start_file(chemin, options)?;
            std::io::copy(&mut std::fs::File::open(e.path())?, zip)?;
            *n += 1;
        }
    }
    Ok(())
}

/// Les rencontres de l'ancienne corbeille (jusqu'à la version 0.2.0) passent dans les archives,
/// comprimées ; l'ancienne corbeille disparaît une fois vide. Relancée à chaque démarrage, dans un fil.
pub fn archiver_corbeille() {
    let corbeille = crate::config::data_dir().join("corbeille");
    archiver_corbeille_dans(&corbeille, &crate::config::archives_dir());
}

fn archiver_corbeille_dans(corbeille: &Path, archives: &Path) {
    let Ok(dossiers) = std::fs::read_dir(corbeille) else { return };
    for dir in dossiers.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        // Le nom qu'avait le dossier dans Musique (le dossier de la corbeille porte l'identifiant).
        let nom = std::fs::read(dir.join("rencontre.json"))
            .ok()
            .and_then(|j| serde_json::from_slice::<serde_json::Value>(&j).ok())
            .and_then(|v| v.get("dossier")?.as_str().filter(|d| !d.is_empty()).map(str::to_string))
            .unwrap_or_else(|| dir.file_name().unwrap_or_default().to_string_lossy().into_owned());
        match archiver_dossier(&dir, archives, &nom) {
            Ok(zip) => log::info!("Corbeille : {} archivé dans {}", dir.display(), zip.display()),
            Err(e) => log::warn!("Corbeille : {} non archivé : {e:#}", dir.display()),
        }
    }
    let _ = std::fs::remove_dir(corbeille);
}

pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

fn srt_time(ms: u64) -> String {
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}


/// Nom du guide d'utilisation livré avec l'application (docs/guide/guide-utilisation.pdf).
pub const GUIDE: &str = "guide-utilisation.pdf";

/// Guide d'utilisation livré : à côté de l'exécutable (Windows, Linux, paquet du Store), dans
/// `Contents/Resources` d'une application macOS, ou dans le dépôt pour une version de développement.
fn guide_livre() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dossier = exe.parent()?;
    let depot = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/guide").join(GUIDE);
    [dossier.join(GUIDE), dossier.join("../Resources").join(GUIDE), depot]
        .into_iter()
        .find(|p| p.is_file())
}

/// Ouvre le guide d'utilisation dans le lecteur PDF du système. Il est d'abord copié dans le dossier des
/// rencontres : le dossier d'installation du Store (WindowsApps) n'est pas fait pour être ouvert par d'autres
/// programmes, et le dossier de données (AppData) d'une application du Store est redirigé vers un dossier privé
/// que l'explorateur ne voit pas (il ouvrait alors « Documents »). Aucune connexion : le guide est livré avec
/// l'application.
pub fn ouvrir_guide() -> Result<()> {
    let source = guide_livre().context("Guide d'utilisation introuvable : réinstallez Tour de table")?;
    let racine = crate::config::meetings_dir();
    let copie = racine.join("Guide d'utilisation.pdf");
    // Même taille : déjà copié par cette version (une nouvelle version du guide change de taille).
    let a_jour = std::fs::metadata(&copie).is_ok_and(|m| std::fs::metadata(&source).is_ok_and(|s| s.len() == m.len()));
    if !a_jour {
        std::fs::create_dir_all(&racine).with_context(|| format!("Dossier {}", racine.display()))?;
        std::fs::copy(&source, &copie).with_context(|| format!("Copie du guide dans {}", copie.display()))?;
    }
    // Copie de la 0.3.2, invisible hors de l'application sous Windows.
    let _ = std::fs::remove_file(crate::config::data_dir().join(GUIDE));
    reveal(&copie);
    Ok(())
}

/// Ouvre un dossier dans l'explorateur de fichiers du système.
/// Pages du menu « Aide » : ouvertes dans le navigateur, seulement sur un clic. L'application ne s'y connecte pas.
pub const LIEN_STORE: &str = "https://apps.microsoft.com/detail/9nz4g5fg7l15";
pub const LIEN_GITHUB: &str = "https://github.com/danlizhot/tour-de-table";

/// Ouvre une page Web dans le navigateur par défaut.
pub fn ouvrir_lien(url: &str) {
    reveal(std::path::Path::new(url));
}

pub fn reveal(path: &std::path::Path) {
    let cmd = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(cmd).arg(path).spawn() {
        log::warn!("Ouverture de {} : {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Source;

    /// Version de développement : le guide du dépôt sert de guide livré.
    #[test]
    fn guide_livre_trouve() {
        let guide = guide_livre().expect("guide d'utilisation introuvable");
        assert!(guide.ends_with(GUIDE));
    }

    fn seg(start_ms: u64, source: Source, text: &str) -> Segment {
        Segment { start_ms, end_ms: start_ms + 1000, source, text: text.into() }
    }

    /// Une seule voix : un paragraphe par minute au plus, pour garder des repères de temps.
    #[test]
    fn paragraphes_d_une_minute() {
        let mut m = Meeting::new("test.bin");
        for (t, texte) in [(0, "Bonjour."), (30_000, "On commence."), (65_000, "Point 7.")] {
            m.insert(seg(t, Source::Salle, texte));
        }
        assert_eq!(m.plain_text(), "[00:00] Salle : Bonjour. On commence.\n\n[01:05] Salle : Point 7.");
    }

    /// Voix reconnues : un paragraphe par voix dans les exports, mais le texte du compte rendu ne change pas.
    #[test]
    fn paragraphes_par_voix() {
        use crate::voix::{Tour, Voix};
        let mut m = Meeting::new("test.bin");
        for (t, texte) in [(0, "Bonjour."), (1000, "On commence."), (3000, "J'ai une question."), (5000, "Vas-y.")] {
            m.insert(seg(t, Source::Mixte, texte));
        }
        let avant = m.texte_compte_rendu();
        m.voix = Some(Voix {
            tours: vec![
                Tour { debut_ms: 0, fin_ms: 2500, voix: 0 },
                Tour { debut_ms: 2800, fin_ms: 4200, voix: 1 },
                Tour { debut_ms: 4800, fin_ms: 6000, voix: 0 },
            ],
            noms: vec!["Présidente".into()],
            ..Default::default()
        });
        assert_eq!(
            m.plain_text(),
            "[00:00] Présidente : Bonjour. On commence.\n\n[00:03] Voix 2 : J'ai une question.\n\n[00:05] Présidente : Vas-y."
        );
        assert!(m.to_srt().contains("00:00:03,000 --> 00:00:04,000\nVoix 2 : J'ai une question."));
        assert_eq!(m.texte_compte_rendu(), avant);
        assert_eq!(avant, "[00:00] Réunion : Bonjour. On commence. J'ai une question. Vas-y.");
    }

    #[test]
    fn ordre_et_exports() {
        let mut m = Meeting::new("test.bin");
        m.insert(seg(5000, Source::Distance, "Allo, vous m'entendez-tu?"));
        m.insert(seg(1000, Source::Salle, "Bon ben, on commence."));
        m.insert(seg(2500, Source::Salle, "Bienvenue à tous."));
        assert_eq!(m.segments[0].start_ms, 1000);
        assert_eq!(
            m.plain_text(),
            "[00:01] Salle : Bon ben, on commence. Bienvenue à tous.\n\n[00:05] À distance : Allo, vous m'entendez-tu?"
        );
        assert!(m.to_markdown().contains("[00:01] **Salle** : Bon ben"));
        assert!(m.to_srt().starts_with("1\n00:00:01,000 --> 00:00:02,000\nSalle : Bon ben"));
    }

    #[test]
    fn pauses() {
        let mut m = Meeting::new("test.bin");
        assert!(!m.en_pause() && m.liste_pauses().is_none());
        m.debuter_pause(60_000);
        m.debuter_pause(61_000);
        assert!(m.en_pause());
        assert_eq!(m.liste_pauses().as_deref(), Some("à partir de 01:00"));
        m.fermer_pause(150_000);
        m.debuter_pause(200_000);
        m.fermer_pause(190_000);
        assert!(!m.en_pause());
        assert_eq!(m.pauses, vec![Pause { debut_ms: 60_000, fin_ms: Some(150_000) }, Pause { debut_ms: 200_000, fin_ms: Some(200_000) }]);
        assert!(m.to_markdown().contains("- Modèle : test.bin\n- Pauses (rien n'est transcrit) : 01:00 à 02:30, 03:20 à 03:20\n\n"));
        assert!(!Meeting::new("test.bin").to_markdown().contains("Pauses"));
    }

    fn rencontre_avec_points() -> Meeting {
        let mut m = Meeting::new("test.bin");
        m.agenda = Some(Agenda::new("od.docx".into(), "Ordre du jour\n1. Ouverture\n2. Budget\n3. Varia".into()));
        m
    }

    #[test]
    fn segment_attribue_a_sa_periode() {
        let mut m = rencontre_avec_points();
        m.insert(seg(500, Source::Salle, "Bon, on attend Julie."));
        m.debuter_point(Some(0), 1000, Declenchement::Manuel);
        m.insert(seg(1000, Source::Salle, "Bienvenue."));
        m.insert(seg(3000, Source::Salle, "On passe au budget?"));
        m.debuter_point(Some(1), 4000, Declenchement::Manuel);
        // Recliquer sur le point actif ne crée pas de période.
        m.debuter_point(Some(1), 4500, Declenchement::Manuel);
        m.insert(seg(4000, Source::Distance, "Le budget est équilibré."));
        assert_eq!(m.periodes.len(), 2);
        assert_eq!(m.periodes[0].fin_ms, Some(4000));
        assert_eq!([500, 1000, 3999, 4000, 99_000].map(|t| m.point_de(t)), [None, Some(0), Some(0), Some(1), Some(1)]);
        assert_eq!(m.point_actif(), Some(1));
        let groupes: Vec<_> = m.segments_par_point().into_iter().map(|(p, v)| (p, v.len())).collect();
        assert_eq!(groupes, vec![(None, 1), (Some(0), 2), (Some(1), 1)]);
        assert_eq!(m.duree_point(1, 10_000), 6000);
    }

    #[test]
    fn retour_sur_un_point_et_hors_point() {
        let mut m = rencontre_avec_points();
        m.debuter_point(Some(0), 0, Declenchement::Manuel);
        m.debuter_point(Some(1), 2000, Declenchement::Manuel);
        m.debuter_point(None, 5000, Declenchement::Manuel); // Hors point
        assert_eq!(m.point_actif(), None);
        m.debuter_point(Some(0), 8000, Declenchement::Manuel); // retour sur l'ouverture
        m.fermer_periode(9000);
        for (t, texte) in [(100, "Ouverture."), (2100, "Budget."), (6000, "Pause café."), (8100, "Retour à l'ouverture.")] {
            m.insert(seg(t, Source::Salle, texte));
        }
        assert_eq!(m.periodes.len(), 3);
        assert_eq!(m.duree_point(0, 20_000), 3000);
        assert_eq!(m.point_de(6000), None);
        assert_eq!(m.point_de(9500), None);
        let ordre: Vec<_> = m.segments_par_point().into_iter().map(|(p, _)| p).collect();
        assert_eq!(ordre, vec![Some(0), Some(1), None, Some(0)]);
        assert_eq!(
            m.plain_text(),
            "— 1. Ouverture —\n\n[00:00] Salle : Ouverture.\n\n— 2. Budget —\n\n[00:02] Salle : Budget.\n\n\
             — Hors point —\n\n[00:06] Salle : Pause café.\n\n— 1. Ouverture —\n\n[00:08] Salle : Retour à l'ouverture."
        );
        let md = m.to_markdown();
        assert!(md.contains("## Transcription\n\n### 1. Ouverture\n\n[00:00] **Salle** : Ouverture.\n\n### 2. Budget\n\n"));
        assert!(m.to_srt().starts_with("1\n00:00:00,100 --> 00:00:01,100\n[1. Ouverture]\nSalle : Ouverture.\n\n2\n"));
        assert!(m.to_srt().contains("3\n00:00:06,000 --> 00:00:07,000\n[Hors point]\nSalle : Pause café."));

        // Suppression du budget : ses périodes passent hors point, la suite est renumérotée.
        m.renumeroter_periodes(|i| match i {
            1 => None,
            i if i > 1 => Some(i - 1),
            i => Some(i),
        });
        assert_eq!(m.point_de(2100), None);
        assert_eq!(m.point_de(100), Some(0));
    }

    #[test]
    fn transcription_nettoyee_exports_et_compte_rendu() {
        let mut m = rencontre_avec_points();
        m.insert(seg(500, Source::Salle, "Euh bon, on attend Julie."));
        m.debuter_point(Some(1), 1000, Declenchement::Manuel);
        m.insert(seg(1000, Source::Salle, "Le le budget est adopté."));
        m.fermer_periode(3000);
        // Sans nettoyage terminé, le compte rendu lit la transcription brute.
        assert_eq!(m.texte_compte_rendu(), m.plain_text());

        let n = crate::nettoyage::executer(&m, None, &crate::quebec::Glossary::parse(""), &Default::default(), &mut |_| {});
        m.nettoyage = Some(n);
        assert_eq!(m.texte_compte_rendu(), "— Hors point —\n\n[00:00] Salle : Bon, on attend Julie.\n\n— 2. Budget —\n\n[00:01] Salle : Le budget est adopté.");
        assert!(m.plain_text().contains("Le le budget"), "la version brute reste intacte");
        let md = m.to_markdown_nettoye();
        assert!(md.contains("## 2. Budget\n\n[00:01] **Salle** : Le budget est adopté."), "{md}");

        // transcription.md de chaque dossier de point.
        for point in [None, Some(0), Some(1)] {
            let md = m.markdown_du_point(point);
            assert_eq!(md.is_some(), point != Some(0), "point non abordé : aucun fichier");
        }
        assert!(m.markdown_du_point(Some(1)).unwrap().starts_with("# 2. Budget\n\n"));
        // Entrée du compte rendu par point : sans horodatages.
        assert_eq!(m.texte_du_point(Some(1)).as_deref(), Some("Le budget est adopté."));
        assert_eq!(m.texte_du_point(Some(0)), None);

        // Points renumérotés : les phrases suivent.
        m.renumeroter_periodes(|i| Some(i + 1));
        assert_eq!(m.nettoyage.as_ref().unwrap().phrases[1].point, Some(2));
        // Ancien rencontre.json : aucun nettoyage.
        assert!(serde_json::from_str::<Meeting>(ANCIEN_FORMAT).unwrap().nettoyage.is_none());
    }

    /// Dossier temporaire vide, propre au test : le vrai dossier Musique n'est jamais touché.
    fn temporaire(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tourdetable-test-{}-{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn le_30_octobre() -> DateTime<Local> {
        use chrono::TimeZone;
        Local.with_ymd_and_hms(2026, 10, 30, 9, 15, 0).unwrap()
    }

    #[test]
    fn slug_sans_accents_ni_ponctuation() {
        assert_eq!(slug("CA mensuel"), "ca-mensuel");
        assert_eq!(slug("Réunion du C.A. — budget 2027 !"), "reunion-du-c-a-budget-2027");
        assert_eq!(slug("  « Œuvres » : Ça déménage à Rouyn-Noranda?  "), "oeuvres-ca-demenage-a-rouyn-noranda");
        assert_eq!(slug("Comité d'été / Ève & Zoë"), "comite-d-ete-eve-zoe");
        assert_eq!(slug("!!! ??? 🎤"), "");

        let long = slug("Assemblée générale annuelle des membres de la coopérative régionale");
        assert_eq!(long, "assemblee-generale-annuelle-des-membres");
        assert!(long.len() <= 40);
        let mot = slug(&"a".repeat(60));
        assert_eq!(mot.len(), 40);
    }

    #[test]
    fn nom_tire_de_l_ordre_du_jour() {
        assert_eq!(nom_de_l_ordre_du_jour("20260708-Oj-Comité économique (1).pdf").as_deref(), Some("Comité économique"));
        assert_eq!(nom_de_l_ordre_du_jour("20261008-Odj-R équipe administratif.pdf").as_deref(), Some("R équipe administratif"));
        assert_eq!(nom_de_l_ordre_du_jour("2026-10-30_ODJ_CA mensuel.docx").as_deref(), Some("CA mensuel"));
        assert_eq!(nom_de_l_ordre_du_jour("Projet d’ordre du jour - Comité de liaison.pdf").as_deref(), Some("Comité de liaison"));
        assert_eq!(nom_de_l_ordre_du_jour("Ordre du jour.docx"), None);
        assert_eq!(nom_de_l_ordre_du_jour("odj.txt"), None);
        assert_eq!(nom_de_l_ordre_du_jour("Saisi à la main"), None);
        // « Ojibwé » commence par « oj » sans en être la mention.
        assert_eq!(nom_de_l_ordre_du_jour("Ojibwé.pdf").as_deref(), Some("Ojibwé"));

        let racine = temporaire("nom-odj");
        let mut m = Meeting::nouvelle_dans(&racine, "m.bin", None, le_30_octobre());
        m.nommer_dans(&racine, Some(&Agenda::new("20260708-Oj-Comité économique.pdf".into(), String::new())));
        assert_eq!(m.dossier, "2026-10-30-rencontre-comite-economique");
        m.nommer_dans(&racine, Some(&Agenda::new("Saisi à la main".into(), String::new())));
        assert_eq!(m.dossier, "2026-10-30-rencontre-comite-economique");
    }

    #[test]
    fn nom_du_dossier() {
        let racine = temporaire("nom");
        let date = le_30_octobre();
        assert_eq!(nom_dossier(&racine, &date, "CA mensuel"), "2026-10-30-rencontre-ca-mensuel");
        assert_eq!(nom_dossier(&racine, &date, "Rencontre : CA mensuel"), "2026-10-30-rencontre-ca-mensuel");
        assert_eq!(nom_dossier(&racine, &date, "Rencontre"), "2026-10-30-rencontre");
        assert_eq!(nom_dossier(&racine, &date, "…"), "2026-10-30-rencontre");
        // Titre par défaut, même d'une autre date que celle du dossier.
        assert_eq!(nom_dossier(&racine, &date, "Rencontre du 2026-10-30 à 09 h 15"), "2026-10-30-rencontre");
        assert_eq!(nom_dossier(&racine, &date, "Rencontre du 2025-01-02 à 14 h 30"), "2026-10-30-rencontre");
        assert_eq!(Meeting::nouvelle_dans(&racine, "m", None, date).dossier, "2026-10-30-rencontre");
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn collisions() {
        let racine = temporaire("collisions");
        let date = le_30_octobre();
        for attendu in ["2026-10-30-rencontre-ca", "2026-10-30-rencontre-ca-2", "2026-10-30-rencontre-ca-3"] {
            let m = Meeting::nouvelle_dans(&racine, "m", Some("CA".into()), date);
            assert_eq!(m.dossier, attendu);
            m.save_dans(&racine).unwrap();
        }
        // Un fichier quelconque du même nom compte aussi.
        std::fs::write(racine.join("2026-10-30-rencontre"), "").unwrap();
        assert_eq!(Meeting::nouvelle_dans(&racine, "m", None, date).dossier, "2026-10-30-rencontre-2");
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn renommer_ne_deplace_pas_le_dossier() {
        let racine = temporaire("renommer");
        let mut m = Meeting::nouvelle_dans(&racine, "m", Some("Budget".into()), le_30_octobre());
        m.save_dans(&racine).unwrap();
        m.title = "Budget révisé".into();
        m.save_dans(&racine).unwrap();
        let v = list_dans(&racine).rencontres;
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].title.as_str(), v[0].dossier.as_str()), ("Budget révisé", "2026-10-30-rencontre-budget"));
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn liste_ignore_ce_qui_n_est_pas_une_rencontre() {
        let racine = temporaire("liste");
        Meeting::nouvelle_dans(&racine, "m", Some("Vraie".into()), le_30_octobre()).save_dans(&racine).unwrap();
        std::fs::create_dir_all(racine.join("Mes chansons")).unwrap();
        std::fs::write(racine.join("Mes chansons/piste.mp3"), "").unwrap();
        std::fs::write(racine.join("notes.txt"), "").unwrap();
        std::fs::create_dir_all(racine.join("abime")).unwrap();
        std::fs::write(racine.join("abime/rencontre.json"), "{pas du JSON").unwrap();
        let v = list_dans(&racine).rencontres;
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].title, "Vraie");
        let _ = std::fs::remove_dir_all(&racine);
    }

    /// rencontre.json d'avant la 0.1.2, sans champ `dossier`.
    const ANCIEN_FORMAT: &str = r#"{
  "id": "2026-10-30_09-15-00",
  "title": "Comité de liaison : Témiscamingue",
  "started_at": "2026-10-30T09:15:00-04:00",
  "duration_s": 3600,
  "model": "ggml-large-v3-turbo-q5_0.bin",
  "segments": [],
  "summary": "Tout va bien."
}"#;

    #[test]
    fn ancien_format_sans_dossier() {
        let m: Meeting = serde_json::from_str(ANCIEN_FORMAT).unwrap();
        assert_eq!(m.dossier, "");
        assert!(m.periodes.is_empty() && m.pauses.is_empty());
        assert_eq!(m.point_de(1000), None);
        // Jamais la racine elle-même.
        assert_eq!(m.dir_dans(Path::new("/racine")), Path::new("/racine/2026-10-30_09-15-00"));

        let racine = temporaire("ancien-format");
        std::fs::create_dir_all(racine.join("ailleurs")).unwrap();
        std::fs::write(racine.join("ailleurs/rencontre.json"), ANCIEN_FORMAT).unwrap();
        let v = list_dans(&racine).rencontres;
        assert_eq!(v[0].dossier, "ailleurs");
        assert_eq!(v[0].dir_dans(&racine), racine.join("ailleurs"));
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn ecriture_durable_remplace_sans_fichier_temporaire() {
        let dir = std::env::temp_dir().join(format!("tdt-durable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let chemin = dir.join("rencontre.json");
        ecrire_durable(&chemin, b"ancien").unwrap();
        ecrire_durable(&chemin, b"nouveau").unwrap();
        assert_eq!(std::fs::read(&chemin).unwrap(), b"nouveau");
        assert!(!dir.join("rencontre.json.tmp").exists());
        synchroniser(&chemin).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ancien_format_ordre_du_jour_sans_points() {
        let json = ANCIEN_FORMAT.replace(
            r#""segments": [],"#,
            r#""segments": [{"start_ms": 1000, "end_ms": 2000, "source": "Salle", "text": "Bonjour."}],
  "agenda": {"file": "od.txt", "text": "1. Ouverture"},"#,
        );
        let m: Meeting = serde_json::from_str(&json).unwrap();
        assert_eq!(m.agenda.as_ref().unwrap().points, vec![]);
        assert!(m.periodes.is_empty());
        // Sans périodes, les exports restent comme avant (aucun intertitre).
        assert_eq!(m.plain_text(), "[00:01] Salle : Bonjour.");
        assert_eq!(serde_json::from_str::<Periode>(r#"{"point": 2, "debut_ms": 10}"#).unwrap().declenchement, Declenchement::Manuel);
    }

    #[test]
    fn liens_de_l_aide() {
        for lien in [LIEN_STORE, LIEN_GITHUB] {
            assert!(lien.starts_with("https://") && !lien.contains(' '), "{lien}");
        }
    }

    #[test]
    fn supprimer_retire_le_dossier_et_rien_d_autre() {
        let d = temporaire("suppression");
        let racine = d.join("Musique/Tour de table");
        let (dir, voisin) = (racine.join("2026-10-30-rencontre-ca"), racine.join("2026-10-31-rencontre"));
        for r in [&dir, &voisin] {
            std::fs::create_dir_all(r.join("source")).unwrap();
            std::fs::write(r.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
            std::fs::write(r.join("source/bloc-001.wav"), vec![7u8; 1000]).unwrap();
        }
        supprimer_dossier(&dir).unwrap();
        assert!(!dir.exists() && voisin.join("source/bloc-001.wav").exists());
        // Déjà supprimé : rien à faire. Un dossier qui n'est pas celui d'une rencontre est refusé.
        supprimer_dossier(&dir).unwrap();
        let autre = d.join("Documents");
        std::fs::create_dir_all(&autre).unwrap();
        std::fs::write(autre.join("notes.txt"), "à garder").unwrap();
        assert!(supprimer_dossier(&autre).is_err());
        assert!(autre.join("notes.txt").exists());
        assert!(supprimer_dossier(&racine).is_err() && voisin.exists());
    }

    #[test]
    fn suppression_inachevee_terminee_au_demarrage() {
        let d = temporaire("suppression-inachevee");
        let racine = d.join("Musique/Tour de table");
        let (dir, voisin) = (racine.join("2026-10-30-rencontre-ca"), racine.join("2026-10-31-rencontre"));
        for r in [&dir, &voisin] {
            std::fs::create_dir_all(r).unwrap();
            std::fs::write(r.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
        }
        // Marqué, puis l'application fermée avant le retrait : jamais rechargé, retiré au démarrage.
        marquer_dans(&dir).unwrap();
        assert_eq!(list_dans(&racine).rencontres.len(), 1);
        assert!(!dir.exists() && voisin.exists());
    }

    #[test]
    fn archiver_comprime_puis_retire_le_dossier() {
        let d = temporaire("archives");
        let (racine, archives) = (d.join("Musique/Tour de table"), d.join("Musique/Tour de table/Archives"));
        let dir = racine.join("2026-10-30-rencontre-ca");
        std::fs::create_dir_all(dir.join("source")).unwrap();
        std::fs::write(dir.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
        std::fs::write(dir.join("source/bloc-001.wav"), vec![7u8; 100_000]).unwrap();

        let zip = archiver_dossier(&dir, &archives, "2026-10-30-rencontre-ca").unwrap();
        assert_eq!(zip, archives.join("2026-10-30-rencontre-ca.zip"));
        assert!(!dir.exists());
        assert!(!archives.join("2026-10-30-rencontre-ca.zip.part").exists());
        // Le dossier Archives n'est pas pris pour une rencontre.
        assert!(list_dans(&racine).rencontres.is_empty());
        let mut lu = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let mut wav = Vec::new();
        std::io::Read::read_to_end(&mut lu.by_name("2026-10-30-rencontre-ca/source/bloc-001.wav").unwrap(), &mut wav).unwrap();
        assert_eq!(wav, vec![7u8; 100_000]);
        assert!(lu.by_name("2026-10-30-rencontre-ca/rencontre.json").is_ok());

        // Même nom une seconde fois : l'archive existante est gardée.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
        let deuxieme = archiver_dossier(&dir, &archives, "2026-10-30-rencontre-ca").unwrap();
        assert_eq!(deuxieme, archives.join("2026-10-30-rencontre-ca-2.zip"));
        assert!(zip.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corbeille_passe_aux_archives() {
        let d = temporaire("corbeille");
        let (corbeille, archives) = (d.join("corbeille"), d.join("Archives"));
        let vieux = corbeille.join("2026-01-01_10-00-00");
        std::fs::create_dir_all(&vieux).unwrap();
        std::fs::write(vieux.join("rencontre.json"), r#"{"dossier": "/x/Musique/Tour de table/2026-01-01-rencontre-ca"}"#).unwrap();
        let sans_json = corbeille.join("2026-02-02_10-00-00");
        std::fs::create_dir_all(&sans_json).unwrap();
        std::fs::write(sans_json.join("salle.wav"), "RIFF").unwrap();

        archiver_corbeille_dans(&corbeille, &archives);

        assert!(archives.join("2026-01-01-rencontre-ca.zip").exists());
        assert!(archives.join("2026-02-02_10-00-00.zip").exists());
        assert!(!corbeille.exists());
        // Relancée au démarrage suivant : rien à refaire.
        archiver_corbeille_dans(&corbeille, &archives);
        assert_eq!(std::fs::read_dir(&archives).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn migration_d_un_ancien_dossier() {
        let donnees = temporaire("migration");
        let (ancienne, racine) = (donnees.join("rencontres"), donnees.join("Musique/Tour de table"));
        let vieux = ancienne.join("2026-10-30_09-15-00");
        std::fs::create_dir_all(&vieux).unwrap();
        std::fs::write(vieux.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
        std::fs::write(vieux.join("salle.wav"), "RIFF").unwrap();
        // Ni un dossier quelconque ni la corbeille ne bougent.
        std::fs::create_dir_all(ancienne.join("vide")).unwrap();
        std::fs::create_dir_all(donnees.join("corbeille/2026-01-01_10-00-00")).unwrap();
        std::fs::write(donnees.join("corbeille/2026-01-01_10-00-00/rencontre.json"), ANCIEN_FORMAT).unwrap();
        // Nom déjà pris dans la nouvelle racine.
        std::fs::create_dir_all(racine.join("2026-10-30-rencontre-comite-de-liaison-temiscamingue")).unwrap();

        migrer(&ancienne, &racine);

        let nouveau = racine.join("2026-10-30-rencontre-comite-de-liaison-temiscamingue-2");
        assert!(!vieux.exists());
        assert_eq!(std::fs::read(nouveau.join("salle.wav")).unwrap(), b"RIFF");
        let json = std::fs::read_to_string(nouveau.join("rencontre.json")).unwrap();
        let m: Meeting = serde_json::from_str(&json).unwrap();
        assert_eq!(m.dossier, "2026-10-30-rencontre-comite-de-liaison-temiscamingue-2");
        assert_eq!((m.id.as_str(), m.summary.as_deref()), ("2026-10-30_09-15-00", Some("Tout va bien.")));
        assert!(ancienne.join("vide").exists());
        assert!(donnees.join("corbeille/2026-01-01_10-00-00/rencontre.json").exists());
        assert_eq!(list_dans(&racine).rencontres.len(), 1);

        // Relancée au démarrage suivant : rien à refaire.
        migrer(&ancienne, &racine);
        assert_eq!(list_dans(&racine).rencontres.len(), 1);
        let _ = std::fs::remove_dir_all(&donnees);
    }

    #[test]
    fn deplacement_par_copie() {
        let base = temporaire("copie");
        let (de, vers) = (base.join("de"), base.join("vers"));
        std::fs::create_dir_all(de.join("sous")).unwrap();
        std::fs::write(de.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
        std::fs::write(de.join("sous/distance.wav"), "RIFF").unwrap();
        deplacer_par_copie(&de, &vers).unwrap();
        assert!(!de.exists());
        assert_eq!(std::fs::read(vers.join("sous/distance.wav")).unwrap(), b"RIFF");

        // Destination déjà présente : échec, l'original reste intact.
        std::fs::create_dir_all(&de).unwrap();
        std::fs::write(de.join("rencontre.json"), ANCIEN_FORMAT).unwrap();
        assert!(deplacer_par_copie(&de, &vers).is_err());
        assert!(de.join("rencontre.json").exists());
        assert!(vers.join("sous/distance.wav").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// `rencontre.json` de la 0.5 (format 0, sans numéro) avec tous ses champs : ordre du jour, points, nettoyage,
    /// pauses, voix provisoires, temps. Les formats d'avant (0.1 : `ANCIEN_FORMAT`, 0.2 sans voix, 0.4 sans temps) n'en
    /// sont que des sous-ensembles. Exemple fictif.
    const FORMAT_0_COMPLET: &str = r##"{
  "id": "2026-11-20_14-00-00",
  "dossier": "2026-11-20-rencontre-comite-des-loisirs",
  "title": "Comité des loisirs",
  "started_at": "2026-11-20T14:00:00-05:00",
  "duration_s": 120,
  "model": "ggml-large-v3-turbo-q5_0.bin",
  "segments": [
    {"start_ms": 0, "end_ms": 4000, "source": "Salle", "text": "Bon, on commence."},
    {"start_ms": 61000, "end_ms": 65000, "source": "Distance", "text": "Le le budget de la patinoire est adopté."}
  ],
  "summary": "# Compte rendu\n\nLe budget de la patinoire est adopté.",
  "agenda": {
    "file": "Ordre du jour.docx",
    "text": "1. Ouverture\n2. Patinoire",
    "points": [
      {"numero": "1", "titre": "Ouverture", "niveau": 1, "detail": ""},
      {"numero": "2", "titre": "Patinoire", "niveau": 1, "detail": "Responsable : Mireille"}
    ]
  },
  "periodes": [
    {"point": 0, "debut_ms": 0, "fin_ms": 60000, "declenchement": "Manuel"},
    {"point": 1, "debut_ms": 60000, "fin_ms": null, "declenchement": "Auto"}
  ],
  "nettoyage": {
    "phrases": [
      {"point": 1, "debut_ms": 61000, "fin_ms": 65000, "source": "Distance", "texte": "Le budget de la patinoire est adopté.", "segments": [1]}
    ],
    "groupes_faits": 2,
    "groupes": 2,
    "segments": 2,
    "sans_modele": false,
    "suspendu": false
  },
  "pauses": [{"debut_ms": 30000, "fin_ms": 40000}],
  "interrompue": true,
  "voix": {"tours": [{"debut_ms": 0, "fin_ms": 4000, "voix": 0}], "noms": ["Mireille"], "provisoire": true},
  "temps": {"transcription_s": 12, "nettoyage_s": 1, "compte_rendu_s": 300, "voix_s": 20}
}"##;

    #[test]
    fn formats_precedents() {
        // Chaque champ des anciens fichiers est relu, puis réécrit à l'identique : rien ne se perd.
        let racine = temporaire("formats-precedents");
        for (nom, json) in [("format-0-01", ANCIEN_FORMAT), ("format-0-05", FORMAT_0_COMPLET)] {
            std::fs::create_dir_all(racine.join(nom)).unwrap();
            std::fs::write(racine.join(nom).join("rencontre.json"), json).unwrap();
        }
        let h = list_dans(&racine);
        assert_eq!(h.rencontres.len(), 2);
        assert!(h.plus_recentes.is_empty() && h.illisibles.is_empty() && h.avis().is_empty());
        for m in &h.rencontres {
            assert_eq!(m.format, 0);
            m.save_dans(&racine).unwrap();
            let original: serde_json::Value = serde_json::from_str(if m.dossier == "format-0-01" { ANCIEN_FORMAT } else { FORMAT_0_COMPLET }).unwrap();
            let mut relu: serde_json::Value = serde_json::from_slice(&std::fs::read(m.dir_dans(&racine).join("rencontre.json")).unwrap()).unwrap();
            assert_eq!(relu["format"], FORMAT, "le numéro du format est écrit");
            // `dossier` : le nom du dossier fait foi (voir `charger`).
            for (cle, valeur) in original.as_object().unwrap().iter().filter(|(cle, _)| *cle != "dossier" && *cle != "started_at") {
                assert_eq!(relu.get(cle), Some(valeur), "{} : champ « {cle} »", m.dossier);
            }
            // `started_at` se réécrit dans le fuseau de la machine (UTC sur la CI) : seul l'instant doit être conservé.
            let instant = |v: &serde_json::Value| DateTime::parse_from_rfc3339(v.as_str().unwrap()).unwrap();
            assert_eq!(instant(&relu["started_at"]), instant(&original["started_at"]), "{} : champ « started_at »", m.dossier);
            // Les champs ajoutés depuis ont leur valeur par défaut et ne s'écrivent que s'ils servent.
            let relu = relu.as_object_mut().unwrap();
            relu.retain(|cle, _| !original.as_object().unwrap().contains_key(cle) && cle != "format" && cle != "dossier");
            for (cle, valeur) in relu.iter() {
                assert!(valeur.is_null() || valeur == &serde_json::json!([]), "{} : champ ajouté « {cle} » = {valeur}", m.dossier);
            }
        }
        let m = h.rencontres.iter().find(|m| m.dossier == "format-0-05").unwrap();
        assert_eq!(m.agenda.as_ref().unwrap().points[1].detail, "Responsable : Mireille");
        assert_eq!(m.periodes[1].declenchement, Declenchement::Auto);
        assert!(m.interrompue && m.voix.as_ref().unwrap().provisoire);
        assert_eq!(m.temps.total_s(), Some(313));
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn format_plus_recent_jamais_reecrit() {
        let racine = temporaire("format-plus-recent");
        // Champ inconnu dans un format plus récent : cette version l'effacerait en réécrivant le fichier.
        let recent = FORMAT_0_COMPLET.replacen("{\n", &format!("{{\n  \"format\": {},\n  \"nouveau\": [1, 2],\n", FORMAT + 1), 1);
        // Champ dont la forme a changé : illisible ici, mais son numéro se lit quand même.
        let change = recent.replacen("\"duration_s\": 120", "\"duration_s\": {\"secondes\": 120}", 1);
        for (nom, json) in [("recente", recent.as_str()), ("changee", change.as_str()), ("abimee", "{\"id\": ")] {
            std::fs::create_dir_all(racine.join(nom)).unwrap();
            std::fs::write(racine.join(nom).join("rencontre.json"), json).unwrap();
        }
        let h = list_dans(&racine);
        assert!(h.rencontres.is_empty());
        let mut recentes: Vec<_> = h.plus_recentes.iter().map(|d| d.file_name().unwrap().to_string_lossy().into_owned()).collect();
        recentes.sort();
        assert_eq!(recentes, ["changee", "recente"]);
        assert_eq!(h.illisibles, [racine.join("abimee")]);
        let avis = h.avis();
        assert_eq!(avis.len(), 2);
        assert!(avis[0].starts_with("2 rencontres ont été enregistrées par une version plus récente"), "{}", avis[0]);
        assert!(avis[1].contains("abimee"), "{}", avis[1]);

        // Lue tout de même (ligne de commande, fichier ouvert ailleurs) : jamais réécrite.
        let mut m: Meeting = serde_json::from_str(&recent).unwrap();
        m.dossier = "recente".into();
        assert_eq!(m.format, FORMAT + 1);
        assert!(m.save_dans(&racine).unwrap_err().to_string().contains("version plus récente"));
        assert_eq!(std::fs::read_to_string(racine.join("recente/rencontre.json")).unwrap(), recent, "fichier intact");
        assert!(charger_fichier(&racine.join("recente/rencontre.json")).is_err());
        assert_eq!(std::fs::read_to_string(racine.join("abimee/rencontre.json")).unwrap(), "{\"id\": ", "fichier abîmé intact");
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn nouvelle_rencontre_au_format_actuel() {
        let racine = temporaire("format-actuel");
        let m = Meeting::nouvelle_dans(&racine, "modele", Some("Essai".into()), Local::now());
        assert_eq!(m.format, FORMAT);
        m.save_dans(&racine).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(m.dir_dans(&racine).join("rencontre.json")).unwrap()).unwrap();
        assert_eq!(json["format"], FORMAT);
        assert_eq!(list_dans(&racine).rencontres[0].format, FORMAT);
        let _ = std::fs::remove_dir_all(&racine);
    }
}
