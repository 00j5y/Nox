# Analyser les relevés

`analyze.py` lit les CSV de `sample.c`. Python 3.9 ou plus récent, sans paquet à installer.

## Mesurer puis résumer

```sh
target/nox-sample "$(pgrep -x Nox)" 180 5 > target/nox-1.csv
python3 benchmarks/analyze.py report target/nox-1.csv target/nox-2.csv --intervals 180 --budget idle
```

- `--intervals 180` : refuse une passe interrompue. Toujours le donner, car un CSV arrêté entre deux lignes paraît complet.
- `--budget idle` : p95 de l'empreinte ≤ 15 Mo, CPU < 0,1 % d'un cœur, moins d'un réveil package idle par seconde (repère interne).
- `--budget active` : maximum < 30 Mo.
- `--skip 300` : écarte les 300 premières secondes si la sonde a démarré avant la stabilisation.
- `--json` : valeurs brutes en octets.

Code de sortie : 0 terminé, 1 budget dépassé, 2 entrée ou passe refusée. Une passe refusée reste listée avec son motif.

**Auxiliaires** · Un CSV par processus, relevés lancés en même temps, puis séparés par une virgule : `app.csv,aide.csv`. Les valeurs sont additionnées ligne par ligne. L'heure de départ n'est pas dans le CSV : l'analyseur ne peut pas vérifier que les relevés étaient simultanés. Un auxiliaire lancé puis terminé entre-temps n'est pas compté.

## Comparer

Une commande par machine, scénario et concurrent. Répéter `--pair RÉFÉRENCE CANDIDAT` pour chaque répétition :

```sh
python3 benchmarks/analyze.py compare --intervals 180 --claim 10 \
  --pair target/autre-1.csv target/nox-1.csv \
  --pair target/autre-2.csv target/nox-2.csv
```

Le rapport vaut référence / candidat. « Soutenue » exige au moins 6 paires (`--min-pairs`) et une borne basse à 95 % au moins égale à `--claim`. Cet exemple de deux paires donne donc un intervalle, mais ne soutient rien. Les durées d'une paire ne peuvent pas différer de plus de 5 %.

## Lire les chiffres

- **Mo** : 1 000 000 octets.
- **p95** : rang le plus proche, dans une passe. Sous 20 relevés, c'est le maximum. Aucun p99 n'est produit.
- **Médiane, min, max** : calculés entre les résumés des passes, sans mélanger leurs relevés.
- **CPU** : temps utilisateur et système total / durée totale. 100 % vaut un cœur.
- **Pente** : droite des moindres carrés, indicative sur quelques minutes. Elle sert aux essais de plusieurs heures.
- **Intervalle à 95 %** : loi de Student sur le logarithme des rapports appariés. Il suppose des paires indépendantes et une dispersion proche d'une loi normale, invérifiable avec 6 paires. Une valeur nulle rend le rapport indisponible, avec son motif.
- **Pics** : un pic entre deux relevés est invisible. Le maximum affiché est celui des relevés.
- **Veille** : l'horloge de `sample.c` s'arrête pendant la veille du Mac. L'analyseur ne peut pas la détecter.

## Tests

```sh
python3 benchmarks/tests/test_analyze.py
```
