# Nox · Plan de validation

**Avant toute mesure** · Ce document spécifie les essais et le format du rapport. Il ne contient aucun résultat expérimental. La suite exécutable et la capture de traces nécessitent une machine macOS. Un runner macOS sans écran peut vérifier la compilation et les tests purs. Il ne peut pas valider une encoche réelle ni ProMotion.

## 1. Budgets proposés

| Mesure | Cible du brief | Critère de lecture proposé |
|---|---|---|
| Empreinte physique au repos | 5 à 15 Mo | p95 au plus 15 Mo après stabilisation, 5 Mo indicatif. Une valeur inférieure est acceptable |
| Empreinte active | Moins de 30 Mo | Vérifier le maximum observé par scénario, publier aussi médiane et p95. Signaler les pics transitoires séparément |
| CPU au repos | Moins de 0,1 % | Temps CPU processus et auxiliaires divisé par durée réelle, 100 % pour un cœur. Publier chaque essai |
| Démarrage froid | Moins de 300 ms | Demande de lancement jusqu’à première surface présentée et réactive. Séparer lecture du disque, signature et première autorisation si observables |
| Cadence | Jusqu’à 120 images/s | À 120 Hz, intervalle nominal 8,33 ms. À 60 Hz, 16,67 ms. Mesurer présentations effectives, p95/p99 et échéances manquées uniquement en mouvement |
| Taille | Moins de 10 Mo | Taille logique du .app signé livré, y compris ressources et composants imbriqués. Distinguer tranche arm64, universel, DMG et taille allouée |
| Réseau et services | Zéro obligatoire | Fonctionnement du cœur hors ligne, aucune tentative réseau de Nox avec options désactivées, aucun auxiliaire résident requis |

Mo désigne ici 1 000 000 octets. Conserver les octets bruts. Ne pas confondre empreinte physique, mémoire résidente (RSS), espace virtuel, allocations et mémoire vidéo. Rapporter les différences de définition entre outils.

**Repères internes à challenger** · Pour 15 Mo au repos, réserver provisoirement 11 Mo au socle et à la fenêtre, 1 Mo à l’état et aux adaptateurs, 1 Mo aux ressources conservées et 2 Mo de marge. Pour l’activité, viser 4 Mo d’images décodées, 5 Mo de surfaces supplémentaires, 3 Mo de travail temporaire et 3 Mo de marge au-delà du repos. Ces enveloppes organisent l’enquête. Elles ne s’additionnent pas comme des mesures indépendantes des frameworks. Une image RGBA 512 × 512 occupe déjà 1 048 576 octets hors alignement et copies. Réduire selon la taille affichée avant mise en cache, borner en octets, purger à la pression mémoire.

Si le budget est dépassé, comparer successivement processus vide, AppKit seul, panneau seul, masque, animation, puis chaque module ajouté isolément. Conserver les dépassements dans le rapport. Ne jamais soustraire la référence AppKit du chiffre produit.

### Ce que change Glance

