# Nox · Architecture proposée

**Statut** · Architecture retenue pour le prototype. Les dimensions, seuils et délais sont des hypothèses de prototypage. Ils seront ajustés sur matériel. Le [brief original](brief.txt) reste la référence pour les phases 0 à 6.

## 1. L’expérience en trois gestes

**Regarder.** Sur un MacBook à encoche, le repos laisse le matériel disparaître dans le noir. En lecture, une pochette de 18 points à gauche et une indication de lecture à droite forment deux ailes. Rien d’utile sous la caméra. Sur un écran externe, un petit repère virtuel centré devient la même surface, activable écran par écran.

**Approcher.** Une zone accessible juste sous la caméra et sur les côtés réagit au survol. Essai initial à 120 ms avant ouverture et 220 ms avant fermeture. Traverser rapidement la barre de menus doit rester possible. Une variation de largeur de 4 points suffit à confirmer l’entrée. Le clic ou la commande clavier ouvre immédiatement. Le retour par Échap restitue la situation précédente.

**Agir.** Sous la ligne de caméra, une surface unique se déploie. En musique, pochette à gauche, titre puis artiste alignés, progression et commandes en bas. Une deuxième activité devient un indicateur discret, sélectionnable au clavier ou par geste. Un dépôt de fichiers ouvre directement la cible, sans onglets décoratifs. Une activité terminée cède sa place sans fermer le panneau.

### Direction visuelle originale

- Noir opaque dans la silhouette, extérieur transparent, texte système, chiffres à largeur fixe pour les durées, contraste renforcé sur demande. Un seul accent lilas pâle pour la sélection ou la progression, jamais seul porteur de sens. Menthe pour le média et la charge, pêche pour le temps et les alertes. Une lueur fixe derrière la carte et un dégradé sur l’action principale sont admis, sans flou continu ni reflet animé. Les fenêtres emploient le matériau translucide du système.
- Grille de 4 points, marges de 16, intervalle de 8. Premier essai déployé à 344 points de large et 136 points utiles sous la caméra. Agrandir selon la mesure du texte, puis borner à l’écran et prévoir un défilement. Coins inférieurs de 22 points, raccords supérieurs concaves de 7, réduits proportionnellement dans l’état compact. Vérifier la jonction sur fond blanc, noir et coloré.
- Conserver l’axe et le bord haut. Laisser le titre apparaître seulement lorsque sa boîte tient. Transition douce entre deux images déjà décodées. Pour le mouvement réduit, couper l’oscillation et utiliser une variation d’opacité courte ou instantanée.
- Contrôles natifs avec noms, valeurs, actions, ordre de lecture, indicateur de focus et équivalents clavier. Le survol ne déplace jamais le focus. Un raccourci accessible via le menu donne accès aux contrôles. Tester VoiceOver, Zoom, contraste, texte long, écriture de droite à gauche et navigation sans pointeur. Exposer l’accessibilité de sa propre fenêtre ne justifie pas le contrôle des autres apps.

## 2. Contrats et cycle de vie

Un processus, un exécutable. Modules logiques internes en premier, sans chargeur de plugins ni bus externe. Le cœur ne connaît que valeurs, identifiants, temps, événements et intentions. Aucun objet Objective-C dans les états partagés.

```text
Sources macOS et modules facultatifs
           ↓  événements datés et regroupés
File principale → réduction déterministe → activités + état par écran
           ↑                                  ↓
Résultats validés ← effets demandés      géométrie cible
                                              ↓
                                panneau AppKit → Core Animation
```

| Responsable | Entrée et sortie | Règle de fin |
|---|---|---|
| Exécution et distribution | File d’événements, horloge injectable, commandes d’effets | Zéro réveil périodique lorsque le cœur est inactif |
| Adaptateurs macOS | Notifications, blocs, références retenues, erreurs vers valeurs Rust | Retirer les observateurs et libérer les références sur la bonne file |
| Écrans et fenêtres | Identité, géométrie, échelle, visibilité vers panneau | Fermer le panneau retiré et annuler ses interactions |
| Gestionnaire d’activités | Création, progression, échéance, annulation vers pile ordonnée | Supprimer les expirées avant tout arbitrage |
| Automate de l’encoche | Intentions, pile, préférences vers état et effets | Réduction pure testable avec horloge simulée |
| Rendu et mouvement | État par écran vers chemins, calques et contrôles | Aucun rendu pour une surface invisible ou inchangée |
| Média, système, fichiers, presse-papiers, calendrier, suivi | Un adaptateur indépendant par capacité | Couper la source, annuler les travaux, purger les caches propres |
| Réglages, diagnostic, licence, mises à jour | Instantanés validés et versionnés | Aucun accès réseau ou profilage obligatoire au lancement |

