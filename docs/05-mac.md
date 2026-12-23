# Phase 1 · Fiche d’essai Mac

**État** · Code source du prototype. Sur le serveur Linux, tests du cœur Rust, analyse Clippy de la cible macOS et production d’un objet Mach-O arm64 sans édition de liens. Aucune exécution graphique ou mesure de consommation sur Mac à ce stade.

## Contrôle local

1. Relever révision, macOS, SDK, modèle et écrans. Construire depuis les sources avec le script du README. L’identifiant local et la signature ad hoc sont provisoires. Ne pas désactiver les protections système.
2. Ouvrir un éditeur et saisir du texte. Lancer Nox en arrière-plan. Vérifier la continuité de la saisie et la jonction au bord haut. L’ouverture dévoile un croissant lilas, une étoile et le nom du produit puis se referme. La commande Replay intro doit permettre un nouvel essai. La fermeture ne doit laisser aucun mouvement.
3. Traverser en moins de 120 ms, puis survoler au-delà. Sortir et rentrer pendant les 220 ms de grâce puis inverser en cours de fermeture. Vérifier la position, les coins et l’absence de saut. Répéter 100 fois. Vérifier les clics sur les menus voisins et en particulier dans les coins transparents du cadre.
4. Activer Réduire les animations. Retour attendu au repos sans lancement animé, survol instantané après le délai. Désactiver puis relancer.
5. Sur écran sans encoche, tester Virtual notch, relance et persistance. Brancher, débrancher et déplacer l’écran à gauche et au-dessus, essayer deux échelles, Spaces, plein écran et veille. Contrôler que la zone caméra reste libre et que le menu Quit Nox termine le processus.
6. Comparer les séries avec et sans intro, sur le même appareil, en suivant S00, S01 et S04 du protocole 03. Archiver le pic pendant l’intro, l’empreinte au repos stabilisé, les réveils et le coût de WindowServer. Comparer également à une version minimale sans habillage avant de conclure sur le budget du socle. Le mode sans intro garde les calques initialisés et ne remplace pas ce témoin.

**Arrêt avant ajout de modules** · Corriger toute perte de focus, rétention de panneau ou animation au repos. Investiguer toute empreinte physique du socle supérieure à 15 Mo. Ni la taille du fichier objet ni une compilation sur serveur ne constituent un résultat de performance.