Le [comparatif publié par Glance le 20 décembre](https://github.com/heyimteee/glance/blob/c232086278af165817ce17e3121e0af2c60b554f/docs/benchmarks/notch-app-idle-memory.md) donne au repos 15,9 Mio pour Glance, 66,6 Mio pour Boring Notch et 79,0 Mio pour Alcove, auxiliaires inclus. Une seule machine, un passage et trois relevés, avec un téléchargeur Sparkle côté Boring Notch. Résultats tiers relus, non reproduits. Pour atteindre un dixième de ces deux dernières valeurs, il faudrait environ 6,98 Mo et 8,28 Mo décimaux respectivement. Ce calcul ne prédit pas les résultats de Nox.

**Jalons de diagnostic proposés** · Viser 10 Mo ou moins pour la fenêtre vide puis 12 Mo au repos complet. Si le socle seul dépasse 15 Mo, arrêter l’ajout de fonctionnalités et attribuer les coûts. Viser 0,05 % d’un cœur en régime stable et moins d’un réveil par seconde. Mesurer aussi la [durée des saccades par seconde](https://developer.apple.com/videos/play/tech-talks/10855/) si les outils Mac le permettent, avec un objectif interne inférieur à 5 ms/s. Ces jalons complètent les objectifs du brief.

## 2. Conditions reproductibles

1. **Figer** les versions des trois apps et du système, le matériel, la RAM, le SDK, les outils, les architectures, la signature, l’alimentation et le profil d’énergie. Noter affichages, disposition, fréquence réelle, échelle, espaces, température et niveau de charge. Enregistrer paramètres et autorisations sans données personnelles.
2. **Comparer** une seule app à la fois sur le même compte de test, sans débogueur, dépendances de mesure identiques. Utiliser les versions de distribution et des licences autorisées. Conserver deux séries distinctes, réglages d’origine et fonctions strictement communes. Isoler la première ouverture avec quarantaine. Préparer au préalable autorisations et médias locaux dans les autres séries.
3. **Alterner** les ordres ABC, BCA, CAB, CBA, BAC, ACB où A est Nox, B Boring Notch et C Alcove. Une répétition par ordre au minimum, retour à un état thermique stable et redémarrage de l’app entre essais. Ne pas mélanger machines, fréquences ou versions. Répéter une série perturbée en conservant la trace d’origine et sa cause.
4. **Mesurer** un témoin sans app avant et après chaque candidat, puis deux séries identiques de Nox pour estimer le bruit. Attendre 300 s avant le repos stable. Utiliser la même instrumentation légère hors processus, par exemple un relevé mémoire toutes les 5 s au repos et chaque seconde en activité. Conserver les horodatages et relever les pics dans une passe dédiée. Évaluer le coût de la sonde. Traces graphiques, allocations et énergie dans des passes séparées. Pas de vidéo pendant la mesure énergétique.
5. **Attribuer** les processus enfants et services propres au produit, y compris s’ils survivent brièvement. Publier par processus et périmètre agrégé en documentant le partage et le risque de double compte. Lecteur musical, WindowServer et autres coûts système séparés, même règle pour les trois produits. Si une attribution fiable manque, indiquer « indisponible » et expliquer.
6. **Archiver** manifeste, export brut, trace native, paramètres, échecs et rapport sans noms de fichiers privés ni presse-papiers réel. Une capacité absente est hors comparaison, jamais un zéro.

**Contrôle complémentaire** · Ajouter Glance en série appariée distincte contre Nox, trois paires dans chaque ordre, sans modifier la série principale. Dans le profil équivalent, désactiver les recherches de mises à jour partout où possible. Contrôler les services XPC aussi par chemin de bundle. Publier séparément le delta de WindowServer avec et sans app. Exiger que la borne basse de l’intervalle à 95 % du rapport apparié sur chaque machine soutienne toute revendication chiffrée, sinon augmenter les répétitions ou renoncer au chiffre. Vérifier les conditions de publication des éditeurs avant diffusion.

### Choix des instruments

- Mémoire via [Xcode et Instruments](https://developer.apple.com/documentation/Xcode/gathering-information-about-memory-use), VM Tracker et outil système footprint si disponible. Vérifier la définition exacte sur le Mac. Collecter RSS séparément. Allocations et Leaks pour localiser la croissance, jamais pour remplacer l’empreinte.
- CPU calculé sur le cumul utilisateur et système sur l’intervalle, en incluant les auxiliaires courts lorsque possible. System Trace pour réveils et blocages, Time Profiler pour les piles. Compter aussi les rappels internes au repos. Faire une passe sans diagnostics intégrés.
- Énergie par la même source disponible sur chaque Mac, en distinguant indice relatif et puissance physique. Suivre les [conseils Apple sur les périodes d’inactivité](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/BestPractices.html). Aucun privilège administrateur imposé à Nox.
- Utiliser [Animation Hitches](https://developer.apple.com/documentation/xcode/improving-app-responsiveness/) ou les pistes de présentation du compositeur si accessibles, Metal System Trace pour le GPU si attribuable. Ne pas compter les callbacks comme des images visibles. Les marqueurs internes Nox servent au diagnostic. La comparaison doit utiliser une observation externe commune.
- Recenser les instruments présents avant automatisation. Si macOS empêche d’inspecter une app signée, garder ses protections et restreindre la comparaison aux mesures publiques accessibles aux trois apps.

## 3. Scénarios

| ID | Procédure identique | Sorties prioritaires |
|---|---|---|
| S00 | Ouvrir puis quitter. Pour le froid, premier lancement après redémarrage stabilisé, un candidat par démarrage, 6 essais par produit. Pour le chaud, 30 relances après sortie complète | Temps jusqu’au premier affichage et à la première interaction. Utiliser un repère externe identique ou déclarer non comparable |
| S01 | Repos 15 min, écran allumé, pointeur immobile hors zone, puis répétition en surface masquée | Empreinte, RSS, CPU, réveils par seconde, énergie |
| S02 | Même lecteur local et même liste 10 min, changement de titre et de pochette toutes les 60 s, pause et reprise | Pics de décodage, CPU, caches, dette après pause |
| S03 | Maintenir déployé 5 min, mêmes informations affichées et même emplacement du pointeur | Rendu superflu, CPU, GPU, mémoire |
| S04 | 60 ouvertures et fermetures à cadence fixe sur 2 min, puis 30 inversions à mi-course. Répéter en mouvement réduit | Intervalles par écran et par séquence, ruptures visuelles, retard d’entrée, focus |
| S05 | 20 dépôts et retraits du même lot local de 10 images de test, puis annulations et fichier manquant | Réactivité, pic mémoire, libération, intégrité des originaux |
| S06 | Musique, minuteur et agenda synthétique 10 min, inclure deux alertes pendant un glissement | Arbitrage, débit des notifications, coût marginal par module. Sous-ensemble commun uniquement |
| S07 | 8 h en arrière-plan, avec une série de 10 interactions par heure, puis 10 min au repos | Pente en octets/heure, récupération, réveils et objets encore référencés |
| S08 | 20 cycles veille/réveil avec minuteur, puis branchement et retrait d’un écran pendant le rendu | Panneaux orphelins, reprise, échéances perdues, doublons |
| S09 | Refaire S01 et S04 sur un écran, deux écrans 60/120 si disponibles, duplication, échelles et origines différentes, plein écran et Spaces | Coût incrémental par écran, placement, menus, fréquence réelle |
| S10 | Refaire S04 avec charge CPU reproductible et pression mémoire maîtrisée. Documenter le profil. Interrompre en cas d’alerte système | Réactivité, latence p95, récupération après pression |
| S11 | Activer puis désactiver chaque module 20 fois, retirer ses permissions, couper le réseau et redémarrer | Aucun abonnement résiduel, accès inattendu, plantage ou rappel tardif |

Pour les essais longs et la veille, une première passe exploratoire est acceptable. Ne pas la présenter comme une série complète. Pour la compilation des langages, comparer des fonctionnalités identiques sur le même SDK, cinq constructions propres puis dix incrémentales après la même modification, téléchargements hors chronomètre. Consigner durée, pic mémoire du compilateur, taille binaire hors symboles et taille livrée. Séparer débogage et optimisation.

## 4. Rapport et décision

Pour chaque cellule produit × machine × scénario × configuration, donner les valeurs par répétition, médiane, extrêmes et nombre d’essais valides. Calculer les percentiles sur les échantillons de chaque passe, puis comparer les résumés des passes appariées. Ne pas publier un p99 significatif à partir de six démarrages. Afficher les données brutes pour les petits effectifs. Signaler l’incertitude et les changements de cadence adaptative.

**Hypothèse « 10× »** · Calculer séparément l’empreinte physique du concurrent divisée par celle de Nox, à périmètre, temps et fonctions égaux. Un rapport de 10 correspond à une empreinte de 10 % de la référence. Définir les scénarios à l’avance, conserver les autres résultats, répéter sur plusieurs machines et donner les intervalles d’incertitude. Ne pas généraliser un cas extrême. Aucun chiffre commercial si l’estimation est instable, si les processus secondaires manquent ou si les fonctions divergent.

**Format du rapport par essai** · Identité de l’artefact et du Mac, protocole, valeurs, observation visuelle, écart au budget, défaut éventuel, lien de trace, décision et nouvelle mesure requise. Le fichier mesures.csv donne les colonnes d’import sans données fictives. Un champ vide accompagné d’un motif indique une mesure absente.

## 5. Portes de validation

- **Phase 1** · Après approbation, compiler d’abord une fenêtre vide puis mesurer. Ajouter géométrie, écran virtuel, survol et fermeture une fonction à la fois. Tests purs sur rectangles absents, invalides, asymétriques et coordonnées négatives. Vérifier au minimum un MacBook à encoche et un écran sans encoche. Aucune prise de focus, menu bloqué, fenêtre fantôme, connexion nécessaire ou boucle de rendu au repos. Si un test matériel manque, conserver le statut partiel.
- **Phase 2** · Capturer 100 inversions à des instants variables, vérifier positions continues, absence de saut final, mouvement réduit, contraste et cadence par écran. Tester séquences aléatoires de l’automate avec une horloge contrôlée.
- **Phase 3** · Valider arrêt du lecteur, permission refusée, sortie sans volume, déconnexion des écouteurs, batterie absente et rafales de HUD. Mesurer un module à la fois.
- **Phase 4** · Agenda révoqué, transferts interrompus, presse-papiers confidentiel, caches saturés, fichiers supprimés hors app et absence de sondage invisible. Vérifier les exclusions avec des données synthétiques.
- **Phase 5** · Tester installation, migrations, VoiceOver, clavier, licence hors ligne, mise à jour corrompue, reprise après échec et signature sur un Mac propre.
- **Phase 6** · Mesures comparatives complètes, stabilité prolongée, tri des régressions et revue de licence. Toute publication ou diffusion requiert une décision séparée.
