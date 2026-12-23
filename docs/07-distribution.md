# Distribution hors ligne

Le paquet local est réservé aux essais. Il fonctionne sans compte, sans clé et sans mise à jour automatique. La fonctionnalité Cargo `distribution` reste facultative et exclue du paquet par défaut. Les tests Mac manuels incluent un aller-retour avec une identité temporaire en mémoire. Aucun certificat de vente ni service d’activation n’est configuré.

## Licences

Les versions qui activent la fonctionnalité peuvent importer un fichier depuis About & License. La clé publique `NOX_LICENSE_PUBLIC_HEX` doit être intégrée à la compilation. Seule la clé publique P-256 au format X9.63 non compressé, encodée en hexadécimal minuscule, est attendue. La clé privée reste chez l’émetteur. Le fichier ASCII contient deux lignes, séparées par LF, avec un LF final facultatif.

1. `nox-license-v1 perpetual <identifiant>` avec un identifiant opaque de 16 octets en hexadécimal minuscule.
2. Signature ECDSA SHA-256 DER en hexadécimal minuscule de la première ligne sans saut de ligne.

La vérification appelle Security.framework à l’import et à l’ouverture du panneau de licence. Seul un reçu valide remplace le précédent dans les préférences locales. Le reçu ne doit contenir aucune donnée personnelle. Pas de verrouillage des fonctions, de révocation ni de limite d’appareils dans cette version.

## Contrôle local d’un candidat

Compiler avec une seconde clé publique indépendante `NOX_UPDATE_PUBLIC_HEX` et le numéro entier de la version déjà installée `NOX_BUILD_NUMBER`. Le manifeste suit le même format de signature avec la première ligne `nox-dmg-arm64-v1 <nouveau-numéro> <sha256>`. Le numéro doit augmenter strictement et le condensat doit représenter le DMG complet en hexadécimal minuscule.

```sh
Nox.app/Contents/MacOS/Nox --verify-update candidate.noxupdate Nox.dmg
```

Cette commande vérifie la signature et compare le fichier local au manifeste. Elle ne monte, ne remplace et ne lance aucun logiciel. Une vérification séparée ne peut pas protéger contre une modification ultérieure du fichier. Garder la mise à jour automatique désactivée tant que la vérification au moment de l’installation, la signature Developer ID, la notarisation, le retour arrière et les essais sur Mac propre ne sont pas validés. La procédure visée figure dans [l’architecture](02-architecture.md).
