# Todo list — Victory RX 580

Plan de travail pour stabiliser le runtime et améliorer les performances sur RX 580. Les cases indiquent du travail à faire : aucun correctif n'est considéré comme terminé sans validation.

**P0** : bloque la stabilité ou la mesure. **P1** : correction importante ou piste majeure de performance. **P2** : amélioration complémentaire. Les causes marquées « à confirmer » sont des hypothèses, pas des diagnostics établis.

## Règles de travail

- [ ] Travailler par problème : reproduire, mesurer, corriger, tester, puis noter le résultat et les limites avant de cocher une tâche.
- [ ] Garder les modifications ciblées et les options expérimentales désactivables ; ne pas mélanger un correctif de stabilité et plusieurs optimisations non mesurées.
- [ ] Ne pas ajouter au dépôt de fichiers de jeu, de captures dérivées du jeu, de caches ou de logs contenant des données du jeu. La politique est rappelée dans [`.victory-root`](.victory-root) et appliquée par [`policy.rs`](crates/victory-core/src/policy.rs).
- [ ] Pour les essais, conserver hors du dépôt : version du jeu, commit, matériel, pilote, réglages, scène, durée, résultats et défauts visuels. Ne jamais publier de données privées sans vérification.
- [ ] Conserver les protections mémoire et éviter de présenter une hausse du TDR Windows ou la désactivation du watchdog comme un correctif.

## P0 — Base de mesure

### BENCH-01 · Créer un benchmark reproductible

Une première version expérimentale est disponible : [guide et limites](rx580/BENCHMARK.md). Elle demande encore une validation sur Windows/RX 580 ; le parcours n'est pas déterministe et ne charge pas automatiquement une sauvegarde.

- [ ] Définir un parcours identique : sauvegarde, scène, météo, résolution, échelle de rendu et durée ; inclure intérieur, extérieur, déplacement et combat.
- [ ] Enregistrer temps par image, FPS moyens et 1 % bas, temps CPU/GPU si disponibles, RAM, VRAM, compilation des pipelines et crashs. Séparer FPS réels et images générées.
- [ ] Comparer plusieurs sessions, caches froid et chaud ; changer une seule option à la fois et signaler les éventuels défauts visuels.
- [ ] Mesurer le surcoût des diagnostics et ne pas comparer une session instrumentée coûteuse avec une session normale.