AppKit et mutation des calques sur le fil principal. Chaque rappel extérieur dépose un événement court. Jamais de décodage d’image, commande d’automatisation bloquante ou lecture disque lourde dans cette file. File de travail à concurrence bornée à la demande, sans fil dédié par module. Ne jamais bloquer un rappel audio. Regrouper les dernières valeurs par source et préserver début, fin, retrait, refus et annulation. En cas de saturation, marquer la source à resynchroniser et relire son état hors rappel.

Chaque module passe de désactivé à demande d’accès si nécessaire, actif, suspendu ou indisponible. Un numéro de génération invalide les réponses tardives. À la désactivation, retirer écouteurs et échéances, annuler les tâches, libérer les images et retirer ses activités. Une permission refusée n’entraîne aucune nouvelle demande automatique. Au réveil, relire écrans, permissions, horloge et activités en cours avant de réafficher.

## 3. Écrans et interactions

1. Énumérer [NSScreen](https://developer.apple.com/documentation/appkit/nsscreen) après initialisation AppKit. Utiliser le cadre global en points, y compris origines négatives. Éviter les constantes propres à un modèle de Mac.
2. Si l’insertion supérieure de sécurité est positive et que les deux [rectangles auxiliaires](https://developer.apple.com/documentation/AppKit/NSScreen/auxiliaryTopLeftArea-uglc) sont cohérents, prendre comme intervalle protégé le bord droit de celui de gauche jusqu’au bord gauche de celui de droite. Hauteur de protection égale à l’insertion supérieure. Ancrer au milieu de cet intervalle et au maximum vertical du cadre. Il s’agit d’une zone sûre estimée, pas d’une mesure des pixels de caméra.
3. En cas d’information incohérente, garder l’insertion intacte et proposer une surface virtuelle en dessous. Sans insertion, centrer le repère virtuel configurable. Aligner le dessin aux pixels de l’écran courant. Réserver les zones de menus et tester masquage automatique, résolution adaptée et mode miroir. Suivre une identité persistante si disponible, jamais l’index de la liste.
4. Essayer un [NSPanel non activant](https://developer.apple.com/documentation/appkit/nsnonactivatingpanelmask), sans titre ni ombre, restant visible quand l’application est inactive. Choisir le niveau le plus bas compatible. Utiliser [NSTrackingArea](https://developer.apple.com/documentation/appkit/nstrackingarea/options-swift.struct/activealways) sur la vue visible, sans interception globale. Restreindre le cadre à la géométrie utile. Vérifier explicitement les clics dans les coins transparents, un hit-test de vue seul ne garantit pas la traversée entre applications. Si nécessaire, séparer la surface décorative non interactive et les zones réellement cliquables.
5. Recalculer sur modification de configuration, changement d’échelle, sortie de veille ou changement d’espace. Un panneau par écran sélectionné, une activité commune et une seule interaction active. Tester les [options de Spaces](https://developer.apple.com/documentation/appkit/nswindow/collectionbehavior-swift.struct) dont canJoinAllSpaces et fullScreenAuxiliary, sans garantir la superposition à toutes les apps. Prévoir le masquage en plein écran. Ne pas recouvrir une interface protégée. Masquer le contenu sensible au verrouillage.
6. Donner à chaque bulle latérale son propre petit panneau, sans élargir celui de l’encoche. Le panneau n’existe que tant que la bulle est visible. La bulle fait 0,9 fois la hauteur de l’encoche et partage son bord bas : elle ne touche pas le haut de l’écran, et son panneau au repos laisse ce vide libre, au point entier près. Ses mesures internes dépendent de sa propre hauteur. L’intervalle visible, 0,328 fois la hauteur de l’encoche, est plus large que l’évasement du haut de l’encoche : au repos, le panneau d’une bulle ne touche jamais celui de l’encoche. Un seul ordre suffit donc, les bulles derrière l’encoche. Le panneau d’une bulle en mouvement contient toute la forme, y compris ce que l’encoche cache, car ses coins arrondis du bas en laissent voir une partie, et il laisse passer les clics. Au repos, la part de l’intervalle proche de l’encoche passe sous le coin transparent de son panneau, l’autre part n’a aucune fenêtre de Nox. Sous ce coin, le passage des clics vers la barre de menus dépend de macOS et reste à vérifier sur un Mac. Répartition, côté, taille et tracé du col sont dans `src/bubble.rs`, fenêtres et mouvement dans `src/mac/bubble.rs`. Une carte ouverte ou le lecteur plein écran les fait rentrer dans l’encoche. Au verrouillage, les bulles disparaissent immédiatement, sans animation.
7. Dans une bulle comme dans l’encoche, l’icône d’un assistant prend exactement la place, la taille et les coins de la pochette.
8. Si un écran disparaît pendant un dépôt, annuler la prévisualisation sans transférer de fichier. Replacer l’activité sur l’écran sélectionné restant. Aucun écran disponible implique zéro panneau et conservation du modèle.

## 4. Arbitrage et animation

**Séparer trois dimensions.** Présentation fermée, survolée, compacte ou déployée. Interaction libre ou glisser-déposer. Surcouche absente, alerte ou indicateur temporaire (HUD). Le repos est une condition d’exécution, compatible avec une surface compacte statique. Plusieurs activités peuvent vivre en même temps sans multiplier les combinaisons d’états.

| Situation | Effet attendu |
|---|---|
| Verrouillage, retrait d’écran ou module désactivé | Invalider les intentions concernées, masquer les informations privées |
| Fichier en approche ou manipulation en cours | Réserver la cible et garder la commande sous le pointeur. Différer les alertes |
| HUD répété, par exemple volume | Remplacer la valeur précédente et déplacer une seule échéance de fin, essai à 1,2 s |
| Notification Nox pendant la lecture | Montrer temporairement l’alerte, puis réévaluer les activités encore valides |
| Deux activités durables | Priorité choisie par l’utilisateur, puis échéance proche, ancien titulaire et identifiant stable. Le changement de progression ne change pas la priorité |
| Sortie rapide puis retour, ancien délai déjà armé | Annuler le délai et ignorer son rappel si sa génération est périmée |
| Veille durant un compte à rebours | Recalculer depuis l’échéance réelle. Ne pas rejouer chaque seconde perdue |

Les interactions explicites passent avant les HUD, puis les alertes et les activités de fond. Les réglages modifient l’ordre de ces dernières. Une échéance unique vise le prochain événement indispensable. Les chronos mesurent le temps écoulé sur une horloge monotone adaptée à la veille. Les réunions suivent l’heure civile et les changements de fuseau.

**Rendu.** AppKit héberge les contrôles. Core Graphics calcule les chemins. Core Animation interpole géométrie et opacité. Même nombre et ordre de segments pour les deux chemins, dimensions positives et rayons bornés. Ne pas étirer glyphes ou pochettes. Agrandir le cadre avant le mouvement, le réduire à la fin, sans fenêtre géante permanente.

**Interruption.** Lire la valeur actuellement présentée via [presentation()](https://developer.apple.com/documentation/quartzcore/calayer/presentation%28%29), avec repli sur la dernière géométrie valide. Écrire la cible finale dans le modèle sans animation implicite, puis remplacer l’animation depuis cette valeur dans la même transaction. Conserver, si possible, la vitesse calculée du ressort scalaire et la normaliser au déplacement résiduel pour [initialVelocity](https://developer.apple.com/documentation/quartzcore/caspringanimation/initialvelocity). Si déplacement quasi nul, terminer directement. La couche de présentation donne une position, pas une vitesse garantie. Seule la fin de génération courante peut réduire le cadre.

**Cadence.** Laisser le compositeur synchroniser les écrans. Si un chemin exige un calcul par image, activer une synchronisation propre à l’écran seulement le temps du mouvement, puis l’invalider. Ne jamais imposer une minuterie à 120 Hz. Réagir à [Réduire les animations](https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshouldreducemotion) pendant les transitions. Examiner Metal seulement si une trace prouve un goulot graphique et qu’une variante mesurée améliore aussi l’énergie.

## 5. Capacités, autorisations et replis

| Fonction | Chemin envisagé | Limite et comportement de repli |
|---|---|---|
| Apple Music, Spotify | Détection des apps lancées, dictionnaires locaux de commandes à vérifier par version, [Apple Events](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.automation.apple-events) après action explicite. Temps de lecture interpolé seulement pendant l’affichage | Ne pas ouvrir un lecteur à son insu. Désactiver recherche temporelle, pochette ou transport non pris en charge. Notifications propres aux lecteurs traitées comme indices instables. Si aucune source fiable, actualiser à l’ouverture |
| Autres lecteurs | Adaptateur annoncé seulement après test. [MPNowPlayingInfoCenter](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter) permet à un lecteur de publier ses informations | Aucun accès universel démontré pour lire les autres apps. Écarter MediaRemote privé. Pas de récupération distante automatique des pochettes |
| Visualisation | Mouvement décoratif identifié comme tel pendant la lecture visible. Pour un vrai spectre, étudier séparément la [capture audio autorisée](https://developer.apple.com/documentation/CoreAudio/capturing-system-audio-with-core-audio-taps) | Aucun enregistrement par défaut. Sans accord, pas d’analyse du son. Suspendre quand masqué |
| Volume, sourdine, sortie, AirPods | [Écoute des propriétés Core Audio](https://developer.apple.com/documentation/coreaudio/audioobjectaddpropertylistenerblock%28_%3A_%3A_%3A_%3A%29) et réabonnement à chaque changement de sortie | Certaines sorties ne fournissent pas de niveau. Afficher alors le périphérique seul. Ne pas inférer modèle ou batterie depuis le nom |
| Charge et batterie faible | [Notifications IOKit](https://developer.apple.com/documentation/iokit/1523868-iopsnotificationcreaterunloopsou?language=occ), seuil avec hystérésis | Sur ordinateur fixe sans batterie, retirer l’indicateur. Pas de doublon par événement identique |
| Luminosité écran et clavier, accessoires Bluetooth | Aucun remplacement général du HUD système établi par les API publiques examinées. Examiner les capacités documentées par matériel | Aucun blocage des touches ou du système. Indicateurs complémentaires facultatifs seulement sur donnée vérifiée. Masquer les capacités inconnues. Pas de service privilégié, de SIP désactivé ou de contournement de Gatekeeper |
| Activités | Minuteurs, chronos, tâches locales, progression des transferts connus, agenda et charge via adaptateurs. Agents de code ultérieurement sur opt-in local | Aucun accès implicite à tous les téléchargements, aux notifications des autres apps ou au contenu des projets. Sans producteur coopératif, accepter une tâche manuelle |
| Étagère | [Glisser-déposer](https://developer.apple.com/documentation/appkit/drag-and-drop), URL locales, aperçu Quick Look sur demande et [partage natif](https://developer.apple.com/documentation/appkit/nssharingservicepicker) | Conserver des références temporaires, gérer fichier déplacé, promesse et accès expiré. Retirer un ou tous les éléments ne supprime jamais les originaux. Confirmer tout partage |
| Presse-papiers | Éteint initialement. Mode capture manuelle d’abord. Historique automatique facultatif selon [accès autorisé](https://developer.apple.com/documentation/AppKit/NSPasteboard/accessBehavior-86972) et [changeCount](https://developer.apple.com/documentation/appkit/nspasteboard/changecount) | Le compteur n’identifie pas la source. Une liste d’exclusion basée sur l’app active reste imparfaite. Refuser les types confidentiels ou transitoires, l’origine ambiguë en mode strict et tout accès refusé. Si la collecte exige un sondage permanent, conserver le mode manuel jusqu’à validation énergétique |
| Agenda | [EventKit](https://developer.apple.com/documentation/eventkit/accessing-the-event-store) après consentement à la lecture. Charger uniquement le jour et les prochaines échéances, réagir aux changements | L’accès écriture seule ne suffit pas. Si refus, garder les minuteurs. Ouvrir un lien de réunion validé uniquement sur clic |
| Suivi facultatif | Deltas CPU, mémoire, réseau locaux en vue ouverte, essai à 1 Hz. Batterie sur événement | Suspendre au masquage. GPU et températures indisponibles si attribution ou sonde non documentée. Ne pas demander root |

**Guide de premier lancement.** `src/guide.rs` contient les questions, les places et les dessins, testés sans Mac. `src/mac/guide.rs` crée la fenêtre et ses calques à l’ouverture et les libère à la fermeture. Aucune image, aucune horloge d’animation : Core Animation interpole tout, et les lumières lentes demandent une cadence basse. Les réponses restent en mémoire jusqu’au dernier clic, puis seules les différences passent par le même chemin que les réglages.

**Assistants de code.** `src/assistant.rs` décrit chacun une seule fois : nom, événements, fichier, copie, icône et réglages. Tout le reste est le même code. Le cœur ne connaît que des étapes : début, fin, erreur, disparition. `src/agent.rs` lit l’événement, ne garde que l’identifiant de session et, avec l’accord de l’utilisateur, un texte nettoyé et borné, puis tient au plus huit sessions par assistant. Couper l’un ne touche ni aux tâches ni aux textes de l’autre. `src/relay.rs` porte le message, qui nomme l’assistant, par un socket Unix local, dans un dossier 0700, avec l’utilisateur vérifié des deux côtés, une taille et une durée bornées. Un fil dort dans `accept` et ne se réveille que pour un message. Le socket est commun, ouvert tant qu’un assistant est suivi, puis fermé et retiré. Un message ne déclenche aucune commande. Antigravity annonce le début avant chaque appel au modèle : une tâche déjà connue garde alors sa place et ne repousse que son expiration, sans rien redessiner. Quand ses huit places sont prises, une conversation de plus attend qu’une place se libère, sinon deux tâches se chasseraient à chaque appel. Le verrouillage efface le texte en mémoire et cache la tâche.

`src/hooks.rs` insère et retire les hooks dans le texte de l’utilisateur, sans le réécrire : `src/json.rs` donne la place de chaque valeur et tout le reste est conservé octet pour octet. `src/patch.rs` garde d’abord une copie de l’ancien fichier, puis le remplace en une seule étape, avec ses droits, après une dernière relecture. Sans copie, rien n’est écrit. Codex retient l’approbation d’un hook par sa place : pour lui, une nouvelle connexion corrige nos hooks là où ils sont et ajoute les manquants à la fin. Le fichier d’Antigravity a une autre forme : une entrée par auteur, puis l’événement, puis les commandes, sans groupe. Nox n’y lit et n’y change que l’entrée `nox`, et la refuse si elle ne contient aucun de ses hooks. Tout cela se teste sans Mac. `src/mac/assistant.rs` ajoute ce qui dépend du système : dossier privé, utilisateur à l’autre bout, icône et réglages.

**Presse-papiers et fichiers.** Historique local en mémoire par défaut après activation, types texte, images et références de fichiers. Recherche locale, éléments épinglés dans le quota, durée et volume configurables, effacement total possible. Si persistance activée, chiffrement via bibliothèque reconnue et clé protégée par le trousseau local, sans synchronisation, index distant ou contenu dans les journaux. Ne pas télécharger un fichier distant pour l’aperçu. Limiter les dimensions avant décodage, annuler les résultats obsolètes.

## 6. Réglages et livraison commerciale

Fenêtre de réglages AppKit chargée à la demande. Sections Général, Apparence, Animations, Médias, Activités, Assistants, HUD système, Étagère, Presse-papiers, Calendrier, Écrans, Performances, Confidentialité, Avancé, À propos et licence. Valider dimensions, vitesse, sensibilité du survol, priorités, raccourcis, sélection d’écran, démarrage volontaire, économie d’énergie et modules. Diffuser uniquement les différences, appliquer sans relance, rétablir la valeur précédente sur erreur. Préférences ordinaires versionnées et migrables. Aucune télémétrie, publicité, connexion obligatoire ou compte requis.

**Vente directe envisagée** · Achat unique entre 7,99 et 12,99 €, essai facultatif. Licence signée par le vendeur, import local et vérification hors ligne via une bibliothèque éprouvée. Clé de signature privée hors application. Test de licence absente, endommagée, restauration et absence de réseau. Pas de validation distante bloquante ni de démon. Décider séparément de la politique de remboursement et des limites d’activation hors ligne.

**Chaîne à qualifier** · Construire le bundle .app, vérifier Info.plist et les explications de permission, inventorier les composants imbriqués. Signer de l’intérieur vers l’extérieur avec Developer ID Application, horodatage et Hardened Runtime. Créer et signer le DMG, [notariser avec les outils Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), agrafer le ticket, contrôler Gatekeeper sur un Mac propre y compris hors ligne. Tester aussi le bundle s’il est distribué séparément. Garder les certificats hors du dépôt.

**Mises à jour** · Évaluer [Sparkle](https://sparkle-project.org/documentation/) en phase 5, hors prototype. Vérifier signature EdDSA des mises à jour et identité Developer ID, refuser une archive altérée ou une régression non autorisée, préserver la version fonctionnelle en cas d’échec. Vérification manuelle par défaut, automatique uniquement sur choix explicite. Mesurer coût et poids des composants secondaires. Aucun service permanent requis. Aucun envoi, achat ou déploiement dans cette étude.
