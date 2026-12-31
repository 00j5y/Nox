# Nox · Version de développement du 25 décembre 2026

L’application se construit, passe ses tests et se lance sur un Mac virtuel GitHub sous macOS 15.8.3. L’ouverture, le survol, un clic et la fermeture y ont été filmés. Le rendu HTML reste un aperçu. Les autorisations, les lecteurs, les fichiers, les écrans multiples et l’encoche réelle demandent encore un Mac physique.

## Ce qui est intégré au code

| Fonction | Comportement prévu | Limites à vérifier |
|---|---|---|
| Encoche | Survol, clic, démarrage animé, transitions réversibles, état compact, activité, alerte et dépôt de fichiers | Réactivité après une inversion, clics sur le bord, VoiceOver et caméra |
| Guide de premier lancement | Quatre questions, une réponse par tuile et un exemple dans l’encoche. Rien n’est enregistré avant le dernier clic, sauf que le guide a été vu. **Set up later** et Échap n’appliquent rien. Il s’ouvre une fois, aussi après une mise à jour depuis 0.2.0, puis par **Setup guide…** | Demandes d’accès réelles, VoiceOver, plusieurs écrans et encoche physique. Un écran trop petit garde l’animation d’ouverture seule |
| Écrans | Encoche virtuelle, écran principal ou sélection individuelle parmi les cinq premiers, tailles normale et large, échelle native. Un écran coupé le reste après débranchement et relance : seul l’identifiant que macOS lui donne est retenu, pour 32 écrans au plus | Sans identifiant, ou si deux écrans branchés ont le même, le choix ne dure que jusqu’au débranchement ou à la fermeture. Tester deux écrans du même modèle, Spaces, veille, ProMotion et plein écran |
| Activités | Minuteur, chronomètre, batterie, musique, rendez-vous et tâches locales. Les rendez-vous des cinq prochaines minutes sont prioritaires | Les compteurs de session ne sont pas restaurés au redémarrage. Vérifier les changements d’heure |
| Bulles latérales | Première activité dans l’encoche, deux suivantes au plus dans des bulles noires un peu moins hautes que l’encoche et décollées du haut de l’écran, un seul signe chacune, sans titre ni nom : pochette ou anneau de huit traits, sans icône. Clic vers la carte, option **Side bubbles** active par défaut. Musique et horloge unique restent sans bulle : elles partagent l’encoche, ou la musique l’occupe seule avec **Music before timers** | Non essayées sur un Mac physique. Une bulle peut couvrir un menu ou une icône de la barre de menus, l’option permet alors de les couper. Elle y prend, intervalle compris, jusqu’à 55 points de plus de chaque côté sur la plus haute encoche testée, 43 points. Focus et chronomètre se distinguent par leur couleur, et par leur nom dans VoiceOver. Sans Retina, les huit traits se touchent sur une encoche virtuelle, mais la part allumée se lit. Un clic dans la moitié de l’intervalle proche de l’encoche peut l’ouvrir. Elles se cachent sans place suffisante, sous une carte ouverte, pendant le lecteur plein écran et au verrouillage. Fluidité, clics voisins, VoiceOver, mémoire et processeur à mesurer |
| Claude Code | Désactivé par défaut. **Connect** ajoute un hook à cinq événements de `~/.claude/settings.json`, après un second clic et une [copie du fichier](#suivre-claude-code), et **Disconnect** retire uniquement ces hooks. À défaut, les lignes sont à coller soi-même. Pendant une tâche : icône à gauche, **Working** ou les premiers mots de la demande à droite, texte sur deux lignes au plus dans Today. Fin ou erreur annoncée quatre secondes, sans la réponse ni le détail. Huit sessions suivies au plus par assistant, la plus récente affichée. Ordre : rendez-vous, musique avec **Music before timers**, Focus, chronomètre, assistants, musique, progression | Non essayé sur un Mac, ni avec Claude Code. L’identifiant de l’application Claude, qui sert à trouver son icône, reste à confirmer : à défaut, un signe neutre dessiné par Nox. À droite de la caméra, la place ne laisse voir qu’un ou deux mots. Voir les [limites](#suivre-claude-code) |
| Codex | Désactivé par défaut. Mêmes boutons, mêmes dessins et mêmes durées que Claude Code, avec son propre **Show the prompt**. **Connect** ajoute un hook à quatre événements de `~/.codex/hooks.json`, après un second clic et une copie. Rien ne s’affiche avant l’[approbation des hooks dans Codex](#suivre-codex), que Nox explique sans pouvoir la donner ni la constater | Non essayé sur un Mac, ni avec Codex. Voir les [limites](#suivre-codex) |
| Antigravity | Désactivé par défaut. Mêmes boutons, mêmes dessins et mêmes durées que Claude Code, avec son propre **Show the prompt**. **Connect** ajoute une entrée `nox`, pour deux événements, à `~/.gemini/config/hooks.json`, après un second clic et une copie. L’application, le CLI et les éditeurs sont suivis ensemble | Non essayé sur un Mac, ni avec Antigravity. Voir les [limites](#suivre-antigravity) |
| T3 Code | Une tâche de Claude Code ou de Codex lancée depuis T3 Code porte le nom et l’icône de T3 Code. Aucun réglage de plus : les hooks, **Show the prompt** et les limites restent ceux de l’assistant | Non essayé sur un Mac, ni avec T3 Code. Voir les [limites](#t3-code) |
| OpenBot | Une tâche de Claude Code lancée depuis OpenBot porte le nom et l’icône d’OpenBot, si **Use my Claude Code setup** est activé dans OpenBot. Nox n’y touche jamais et n’ajoute aucun réglage | Non essayé sur un Mac, ni avec OpenBot. Voir les [limites](#openbot) |
| Musique | Détection des lecteurs ouverts à la consultation du réglage, connexion volontaire puis lecteur retenu d’un lancement à l’autre, sans jamais l’ouvrir, titre, artiste, commandes et recherche dans la piste | Music et Spotify uniquement. Les notifications sont des indices. Une lecture qui échoue est retentée pendant une seconde, sans oublier le lecteur. Une piste sans durée, comme une radio, n’affiche pas de temps. Music ne donne pas toujours sa piste, comme certains titres en streaming hors bibliothèque depuis macOS 26 (erreur -1728) : Nox affiche alors le titre et l’artiste annoncés par le signal de lecture de Music, contenu non documenté, gardé en mémoire seulement. Sans signal pour la piste en cours, il indique qu’elle ne peut pas être lue. Autorisations et dictionnaires AppleScript à tester avec les lecteurs installés |
| Carte transparente | Noire contre la caméra, puis verre clair laissant voir le bureau une fois ouverte. Verre système sur macOS 26, flou système avant. L’encoche au repos reste noire. Réglage dédié et respect de Réduire la transparence | Rendu, contraste et consommation à vérifier sur un vrai Mac |
| Lecteur plein écran | S’ouvre depuis la pochette de la carte. Fond tiré de la pochette, heure, piste, volume, aléatoire, répétition et paroles. Échap ferme, espace met en pause, les flèches changent de piste ou de volume, L affiche les paroles | Commandes à essayer avec Music et Spotify. Spotify n’a pas de répétition d’un seul titre |
| Paroles | Paroles enregistrées dans Music, puis LRCLIB si l’accord a été donné. Titre, artiste et durée envoyés, seulement quand les paroles sont affichées | Tous les titres n’ont pas de paroles synchronisées. Sans minutage, la ligne suivie n’est pas mise en avant |
| Paroles sur le bureau | Un clic sur la note de la carte musicale, ou **Lyrics on Desktop** dans le menu, pose les paroles entre le fond d’écran et les icônes. Sept styles au choix sur la carte, le dernier est retenu. Éteint à chaque lancement. Rien n’est dessiné pendant une pause, sur un bureau entièrement couvert ou sur un Mac verrouillé. Stomp demande une copie de la pochette de 1600 pixels. **Reduce motion** retire les traînées | LRCLIB donne l’heure de chaque ligne, pas de chaque mot : le moment d’un mot est estimé d’après sa longueur. Sans paroles synchronisées, le titre et l’artiste défilent. Consommation à mesurer sur un vrai Mac |
| Lecteur verrouillé | Petite carte musicale au-dessus de l’écran verrouillé, désactivée par défaut | Même passage privé par SkyLight que le cadenas. Clics à vérifier sur un vrai écran verrouillé |
| Pochettes | Miniature locale de 96 pixels, copie de 640 pixels tant que le lecteur plein écran est ouvert. Retournement au changement de piste. Animation décorative sans microphone | Les pochettes Spotify viennent du serveur d’images de Spotify, seulement après accord. Le processus temporaire osascript compte dans les mesures |
| Indicateurs | Charge, volume et sourdine de part et d’autre de la caméra. Carte pour les seuils bas, le changement de sortie et l’arrivée ou le départ d’un appareil audio Bluetooth. Modèle et niveaux gauche, droite et boîtier des AirPods, lus une fois à la connexion puis à l’ouverture de Today | Les indicateurs système restent actifs. Aucune détection des accessoires non audio ou du jumelage. Les niveaux viennent de `system_profiler`, lancé hors de Nox, et n’ont pas été confirmés avec de vrais AirPods |
| Verrouillage | Cadenas animé à la fermeture et à l’ouverture de session, sans aucune autre information affichée, sauf le lecteur s’il a été activé | Essayé avec des notifications simulées. L’affichage au-dessus de l’écran verrouillé passe par des fonctions privées de SkyLight, chargées à la demande. Si elles manquent, le cadenas n’apparaît qu’au retour sur le bureau. Incompatible avec une diffusion sur le Mac App Store |
| Étagère | 128 références locales au maximum, partage natif, aperçu Quick Look et glisser-déposer sortant | Les fichiers déplacés et les pièces jointes promises ne sont pas suivis. Retirer une référence laisse le fichier intact |
| Presse-papiers | Capture manuelle après activation, texte, images et chemins, recherche, épingles, délais, quotas et exclusions | Les étiquettes de source restent déclaratives. Les copies sans étiquette sont refusées par défaut. Une image peut consommer de la mémoire avant validation de sa taille |
| Calendrier | Autorisation EventKit sur action, aujourd’hui et demain, compte à rebours et liens HTTPS reconnus vers Meet, Teams, FaceTime et Zoom | Lecture seule dans le code. macOS demande l’accès complet pour lire. Les invitations refusées peuvent apparaître |
| Suivi | CPU, mémoire, réseau et batterie sur la carte visible. Échantillons réutilisés, économie d’énergie et désactivation possibles | GPU et température non affichés. Les mesures de l’ordinateur ne remplacent pas la sonde dédiée à Nox |
| Réglages | 15 sections, raccourcis du menu, options d’ouverture à la connexion, vitesse, sensibilité du survol et confidentialité | Raccourcis internes uniquement, interface en anglais, validation visuelle et clavier requise |
| Distribution | Icône, scripts de paquet local, vérificateur de reçu et de manifeste facultatif | Ni vente, ni clés de production, ni mise à jour automatique, ni notarisation |

## Signaler une progression locale

Activer **Settings → Live Activities → Progress from other apps**. Une application locale peut ensuite transmettre une catégorie et un pourcentage entier. Exemple sur le Mac de test avec Nox déjà ouvert.

```sh
Nox.app/Contents/MacOS/Nox --activity transfer 64
Nox.app/Contents/MacOS/Nox --activity transfer 100
```

Les catégories sont `download`, `transfer`, `build`, `agent`, `brightness` et `keyboard`. Les valeurs vont de 0 à 100. Les deux dernières donnent une indication temporaire et ne modifient aucun réglage système. Nox ne surveille ni les téléchargements d’autres applications ni leurs dossiers. Une autre application locale peut émettre ces messages sans authentification. Ils ne doivent déclencher aucune commande. Couper l’option vide les progressions.

## Suivre Claude Code

Claude Code lance `Nox --hook claude` à chaque événement et lui donne un texte JSON. Cette commande n’ouvre pas Nox, n’écrit rien et se termine toujours avec succès, même si l’application est absente, abîmée ou figée. Elle ne transmet que l’identifiant de session, l’étape et, si **Show the prompt** est actif, 160 caractères au plus de la demande.

| Événement | Effet |
|---|---|
| `UserPromptSubmit` | La tâche commence, ou remplace celle de la même session |
| `Stop` | Fin annoncée, sauf si un sous-agent ou un workflow tourne encore en arrière-plan |
| `StopFailure` | Arrêt sur erreur annoncé |
| `Interrupt`, `SessionEnd` | La tâche disparaît sans annonce |

**Copie avant chaque changement.** Connect et Disconnect gardent d’abord les octets exacts du fichier dans `~/Library/Application Support/Nox/claude-settings-backup.json`, lisible par le seul utilisateur. Une seule copie, remplacée à chaque écriture : après Connect puis Disconnect, elle contient la version avec nos hooks, pas celle d’avant Connect. Elle peut contenir des secrets et reste là jusqu’à ce que l’utilisateur la supprime, même après Disconnect ou le retrait de Nox. Rien n’est copié si rien n’est écrit, ni si le fichier n’existait pas. Si la copie est impossible, le fichier de Claude Code n’est pas touché.

**Ajout à la main.** Quand Nox refuse d’écrire, **Copy lines** met dans le presse-papiers de ce Mac nos seuls hooks, en JSON valide, sans rien du fichier. S’il contient déjà `hooks`, y ajouter les cinq événements. **Listen** active ensuite l’écoute sans écrire dans le fichier. Si Nox peut le lire et n’y trouve pas toutes ses lignes, il le dit et reste coupé. S’il ne peut pas le lire, il se fie à l’utilisateur et indique qu’il ne peut pas vérifier. Disconnect coupe toujours l’écoute et, s’il ne peut pas retirer les lignes, demande de le faire à la main. Si le fichier vient de changer, **Try again** relance l’essai.

Limites connues :

- Claude Code 2.1.335 ou plus récent est nécessaire, à cause de `Interrupt`. De 2.1.101 à 2.1.334, cet événement inconnu est ignoré, avec un avertissement possible à l’ouverture de chaque session de terminal. Avant 2.1.101, **tout** le fichier de réglages est ignoré, règles de permission comprises. Nox ne lit pas la version installée : il donne ce minimum avant le second clic. Disconnect remet tout en ordre. Lu dans la documentation et le journal des versions de Claude Code, non essayé.
- La mort du processus de Claude Code n’est pas suivie. Le parent du hook peut n’être qu’un shell de passage, et une erreur effacerait une tâche en cours. Sans événement de fin, la tâche disparaît au bout de deux heures.
- Claude Code envoie aussi `UserPromptSubmit` pour une tâche planifiée ou le retour d’un sous-agent. Un texte qui commence par une balise est remplacé par **Working**.
- `CLAUDE_CONFIG_DIR`, défini dans un terminal, n’est pas visible depuis l’application. Copier alors les hooks dans le fichier de ce dossier. `disableAllHooks` ou une règle d’entreprise peut aussi les couper.
- Un fichier qui n’est pas du JSON strict, trop grand, en lecture seule, lié deux fois ou d’un autre propriétaire est refusé et reste intact. Un lien symbolique est conservé, seul le fichier visé change. Un très court instant sépare la dernière relecture du remplacement : une écriture faite exactement à ce moment serait perdue.
- Si le fichier n’existait pas, Disconnect laisse un fichier contenant `{}`. Si un autre programme a remis le fichier en forme entre-temps, les hooks partent, mais la mise en forme de ce programme reste.
- Un arrêt brutal pendant l’écriture, comme une coupure de courant, peut laisser un fichier caché `.nox-…` à côté des réglages ou de leur copie. Il contient tout ou partie du texte des réglages, avec des droits jamais plus larges que les leurs. Nox ne le relit pas et ne le retire pas : le supprimer à la main.
- Un hook attend 150 ms au plus. Sur un Mac trop chargé pour lancer la commande, lire le texte et l’envoyer dans ce délai, l’événement est perdu, et une fin perdue laisse la tâche affichée jusqu’à la suivante de cette session, sa fermeture ou deux heures. Un message déjà envoyé, lui, est lu même si le hook est parti entre-temps.
- Après un déplacement de Nox, les hooks ne font plus rien. Déconnecter puis reconnecter.

## Suivre Codex

Même fonctionnement que pour Claude Code, avec un réglage, un fichier et une copie à part. Codex lance `Nox --hook codex`. Un seul des deux peut être suivi, et les deux ensemble : la tâche la plus récente est affichée.

| Événement | Effet |
|---|---|
| `UserPromptSubmit` | La tâche commence, ou remplace celle de la même session |
| `Stop` | Fin annoncée |
| `Interrupt`, `SessionEnd` | La tâche disparaît sans annonce |

Un événement avec `agent_id` vient d’un sous-agent : il est ignoré.

**Approbation.** Codex ne lance un hook qu’après l’accord de l’utilisateur, dans Codex : `/hooks` dans le terminal, **Settings → Hooks** dans l’application. Nox l’explique avant le second clic et le rappelle après. Il ne lit ni n’écrit `config.toml`, ne peut pas donner cet accord et ne sait pas s’il a été donné : il dit seulement que les hooks sont ajoutés.

**Fichier.** Connect ajoute un groupe à la fin de chacun de ces quatre événements de `~/.codex/hooks.json`, avec les mêmes garanties que pour Claude Code et une copie dans `~/Library/Application Support/Nox/codex-hooks-backup.json`. Codex retient l’approbation par la place du groupe et par le texte du hook. Un nouveau Connect corrige donc nos hooks à leur place, ajoute les manquants à la fin et ne déplace aucun autre groupe. S’il n’y a rien à changer, il n’écrit rien. Si le dossier `~/.codex` n’existe pas, Nox ne le crée pas : ouvrir Codex une fois, puis connecter.

Limites connues :

- Codex 0.150.0 ou plus récent est nécessaire, à cause d’[`Interrupt`](https://github.com/openai/codex/blob/rust-v0.150.0/codex-rs/config/src/hook_config.rs). Une version plus ancienne ignore les événements qu’elle ne connaît pas et garde le reste : une tâche interrompue y reste affichée jusqu’à la demande suivante, la fin de la session ou deux heures. Avant 0.145.0, la fin de session manque aussi. Nox ne lit pas la version installée. Lu dans le code public de Codex, non essayé.
- Après un déplacement de Nox, choisir à nouveau **Connect**. Le texte du hook change, donc Codex peut redemander l’approbation. **Disconnect** peut aussi décaler les groupes ajoutés après les nôtres, et Codex peut alors redemander leur approbation.
- Depuis 0.140.0, Codex refuse tout le fichier s’il contient, au premier niveau, une autre clé que `description` et `hooks`. Nox ne le vérifie pas : ses hooks peuvent être ajoutés sans que Codex les charge.
- « Codex is done » suit `Stop`. Si un autre hook `Stop` demande à Codex de continuer, l’annonce arrive trop tôt. La [page officielle](https://learn.chatgpt.com/docs/hooks.md), lue le 24 décembre 2026, ne décrit dans `Stop` aucune liste de tâches en arrière-plan : l’annonce peut donc aussi précéder leur fin.
- Un tour qui finit sur une erreur du service n’envoie aucun événement ([openai/codex nº 54884](https://github.com/openai/codex/issues/54884), signalé par un utilisateur). La tâche reste affichée jusqu’à la demande suivante de cette session, sa fermeture ou deux heures. Il n’y a donc pas d’annonce d’arrêt sur erreur.
- `SessionEnd` arrive aussi quand une session reste trente minutes sans client.
- Codex lance le hook dans le shell de connexion de l’utilisateur. Un profil qui affiche du texte à l’ouverture peut ajouter ce texte à la demande, et un profil de plus de deux secondes fait échouer le hook. Nox n’y peut rien. La commande est vérifiée avec `sh`, pas avec `fish`.
- `CODEX_HOME`, défini dans un terminal, n’est pas visible depuis l’application. Connecter d’abord, puis recopier soi-même nos hooks de `~/.codex/hooks.json` dans le `hooks.json` de ce dossier.
- Si `config.toml` contient aussi des hooks, Codex lance ceux des deux fichiers et affiche un avertissement. S’il coupe les hooks, Nox n’en sait rien.
- Les conversations ordinaires de ChatGPT et les tâches de Codex dans le cloud ne sont pas suivies.

| Non essayé sur un vrai Mac | Pourquoi c’est à voir |
|---|---|
| Une vraie tâche de Codex, dans le terminal et dans l’application | Les événements sont lus dans la documentation et le code, jamais reçus |
| L’approbation des hooks, puis après un déplacement de Nox | Elle se passe entièrement dans Codex |
| L’icône de l’application et son identifiant, `com.openai.codex` | Deux applications peuvent le porter : à défaut, un signe neutre |
| Une vraie encoche, VoiceOver et la fenêtre de réglages avec les deux assistants | Seul le code est contrôlé hors Mac |
| Un shell de connexion lent, bavard ou `fish` | Codex l’ouvre à chaque hook |
| La durée du hook et les réveils pendant une longue tâche | Aucune mesure |

## Suivre Antigravity

Même fonctionnement, avec un réglage, un fichier et une copie à part. Antigravity lance `Nox --hook antigravity`. L’application, le CLI et les éditeurs partagent le fichier et s’affichent sous le même nom.

| Événement | Effet |
|---|---|
| `PreInvocation`, avant chaque appel au modèle | Le premier commence la tâche. Les suivants repoussent son expiration, sans la déplacer ni la redessiner |
| `Stop` avec `USER_CANCELED` | La tâche disparaît sans annonce |
| `Stop` avec `ERROR` | Arrêt sur erreur annoncé |
| `Stop` avec `fullyIdle` à `false` | Rien : du travail continue en arrière-plan |
| Tout autre `Stop` | Fin annoncée |

Un événement dont `rootConversationId` diffère de `conversationId` vient d’un sous-agent : il est ignoré. Le texte vient de `lastUserInput`, seulement avec **Show the prompt**. S’il change pendant la tâche, le dernier reçu est affiché, sans annonce. Après un verrouillage, il peut revenir à l’appel suivant. Nox n’ouvre ni `transcriptPath` ni aucun autre fichier de `~/.gemini`.

**Jamais d’attente.** La commande écrit d’abord `{}`, une seule fois, avant de lire quoi que ce soit ou de chercher Nox. Elle finit toujours avec le code 0. Le programme de Nox se donne 100 ms, pour que le tout tienne en 150 ms avec le shell. La [page officielle](https://antigravity.google/docs/hooks), lue le 25 décembre 2026, demande une réponse en JSON et ne dit pas qu’une sortie vide est admise pour ces deux événements : Nox répond donc `{}`, sans décision ni étape ajoutée.

| Durée de toute la commande sous Linux | Médiane | Maximum |
|---|---:|---:|
| Nox ouvert, 120 essais | 2 ms | 9 ms |
| Nox fermé, 120 essais | 2 ms | 8 ms |
| Nox supprimé, 200 essais | 1 ms | 7 ms |
| Socket muet, 60 essais | 108 ms | 116 ms |
| Entrée jamais fermée, 60 essais | 108 ms | 114 ms |

Mesuré avec la vraie ligne de commande et le code commun, dans un petit programme de mesure, pas avec l’application. À refaire sur un Mac.

**Fichier.** Connect ajoute une seule entrée, `nox`, à la fin de `~/.gemini/config/hooks.json`, avec les mêmes garanties que pour Claude Code et une copie dans `~/Library/Application Support/Nox/antigravity-hooks-backup.json`. Si ce dossier n’existe pas, Nox ne le crée pas. Une entrée `nox` sans aucun de nos hooks appartient à quelqu’un d’autre : Connect refuse et Disconnect n’y touche pas. Si l’utilisateur a complété la nôtre, Disconnect ne retire que nos commandes et ce qu’elles laissent vide. Ce qui reste est alors à lui : un nouveau Connect refuse tant que cette entrée porte ce nom. Avec `"enabled": false`, Nox dit que l’entrée est coupée dans le fichier et ne change pas ce choix.

**Versions**, d’après le [journal officiel](https://antigravity.google/docs/changelog), lu le 25 décembre 2026, non essayé :

| | CLI | Application | Éditeurs |
|---|---|---|---|
| Texte de la demande | 1.4.7 | 2.28.0 | Inconnue |
| `hookEventName`, nécessaire à Nox | 1.5.4 | Inconnue | Inconnue |
| `rootConversationId`, pour écarter les sous-agents | 1.5.22 | Inconnue | Inconnue |

Limites connues :

- Rien n’a été essayé avec un vrai Antigravity. Les événements sont lus dans la documentation, et l’accueil réservé à `{}` reste à constater.
- Le CLI 1.5.22 ou plus récent est conseillé. Sans `rootConversationId`, un sous-agent peut s’afficher comme une tâche. Sans `hookEventName`, rien ne s’affiche. Nox ne lit pas la version installée.
- La documentation ne dit pas si un second `Stop` suit un `Stop` avec `fullyIdle` à `false`. S’il ne vient pas, la tâche disparaît sans annonce deux heures après le dernier appel au modèle.
- Un `PreInvocation` arrivé après `Stop` recommence une tâche : rien ne le distingue d’une nouvelle demande. Si l’on annule pendant les quelques millisecondes d’un hook, la tâche peut donc revenir, jusqu’au `Stop` suivant ou deux heures.
- Une tâche qui passe plus de deux heures sans appeler le modèle disparaît, puis revient à l’appel suivant.
- Une neuvième conversation active n’est pas affichée tant qu’aucune des huit autres ne finit ou n’expire.
- Si un autre hook `Stop` demande à Antigravity de continuer, l’annonce de fin arrive trop tôt.
- Après un déplacement de Nox, les hooks répondent toujours `{}` mais ne disent plus rien. Choisir à nouveau **Connect** : ils sont corrigés à leur place.
- Nox ne cherche ses hooks que dans l’entrée `nox`. Renommée à la main, elle est à retirer à la main.
- Au-delà de 4 Mo, l’entrée n’est pas lue jusqu’au bout et l’événement est ignoré.
- Les tâches dans le cloud, le mobile et les demandes d’autorisation ne sont pas suivis. Le guide de premier lancement ne parle pas d’Antigravity.

| Non essayé sur un vrai Mac | Pourquoi c’est à voir |
|---|---|
| Une vraie tâche, dans l’application, le CLI et un éditeur | Aucun événement réel reçu |
| L’icône et les identifiants `com.google.antigravity` et `com.google.antigravity-ide` | Lus dans le catalogue Homebrew. À défaut, un signe neutre |
| La fenêtre de réglages avec trois assistants, VoiceOver, une vraie encoche | Seul le code est contrôlé hors Mac |
| La durée du hook et les réveils pendant une longue tâche | Mesurée sous Linux seulement |

## T3 Code

[T3 Code](https://github.com/pingdotgg/t3code) lance Claude Code et Codex à la place de l’utilisateur, avec leurs propres hooks. La tâche s’affiche alors avec le nom « T3 Code » et l’icône de cette application, lue sur le Mac. Tout le reste ne change pas : connecter Claude Code ou Codex suffit, avec la même commande dans leurs fichiers.

| Assistant | Variable lue par son hook | Valeur exacte |
|---|---|---|
| Claude Code | `CLAUDE_CODE_ENTRYPOINT` | `t3-code` |
| Codex | `CODEX_INTERNAL_ORIGINATOR_OVERRIDE` | `T3 Code` |

Variable absente ou autre valeur, même proche : la tâche reste celle de Claude Code ou de Codex. La valeur n’est ni transmise, ni affichée, ni écrite : seul un mot fixe part vers Nox. L’icône est cherchée une fois, à la première tâche de T3 Code.

Limites connues :

- Rien n’a été essayé avec un vrai T3 Code. Les deux valeurs et l’identifiant `com.t3tools.t3code` sont lus dans son code du 23 décembre 2026. Il s’agit de détails internes, qui peuvent changer sans prévenir : la tâche reprendrait alors le nom de l’assistant.
- Un environnement ou des réglages personnels peuvent remplacer ces valeurs. À l’inverse, un programme du même utilisateur peut les imiter : il n’obtient qu’un autre nom et une autre icône.
- Une session reprise ailleurs prend l’origine de sa dernière demande.
- Un compte réglé dans T3 Code avec son propre dossier ne lit pas `~/.claude` ou `~/.codex`. Copier alors les hooks dans ce dossier.
- T3 Code et T3 Code (Nightly) portent le même identifiant. Avec les deux, macOS choisit l’icône. Le nom affiché reste « T3 Code ».
- Antigravity lancé depuis T3 Code n’est pas suivi : T3 Code lui donne un dossier à part, sans les hooks de `~/.gemini`. Pour la même raison, **Connect** pour Antigravity ne devrait rien changer aux titres et aux messages de commit que T3 Code lui demande. Il les refuse seulement quand ce dossier à part contient des hooks ou des serveurs MCP. Lu dans son code, non essayé.
- Pendant une mise à jour, tant que l’ancien Nox reste ouvert, il ignore les tâches de T3 Code. Le relancer suffit.

| Non essayé | Pourquoi c’est à voir |
|---|---|
| Une vraie tâche de Claude Code, puis de Codex, lancée depuis T3 Code | Que la variable arrive jusqu’au hook est lu dans la documentation et le code, pas constaté |
| L’icône, avec T3 Code, Nightly ou les deux | Identifiant lu dans le code. À défaut, un signe neutre |
| VoiceOver, une vraie encoche | Seul le code est contrôlé hors Mac |

Nox n’est pas affilié à T3 Tools. Le dépôt ne contient aucun logo de T3 Code.

## OpenBot

[OpenBot](https://github.com/openbot-hub/openbot) fait travailler des agents, dont ceux de Claude avec Claude Code. Leurs tâches s’affichent avec le nom « OpenBot » et l’icône de cette application, lue sur le Mac. Tout le reste est celui de Claude Code : hooks, limites et **Show the prompt**.

Deux réglages sont nécessaires :

1. Connecter [Claude Code](#suivre-claude-code) dans Nox.
2. Dans OpenBot, activer **Use my Claude Code setup**, dans Settings → Providers → Claude. OpenBot le laisse coupé par défaut, et Nox ne le change jamais.

Ce second réglage ne sert pas qu’à Nox. OpenBot charge alors aussi les autres fichiers de Claude Code : instructions, skills, agents, plugins et tous les autres hooks. Chaque demande devient plus lourde.

Le hook de Claude Code lit la même variable que pour T3 Code, `CLAUDE_CODE_ENTRYPOINT`, et cherche la valeur exacte `openbot`. Absente ou différente, même de peu : la tâche porte le nom « Claude Code ». La valeur lue n’est ni transmise, ni affichée, ni écrite : seul un mot fixe, choisi par Nox, part vers l’application. L’icône est cherchée une fois, à la première tâche d’OpenBot.

Limites connues :

- Rien n’a été essayé avec un vrai OpenBot. Le réglage, la valeur, l’identifiant `app.openbot.desktop` et les limites qui suivent sont lus dans son code du 25 décembre 2026. Il s’agit de détails internes, qui peuvent changer sans prévenir.
- Claude seulement. Les autres modèles d’OpenBot, Codex et Antigravity compris, ne prennent pas ce nom.
- Avec une clé d’API, OpenBot annonce `sdk-ts`, comme d’autres programmes : la tâche porte le nom « Claude Code ».
- Un OpenBot installé sur un autre ordinateur ou sur un serveur n’affiche rien sur ce Mac.
- Un agent limité à son dossier de travail n’affiche rien : OpenBot bloque alors les hooks de l’utilisateur.
- À l’inverse, OpenBot charge toujours les fichiers du dossier de l’agent. Si ce dossier est le dossier personnel, ses tâches s’affichent même sans le réglage.
- Avec un dossier de configuration de Claude à soi (`CLAUDE_CONFIG_DIR`), les hooks de `~/.claude` ne sont pas lus. Les copier dans ce dossier.
- Avec **Show the prompt**, les mots affichés peuvent venir d’une routine ou d’un autre agent, pas seulement de l’utilisateur. Quand OpenBot place ses propres informations avant le message, comme au début d’une conversation, **Working** devrait rester affiché. Rien ne dit si le hook reçoit alors tout le texte ou seulement son dernier bloc, le message.
- Un environnement ou des réglages personnels peuvent remplacer la valeur. À l’inverse, un programme du même utilisateur peut l’imiter : il n’obtient qu’un autre nom et une autre icône.
- Pendant une mise à jour de Nox, l’ancien Nox encore ouvert ignore les messages qui nomment OpenBot. Si une tâche a commencé avec l’ancien hook et que sa fin part du nouveau, il ignore donc cette fin : la tâche reste affichée jusqu’à la relance de Nox, deux heures au plus.
- Si OpenBot est installé après sa première tâche affichée, le signe neutre reste à la place de son icône jusqu’à la relance de Nox.

| Non essayé | Pourquoi c’est à voir |
|---|---|
| Une vraie tâche lancée depuis OpenBot | Que la variable arrive jusqu’au hook est lu dans la documentation et le code, pas constaté |
| Les titres, la mémoire et les résumés qu’OpenBot demande à Claude en arrière-plan | Lancés sans les hooks de l’utilisateur, selon son code : ils ne devraient rien afficher |
| La compression d’une conversation par `/compact`, dans trois cas : en arrière-plan (coupée par défaut dans OpenBot) ; avant l’expiration du cache d’une longue conversation inactive (activée par défaut, dès 100 000 jetons avec un cache d’une heure, après environ 54 minutes) ; à la demande, `/compact` tapé dans la conversation | Les trois passent par une session qui charge les hooks. Rien ne dit si `/compact` annonce un début et une fin de tâche. Avec un début sans fin, « OpenBot » pourrait rester affiché deux heures au plus, et apparaître sans demande de l’utilisateur dans les deux premiers cas |
| L’icône, avec et sans l’application | Identifiant lu dans le code. À défaut, un signe neutre |
| VoiceOver, une vraie encoche | Seul le code est contrôlé hors Mac |

Nox n’est pas affilié à OpenBot. Le dépôt ne contient ni logo ni code d’OpenBot.

## Vérification sur Mac

1. Installer le paquet local sur une session de test. Vérifier que le lancement ne demande aucune autorisation. Ouvrir puis fermer les 15 sections, tester les trois commandes du menu avec chaque carte et vérifier la navigation au clavier.
2. Refuser puis autoriser Calendrier et Automatisation séparément. Tester une réunion sans lien, une autre avec un lien, la révocation d’accès, les deux lecteurs fermés et un changement de morceau pendant une recherche.
3. Tester des fichiers jetables, les doublons, le retrait, le déplacement et le partage annulé. Pour le presse-papiers, employer uniquement des exemples fictifs, vérifier les exclusions, les quotas, l’expiration et l’effacement.
4. Activer les indicateurs un par un. Tester un ordinateur sans batterie, une sortie sans volume, des écouteurs Bluetooth et le retour aux haut-parleurs. Vérifier l’absence de bannière répétée à l’identique.
5. Suivre la [fiche de mesure](05-mac.md) et le [protocole comparatif](03-validation.md). Ne publier aucun résultat avant validation du matériel, des versions et des profils équivalents.

## Reprise facultative de l’agenda

L’option **Settings → Calendar → Load events at launch** est désactivée par défaut. Si elle est cochée et que l’accès complet a déjà été accordé, Nox recharge le planning sans ouvrir de fenêtre. La fenêtre est créée à la première consultation. Les liens ne sont recherchés que pour une fenêtre ouverte. Désactiver l’option ou choisir **Clear & disable calendar** efface le cache de la session et désactive la reprise. Sur Mac, vérifier trois démarrages avec l’option désactivée, activée après autorisation et activée après révocation. Aucune demande d’accès ne doit apparaître au lancement.

## Horloges, veille et priorités

Le chronomètre, le minuteur et les alertes utilisent les durées de [CLOCK_MONOTONIC sur Darwin](https://raw.githubusercontent.com/apple-oss-distributions/Libc/main/gen/clock_gettime.3), qui incluent la veille. L’heure civile sert à afficher l’heure et à positionner les rendez-vous. La carte et le badge d’un second écran peuvent demander deux cadences distinctes. Le moteur retient la prochaine échéance visible et ne requiert aucun réveil périodique sans activité.

Sur Mac, lancer une session, mettre l’appareil en veille et vérifier le temps restant au retour. Vérifier également qu’une alerte de volume ne masque pas la fin de session, que l’option silencieuse la supprime et que la carte Système ne fige pas le minuteur de l’autre écran.