**Validation :** protocole et résultats avant/après comparables, avec configuration complète. Les chiffres actuels sont indicatifs : [`rx580/NOTES.md`](rx580/NOTES.md#L5), [`list/thin.rs`](crates/victory-gpu/src/list/thin.rs#L1).

## P0 — Stabilité

### BUG-01 · GPU hangs et resets du pilote

- [ ] Reproduire sur un parcours contrôlé et récupérer le motif de device removal, les breadcrumbs et les dernières commandes/pipelines à l'aide d'une build de diagnostic.
- [ ] Tester séparément effets de mort, sang et particules, puis barrières, copies et synchronisation. `killfx` est suspecté, mais sa responsabilité n'est pas prouvée.
- [ ] Corriger la cause identifiée et couvrir le chemin concerné par un test de régression ; garder le contournement actuel tant que nécessaire.
- [ ] Valider par plusieurs sessions longues incluant combats et changements de zone ; consigner aussi les échecs et le matériel testé.

**Références :** [`rx580/NOTES.md`](rx580/NOTES.md#L5), [`host.rs` : diagnostics DRED](crates/victory-gpu/src/host.rs#L2404).

### BUG-02 · Freeze dans la scène de prison

- [ ] Reproduire depuis New Game et comparer avec une sauvegarde après la scène.
- [ ] Vérifier successivement streaming, ressources, attentes CPU/GPU et mémoire ; capturer la dernière activité avant le blocage.
- [ ] Ajouter la scène au parcours de non-régression et documenter la cause ou l'incertitude restante.

**Validation :** plusieurs passages complets sans freeze sur la configuration de test. Charger une sauvegarde ultérieure reste un contournement. Référence : [`README.md`](README.md#L114).

### BUG-03 · Crash FSR et patchs de résolution

- [ ] Reproduire le crash avec les paramètres exacts et diagnostiquer la division par zéro observée pour une échelle FSR de 0,5.
- [ ] Tester les couples résolution/échelle/upscaler et le contrôle du pool mémoire ; ne pas masquer un véritable manque de mémoire.
- [ ] Vérifier version et octets attendus avant patch ; en cas d'incompatibilité, refuser proprement et indiquer un réglage sûr.
- [ ] Couvrir chargement, changement de résolution et sessions longues par des tests.

**Validation :** pas de crash sur les modes déclarés compatibles ; échec explicite pour les autres. Références : [`resolution.rs`](crates/victory-loader/src/resolution.rs), [`README.md`](README.md#L117). Les patchs existants ciblent une version précise du jeu.

### BUG-04 · Pression mémoire et famine des threads

- [ ] Profiler la croissance RAM/VRAM sur un long trajet et identifier allocations vivantes, caches et mémoire conservée.
- [ ] Libérer ou plafonner uniquement ce qui peut l'être sans invalider les ressources encore utilisées ; garder le watchdog pendant l'enquête.
- [ ] Tester les priorités des threads sur plusieurs CPU ; vérifier que le streaming et Windows restent réactifs. Le réglage `VICTORY_TITLE_HIGHEST=-1` est un contournement observé sur une machine, à valider ailleurs.

**Validation :** mémoire et temps de chargement suivis sur une session longue, sans nouvelle disparition d'objets ni freeze. Références : [`rx580/NOTES.md`](rx580/NOTES.md#L28), [`kernel.rs`](crates/victory-hle/src/modules/kernel.rs#L434), [`memory.rs`](crates/victory-gpu/src/memory.rs).

## P1 — Correction de l'image et du gameplay

### BUG-05 · Objets et meshes qui disparaissent

- [ ] Remplacer la perte silencieuse des groupes qui dépassent le slot mesh par un découpage ou une gestion de capacité bornée.
- [ ] Ajouter un compteur/avertissement de dépassement et surveiller le coût VRAM.
- [ ] Tester les scènes denses, dont le port, avec différentes tailles de lots et de slots. `VICTORY_MESH_SLOT_MB=32` est un contournement, pas une preuve que tous les cas tiennent.

**Validation :** aucun groupe valide perdu dans les tests, objets visibles et budget mémoire maîtrisé. Références : [`host.rs`](crates/victory-gpu/src/host.rs#L57), [`rx580/NOTES.md`](rx580/NOTES.md#L28).

### BUG-06 · Maillages étirés près des PNJ

- [ ] Reproduire les combinaisons de `RELAY`, `CARD_STEPS` et `FILL_TITLE` ; vérifier ordre des constantes, copies et barrières.
- [ ] Corriger la cause plutôt que dépendre d'une combinaison de réglages ; ajouter des captures comparatives et des tests de synchronisation.
- [ ] Ne changer les valeurs par défaut qu'après tests répétés : la combinaison indiquée « clean so far » ne repose que sur une courte session documentée.

**Validation :** pas de déformation sur plusieurs sessions et pas de régression de stabilité. Référence : [`rx580/NOTES.md`](rx580/NOTES.md#L14).

### BUG-07 · Textures, murs et éclairage incorrects

- [ ] Comparer une session avec les murs à une session sans murs ; tracer les lectures de streaming et les readbacks. Ne pas supposer une cause unique.
- [ ] Auditer alias, invalidation et synchronisation des textures placées ; corriger le cas où les vues UAV placées ne peuvent pas être résolues. Le message de diagnostic distinguait incorrectement les vues SRV et UAV : sa correction ne restaure pas les écritures. Vérifier le type et l'adresse des vues concernées avec un nouveau log.
- [ ] Vérifier les vues de formats incompatibles, la conversion de couleur et la cohérence des samplers statiques/dynamiques.
- [ ] Distinguer texture manquante, limite VRAM, pipeline en cours de compilation et passe désactivée ; tester intérieur, extérieur, nuit et déplacement.

**Validation :** comparaisons visuelles et logs sans écritures perdues dans les cas couverts. Références : [`descriptor/host.rs`](crates/victory-gpu/src/descriptor/host.rs#L4919), [`dstorage.rs`](crates/victory-hle/src/modules/dstorage.rs#L650), [`sampler.rs`](crates/victory-gpu/src/sampler.rs).

### BUG-08 · Requêtes GPU et autres raccourcis

- [ ] Implémenter les types de requêtes réellement nécessaires et leur résolution synchronisée : les résultats actuels sont des valeurs plausibles, pas des mesures GPU.
- [ ] Journaliser les commandes indirectes rejetées par les limites ; traiter correctement le travail valide trop volumineux et corriger le raccourci des rectangles indirects.
- [ ] Auditer le plafonnement des descripteurs et les slots nuls ; identifier les scènes réellement touchées avant de concevoir le remappage.
- [ ] Tester les fonctionnalités HLE manquantes selon leur impact : commandes manette, audio, HDR et captures notamment.

**Validation :** tests ciblés sur les résultats des requêtes, limites indirectes et interfaces modifiées, puis non-régression en jeu. Références : [`list.rs`](crates/victory-gpu/src/list.rs#L1583), [`indirect.rs`](crates/victory-gpu/src/indirect.rs), [`descriptor/host.rs`](crates/victory-gpu/src/descriptor/host.rs#L1805), [`victory-hle`](crates/victory-hle/src/modules).

## P1 — Performances CPU et synchronisation

### PERF-01 · Commandes et soumissions

- [ ] Profiler l'enregistrement différé `THIN`, les threads, allocations et copies ; comparer plusieurs nombres de threads sur le même parcours.
- [ ] Identifier les attentes sur fences et les moments où le GPU attend le CPU ; améliorer soumission asynchrone et regroupement seulement là où l'ordre reste correct.
- [ ] Comparer `RELAY`, `CARD_STEPS`, `FILL_TITLE` et regroupements par essais isolés, avec captures et test de stabilité. Le script RX 580 active déjà plusieurs de ces optimisations.

**Validation :** baisse répétable du temps par image ou des 1 % bas, sans déformation ni hang supplémentaire. Références : [`list/thin.rs`](crates/victory-gpu/src/list/thin.rs#L1), [`queue/behind.rs`](crates/victory-gpu/src/queue/behind.rs#L1), [`run_rx580.ps1`](rx580/run_rx580.ps1#L30).

### PERF-02 · Copies mémoire et verrous

Optimisations ciblées : parcours des masques de mots modifiés par blocs de bits (`masked.rs`) et tri partagé des exclusions entre morceaux lors du retour mémoire GPU (`ranges.rs`, `shadow.rs`). Les plages produites sont vérifiées par tests de référence ; des essais synthétiques locaux ne remplacent pas une validation en jeu. Gain et stabilité sur Windows/RX 580 restent à mesurer.

- [ ] Profiler la contention dans `watch`, les snapshots et comparaisons de `shadow` et les écritures dans la mémoire du titre.
- [ ] Réduire les plages copiées et regrouper/réutiliser les buffers d'upload lorsque les durées de vie et les alias le permettent.
- [ ] Tester les lectures GPU vers CPU nécessaires et ne supprimer que les copies démontrées inutiles ; mesurer le nombre optimal de threads.

**Validation :** moins de temps CPU/copies et aucune régression sur la cohérence des ressources ou les readbacks. Références : [`watch.rs`](crates/victory-gpu/src/watch.rs), [`shadow.rs`](crates/victory-gpu/src/shadow.rs), [`host.rs`](crates/victory-gpu/src/host.rs#L9018), [`texback.rs`](crates/victory-gpu/src/texback.rs).

### PERF-03 · Descripteurs et compilation de pipelines

- [ ] Profiler et réduire les reconstructions/copies de descripteurs inchangés et la contention sur leurs heaps.
- [ ] Précompiler en priorité les pipelines réellement utilisés ; tester la validité du cache après changement de pilote, de matériel ou de traduction. La préparation hors jeu ne marque plus les pipelines refusés comme prêts et sa liste dépend maintenant notamment de l'adaptateur ; à valider sur Windows.
- [ ] Valider sous Windows `-Vram4GB`, `-Mode Shaders` et `-Mode WarmUsed` du script RX580 ; ils ne modifient pas OldWolf. Le profil est indicatif, pas une limite ferme de VRAM, et la préparation n'utilise pas le watchdog du jeu.
- [ ] Vérifier la réutilisation réelle des shaders préparés : les conteneurs DXBC bruts sont désormais bornés à leur taille déclarée et l'empreinte de base du cache est affichée. Relever les fichiers ignorés, enregistrements illisibles et paramètres du launcher ; un scan ne garantit pas une couverture complète.
- [ ] Afficher les dessins en attente et comparer caches froid/chaud ; éviter la compilation agressive de tous les pipelines sans limite.

**Validation :** moins de saccades et de travail CPU sans dessins manquants ni cache invalide. Références : [`port_descriptors.rs`](crates/victory-gpu/src/port_descriptors.rs), [`pipeline/known.rs`](crates/victory-gpu/src/pipeline/known.rs), [`pipeline/library.rs`](crates/victory-gpu/src/pipeline/library.rs).

## P1/P2 — Performances GPU, mémoire et qualité

### PERF-04 · Émulation mesh et shaders

- [ ] Mesurer les dispatchs et barrières de l'émulation mesh ; adapter les lots sans perdre de groupes ni casser la synchronisation (dépend de BUG-05 et BUG-06).
- [ ] Profiler les shaders les plus coûteux sur RX 580 et tester les optimisations de traduction individuellement.
- [ ] Pipelines compute refusés (`0x80070057`) : le log P2000 rapporte une demande wave64 sur un GPU wave32 ; les messages pouvant s'entremêler, confirmer pour chaque shader. Le traducteur essaie désormais les formes exactes après jump threading sur les hôtes wave32 ; la traduction peut encore exiger wave64. Le cache wave32 est invalidé pour ce changement, pas celui des autres cartes. Valider sur Windows, puis examiner les shaders concernés si le problème persiste.
- [ ] Vérifier la conversion wave32 du sous-ensemble mesh émulé à indice `v_mbcnt(-1)`, sans LDS ni opération inter-lanes : le log utilisateur contenait 572 refus de pipelines mesh (411 shaders distincts), dont le lien individuel avec les 589 erreurs wave64 reste à établir. Les mesh plus complexes restent non corrigés. Tester les sorties sur GPU et le nouveau cache ciblé ; il faut identifier les formes encore refusées.
- [ ] Vérifier la correction des waves et des barrières et l'invalidation du cache à chaque changement de traduction. Ne pas activer les conversions approximatives ou les barrières expérimentales sans validation.
- [ ] Valider sur Windows la séparation des root signatures de l'éclairage ambiant : Radiance/Air ne doivent plus lier leur UAV comme SRV ; Resolve doit recevoir une SRV de profondeur. Vérifier les autres erreurs de descripteurs et les viewport/scissor, sans supposer que toutes viennent de ce cas.

**Validation :** GPU/temps par image amélioré sur scènes peu et très denses, sans défaut visuel nouveau. Références : [`draw.rs`](crates/victory-gpu/src/draw.rs), [`emit/mod.rs`](crates/victory-shader/src/emit/mod.rs#L560), [`shader_cache.rs`](crates/victory-gpu/src/shader_cache.rs).

### PERF-05 · Streaming et VRAM

- [ ] Mesurer évictions, uploads et temps disque/décodage avant de limiter les textures.
- [ ] Le log signale un tiling de texture copiée en retour non pris en charge : éviter le readback inutile ne corrige pas l'écriture. Identifier son format et son swizzle avec le nouveau diagnostic avant d'implémenter le layout.
- [ ] Tester chargement anticipé, réutilisation des ressources temporaires et niveaux de textures à la demande ; surveiller fragmentation et mémoire sur la durée.
- [ ] Déterminer pour chaque saccade si elle vient du streaming, de la compilation ou des transferts avant d'optimiser.

**Validation :** moins de saccades et budget maîtrisé sans disparition ou dégradation inattendue des textures. Références : [`tiles.rs`](crates/victory-gpu/src/tiles.rs), [`residency.rs`](crates/victory-gpu/src/residency.rs), [`dstorage.rs`](crates/victory-hle/src/modules/dstorage.rs).

### PERF-06 · Profils graphiques mesurés

- [ ] Comparer 720p, 936p et 1080p sur le même parcours, en indiquant la résolution de sortie et l'échelle de rendu interne.
- [ ] Mesurer séparément nuages/brouillard, distance et passes RT ; documenter pour chaque option le gain et la perte visuelle.
- [ ] Créer des profils « stabilité/qualité » et « performance » uniquement après validation ; vérifier les dépendances entre passes et l'éclairage de remplacement.
- [ ] Tester ombres, reflets, eau et profondeur de champ avant de les recommander : plusieurs options sont documentées sans gain observé et avec des artefacts possibles.

**Validation :** résultats reproductibles et captures comparables pour chaque profil ; pas de gain revendiqué si le travail n'est simplement plus dessiné. Références : [`rx580/NOTES.md`](rx580/NOTES.md#L34), [`modmenu/Program.cs`](rx580/modmenu/Program.cs#L212).

## P2 — Fluidité affichée et maintenance

### UX-01 · Frame generation iGPU

- [ ] Tester tearing, HUD, mouvements rapides et comportement sans second GPU compatible ; corriger les défauts reproductibles.
- [ ] Mesurer séparément FPS réels, images générées et latence. Les images générées ne remplacent pas des FPS réels ni une base stable.

Références : [`igpu_fg.rs`](crates/victory-gpu/src/igpu_fg.rs), [`rx580/NOTES.md`](rx580/NOTES.md#L65).

### UX-02 · Configuration et suivi

- [ ] Documenter les différences entre le launcher et le script RX 580, notamment leurs résolutions par défaut respectives.
- [ ] Expliquer les dépendances et risques des options expérimentales ; prévoir un retour facile aux réglages sûrs.
- [ ] Mettre à jour cette liste après chaque travail : résultat, matériel testé, régression éventuelle et lien vers le changement ou l'issue. Ne cocher qu'après validation.

Références : [`README.md`](README.md#L98), [`run_rx580.ps1`](rx580/run_rx580.ps1#L12).
