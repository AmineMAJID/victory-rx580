# Benchmark RX 580 expérimental

Ce mode rejoue un **parcours d'entrées chronométrées en jeu** et mesure les intervalles entre appels de présentation du titre. Ce n'est pas une capture/relecture déterministe : PNJ, trafic, météo, position exacte, streaming, priorité des threads et compilation des shaders peuvent changer. Le test ne charge pas automatiquement une sauvegarde et ne contrôle pas la météo. À faible FPS, la durée des appuis est en temps réel : leur effet sur le déplacement du jeu peut varier.

Le mode utilise une build **diagnostics**, différente de la build release normale. Il ne mesure pas le temps GPU isolé ; il ne remplace pas `victory replay`. La génération d'images iGPU est désactivée et les intervalles concernent les présentations du titre, pas les images générées ni nécessairement leur affichage physique. Garder les mêmes build, pilote et paramètres pour les comparaisons ; une build diagnostics peut elle-même modifier les performances.

## Préparer

1. Sur Windows, avec la copie du jeu et les outils de compilation requis, compiler depuis la racine du dépôt :

   ```powershell
   cargo build --profile diag -p victory --features diagnostics
   ```

   Comme pour le lancement normal, placer le `D3D12Core.dll` approprié dans le dossier `D3D12` à côté de `target\diag\victory.exe`.
2. Choisir une sauvegarde, un point de départ sûr et une orientation de caméra ; noter aussi météo, heure, version du jeu, pilote, matériel, état du cache et réglages. Il faudra les remettre identiques manuellement.
3. Adapter au besoin [`benchmark-route.txt`](benchmark-route.txt) en enregistrant une copie **hors du dépôt**. L'exemple fait avancer puis tourner la caméra : vérifier qu'il est sûr pour la scène choisie et ne traverse pas de menu ou d'obstacle. Une route vide d'actions permet un test statique.
4. Créer un **nouveau dossier vide hors de tout dépôt VIctory**, par exemple :

   ```powershell
   New-Item -ItemType Directory -Path "$env:LOCALAPPDATA\victory-bench\essai-01"
   ```

   Ne jamais placer les rapports, captures, logs ou fichiers de jeu dans le dépôt. Le runtime vérifie la destination avant d'écrire.

## Lancer

Dans PowerShell, depuis la racine du dépôt :

```powershell
.\rx580\run_rx580.ps1 -GameDir 'D:\chemin\vers\jeu' `
  -BenchmarkDir "$env:LOCALAPPDATA\victory-bench\essai-01" `
  -BenchmarkRoute 'D:\chemin\vers\ma-route.txt'
```

Omettre `-BenchmarkRoute` pour utiliser l'exemple fourni. Le script utilise `target\diag\victory.exe` par défaut en mode benchmark ; `-Exe` permet d'indiquer une autre build **diagnostics**. Il conserve le watchdog mémoire, désactive le lancement du mod menu, impose les contrôles clavier et refuse la frame generation. Ne pas modifier le fichier de skip ou les réglages pendant le test ; fermer tout mod menu déjà lancé. `settings.txt` prend une photographie des variables `VICTORY_*` au démarrage et le hash du fichier de skip, pas de leurs éventuelles modifications ultérieures.

Attendre dans les logs le message **`benchmark ready`**, charger la sauvegarde et placer le personnage et la caméra. Dans **une deuxième fenêtre PowerShell**, déclencher le test :

```powershell
New-Item -ItemType File -Path "$env:LOCALAPPDATA\victory-bench\essai-01\go"
```

La prochaine présentation réussie démarre le chrono. Pendant l'échauffement et le parcours, les entrées de jeu provenant du clavier/manette/souris via GameInput sont neutralisées au profit du scénario : ne pas toucher aux commandes. Les appuis sont relâchés à la fin même si les présentations s'arrêtent ; si le jeu se bloque ou ferme avant la fin, aucun résultat complet n'est garanti. Le jeu continue après le test et doit être fermé normalement.

Le fichier `result.txt` apparaît une fois le rapport terminé. S'il ne paraît pas, vérifier les logs pour `benchmark disabled`, une route invalide ou une erreur d'écriture, et vérifier que le jeu présente encore des images. Ne pas réutiliser un dossier : le script exige un nouveau dossier vide pour chaque lancement.

## Route

Fichier texte UTF-8, une entrée par ligne, `#` pour les commentaires :

```text
warmup=5
duration=30
0,2,W
4,5,L
```

`warmup` est compris entre 0 et 120 secondes, `duration` entre 1 et 600. Les lignes `début,fin,touche` sont relatives à la fin de l'échauffement, avec début inclus et fin exclue ; plusieurs lignes peuvent se chevaucher. Utiliser un point décimal. Touches disponibles : lettres, chiffres, `Up`, `Down`, `Left`, `Right`, `Enter`, `Space`, `Shift`. Elles passent par GameInput et son pad clavier de secours ; leurs effets réels dépendent du jeu et de sa configuration. Dans ce mode, W/A/S/D déplacent et I/J/K/L contrôlent la caméra selon le mapping de secours. Ce n'est ni une lecture de position, ni une garantie que tous les modes du jeu utiliseront ces touches.

## Rapports et comparaison

- `route.txt` : copie exacte de la route utilisée.
- `settings.txt` : variables d'environnement `VICTORY_*` au démarrage, empreintes SHA-256 des exécutables Victory et du jeu, et hash du fichier de skip s'il est lisible. **Peut contenir des chemins locaux** ; le vérifier avant partage. Le pilote, les bindings et l'état réel de la scène ne sont pas capturés automatiquement.
- `frames.csv` : intervalles complets entre présentations réussies, en millisecondes. Les intervalles qui traversent les limites d'échauffement ou de fin sont exclus.
- `result.txt` : moyenne FPS calculée depuis les intervalles, 1 % bas (FPS des 1 % d'intervalles les plus longs), pire intervalle, pics échantillonnés approximativement chaque seconde de mémoire engagée et de working set (RAM résidente) du processus, et de VRAM locale si disponibles. Ce ne sont pas des pics garantis : un pic entre deux échantillons peut être manqué. L'instrumentation a un coût.

Lancer un second essai dans un autre dossier, puis :

```powershell
.\rx580\compare-benchmarks.ps1 "$env:LOCALAPPDATA\victory-bench\essai-01" "$env:LOCALAPPDATA\victory-bench\essai-02"
```

Le script signale les différences de route ou de paramètres enregistrés, mais il ne peut pas vérifier la sauvegarde, la scène ou les réglages non enregistrés. Répéter les essais et interpréter les écarts avec prudence.
