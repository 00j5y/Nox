# Phase 1 · Fiche d’essai Mac

**État** · Application universelle construite, testée et lancée sur un Mac virtuel GitHub sous macOS 15.8.3. Animation d’ouverture, survol, démarrage d’une session par un clic, compte à rebours compact et fermeture filmés. Premiers relevés courts autour de 10 Mo d’empreinte, sans réveil notable une fois l’activité de lancement retombée. Aucun essai sur un Mac physique, une encoche réelle, un écran 120 Hz ou un Mac Intel à ce stade.

## Contrôle local

1. Relever révision, macOS, SDK, modèle et écrans. Construire depuis les sources avec le script du README. L’identifiant local et la signature ad hoc sont provisoires. Ne pas désactiver les protections système.
2. Ouvrir un éditeur et saisir du texte. Lancer Nox en arrière-plan. Vérifier la continuité de la saisie et la jonction au bord haut. L’ouverture dévoile le logo de Nox, un astre argenté coupé par l’encoche, et le nom du produit puis se referme. La commande Replay intro doit permettre un nouvel essai. La fermeture ne doit laisser aucun mouvement.
3. Traverser en moins de 120 ms, puis survoler au-delà. Sortir et rentrer pendant les 220 ms de grâce puis inverser en cours de fermeture. Vérifier la position, les coins et l’absence de saut. Répéter 100 fois. Vérifier les clics sur les menus voisins et en particulier dans les coins transparents du cadre.
4. Activer Réduire les animations. Retour attendu au repos sans lancement animé, survol instantané après le délai. Désactiver puis relancer.
5. Sur écran sans encoche, tester Virtual notch, relance et persistance. Brancher, débrancher et déplacer l’écran à gauche et au-dessus, essayer deux échelles, Spaces, plein écran et veille. Contrôler que la zone caméra reste libre et que le menu Quit Nox termine le processus.
6. Lancer un chronomètre et une session Focus, puis la musique. Vérifier la sortie et le retour des deux bulles, l’inversion en cours de mouvement et l’absence de saut, avec et sans Réduire les animations. Changer de contenu à droite, d’un transfert à la musique : le bord proche de l’encoche ne doit pas bouger. Vérifier le vide entre chaque bulle et le haut de l’écran, à l’arrêt et en mouvement, et l’alignement de leur bord bas avec celui de l’encoche. Cliquer sur chaque bulle, jusque sur son bord proche de l’encoche, dans l’intervalle, dans le vide du haut et dans les coins autour des bouts ronds. Noter si un clic dans l’intervalle atteint la barre de menus ou ouvre l’encoche, avant et après un verrouillage. Lire les anneaux sur un écran sans Retina. Contrôler un menu long et des icônes proches de la caméra, VoiceOver, Spaces, plein écran, le changement de volume et un verrouillage avec deux bulles visibles. Le volume ouvre une carte sous l’encoche : les bulles y rentrent, puis reviennent à sa fermeture. Ouvrir puis fermer le lecteur plein écran avec deux bulles : aucune ne doit rester visible, sur aucun écran, et elles reviennent quand il a disparu. Verrouiller avec et sans le lecteur de l’écran verrouillé : aucune bulle dans les deux cas. Relever mémoire, processeur et réveils avec zéro, une et deux bulles. **Aucun de ces essais n’a été fait sur un Mac physique.**
7. Avec un compte de test et une copie du fichier `~/.claude/settings.json`, connecter Claude Code dans Settings → Live Activities. Vérifier le texte affiché avant le second clic, entier sur trois lignes, le fichier après, puis l’égalité avec la copie après Disconnect. Après chaque clic, comparer `~/Library/Application Support/Nox/claude-settings-backup.json` au fichier d’avant et vérifier ses droits, 0600 dans un dossier 0700. Recommencer avec un fichier absent, un lien symbolique et un fichier en lecture seule. Avec ce dernier, puis avec un fichier qui contient un commentaire : **Copy lines**, coller, **Listen** avant et après le collage, puis Disconnect. Le presse-papiers ne change qu’au clic et ne contient que nos hooks. Remplacer le dossier de la copie par un fichier : Connect refuse et rien ne change. Lancer une tâche, l’interrompre, la laisser finir, quitter Claude Code pendant une tâche. Rendre le fichier impossible à écrire puis déconnecter : Disconnect reste proposé tant que les hooks sont dans le fichier. Pendant une tâche avec une progression locale, cliquer sur la bulle de progression : Today montre la progression, même si la souris passe sur la carte avant sa fermeture. Une fois la carte fermée, survoler puis cliquer l’encoche : elle montre Claude Code. Contrôler l’icône et ses coins dans l’encoche, la bulle et Today, avec et sans l’application Claude. Activer puis couper Show the prompt pendant une tâche. Verrouiller pendant une tâche et au moment de sa fin, avec et sans Padlock : ni texte, ni icône, ni annonce, même après. Contrôler VoiceOver, puis la durée du hook avec Nox ouvert, fermé et figé, et les réveils pendant une longue tâche. Vérifier que Nox est refusé depuis une copie que macOS exécute à un endroit temporaire. **Aucun de ces essais n’a été fait sur un Mac.**
8. Comparer les séries avec et sans intro, sur le même appareil, en suivant S00, S01 et S04 du protocole 03. Archiver le pic pendant l’intro, l’empreinte au repos stabilisé, les réveils et le coût de WindowServer. Comparer également à une version minimale sans habillage avant de conclure sur le budget du socle. Le mode sans intro garde les calques initialisés et ne remplace pas ce témoin.
9. Ouvrir **Setup guide…** dans le menu. Parcourir les quatre questions à la souris, puis au clavier (flèches, chiffres, Entrée, Échap) et avec VoiceOver. Vérifier que Échap ne change aucun réglage, que le dernier clic n’applique que les différences, et que la mémoire revient près de son niveau de repos après la fermeture. Répéter avec Réduire les animations, sur un écran externe et en débranchant cet écran pendant le guide.

