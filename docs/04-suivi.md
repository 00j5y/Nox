# Nox · Suivi des décisions

**23 décembre 2026 · Avis consolidés.** Orion et Vector recommandent Rust, une fenêtre AppKit par écran choisi et Core Animation sans moteur Metal dédié au départ. Les deux avis portent sur les sources, sans compilation ni mesure de Nox. Le fondateur a demandé de démarrer le chantier puis de versionner et pousser chaque étape terminée.

**Choix pour la phase 1** · Construire le prototype local Rust avec objc2, macOS 14+ sur Apple Silicon en premier. Vérifier la fenêtre, l’encoche virtuelle et physique, le survol, la réversibilité et le coût au repos avant d’intégrer les modules. La géométrie seule ne nécessite pas de fixer la cible à macOS 15.

**Arbitrage sur les budgets** · Vector suggère de tolérer jusqu’à 35 Mo en activité. Conserver la cible du brief, strictement sous 30 Mo, et consigner tout dépassement. Un témoin Swift/AppKit limité à la même fenêtre pourrait aider à isoler les coûts en cas de dépassement, sans introduire Swift dans le cœur du produit.

| Responsable | État et preuve | Dépendance et prochaine action |
|---|---|---|
| Atlas, architecture | Proposition documentée en 01 et 02, étude des deux dépôts et des API | Versionner chaque étape contrôlée |
| Orion, macOS | Avis reçu, cohérent avec les sources objc2 et Blood du chapitre 01 | Avis terminé. Focus, Spaces, plein écran et écrans mixtes à tester sur Mac |
| Vector, performances | Avis reçu, comparatif Glance relu, protocole 03 complété | Avis terminé. Coût des auxiliaires et du compositeur à mesurer |
| Fondateur | Feu vert pour démarrer | Rust, AppKit et Core Animation, macOS 14+ et Apple Silicon en premier |
| Atlas, phase 1 | Prototype écrit, huit tests du cœur réussis | Lier le bundle et suivre la fiche 05 sur Mac |

**Risque le plus tôt vérifiable** · Une fenêtre au niveau de la barre des menus peut perturber les clics et le plein écran. Abandonner une superposition intrusive au profit d’une cible plus petite sous la barre si nécessaire. Mesurer aussi le socle AppKit avant de financer l’optimisation de fonctionnalités secondaires.

**Accès nécessaires** · La recherche n’exige aucun certificat. Pour le prototype, prévoir le SDK macOS et une session graphique de test. Pour la fluidité réelle, prévoir un écran compatible, puis une configuration externe. Le compte développeur et la signature commerciale interviennent plus tard. Aucun droit administrateur, secret ou changement de production demandé ici.

## Intégration du 23 décembre

| Responsable | État vérifié dans le dépôt | Essai restant sur Mac |
|---|---|---|
| Orion | Étagère intégrée dans src/mac/shelf.rs | Finder, Quick Look et partage |
| Echo | Calendrier intégré dans src/mac/calendar.rs | Autorisations, révocation et réveil |
| Sentinel | Historique manuel intégré dans src/mac/clipboard.rs | Focus de l’application source et refus de lecture |
| Vector | Mesures intégrées dans src/mac/monitor.rs et benchmarks | Comparaison avec les outils système |
| Atlas | Cartes, animations, réglages, intégrations, tests et paquet local | Exécution native, mémoire, énergie et validation graphique |

Le détail des limites est dans [l’état du produit](06-etat.md). Les premiers relevés viennent d’un Mac virtuel GitHub et restent indicatifs. Aucune série du protocole n’a encore été menée sur un Mac physique.
