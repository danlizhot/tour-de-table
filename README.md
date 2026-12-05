<p align="center"><img src="assets/icon-256.png" width="128" alt="Logo de Tour de table"></p>

# Tour de table

![Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![Windows · macOS · Linux](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-natif-555555)
[![Microsoft Store](https://img.shields.io/badge/Microsoft%20Store-T%C3%A9l%C3%A9charger-0067B8?logo=microsoft&logoColor=white)](https://apps.microsoft.com/detail/9nz4g5fg7l15)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-2E7D32)](LICENSE)
![État : alpha](https://img.shields.io/badge/%C3%A9tat-alpha-E6A700)

> *Tout le monde parle, rien ne se perd.*

**Transcription de rencontres en français québécois, 100 % locale.**

Tour de table capte en même temps le **micro de la salle** et le **son des participants à distance**
(Teams, Zoom, Meet, Webex… tout ce qui sort de l'ordinateur), puis transcrit en français québécois
avec Whisper, directement sur votre machine. Aucun son ni texte ne quitte l'ordinateur.

**Windows : [Tour de table dans le Microsoft Store](https://apps.microsoft.com/detail/9nz4g5fg7l15)**, gratuit, mis à jour automatiquement. macOS et
Linux : voir les [versions sur GitHub](https://github.com/danlizhot/tour-de-table/releases).

📘 **[Guide d'utilisation (PDF imprimable)](https://danlizhot.github.io/tour-de-table/guide/guide-utilisation.pdf)**, avec des captures
d'écran pas à pas. Il est aussi livré avec l'application : bouton « Guide d'utilisation », au bas de la colonne de gauche : c'est
celui de la version installée, consultable sans connexion. Le menu « Aide », à côté du numéro de version, ouvre la fiche du
Microsoft Store et le projet sur GitHub, dans le navigateur.

![Capture d'écran](assets/capture.png)

Inspiré de [Meetily](https://github.com/Zackriya-Solutions/meetily), réécrit entièrement en Rust :

| | Meetily | Tour de table |
|---|---|---|
| Pile | Tauri + Next.js + serveur Python FastAPI | **Un seul exécutable Rust** |
| Interface | WebView (navigateur embarqué) | egui natif (rendu GPU) |
| Taille | Plusieurs centaines de Mo | **42 Mo** à télécharger sous Windows, 11 Mo sous macOS et Linux (whisper.cpp et llama.cpp inclus) |
| RAM au repos | WebView + Python | **~0,7 Go**, modèle Whisper déjà chargé (démarrage instantané) |
| Compte rendu | Ollama ou service infonuagique à configurer | **Qwen3.6 35B-A3B intégré** (Qwen3.5 9B sur les Mac de moins de 24 Go), rédigé point par point selon l'ordre du jour |
| Langue | Générique | **Français québécois** (invite, typographie OQLF, lexique) |

## Pourquoi Rust?

* whisper.cpp est en C/C++ : Rust s'y lie sans surcoût (pas de cgo, pas de ramasse-miettes
  qui interrompt le fil audio en temps réel).
* Le fil audio et la transcription tournent sans pauses imprévisibles, et l'exécutable est petit.
* L'écosystème couvre déjà tout le nécessaire : `cpal` pour l'audio (WASAPI loopback sous Windows,
  « process tap » sous macOS), `whisper-rs` et `egui`.

## Mémoire : 16 Go minimum

Tour de table n'offre **aucun choix de modèle** : il utilise toujours **Whisper Large v3 Turbo q5**
(574 Mo à télécharger, ~1,2 Go de RAM en transcription, mesuré : 0,9 à 1,15 Go), le meilleur
rapport précision/vitesse sur l'accent québécois. Rien à régler pour déployer l'application dans
une organisation. **16 Go de mémoire vive sont nécessaires** pour le compte rendu : sous ce seuil,
Tour de table l'indique au démarrage, ne télécharge pas le modèle de rédaction et ne rédige pas de
lui-même. Le bouton **Copier pour un assistant en ligne** (onglet Compte rendu, sur tous les postes)
copie une demande prête à coller dans Copilot ou ChatGPT : consignes de rédaction, ordre du jour et
transcription nettoyée avec le nom des voix. L'application n'envoie rien elle-même.

* Modèle **quantifié en 5 bits** : environ 3× moins de mémoire, avec une perte de précision minime.
* Il reste en mémoire entre les rencontres (démarrage instantané).
* Le compte rendu se fait **après** la rencontre. Le modèle de langue n'est donc jamais en
  concurrence avec Whisper pour la RAM.
* Le contexte audio de l'encodeur est ajusté à la durée de chaque énoncé (au moins 15 s), au lieu
  des 30 s fixes de Whisper.
* **Regroupement adaptatif** : si la transcription prend du retard, les énoncés en attente sont
  fusionnés en une seule passe d'encodeur (jusqu'à 28 s), et Tour de table rattrape tout seul son retard.
* Réglages automatiques : fils de calcul (tous les cœurs moins deux, au plus 8), décodage simple
  (sans faisceau ni relances), sensibilité de la détection de voix fixe.
* **Puce graphique décidée par mesure** (Windows, Vulkan) : une minute après le premier démarrage, quand
  l'application est inoccupée, un étalonnage d'environ 3 minutes compare la puce graphique au processeur
  sur un extrait synthétique de 20 s, pour la transcription et pour la rédaction, dans un processus à part.
  La puce n'est retenue que si elle fait gagner au moins 15 % du temps et donne le même texte. Une vieille
  puce (Intel UHD 630) reste écartée : plus lente, texte erroné. La rédaction par Qwen3.6 35B-A3B reste
  toujours sur le processeur, sans mesure : sur une Intel Iris Xe, la lecture d'une transcription d'une heure
  n'était pas finie après 82 minutes, contre 24 minutes sur le processeur. Un plantage du pilote en cours d'usage
  ramène le moteur sur le processeur pour de bon (la rédaction reprend aussitôt sur le processeur). Verdict
  dans `puce-graphique.json`, dans le dossier de données ; il est refait à chaque nouvelle version. Sur Mac,
  Metal est toujours utilisé. Sur certaines puces Intel, Whisper tourne parfois en boucle sur un passage
  (« l'examen final, l'examen final… ») là où le processeur transcrit juste : un énoncé qui boucle sur la
  puce est retranscrit sur le processeur, avec une copie du modèle chargée à la première boucle.

## Spécialisation québécoise

* **Invite québécoise** : Whisper imite le texte qui précède. Tour de table lui fournit un contexte rédigé
  en québécois (« on commence-tu? », « tsé », « pantoute », « courriel », « dîner »…), suivi de la
  fin de la transcription en cours pour garder les noms cohérents d'un énoncé à l'autre.
* **Typographie OQLF** : « 14h30 » devient « 14 h 30 », « $10 » devient « 10 $ », pas d'espace
  avant ? ! ;, et une espace avant le deux-points.
* **Lexique** (Paramètres) : noms propres, organismes et acronymes, un par ligne, pour guider la
  reconnaissance. On peut aussi y mettre des corrections, p. ex. `hydro québec => Hydro-Québec`.
* **Filtre d'hallucinations** : Whisper invente parfois « Sous-titrage Société Radio-Canada » ou
  « Merci d'avoir regardé » sur du silence. Ces phrases sont retirées. Une boucle (« Oui. Oui. Oui. … »,
  une même suite de 1 à 12 mots répétée 5 fois ou plus, ou le même segment 5 fois de suite) est réduite à
  une seule occurrence dès la sortie de Whisper : elle n'entretient plus la suite par le contexte, et un vrai
  « oui, oui, oui, oui » reste intact.
  Un énoncé qui boucle est d'abord transcrit une seconde fois, sans le texte précédent et avec les relances à
  température plus élevée de Whisper (seulement pour cet énoncé) : ce qui avait été dit sous la boucle est
  récupéré quand c'est possible ; sinon, la boucle est réduite.

## Nettoyage de la transcription

Dès l'arrêt de l'enregistrement (pour un import : dès la validation du découpage par point), la
transcription est nettoyée en quelques secondes, point par point (« Nettoyage — point 3 sur 8 »). Jamais pendant un
enregistrement ou une transcription : une rencontre qui démarre interrompt le nettoyage, qui
reprend ensuite là où il en était (même après une fermeture de l'application).

* **La transcription brute n'est jamais modifiée.** La fiche de la rencontre propose les deux
  versions (« Brute / Nettoyée ») et un bouton « Relancer le nettoyage ».
* **Par règles, sans modèle de langue** : phrases coupées entre deux énoncés recollées, boucles
  de Whisper (même phrase répétée trois fois ou plus) réduites, hésitations retirées (« euh »,
  « hum », « bon ben » en début de phrase, « le le »), expressions de remplissage isolées entre
  virgules (« , genre, », « en fait, ») et simples interjections (« Ok. »), sauf quand elles
  répondent à une question ou à une proposition (un « Oui. » après « Je propose… » est un vote).
  Puis lexique et typographie. Les québécismes porteurs de sens (« tsé », « pantoute »,
  « correct ») sont gardés, comme un prénom (« avec Ben hier »). Les listes sont dans
  `data/nettoyage.txt`. Une année dite en deux nombres (« en 20-24 », « depuis vingt vingt-quatre »)
  est récrite « 2024 », seulement après un mot de temps et jamais devant une unité (« 20-25 hectares »
  reste une fourchette).
* Le modèle de langue sert seulement au compte rendu : une correction de chaque phrase par le
  modèle prenait plus que la durée de la rencontre sur un ordinateur sans carte graphique.
* Le compte rendu part de la version nettoyée. Exports : `transcription-nettoyee.md`, et un
  `transcription.md` dans le dossier de chaque point.

## Reconnaissance des voix

Après chaque rencontre, quand l'application n'a rien d'autre à faire, Tour de table distingue les
personnes qui parlent : la transcription et ses exports affichent « Voix 1 », « Voix 2 »… au lieu de
« Réunion ». Le calcul prend environ un cinquième de la durée de la rencontre, sur le processeur, dans
un processus à part : un enregistrement ou un import qui démarre l'arrête, et il reprend ensuite.
Pour une rencontre plus ancienne : bouton « Reconnaître les voix » de l'onglet Transcription.

* « Nommer les voix » donne un nom ou un rôle à chaque voix, avec son temps de parole. Deux voix
  du même nom n'en font qu'une : une personne parfois coupée en deux voix se répare ainsi.
* Réglage fixe, sans paramètre : les voix de moins de 30 secondes de parole (rires, deux personnes à
  la fois) sont écartées. Sur trois rencontres d'essai, on retrouve le nombre de personnes, parfois
  avec une voix de plus ; un changement de volume ne change presque rien.
* Le compte rendu se sert des voix nommées pour les présences ; le texte rédigé ne lit pas encore les voix : leur
  effet sur la rédaction reste à mesurer.

**Voix en direct.** Pendant un enregistrement ou un import, Tour de table montre déjà qui parle : pastilles en
pointillé dans la transcription et carte « Qui parle », où l'on peut nommer les voix sans attendre la fin. Ces voix
sont provisoires (recalculées chaque minute, une voix apparaît après 30 s de parole) ; à la fin, le calcul complet
les remplace et reprend les noms donnés aux voix qui parlent aux mêmes moments. Le calcul tourne dans un processus
à part, sur un seul cœur (environ 4 % du temps réel).

## Ordre du jour et compte rendu

Déposez l'ordre du jour **avant** la rencontre (sur l'écran de départ) ou **après** (dans la fiche
de la rencontre). Vous pouvez glisser le fichier dans la fenêtre, utiliser « Parcourir… », ou le
saisir à la main.

* **Formats** : Word (`.docx`, ou `.doc` de Word 97-2003), PDF texte, `.txt`, `.md`. La
  numérotation automatique des listes Word est reconstituée (1., 2., 2.1…). Un PDF numérisé en
  image n'a pas de texte lisible.
* **Points** : l'ordre du jour devient une liste de points (« 1. », « 1) », « Point 1 : », « I. »,
  « a) », puces, sous-points). « Modifier les points » permet d'en ajouter, d'en renommer, d'en
  supprimer ou de les réordonner, avant ou pendant la rencontre.
* **Découpage par point** : « Débuter le point » (qui démarre l'enregistrement au besoin) marque
  le point en cours ; on peut revenir sur un point déjà traité ou passer « Hors point ».
  Raccourcis : Ctrl + flèche droite ou gauche (point suivant ou précédent), Ctrl + H (hors point),
  Cmd sur macOS. La transcription et les exports portent un intertitre par point.
* **Avant la rencontre**, les sujets et les noms de l'ordre du jour sont ajoutés à l'invite de
  Whisper, ce qui améliore la reconnaissance des noms propres et du jargon.
* **« Rédiger le compte rendu »** suit la forme des comptes rendus d'organisme : en-tête (titre,
  date et heure, reprises de l'ordre du jour s'il les annonce), présences, puis chaque point de
  l'ordre du jour avec la même numérotation, et la levée de la séance. Chaque point est rédigé au
  présent et à la troisième personne, en une synthèse de la discussion de quelques paragraphes, sans
  puces : ce qui est présenté (« Mme Bérubé présente… »), les points de vue et les questions
  soulevées, puis ce qui est convenu (« Il est convenu que… »). Le tour de table donne quelques
  phrases par personne, le varia un sous-titre par sujet, la prochaine rencontre quelques puces. Un point non abordé est indiqué comme tel, et le modèle a pour
  consigne de ne rien inventer.
* **Présences** : la liste reprend les noms donnés aux voix reconnues, sans passer par le modèle :
  une personne seulement nommée dans la discussion n'y figure pas, une personne qui n'a pas pris
  la parole non plus. Sans voix nommée, la section est omise. Les « Mme » et « M. » sont à relire.
* Le texte est rédigé en **français québécois standard** (terminologie et typographie de l'OQLF),
  puis la typographie est vérifiée par Tour de table (« 14 h 30 », « 2 500 $ »).
* **Garde-fou sur les chiffres** : tout montant ou nombre du compte rendu absent de la
  transcription et de l'ordre du jour est signalé dans un encadré « À vérifier ». Exemple réel
  avec Qwen2.5 7B : « budget dépassé de 200 $ », alors que 2 300 $ avaient été dépensés sur
  2 500 $. Le compte rendu reste un **brouillon à relire** avant diffusion.
* Sans ordre du jour, Tour de table produit un résumé des discussions, sujet par sujet.
* **Compte rendu par point** : quand la rencontre a un ordre du jour, le modèle lit d'abord toute la
  transcription et range chaque sujet discuté sous un seul point (« 4.1 | sujet »), pour qu'un sujet
  ne soit pas rédigé deux fois. Chaque point est ensuite rédigé d'après ses sujets et les seuls
  passages de la transcription où ils sont discutés, quatre points à la fois (« Compte rendu —
  point 3 sur 8 » compte les points terminés). Un point qui a des sous-points n'est qu'un intertitre ; une adoption ou la fin de
  la rencontre tient en une ou deux phrases. Un dernier appel ajoute la levée de la
  séance. Durée mesurée : de 0,7 à 1 fois la durée de la rencontre.
* **Rencontres sans ordre du jour** : la transcription complète est lue d'un coup, puis résumée dans
  l'ordre de la rencontre (un intertitre par sujet, sans rubrique de décisions ni de suites à donner) ;
  jusqu'à 6 144 jetons de résumé, assez pour une rencontre de trois heures et plus.
* **Temps de traitement** : la fiche indique le temps de chaque étape sur l'ordinateur et leur total
  (« Traitement : transcription 35 min · nettoyage 12 s · compte rendu 42 min · total 1 h 17 · voix 12 min
  (à part) »). Pour un enregistrement, la transcription ne compte que la fin, après « Arrêter » ; les voix,
  calculées quand l'ordinateur est libre, restent hors du total. Absent des rencontres d'avant.
* **Arrière-plan (Windows)** : fermer la fenêtre pendant un travail (transcription, nettoyage, compte rendu,
  voix) le laisse se terminer, avec une icône près de l'horloge (avancement, Ouvrir, Quitter) ; à la fin, une
  notification dit ce qui est prêt, avec « Ouvrir », et l'application se ferme. Jamais pendant un enregistrement.
  Relancer Tour de table ramène la fenêtre déjà ouverte au lieu d'en ouvrir une deuxième.
* Exporté dans `compte-rendu.docx` (Word : Calibri, titres en gras, puces, prêt à relire et à
  diffuser) et `compte-rendu.md`, et inclus dans `transcription.md`.

**Modèle de langue intégré : rien à installer.** Le programme auxiliaire `tourdetable-redaction`,
livré avec l'application, fait tourner llama.cpp sur l'ordinateur, avec un seul chargement du
modèle pour tout le compte rendu. Le modèle est choisi par l'application selon la mémoire vive
du poste, jamais par l'utilisateur :

* **Qwen3.6 35B-A3B**, en quantification APEX I-Nano (licence Apache 2.0, 11,7 Go à télécharger).
  Sur les postes de 24 Go et plus, il est chargé en entier (13 à 14 Go de mémoire pendant la
  rédaction). Sur les postes de 16 et de 20 Go, il est lu dans son fichier (mmap) : le système
  garde en mémoire les parties utilisées et libère les autres au besoin. Banc d'essai du
  25 novembre 2026, rédaction limitée à 10 Go de mémoire (quatre rencontres) : 34/44 en 47 min de
  moyenne, contre 29,5/44 en 66 min pour Qwen3.5 9B dans les mêmes conditions.
* **Mac de 16 et de 20 Go : Qwen3.5 9B** (licence Apache 2.0, 5,7 Go à télécharger, 8 à 10 Go de
  mémoire pendant la rédaction) : la rédaction y passe par la puce graphique, qui ne dispose que
  d'une partie de la mémoire.

Qwen3.5 4B, deux fois plus rapide que le 9B, inventait trop de sujets dans les comptes rendus. Ces
modèles réfléchissent par défaut avant de répondre : Tour de table désactive cette réflexion, trop
lente sur un ordinateur sans carte graphique.

Chaque téléchargement reprend là où il s'était arrêté, et sa taille et son SHA-256 sont vérifiés ;
un fichier endommagé est supprimé et téléchargé une seconde fois. À chaque démarrage, la taille
des modèles est contrôlée : s'il en manque un (ou si une nouvelle version a changé de modèle),
l'écran d'installation revient pour ce qui manque seulement.
La transcription doit être terminée avant la rédaction : les deux modèles ne calculent jamais en
même temps.

## Sources audio

| Système | Micro de la salle | Participants à distance |
|---|---|---|
| **Windows 10/11** | WASAPI | Loopback WASAPI sur la sortie (aucun pilote à installer) |
| **macOS 14.6+** | CoreAudio | « Process tap » CoreAudio (autorisation demandée au 1er usage) |
| **Linux** | ALSA / PulseAudio | Source `.monitor` de PulseAudio ou PipeWire (`parec`) |

**Deux modes**, choisis dans les Paramètres par une seule question : « Les participants à distance
sortent-ils dans les haut-parleurs de la salle? »
* **Non : sources séparées** (défaut) : chaque segment est étiqueté **Salle** ou **À distance**.
  Idéal avec un casque, ou un haut-parleur de conférence qui annule l'écho.
* **Oui : sources mixées**. Le micro capte aussi les participants à distance : les deux sources
  sont réunies, sinon ils seraient transcrits deux fois.

La capture loopback de Windows ne livre rien quand aucun son ne joue. Tour de table réaligne donc chaque
source sur l'horloge pour garder des horodatages justes.

## Utilisation

Le [guide d'utilisation](https://danlizhot.github.io/tour-de-table/guide/guide-utilisation.pdf) reprend ces étapes pas à pas,
avec des captures d'écran. Il est produit à partir de `docs/guide/guide.html` (contenu), `style.css` (mise en page
d'impression), `couverture.html` et des captures de `docs/guide/captures/` (thème clair, 1440 × 900, rencontre fictive) :
`python3 docs/guide/generer.py` (requiert Chromium ou Chrome, Pillow et les outils poppler).

1. Lancez Tour de table. Au premier démarrage, il installe tout seul ses modèles, sans rien
   demander : reconnaissance de la parole (574 Mo), reconnaissance des voix (46 Mo), puis rédaction
   des comptes rendus (11,7 Go ; 5,7 Go sur un Mac de moins de 24 Go).
   L'écran « Installation… » montre l'avancement et le temps restant. C'est la seule connexion
   Internet, et elle n'a lieu qu'une fois (Hugging Face). Vous pouvez fermer l'application en
   cours de route : l'installation reprend là où elle s'était arrêtée au démarrage suivant.
2. Au besoin, choisissez le micro et la sortie audio dans **Paramètres** (« Par défaut » convient
   le plus souvent). Sur l'écran **Nouvelle rencontre**, déposez l'ordre du jour si vous l'avez, cochez ce qu'on
   enregistre (micro de la salle, son de l'ordinateur), puis cliquez sur **Démarrer l'enregistrement**.
3. La transcription s'affiche au fil de la rencontre et elle est sauvegardée après chaque phrase.
   Vous ne perdez donc rien en cas de panne.
4. À l'arrêt : **Rédiger le compte rendu** (modèle de langue local), **Exporter** (Markdown,
   texte, sous-titres SRT) ou **Copier**.

**Importer un enregistrement existant** : bouton « Importer un enregistrement… » ou glisser le
fichier dans la fenêtre. Formats : MP4 (enregistrements Teams), M4A (Zoom, téléphones), MP3, WAV,
FLAC, OGG. Le fichier devient une rencontre comme les autres : ordre du jour, transcription et
compte rendu. Décodage entièrement intégré (Symphonia), sans logiciel à installer, et en flux :
même un enregistrement de plusieurs heures n'est jamais chargé entier en mémoire. Une copie
intacte du fichier est gardée dans `source/` ; l'audio est rangé en blocs de 2 minutes,
transcrits l'un après l'autre (la progression s'affiche par bloc).

À la fin de la transcription, avec un ordre du jour, l'application range l'audio par point
d'après les annonces reconnues (« on passe au point 3… »), sans rien demander. Sans ordre du
jour, tout reste hors point. Pour corriger, le bouton « Découper par points » de la fiche affiche la
transcription ligne par ligne : un clic sur une ligne y fait commencer un point, un clic sur l'en-tête d'un point
permet d'en changer, de le déplacer d'une ligne ou de le retirer, et le lecteur fait entendre le passage.
« Valider le découpage » range ensuite l'audio par point.

**Compte rendu automatique** : si un ordre du jour est joint (déposé avant l'import ou avant de
démarrer la rencontre), le compte rendu est rédigé dès la fin du nettoyage de la transcription
(pour un import, après le rangement de l'audio par point). On peut donc
déposer l'ordre du jour, importer l'enregistrement et revenir plus tard : tout est prêt.

**En arrière-plan** : la transcription d'un import et la rédaction du compte rendu se font
sans bloquer l'application, qui reste ouverte. Quand le compte rendu est prêt, un avis s'affiche
et l'icône est signalée dans la barre des tâches (le Dock sous macOS) si vous travaillez dans une
autre fenêtre. Sous Windows, l'icône montre aussi l'avancement de l'import et du compte rendu,
comme une barre de progression. Le bouton **Visualiser** de la fiche ouvre le compte rendu dans
Word (`compte-rendu.docx`).

**Réécouter** : un lecteur est fixé au bas de la fiche. La lecture part du bouton ▶ d'un paragraphe de la
transcription, du bouton « Écouter » d'un point du compte rendu, ou d'un clic sur la ligne du temps, qui montre les
points (en haut) et qui parle (en bas) ; elle continue ensuite d'elle-même, avec des bonds de 5 s en arrière ou en
avant, et la transcription suit le paragraphe entendu. « Voir dans la transcription » ouvre le passage d'un point à
côté du compte rendu pour comparer. L'audio est lu par morceaux de 20 s, jamais chargé en entier ; pas d'écoute
pendant un enregistrement (le son de l'ordinateur serait capté).

**Paramètres** : seulement le micro et la sortie audio, la question sur les haut-parleurs de la
salle et le lexique. Le thème clair ou foncé se change par le bouton au bas de la colonne de gauche. Tout le reste (modèles, performance, détection de voix, conservation de
l'audio, compte rendu automatique) est décidé par l'application.

Ligne de commande, pour transcrire un enregistrement existant (il devient une rencontre du
dossier Musique, découpée par point d'après les annonces détectées, acceptées sans vérification).
Elle ne télécharge rien : lancez l'application une première fois, ou copiez les modèles (voir
« Déploiement en organisation »).

```
tourdetable --transcrire enregistrement.m4a                       # MP4, M4A, MP3, WAV, FLAC, OGG
tourdetable --compte-rendu ordre-du-jour.docx enregistrement.mp4   # ou transcription.txt
```

Emplacement des données. Les rencontres sont dans le dossier Musique, une par dossier nommé
d'après sa date et son titre (`2026-10-30-rencontre-ca-mensuel`, ou `2026-10-30-rencontre`
sans titre). Avec un ordre du jour déposé avant de commencer, le nom vient du fichier :
« 20260708-Oj-Comité économique.pdf » donne `2026-10-30-rencontre-comite-economique` (date de la
rencontre, sans la date ni la mention « Oj » du fichier). Renommer une rencontre ne renomme pas son dossier. Pendant la rencontre, l'audio
est écrit en blocs de 2 minutes ; à la fin, ils sont remplacés par un seul fichier,
`AAAAMMJJ-Rencontre-Tour de table.wav` (mode « Sources séparées » : un fichier `-salle` et un
fichier `-distance`). Le bouton « Archiver » de la fiche comprime une rencontre dans
`Tour de table/Archives/<dossier>.zip` et la retire de l'historique ; le bouton « Archives », au bas de
l'historique, ouvre ce dossier. « Supprimer définitivement » (corbeille de la fiche, après confirmation) efface
le dossier de la rencontre sans passer par la corbeille du système ; « Annuler l'import », sur la carte d'un import
en cours, arrête sa transcription et efface ce qu'il a créé (jamais le fichier importé). Le dossier n'est retiré
qu'une fois que plus rien n'y travaille, et il est d'abord marqué (`a-supprimer`) : une suppression inachevée
(application fermée, fichier encore ouvert) se termine au démarrage suivant. Les modèles, la configuration et
le journal restent dans le dossier de l'application ; l'ancienne corbeille (jusqu'à la version 0.2.0) passe
dans les archives au lancement. Les rencontres des versions
précédentes (et celles de « Noter », l'ancien nom) y sont déplacées automatiquement au lancement.

| Système | Rencontres et archives | Modèles, paramètres, journal |
|---|---|---|
| Windows | `Musique\Tour de table\` | `%APPDATA%\TourDeTable\TourDeTable\data\` |
| macOS | `~/Music/Tour de table/` | `~/Library/Application Support/ca.TourDeTable.TourDeTable/` |
| Linux | `$XDG_MUSIC_DIR/Tour de table/` (souvent `~/Musique`) | `~/.local/share/tourdetable/` |

## Déploiement en organisation

L'application est distribuée **sans aucun modèle** et n'a **aucun paramètre** de déploiement.

**Accès réseau.** Au premier démarrage, les modèles sont téléchargés depuis Hugging Face. À
autoriser dans le pare-feu ou le filtre Web : `huggingface.co`, qui redirige vers ses serveurs de
téléchargement en `*.hf.co` (constaté le 25 octobre 2026 : `us.aws.cdn.hf.co` depuis l'Amérique
du Nord ; le nom varie selon la région, d'où le joker). Un proxy est suivi s'il est déclaré dans
les variables d'environnement `HTTPS_PROXY`, `HTTP_PROXY` ou `ALL_PROXY` (exceptions :
`NO_PROXY`) ; le proxy configuré dans les réglages de Windows ou de macOS n'est pas lu. Les
certificats sont vérifiés par le magasin du système : un proxy qui inspecte le trafic chiffré
fonctionne si son autorité de certification est installée sur le poste.

**Postes sans accès Internet.** Copiez d'avance les fichiers du poste (la reconnaissance
vocale, les deux modèles de reconnaissance des voix, et le modèle de rédaction qui correspond à sa
mémoire vive) dans le dossier des modèles, sous les noms de la première colonne. Au démarrage, Tour de table calcule leur empreinte (quelques secondes, sans écran
d'installation) et les utilise directement ; un fichier dont l'empreinte ne correspond pas est
supprimé, et l'écran d'installation tente de le télécharger.

| Fichier | Octets | SHA-256 | Source |
|---|---|---|---|
| `ggml-large-v3-turbo-q5_0.bin` | 574 041 195 | `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2` | https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin |
| `pyannote-segmentation-3.0.onnx` | 5 992 913 | `220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079` | https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/main/model.onnx |
| `3dspeaker-eres2net-base-16k.onnx` | 39 593 762 | `f1ee61be04000b50392a63442e5dd9feaea7e81dddd494d3647cf1c3d88a1498` | https://huggingface.co/csukuangfj/speaker-embedding-models/resolve/main/3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx |
| `Qwen3.5-9B-Q4_K_M.gguf` (Mac de moins de 24 Go) | 5 680 522 464 | `03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8` | https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf |
| `Qwen3.6-35B-A3B-APEX-MTP-I-Nano.gguf` | 11 686 645 344 | `c41cdce38c767a13eccc65a676d28a5506ef285c31614d1e7d822979b9b3559e` | https://huggingface.co/mudler/Qwen3.6-35B-A3B-APEX-MTP-GGUF/resolve/main/Qwen3.6-35B-A3B-APEX-MTP-I-Nano.gguf |

| Système | Dossier des modèles (pour chaque utilisateur) |
|---|---|
| Windows | `%APPDATA%\TourDeTable\TourDeTable\data\modeles\` |
| macOS | `~/Library/Application Support/ca.TourDeTable.TourDeTable/modeles/` |
| Linux | `~/.local/share/tourdetable/modeles/` (ou `$XDG_DATA_HOME/tourdetable/modeles/`) |

Vérification de l'empreinte avant la copie : `Get-FileHash fichier` (PowerShell), `shasum -a 256
fichier` (macOS) ou `sha256sum fichier` (Linux). La version du Microsoft Store tourne dans un
paquet dont Windows peut rediriger le dossier `%APPDATA%` ; pour un déploiement hors ligne,
préférez la version `.zip`, ou vérifiez l'emplacement réel dans la première ligne de
`journal.txt`.

**Dossier des rencontres partagé.** Le dossier `Musique\Tour de table` peut être synchronisé (OneDrive, lecteur
réseau). Le format des fichiers est stable et décrit dans [docs/format-des-fichiers.md](docs/format-des-fichiers.md) :
chaque version lit les rencontres des versions précédentes, et une version plus ancienne ne réécrit jamais une rencontre
enregistrée par une version plus récente (elle demande de mettre l'application à jour). Gardez quand même la même
version sur les postes qui partagent un dossier.

## Dépannage

* **Journal** : chaque lancement écrit `journal.txt` dans le dossier de données (voir plus haut),
  et le lancement précédent est conservé dans `journal-precedent.txt`. Joignez-le à toute
  demande d'aide.
* **L'application ne s'ouvre pas** (machine virtuelle, bureau à distance, pilote graphique
  absent) : Tour de table essaie d'abord Direct3D 12 sous Windows, y compris son rendu logiciel
  WARP, qui fonctionne sans carte graphique, puis OpenGL. Si les deux échouent, une boîte de
  dialogue affiche la raison. Pour imposer un moteur, définissez la variable d'environnement
  `TOURDETABLE_AFFICHAGE` à `wgpu` ou à `glow`.
* **Linux sous Wayland** : la fenêtre s'ouvre par X11 (XWayland) quand il est disponible, car
  le glisser-déposer de fichiers ne fonctionne pas autrement. Si l'affichage est flou ou mal
  dimensionné, définissez `TOURDETABLE_WAYLAND=1` pour garder Wayland (sans glisser-déposer :
  utilisez alors « Importer un enregistrement… »).

## Compilation

Prérequis : Rust (stable), CMake, Clang/LLVM. Sous Linux, ajoutez `libasound2-dev`.

```
cargo build --release                    # CPU (Windows, Linux)
cargo build --release --features metal   # macOS Apple Silicon (GPU)
cargo build --release --workspace --features vulkan,tourdetable-redaction/vulkan  # Windows livré (SDK Vulkan requis)
cargo build --release --features cuda    # GPU NVIDIA (CUDA requis)
cargo test
```

Pour un exécutable à distribuer, ajoutez `GGML_NATIVE=OFF` (sinon il est optimisé pour le seul
processeur de la machine qui compile). Le flux GitHub Actions `.github/workflows/build.yml`
produit Windows (`.zip`), macOS (`.app`) et Linux (`.tar.gz`) à chaque étiquette `v*`, ou à la
demande (« Run workflow » dans l'onglet Actions) ; une PR ne compile que Windows.

Pour régénérer les icônes et les tuiles du Store à partir de `assets/logo.svg` : `cargo run --example gen_icons`.

### Microsoft Store

La compilation Windows produit aussi `tourdetable-windows-x64.msix`, le paquet pour le
Microsoft Store (manifeste : `packaging/windows/AppxManifest.xml`, identité du Partner Center).
Il n'est pas signé : le Store le signe à la publication. Les textes de la fiche du Store sont dans
`packaging/windows/fiche-store.md`, et la politique de confidentialité dans `CONFIDENTIALITE.md`. Celle-ci est publiée à
https://danlizhot.github.io/tour-de-table/confidentialite/ (GitHub Pages, dossier `docs/` de la
branche `main` ; l'ancienne adresse `tour-de-table-confidentialite` redirige vers celle-ci). Après une
modification, régénérez la page avec
`python3 -I packaging/politique_html.py CONFIDENTIALITE.md docs/confidentialite/index.html`.

## Architecture

```
src/
  main.rs        point d'entrée (interface ou --transcrire)
  ui/mod.rs      interface egui : état, boucle, historique
  ui/colonne.rs  colonne de gauche : nouvelle rencontre, historique, guide, archives, paramètres, thème, menu Aide
  ui/nouvelle.rs écran « Nouvelle rencontre »
  ui/live.rs     rencontre en cours, import, contrôles
  ui/past.rs     fiche d'une rencontre, compte rendu
  ui/onglets.rs  onglets de la fiche (ordre du jour, transcription, compte rendu), un volet ou deux côte à côte
  ui/nettoyage.rs file du nettoyage, « Brute / Nettoyée »
  ui/agenda.rs   ordre du jour
  ui/settings.rs Paramètres
  ui/installation.rs installation des modèles au premier démarrage
  ui/apparence.rs palettes des thèmes clair et foncé, police Inter, boutons, cartes, pastilles
  ui/widgets.rs  transcription, Markdown, logo vectoriel
  ui/suppression.rs « Supprimer définitivement » et « Annuler l'import »
  ui/arriere_plan.rs fenêtre fermée pendant un travail (Windows) ; zone_notification.rs, notification.rs, instance.rs
  audio/mod.rs   capture micro + loopback par plateforme
  audio/dsp.rs   mono, rééchantillonnage 16 kHz (FIR), détection de voix, découpage
  recorder.rs    session : alignement horloge, mixage, changement de point
  audio/blocs.rs audio en blocs de 2 min par point, puis fichier unique : index, reconstitution, réparation
  stt.rs         fil Whisper (modèle gardé en mémoire)
  quebec.rs      invite, typographie, lexique, filtre d'hallucinations
  nettoyage.rs   nettoyage de la transcription, par règles (data/nettoyage.txt)
  storage.rs     rencontres (JSON) et exports MD/TXT/SRT
  voix.rs        reconnaissance des voix, processus tourdetable --voix (calcul par tourdetable-voix)
  regroupement.rs regroupement des empreintes de voix (liaison moyenne, seuil fixe)
  ui/voix.rs     file de la reconnaissance des voix, « Nommer les voix »
  voix_direct.rs voix provisoires pendant l'enregistrement, processus tourdetable --voix-direct
  models.rs      modèles (Whisper, rédaction), téléchargement et vérification
  agenda.rs      lecture de l'ordre du jour (Word, PDF, texte)
  summary.rs     compte rendu par le modèle intégré (découpage des longues rencontres)
  docx.rs        export du compte rendu en Word
  audio/import.rs  import d'enregistrements (MP4, M4A, MP3, WAV, FLAC, OGG), décodage en flux
  audio/frontieres.rs  rangement par point de l'audio d'un import (ou « Découper par points »)
  audio/lecture.rs écoute par morceaux : frontière, paragraphe, point (pause, avancement)
  ui/ecoute.rs   lecteur fixe au bas de la fiche : lecture continue, ligne du temps des points et des voix
  ui/mode_decoupage.rs « Découper par points » dans la transcription
  ui/verification.rs  vérification des frontières proposées à la fin d'un import
  cli.rs         commandes --transcrire et --compte-rendu
redaction/       programme auxiliaire de rédaction (llama.cpp), séparé à cause de ggml
voix/            programme auxiliaire de reconnaissance des voix (sherpa-onnx), séparé à cause de std::regex
```

Fils d'exécution : `audio` (capture → 16 kHz → VAD → énoncés) → `whisper` (transcription) →
interface. Aucun travail lourd ne se fait dans le fil de l'interface.

## Le logo

Une **table ronde** vue de haut, huit **participants** autour et, au centre, une **onde sonore** :
la conversation qui fait le tour de la table. Le tout sur le **bleu du drapeau du Québec**.
Source vectorielle : `assets/logo.svg`.

## Nous joindre

[tourdetable.app@outlook.com](mailto:tourdetable.app@outlook.com)

## Licence

MIT. Inspiré de Meetily (MIT, Zackriya Solutions). Le zip Windows contient `vulkan-1.dll`, le chargeur
Vulkan de Khronos (Apache 2.0).
La police Inter (The Inter Project Authors) est intégrée à l'exécutable sous la licence SIL Open Font
License 1.1 (`assets/polices/LICENCE-Inter-OFL.txt`).
