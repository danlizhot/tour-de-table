# Format des fichiers d'une rencontre

Chaque rencontre est un dossier de `Musique/Tour de table` (Windows : `Musique\Tour de table`). Son nom
(`AAAA-MM-JJ-rencontre-…`) est fixé à la création : renommer la rencontre dans l'application ne le change pas.

```text
2026-11-20-rencontre-comite-des-loisirs/
  rencontre.json              la rencontre : transcription, ordre du jour, découpage, compte rendu, voix
  index-audio.json            liste des blocs audio (environ 2 minutes chacun)
  00-hors-point/passage-01/bloc-001-salle.wav …
  01-ouverture/passage-01/…   un dossier par point de l'ordre du jour, avec sa transcription.md
  transcription.md, .txt, .srt, transcription-nettoyee.md
  compte-rendu.md, compte-rendu.docx
```

Seuls `rencontre.json`, `index-audio.json` et les fichiers audio font foi. Les fichiers `.md`, `.txt`, `.srt` et
`.docx` sont des exports, réécrits à chaque modification : on peut les ouvrir, les copier ou les supprimer, pas les
modifier pour changer la rencontre. Les rencontres d'avant les blocs gardent `salle.wav`, `distance.wav` ou
`reunion.wav`.

## Numéro de format

`rencontre.json` et `index-audio.json` commencent par un numéro de format :

```json
{
  "format": 1,
  "id": "2026-11-20_14-00-00",
  …
}
```

| Format | Versions | Changement |
|---|---|---|
| 0 (absent) | 0.1 à 0.5 | Les champs se sont ajoutés un à un, toujours facultatifs |
| 1 | 0.6 et suivantes | Numéro de format écrit dans les deux fichiers |

## Engagements

1. **Toute version lit les rencontres de toutes les versions précédentes**, sans rien perdre. Un champ ajouté est
   toujours facultatif. Un champ n'est jamais renommé ni retiré, et son sens ne change pas.
2. **Le numéro de format augmente dès que ce qu'on écrit change** : champ ajouté, ou nouvelle valeur possible d'un
   champ.
3. **Une version ne réécrit jamais une rencontre d'un format plus récent que le sien.** Elle l'ignorerait en partie
   et effacerait, en la réécrivant, ce qu'elle ne connaît pas. Elle ne l'affiche pas et dit au démarrage qu'il faut
   mettre l'application à jour. C'est le cas d'un dossier `Tour de table` partagé (OneDrive, réseau) entre des postes
   qui n'ont pas la même version.
4. **Une rencontre illisible n'est ni modifiée ni supprimée.** Elle est nommée dans un avis au démarrage et reste
   telle quelle dans son dossier.
5. Les fichiers sont écrits de façon atomique (fichier `.tmp` forcé sur le disque, puis renommé) : une coupure de
   courant laisse l'ancienne version ou la nouvelle, jamais un fichier tronqué.

Pour les développeurs : `storage::FORMAT`, les tests `formats_precedents` et `format_plus_recent_jamais_reecrit`
(`src/storage.rs`) et `format_de_l_index` (`src/audio/blocs.rs`). Chaque nouveau format ajoute aux tests un exemple
du précédent.

## `rencontre.json`

| Champ | Contenu | Depuis |
|---|---|---|
| `format` | Numéro de format | 0.6 |
| `id` | Identifiant fixé à la création (`AAAA-MM-JJ_HH-MM-SS`) | 0.1 |
| `dossier` | Nom du dossier ; le dossier réel fait foi | 0.1.2 |
| `title` | Titre de la rencontre | 0.1 |
| `started_at` | Début (ISO 8601, avec le fuseau) | 0.1 |
| `duration_s` | Durée en secondes | 0.1 |
| `model` | Modèle de reconnaissance vocale employé | 0.1 |
| `segments` | Transcription brute, jamais modifiée : `start_ms`, `end_ms`, `source` (`Salle`, `Distance`, `Mixte`), `text` | 0.1 |
| `summary` | Compte rendu (ou résumé) en Markdown | 0.1 |
| `agenda` | Ordre du jour : `file`, `text`, `points` (`numero`, `titre`, `niveau`, `detail`) | 0.1 |
| `periodes` | Découpage par point : `point` (indice dans `points`, `null` hors point), `debut_ms`, `fin_ms`, `declenchement` (`Manuel`, `Auto`) | 0.1 |
| `nettoyage` | Transcription nettoyée : `phrases` (`point`, `debut_ms`, `fin_ms`, `source`, `texte`, `segments`) et l'état du travail | 0.1 |
| `pauses` | Pauses : `debut_ms`, `fin_ms` | 0.1 |
| `interrompue` | Arrêtée par une panne (écrit seulement si vrai) | 0.2 |
| `voix` | Voix reconnues : `tours` (`debut_ms`, `fin_ms`, `voix`), `noms`, `provisoire` (0.5) | 0.3 |
| `temps` | Temps de traitement en secondes : `transcription_s`, `nettoyage_s`, `compte_rendu_s`, `voix_s` | 0.5 |

Les heures `…_ms` sont en millisecondes depuis le début de l'enregistrement, pauses comprises.

## `index-audio.json`

| Champ | Contenu |
|---|---|
| `format` | Numéro de format (0.6) |
| `frequence` | Échantillons par seconde (16 000) |
| `blocs` | Un bloc par fichier audio : `point`, `passage`, `numero`, `source`, `decalage` (premier échantillon depuis le début), `echantillons`, `duree_ms`, `fichier` (chemin relatif, séparé par « / »), `sha256`, `position` (dans un fichier consolidé) |

Un `fichier` qui sort du dossier de la rencontre (chemin absolu, « .. ») rend l'index illisible : un dossier reçu
d'ailleurs ne peut désigner aucun autre fichier de l'ordinateur.
