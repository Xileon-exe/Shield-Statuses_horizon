<div align="center">

<img src="icon.png" width="96" alt="Shield Statuses icon">

# Shield Statuses for Horizon

![Horizon](https://img.shields.io/badge/Horizon-Nightly%20c666da0-2cc4d6?style=flat-square)
![Minecraft](https://img.shields.io/badge/Minecraft-Java%2026.3-62b47a?style=flat-square)
[![Rust](https://img.shields.io/badge/Rust-native%20mod-dea584?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
![Version](https://img.shields.io/badge/version-0.1.2-2cc4d6?style=flat-square)
[![Tests](https://img.shields.io/badge/tests-12%20passing-2ea043?style=flat-square)](#tests-and-quality)
[![Licence](https://img.shields.io/badge/licence-MIT-blue?style=flat-square)](LICENSE)

**Represents shield states using colors & textures.**

[What it is](#what-it-is) | [What it does](#what-it-does) | [Why this port](#why-this-port) | [Install](#install) | [Settings](#settings) | [Limits](#limits) | [Development](#development) | [Contributors](#contributors) | [Credits](#credits) | [Licence](#licence) | [Français](#français)

</div>

## What it is

Shield Statuses for Horizon is a **native Rust mod** for **Horizon**, the Minecraft: Java Edition 26.3 client written in Rust. It is a port of [Shield Statuses](https://github.com/Walksy/ShieldStatus) 4.2.2 by Walksy, a client-side Fabric mod.

The mod puts a colour over a player's shield to show its state: **enabled** (it can block), **disabled** (an axe broke its guard and it is recharging), **rising** (it is being raised) and **active** (it is blocking). The original description is kept unchanged: *"Represents shield states using colors & textures"*.

It runs on the client only and writes nothing to your world.

**Short version:** download [`shieldstatus.hmod`](dist/shieldstatus.hmod), install it in the Horizon launcher on the Nightly build `c666da0`, let the launcher build the native mod (the launcher prints its `native-c666da0-…` identifier; the exact identifier for this revision is in [docs/NATIVE_BUILD.md](docs/NATIVE_BUILD.md)), enable **Shield Statuses** on the launcher's **Mods** page, press **Play**. [Full steps](#install).

## What it does

- **First-person shield, main hand and off hand.** The shield base plate is tinted green while enabled and red while disabled, with optional yellow for rising and an active tint. This is the point of the native port: the previous WebAssembly port could not tint the shield held in first person.
- **Third-person local player and other players.** Player hand shields in the world go through the same item renderer and receive the same colour rules. The local player's state is computed every client tick from the held stacks, item use duration and item cooldown.
- **Other players.** Their held items and item-use state are read from the humanoid arm-pose snapshot the game asks for once per tick. Their shield cooldown comes from the shield-disable entity status (30), which starts a 100-tick cooldown, as in WalksyLib's shield tracker. Other players therefore get the enabled, rising, active and disabled colours too.
- **GUI shield icons.** Shield items drawn in the inventory and HUD use the local player's current colour, as the original does.
- **Colours only on the base plate.** The shield base sprite (`entity/shield/shield_base` or `entity/shield/shield_base_nopattern`) is tinted. Banner patterns, the base-colour layer and the enchantment glint keep their own colours.
- **Optional interpolation.** With **Interpolate Colors** on, the colour fades from the disabled colour back to the enabled colour as the cooldown runs out, so you can estimate when the shield will be ready again. With it off, the two static colours are used.
- **Settings and keybind.** Eleven settings, the original labels, categories, defaults and tooltips, in English and French. **Cycle Shown Players** is unbound by default and cycles All, Self Only and Other Players Only; the new value is shown on the action bar (`Shown Players: …`), like the original's notice.

## Why this port

- **The WebAssembly API could not do the key part.** The original Fabric mod intercepts vanilla's shield special renderer with a Java mixin. A sandboxed WebAssembly Horizon mod cannot reach first-person item submission, so the shield in your hand stayed untinted. Native mods can patch the game's item renderer with `[[native.mixin]]`.
- **Native mixins on the pinned build.** Shield submission lives in `horizon-client-lib`, which has no replaceable functions, so the mixins wrap the game-crate functions that submit resolved items: `Game::submit_item_lit_hdr`, `Game::submit_item_unlit` and `Game::draw_item_model`. Six mixins patch three functions without rebuilding the game.
- **Same rules, same defaults.** Colours, the `ShownPlayers` order and names, the five-tick blocking threshold, the 100-tick cooldown, the tint toggles, the white fallback and the interpolation direction all match the original Java code.
- **Tested logic.** The colour and state rules and the remote shield tracker are pure Rust with 15 unit tests that need no game and no host.
- **Small and pinned.** One crate, no third-party runtime dependency beyond the mod API, pinned to the exact Nightly build `c666da0ce8ba97d5542e9d321d40f9df10455e29` (Nightly 2026-12-20).

## Install

The mod needs the exact Horizon Nightly build **`c666da0`** (`c666da0ce8ba97d5542e9d321d40f9df10455e29`, December 20, 2026). Its native mixins are exact-build-only: on another Nightly the launcher leaves it out until it is rebuilt for that build.

1. Download **[dist/shieldstatus.hmod](dist/shieldstatus.hmod)** from this repository, or install straight from GitHub with **Add from GitHub** in the launcher's **Mods** page (or `horizon-launcher mods add-github https://github.com/Xileon-exe/Shield-Statuses_horizon --trust-native-code`). There is no release or tag yet: GitHub installs use the default branch source.
2. Allow native code when the launcher asks (`--trust-native-code` on the command line). Native mods run with your user rights, outside the mod sandbox; read the source before trusting it.
3. Build the native mod on the Mods page, or from a checkout with:
   ```sh
   horizon-launcher native-build . --instance "<Instance>" --trust-native-code
   ```
   The launcher compiles the crate against the pinned game build and makes the result the one the instance plays. On build `c666da0` it selects a build named `native-c666da0-<hash>`; the exact identifier produced for this revision and the package SHA-256 are in [docs/NATIVE_BUILD.md](docs/NATIVE_BUILD.md). The mixin step reports `Function replacement: 3 functions patched by 6 mixins, without rebuilding the game`.
4. Enable **Shield Statuses** on the Mods page if it is not already on, then press **Play**.

The `.hmod` is a source package: the launcher compiles it against your installed game build. A plain `.hmod` build can also be produced from a checkout with `cargo horizon-mod build` (it writes `target/horizon-mod/shieldstatus.hmod`); it does not compile the mixins by itself.

> **Nightly only, exact build.** `cargo horizon-mod check` and the native mixin patch are verified against `c666da0ce8ba97d5542e9d321d40f9df10455e29`. After a Horizon update, run `cargo horizon-mod update` to move the Horizon pin, set `[native] mixins` to the new build's `horizon-mixins` commit, and rebuild.

## Settings

Open **Options → Mods → Shield Statuses** in game. The defaults are the original ones.

| Setting | Default | What it does |
| --- | --- | --- |
| Mod Enabled | On | Master switch. When off, shields draw untinted. |
| Shown Players | `All` | Whose shields are coloured: `All`, `Self Only` or `Other Players Only`. |
| Interpolate Colors | Off | Off: two static colours. On: fade from the disabled colour back to enabled as the cooldown ends. |
| Enabled Tint | On | Colour the shield while it can block. |
| Enabled Color | `#00FF00` (green) | Colour used while the shield is enabled. |
| Disabled Tint | On | Colour the shield while an axe has disabled it. |
| Disabled Color | `#FF0000` (red) | Colour used while the shield is on cooldown. |
| Rising Tint | Off | Colour the shield while it is being raised. |
| Rising Color | `#FFFF00` (yellow) | Colour used while it is being raised. |
| Active Tint | Off | Colour the shield while it is blocking. |
| Active Color | `#00FF00` (green) | Colour used while it is blocking. |

A tint toggle that is off falls back to white for that state. Rising is checked first, then active, then the enabled/disabled pair, exactly as in the original `ShieldStatusConfig.getColor`.

**Keybind:** `Cycle Shown Players` (category **Shield Statuses**), unbound by default. It cycles `All → Self Only → Other Players Only → All` and prints `Shown Players: <name>` on the action bar. The original used a toast for the same message; the mod API has no toast-creation hook, so the port uses the action bar.

## Limits

The port keeps the original behaviour where the Horizon API allows it. These parts are not ported or differ:

- **Custom banner texture (not portable).** The original's **Custom Banner**, **Banner Texture**, **Disabled Banner** and **Disabled Banner Texture** options put a PNG, JPG or animated GIF on the shield's banner area. Horizon does not let a mod load arbitrary runtime image files onto that atlas area, so these options are not registered. Banner patterns and base colours still draw normally and stay untinted; only the shield base plate is tinted.
- **Grayscale texture and preview panel (not portable).** The original's **Grayscale Texture** option (which generates and uploads a greyed-out shield texture so tints show their true colour) and its live **Preview** panel are not ported; both rely on Fabric client resource and rendering features the mod API does not expose. The `grayscale_texture` field stays in the logic with its original default (`false`).
- **WalksyLib server opt-out (not portable).** The original can be turned off for other players by a server through WalksyLib's plugin channel (`walksy:…` / WalksyLibControl, feature `other-player-shields`). Horizon has no equivalent handshake or plugin channel, so a server cannot hide other players' shield colours from this port. `Shown Players` still lets each player hide them locally.
- **Remote servers and other players.** The enabled, rising and active colours of another player use the equipment and item-use state the client normally receives. The disabled colour depends on the server's shield-disable entity status (30); on a remote server or game mode that does not send it, other players show only the enabled colour (or their rising/active tint when those options are on), outside solo/LAN. WalksyLib's extra fallback that guesses remote disables from shield-break sounds and local axe attacks is not ported.
- **Exact Nightly build only.** The `[[native.mixin]]` table pins `horizon = "c666da0ce8ba97d5542e9d321d40f9df10455e29"`. The mod is refused on other Horizon builds until rebuilt and repinned.
- **In-game checks and 0.1.2 hardening.** The native build was checked in a running Horizon client on Linux (software renderer): solo (local shield green while ready and blocking, hotbar icon green), two players on a server without the mod (the other player's shield green when idle and blocking, third-person view), disconnect and reconnect, and a player without the mod joining a server that has the mod. The axe-disable cooldown of another player (red for about 5 s) is covered by unit tests but was not timed in game yet. In 0.1.2 the render hooks (`render_player_pre`, `render_gui_pre`, `render_hand`) read only the settings and remote state cached on the client tick and make no host call; a server that does not run the mod or does not send the shield-disable status (entity event 30), and a frame drawn outside the World phase, fall back to the ready or plain colour instead of panicking.

## Development

### Build from source

```sh
cargo horizon-mod build
```

This writes `target/horizon-mod/shieldstatus.hmod`. To compile the mixins against your game build and select the native build for an instance:

```sh
horizon-launcher native-build . --instance "<Instance>" --trust-native-code
```

After a Horizon update, repin the project and rebuild:

```sh
cargo horizon-mod update
```

### Tests and quality

```sh
cargo test
cargo horizon-mod check
```

The **15 unit tests** need no game and no host. They cover the default values, `ShownPlayers` cycling, pretty names and visibility, the static enabled/disabled colours, white fallback for disabled tint toggles, rising/active tint priority, interpolation direction, clamping and Java-style rounding, the state rules (five-tick active threshold, rising, cooldown progress, usable-shield rule), and the remote tracker (ready colour with no snapshot, snapshot expiry after four ticks, 100-tick cooldown after entity status 30, interpolation and tint toggles for other players).

`cargo horizon-mod check` passes against the pinned build `c666da0ce8ba97d5542e9d321d40f9df10455e29` (Nightly `c666da0`, December 20, 2026). The pins live in `horizon-mod.toml` (`[native] horizon` and `[native] mixins`).

`horizon-launcher native-build` against the same build reports:

```text
Function replacement: 3 functions patched by 6 mixins, without rebuilding the game
native-c666da0-<hash> built and selected for its instance.
```

The exact identifier produced for this revision and the package SHA-256 are in [docs/NATIVE_BUILD.md](docs/NATIVE_BUILD.md).

### Project layout

```text
src/logic.rs        pure rules: colours, ShownPlayers, defaults, state derivation, tests
src/lib.rs          settings, keybind, local and remote state, hook entry points
src/mixins/         HEAD and RETURN helper functions injected by [[native.mixin]]
horizon-mod.toml    manifest, Nightly pins, six native mixin rows
assets/shieldstatus/lang/  English and French translations
icon.png            original icon
LICENSE             original MIT licence, kept verbatim
NOTICE.md           attribution
```

Other files:

```text
Cargo.toml, Cargo.lock   Rust crate and pinned SDK path
dist/shieldstatus.hmod   built mod package
```

`.horizon/` (fetched SDK) and `target/` (build output) are generated and not committed.

## Contributors

- **[Xileon-exe](https://github.com/Xileon-exe)**: native Horizon port; implementation, native mixins, tests and documentation.
- **[Walksy](https://github.com/Walksy)**: the original Shield Statuses mod.
- **Maya**: the original icon.

## Credits

- **Original mod:** Shield Statuses 4.2.2 by [Walksy](https://github.com/Walksy), [Walksy/ShieldStatus](https://github.com/Walksy/ShieldStatus), released under the **MIT Licence**.
- **Original icon:** Maya.
- **Horizon port:** [Xileon-exe](https://github.com/Xileon-exe), [Xileon-exe/Shield-Statuses_horizon](https://github.com/Xileon-exe/Shield-Statuses_horizon).

See [`NOTICE.md`](NOTICE.md) for the attribution notes.

## Licence

**MIT Licence.** See [`LICENSE`](LICENSE), kept verbatim from the original repository (Copyright (c) 2025 Walksy).

Not affiliated with or endorsed by Mojang Studios, Microsoft, Walksy, or the Horizon team. Minecraft assets are not included; you bring your own copy of the game.

---

<a id="français"></a>

# Shield Statuses pour Horizon

**Représente l'état des boucliers avec des couleurs et des textures.** — description d'origine conservée en anglais : *"Represents shield states using colors & textures"*.

## Ce que c'est

Shield Statuses pour Horizon est un **mod natif en Rust** pour Horizon, le client Minecraft: Java Edition 26.3 écrit en Rust. C'est un portage de [Shield Statuses](https://github.com/Walksy/ShieldStatus) 4.2.2 de Walksy, un mod Fabric côté client.

Le mod applique une couleur sur le bouclier d'un joueur pour montrer son état : **activé** (il peut bloquer), **désactivé** (une hache a cassé sa garde, il se recharge), **levée** (il est en train de se lever) et **blocage** (il bloque). Il fonctionne uniquement côté client et n'écrit rien dans votre monde.

**Version courte :** téléchargez [`shieldstatus.hmod`](dist/shieldstatus.hmod), installez-le dans le lanceur Horizon sur le build Nightly `c666da0`, laissez le lanceur compiler le mod natif (le lanceur affiche son identifiant `native-c666da0-…` ; l'identifiant exact pour cette révision est dans [docs/NATIVE_BUILD.md](docs/NATIVE_BUILD.md)), activez **Shield Statuses** dans la page **Mods** du lanceur, puis appuyez sur **Play**. [Étapes complètes](#installation).

## Ce qu'il fait

- **Bouclier en première personne, main principale et main secondaire.** La plaque de base du bouclier est teintée en vert quand il est activé, en rouge quand il est désactivé, avec en option du jaune pour la levée et une teinte de blocage. C'est le point clé du portage natif : le portage WebAssembly précédent ne pouvait pas teinter le bouclier tenu en première personne.
- **Troisième personne, joueur local et autres joueurs.** Les boucliers tenus en main dans le monde passent par le même moteur de rendu d'objets et reçoivent les mêmes règles de couleur. L'état du joueur local est calculé à chaque tick client à partir des objets tenus, de la durée d'utilisation et du temps de recharge de l'objet.
- **Autres joueurs.** Leurs objets tenus et leur état d'utilisation sont lus dans l'instantané de pose des bras humanoïdes que le jeu demande une fois par tick. Leur temps de recharge vient de l'événement d'entité de désactivation du bouclier (statut 30), qui lance un temps de recharge de 100 ticks, comme dans le suivi de bouclier de WalksyLib. Les autres joueurs reçoivent donc aussi les couleurs activé, levée, blocage et désactivé.
- **Icônes de bouclier dans l'interface.** Les boucliers dessinés dans l'inventaire et le HUD prennent la couleur actuelle du joueur local, comme dans l'original.
- **Couleur sur la plaque de base uniquement.** Le sprite de base du bouclier (`entity/shield/shield_base` ou `entity/shield/shield_base_nopattern`) est teinté. Les motifs de bannière, la couche de couleur de base et le reflet d'enchantement gardent leurs propres couleurs.
- **Interpolation en option.** Avec **Interpoler les couleurs**, la couleur passe progressivement de la couleur désactivée vers la couleur activée à mesure que le temps de recharge se termine, pour estimer quand le bouclier sera de nouveau prêt. Sans l'option, les deux couleurs statiques sont utilisées.
- **Réglages et raccourci.** Onze réglages, avec les libellés, catégories, valeurs par défaut et infobulles d'origine, en anglais et en français. **Changer les joueurs affichés** n'a pas de raccourci par défaut et fait défiler Tous, Soi uniquement et Autres joueurs uniquement ; la nouvelle valeur s'affiche dans la barre d'action (`Shown Players: …`), comme l'annonce d'origine.

## Pourquoi ce port

- **L'API WebAssembly ne pouvait pas faire l'essentiel.** Le mod Fabric d'origine intercepte le moteur de rendu spécial des boucliers avec un mixin Java. Un mod Horizon WebAssembly sandboxé ne peut pas atteindre la soumission des objets en première personne : le bouclier tenu en main restait donc sans teinte. Les mods natifs peuvent modifier le moteur de rendu d'objets avec `[[native.mixin]]`.
- **Mixins natifs sur le build épinglé.** La soumission du bouclier se trouve dans `horizon-client-lib`, qui n'a aucune fonction remplaçable ; les mixins enveloppent donc les fonctions du crate du jeu qui soumettent les objets résolus : `Game::submit_item_lit_hdr`, `Game::submit_item_unlit` et `Game::draw_item_model`. Six mixins modifient trois fonctions sans reconstruire le jeu.
- **Mêmes règles, mêmes valeurs par défaut.** Les couleurs, l'ordre et les noms de `ShownPlayers`, le seuil de blocage de cinq ticks, le temps de recharge de 100 ticks, les interrupteurs de teinte, le repli sur blanc et le sens de l'interpolation correspondent tous au code Java d'origine.
- **Logique testée.** Les règles de couleur et d'état ainsi que le suivi des boucliers distants sont du Rust pur, avec 15 tests unitaires qui n'ont besoin ni du jeu ni d'un hôte.
- **Petit et épinglé.** Un seul crate, aucune dépendance d'exécution tierce en dehors de l'API du mod, épinglé au build Nightly exact `c666da0ce8ba97d5542e9d321d40f9df10455e29` (Nightly du 20 décembre 2026).

## Installation

Le mod exige le build Horizon Nightly exact **`c666da0`** (`c666da0ce8ba97d5542e9d321d40f9df10455e29`, 20 décembre 2026). Ses mixins natifs sont limités à ce build exact : sur un autre Nightly, le lanceur le laisse de côté jusqu'à ce qu'il soit recompilé pour ce build.

1. Téléchargez **[dist/shieldstatus.hmod](dist/shieldstatus.hmod)** depuis ce dépôt, ou installez directement depuis GitHub avec **Add from GitHub** dans la page **Mods** du lanceur (ou `horizon-launcher mods add-github https://github.com/Xileon-exe/Shield-Statuses_horizon --trust-native-code`). Il n'y a pas encore de release ni de tag : l'installation GitHub prend la source de la branche par défaut.
2. Autorisez le code natif quand le lanceur le demande (`--trust-native-code` en ligne de commande). Les mods natifs s'exécutent avec vos droits d'utilisateur, hors du bac à sable des mods ; lisez la source avant de lui faire confiance.
3. Compilez le mod natif depuis la page Mods, ou depuis un clone avec :
   ```sh
   horizon-launcher native-build . --instance "<Instance>" --trust-native-code
   ```
   Le lanceur compile le crate pour le build du jeu épinglé et fait du résultat le build utilisé par l'instance. Sur le build `c666da0`, il sélectionne un build nommé `native-c666da0-<hash>` ; l'identifiant exact produit pour cette révision et le SHA-256 du paquet sont dans [docs/NATIVE_BUILD.md](docs/NATIVE_BUILD.md). L'étape de mixin indique `Function replacement: 3 functions patched by 6 mixins, without rebuilding the game`.
4. Activez **Shield Statuses** dans la page Mods s'il ne l'est pas déjà, puis appuyez sur **Play**.

Le `.hmod` est un paquet source : le lanceur le compile pour votre build de jeu installé. Un `.hmod` seul peut aussi être produit depuis un clone avec `cargo horizon-mod build` (il écrit `target/horizon-mod/shieldstatus.hmod`) ; il ne compile pas les mixins à lui seul.

> **Nightly uniquement, build exact.** `cargo horizon-mod check` et le patch des mixins natifs sont vérifiés sur `c666da0ce8ba97d5542e9d321d40f9df10455e29`. Après une mise à jour de Horizon, lancez `cargo horizon-mod update` pour déplacer l'épinglage et recompiler.

## Réglages

Ouvrez **Options → Mods → Shield Statuses** en jeu. Les valeurs par défaut sont celles d'origine.

| Réglage | Défaut | Effet |
| --- | --- | --- |
| Mod activé | Oui | Interrupteur principal. Désactivé, les boucliers sont dessinés sans teinte. |
| Joueurs affichés | `Tous` | Quels boucliers sont colorés : `Tous`, `Soi uniquement` ou `Autres joueurs uniquement`. |
| Interpoler les couleurs | Non | Non : deux couleurs statiques. Oui : fondu de la couleur désactivée vers la couleur activée à mesure que la recharge se termine. |
| Teinte activée | Oui | Colore le bouclier tant qu'il peut bloquer. |
| Couleur activée | `#00FF00` (vert) | Couleur utilisée quand le bouclier est activé. |
| Teinte désactivée | Oui | Colore le bouclier quand une hache l'a désactivé. |
| Couleur désactivée | `#FF0000` (rouge) | Couleur utilisée pendant le temps de recharge du bouclier. |
| Teinte de levée | Non | Colore le bouclier pendant qu'il se lève. |
| Couleur de levée | `#FFFF00` (jaune) | Couleur utilisée pendant la levée. |
| Teinte de blocage | Non | Colore le bouclier pendant qu'il bloque. |
| Couleur de blocage | `#00FF00` (vert) | Couleur utilisée pendant le blocage. |

Un interrupteur de teinte désactivé utilise le blanc pour cet état. La levée est vérifiée en premier, puis le blocage, puis la paire activé/désactivé, exactement comme dans `ShieldStatusConfig.getColor` d'origine.

**Raccourci :** `Changer les joueurs affichés` (catégorie **Shield Statuses**), sans touche par défaut. Il fait défiler `Tous → Soi uniquement → Autres joueurs uniquement → Tous` et affiche `Shown Players: <nom>` dans la barre d'action. L'original utilisait une notification toast pour le même message ; l'API des mods n'a pas de hook de création de toast, le portage utilise donc la barre d'action.

## Limites

Le portage conserve le comportement d'origine là où l'API Horizon le permet. Ces éléments ne sont pas portés ou diffèrent :

- **Texture de bannière personnalisée (non portable).** Les options d'origine **Custom Banner**, **Banner Texture**, **Disabled Banner** et **Disabled Banner Texture** appliquent une image PNG, JPG ou GIF animée sur la zone de bannière du bouclier. Horizon ne permet pas à un mod de charger des images arbitraires à l'exécution sur cette zone de l'atlas : ces options ne sont donc pas enregistrées. Les motifs de bannière et les couleurs de base s'affichent normalement et restent sans teinte ; seule la plaque de base du bouclier est teintée.
- **Texture en niveaux de gris et panneau d'aperçu (non portables).** L'option d'origine **Grayscale Texture** (qui génère et téléverse une texture de bouclier grisée pour que les teintes montrent leur vraie couleur) et son panneau **Preview** en direct ne sont pas portés ; tous deux reposent sur des fonctions de ressources et de rendu Fabric que l'API des mods n'expose pas. Le champ `grayscale_texture` reste dans la logique avec sa valeur par défaut d'origine (`false`).
- **Refus serveur WalksyLib (non portable).** L'original peut être coupé pour les autres joueurs par un serveur via le canal de plugin de WalksyLib (`walksy:…` / WalksyLibControl, fonctionnalité `other-player-shields`). Horizon n'a pas de poignée de main ni de canal de plugin équivalent : un serveur ne peut donc pas masquer les couleurs de bouclier des autres joueurs dans ce portage. `Joueurs affichés` permet toujours à chaque joueur de les masquer localement.
- **Serveur distant et autres joueurs.** Les couleurs activé, levée et blocage d'un autre joueur utilisent l'équipement et l'état d'utilisation que le client reçoit normalement. La couleur désactivé dépend de l'événement d'entité de désactivation du bouclier (statut 30) envoyé par le serveur ; sur un serveur distant ou un mode de jeu qui ne l'envoie pas, les autres joueurs n'affichent que la couleur « activé » (ou leur teinte de levée/blocage si ces options sont activées), hors solo/LAN. Le repli supplémentaire de WalksyLib, qui devine les désactivations distantes à partir des sons de rupture de bouclier et des attaques locales à la hache, n'est pas porté.
- **Build Nightly exact uniquement.** Le tableau `[[native.mixin]]` épingle `horizon = "c666da0ce8ba97d5542e9d321d40f9df10455e29"`. Le mod est refusé sur les autres builds Horizon tant qu'il n'est pas recompilé et réépinglé.
- **Vérifications en jeu et durcissement 0.1.2.** Le build natif a été vérifié dans un client Horizon lancé sous Linux (rendu logiciel) : en solo (bouclier local vert prêt et en blocage, icône de la barre d'objets verte), à deux joueurs sur un serveur sans le mod (bouclier de l'autre joueur vert à l'arrêt et en blocage, vue à la troisième personne), déconnexion et reconnexion, et un joueur sans le mod rejoignant un serveur qui l'a. La recharge de désactivation à la hache chez un autre joueur (rouge pendant environ 5 s) est couverte par les tests unitaires mais n'a pas encore été chronométrée en jeu. En 0.1.2, les hooks de rendu (`render_player_pre`, `render_gui_pre`, `render_hand`) lisent uniquement les réglages et l'état distant mis en cache au tick client et n'appellent aucune fonction de l'hôte ; un serveur qui n'a pas le mod ou qui n'envoie pas le statut de désactivation du bouclier (événement d'entité 30), ainsi qu'une image dessinée hors de la phase World, retombent sur la couleur prête ou sans teinte au lieu de planter.

## Développement

### Compiler depuis la source

```sh
cargo horizon-mod build
```

Écrit `target/horizon-mod/shieldstatus.hmod`. Pour compiler les mixins pour votre build de jeu et sélectionner le build natif d'une instance :

```sh
horizon-launcher native-build . --instance "<Instance>" --trust-native-code
```

Après une mise à jour de Horizon, déplacez l'épinglage Horizon avec `cargo horizon-mod update`, mettez `[native] mixins` sur le commit `horizon-mixins` du nouveau build, puis recompilez :

```sh
cargo horizon-mod update
```

### Tests et qualité

```sh
cargo test
cargo horizon-mod check
```

Les **15 tests unitaires** n'ont besoin ni du jeu ni d'un hôte. Ils couvrent les valeurs par défaut, le défilement de `ShownPlayers`, ses noms lisibles et sa visibilité, les couleurs statiques activé/désactivé, le repli sur blanc quand une teinte est désactivée, la priorité des teintes levée/blocage, le sens de l'interpolation, le bornage et l'arrondi façon Java, les règles d'état (seuil de blocage de cinq ticks, levée, progression de la recharge, règle du bouclier utilisable), et le suivi distant (couleur prête sans instantané, expiration d'un instantané après quatre ticks, recharge de 100 ticks après le statut d'entité 30, interpolation et options de teinte pour les autres joueurs).

`cargo horizon-mod check` passe sur le build épinglé `c666da0ce8ba97d5542e9d321d40f9df10455e29` (Nightly `c666da0`, 20 décembre 2026). L'épinglage se trouve dans `horizon-mod.toml` (`[native] horizon` et `[native] mixins`).

`horizon-launcher native-build` sur le même build indique :

```text
Function replacement: 3 functions patched by 6 mixins, without rebuilding the game
native-c666da0-<hash> built and selected for its instance.
```

The exact identifier produced for this revision and the package SHA-256 are in [docs/NATIVE_BUILD.md](docs/NATIVE_BUILD.md).

### Structure du projet

```text
src/logic.rs        règles pures : couleurs, ShownPlayers, défauts, calcul d'état, tests
src/lib.rs          réglages, raccourci, état local et distant, points d'entrée des hooks
src/mixins/         fonctions d'aide HEAD et RETURN injectées par [[native.mixin]]
horizon-mod.toml    manifeste, épinglage Nightly, six lignes de mixins natifs
assets/shieldstatus/lang/  traductions anglaise et française
icon.png            icône d'origine
LICENSE             licence MIT d'origine, conservée telle quelle
NOTICE.md           attribution
```

Autres fichiers :

```text
Cargo.toml, Cargo.lock   crate Rust et chemin du SDK épinglé
dist/shieldstatus.hmod   paquet du mod compilé
```

`.horizon/` (SDK téléchargé) et `target/` (sortie de compilation) sont générés et ne sont pas commités.

## Contributeurs

- **[Xileon-exe](https://github.com/Xileon-exe)** : portage natif Horizon ; implémentation, mixins natifs, tests et documentation.
- **[Walksy](https://github.com/Walksy)** : le mod Shield Statuses d'origine.
- **Maya** : l'icône d'origine.

## Crédits

- **Mod d'origine :** Shield Statuses 4.2.2 par [Walksy](https://github.com/Walksy), [Walksy/ShieldStatus](https://github.com/Walksy/ShieldStatus), publié sous **licence MIT**.
- **Icône d'origine :** Maya.
- **Portage Horizon :** [Xileon-exe](https://github.com/Xileon-exe), [Xileon-exe/Shield-Statuses_horizon](https://github.com/Xileon-exe/Shield-Statuses_horizon).

Voir [`NOTICE.md`](NOTICE.md) pour les notes d'attribution.

## Licence

**Licence MIT.** Voir [`LICENSE`](LICENSE), conservé tel quel depuis le dépôt d'origine (Copyright (c) 2025 Walksy).

Non affilié à Mojang Studios, Microsoft, Walksy ou à l'équipe Horizon, et non approuvé par eux. Les ressources Minecraft ne sont pas incluses ; vous utilisez votre propre copie du jeu.