**Essai de lancement** · `--smoke` lance aussi deux fois la commande des hooks de Claude Code avec un texte inventé, attend l’affichage de la tâche puis de sa fin, et donne la durée de chaque commande sur la ligne `NOX_SMOKE_HOOKS`. Il ajoute aussi les hooks à un fichier temporaire et les retire, puis compare les octets et les droits, copie comprise, dans ce même dossier temporaire. Il ne touche ni au fichier de Claude Code ni aux réglages de Nox. Si Nox est déjà ouvert, les deux commandes ne sont pas lancées et la ligne le dit. Cet essai ne remplace pas le point 7.

**Contrôle du socle avant diffusion** · Corriger toute perte de focus, rétention de panneau ou animation au repos. Investiguer toute empreinte physique du socle supérieure à 15 Mo. Ni la taille du fichier objet ni une compilation sur serveur ne constituent un résultat de performance.

## Mesure externe du socle

Le lancement avec `--baseline` conserve le menu et un panneau noir par écran admissible, sans dessin personnalisé, suivi de souris ou animation. Comparer ce témoin, le lancement `--no-intro` et le lancement normal. Quitter entre essais. Ne pas utiliser le témoin pour le chiffre produit.

Sur le Mac de test, compiler la sonde séparément depuis la racine du dépôt. Exemple pour un seul processus Nox déjà lancé, après stabilisation de cinq minutes, écran allumé et veille désactivée pour ce passage uniquement.

```sh
mkdir -p target
xcrun clang -Wall -Wextra -Werror -O2 benchmarks/sample.c -o target/nox-sample
target/nox-sample "$(pgrep -x Nox)" 180 5 > "target/nox-$(date +%s).csv"
```

La première ligne de données donne la référence mémoire. Les 180 suivantes contiennent les compteurs par intervalle. Calculer le CPU moyen par la somme des temps utilisateur et système divisée par le dernier temps écoulé, multipliée par 100. Les réveils correspondent uniquement aux sorties d’inactivité du processeur attribuées au processus. Ne pas interpréter ce compteur comme un nombre total de minuteurs. Contrôler les unités avec Instruments sur la machine. Si le processus s’arrête ou que macOS refuse la lecture, invalider la série, sans élévation de privilèges. Une seule sonde ne couvre ni les auxiliaires ni les coûts du compositeur. Cette première mesure n’est donc pas un comparatif complet.

Interfaces consultées dans les sources Apple [resource.h](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/resource.h), [libproc.h](https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.h) et [mach_time.h](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/mach_time.h). Compilation et exécution de la sonde à vérifier sur macOS.

## Mesure du paquet intégré

Le script suivant lance uniquement le paquet indiqué, refuse une seconde instance et ferme son propre processus à la fin. Il conserve les données brutes, le contexte et deux rapports dans un nouveau dossier sous `target`. Utiliser le chemin produit par la compilation locale.

```sh
scripts/measure-mac.sh dist/local.XXXXXXXX/Nox.app smoke
scripts/measure-mac.sh dist/local.XXXXXXXX/Nox.app idle
```

- **smoke** vérifie en quelques secondes que la sonde et l’exécutable fonctionnent ensemble. Cette passe ne valide aucun budget.
- **idle** mesure le repos après cinq minutes de stabilisation, avec 180 intervalles de cinq secondes.
- **baseline** mesure la fenêtre témoin sans inclure ce résultat dans le budget du produit.
- **active** applique le budget actif. Maintenir le scénario choisi pendant toute la mesure et le consigner séparément.
- **endurance** relève huit heures après stabilisation. La mise en veille perturbe les intervalles et doit faire l’objet d’un essai séparé.

Seul le processus principal est suivi par ce script. Pour une comparaison, ajouter les auxiliaires et relever séparément WindowServer, le GPU et la cadence des images. Voir le [guide des rapports](../benchmarks/ANALYZE.md).
