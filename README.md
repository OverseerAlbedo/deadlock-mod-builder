# Deadlock Mod Builder

[![Windows tests and portable application](https://github.com/OverseerAlbedo/deadlock-mod-builder/actions/workflows/windows.yml/badge.svg)](https://github.com/OverseerAlbedo/deadlock-mod-builder/actions/workflows/windows.yml)
[![Latest release](https://img.shields.io/github/v/release/OverseerAlbedo/deadlock-mod-builder?include_prereleases&label=release)](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases)
[![Website](https://img.shields.io/badge/website-overseeralbedo.github.io-blue.svg)](https://overseeralbedo.github.io/deadlock-mod-builder/)
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue.svg)](LICENSE)

**English** · [简体中文](README.zh-CN.md)

Deadlock Mod Builder is a Windows desktop app that turns a character model into a Deadlock hero replacement mod. Pick the hero, add your model, review the guns, materials and movement, then build and install a VPK, all in one app. Blender runs in the background to prepare the model; no separate Python installation is needed.

![Character & model step](docs/images/character-and-model.png)
*Character & model: pick the hero to replace and your model file. The pictures on this page use a plain example model.*

## Features

- **Six guided steps** from your model file to an installed mod, with a new-user guide and plain-language explanations. Simple mode shows only what a first mod needs; Expert shows everything. The explaining text on the pages can be set to Full or Short.
- **Works with real-world rigs:** Mixamo, Rigify, DAZ, Character Creator, MMD and ValveBiped naming, unusual bone names, cluttered scenes, game rips and models with shape keys.
- **Guns:** use the gun in your model or in a separate gun file, including dual-wield heroes and gun charms that swing, and drag it into place in a live 3D fit preview in the hero's hands.
- **Size:** your model takes the hero's proportions or keeps its own; with its own, the whole character can be made smaller or larger (80% to 125%).
- **Materials:** textures are found in your model's materials, with a color editor, texture replacement and a review list before building.
- **Faces:** choose an expression from your model's shape keys, one slider per key with the 3D view following at once, and let your model's own jaw and eyes move with the hero's in a match (Face in the game, a Beta).
- **Movement:** hair, tails, ears, skirts, cloth and streamers move on their own, with Fine-tune sliders, saved presets and a Movement preview that simulates the game's cloth while the hero stands, runs, jumps and falls.
- **Setup that checks itself:** every tool path is checked as you type with one-click fixes, Test my setup tries the compilers, and every error says what to do.
- **Extras:** hero icons and sounds (tagged by hero, ability, weapon and voice, with an editor for the part that plays, volume and fades), recolored ability and weapon effects, your own models for ability objects, new icons and names for the shop's items, your own pictures for the hideout and for the match map's posters, ads and banners, and colors: click a color on the hero's own clothes or on your replacement model and give it a new one, also on gray, white and black parts and on one part only, with a 3D preview.
- **Motion:** play the hero's animations on your character and replace a clip, also with one made from your own animation in Blender or with a game animation: another hero's, or one of the hero's own.
- **Select screen:** the hero's menu poses (and how they play), the roster picture, the hero's three tags with their colors and the name picture on the game's hero select screen, and the hero's ability pictures.
- **Projects:** Undo and Redo, file windows that remember your folders, and a copy of your project for another hero.
- **Installed mods:** Build & install says what every VPK in the game's addons folder changes and how large it is, with labels of your own, and repairs hero models compiled before the game's October 2026 camera attachment change, keeping a backup. Hero tags, item changes and map textures are kept in files of the app's own, so several mods show them together, and Reset all to default… brings the game's own back.
- **Themes:** dark and light themes to choose from in Settings → Appearance, and every 3D view follows the theme.
- **Languages:** the interface is available in English and Simplified Chinese (简体中文), with heroes, items and abilities named as the game's own text names them. Choose the language in Settings → General.

## What you need

- Windows 11 x64 (Windows 10 x64 should also work).
- [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). The installer adds it if it is missing.

Install these four tools:

| Tool | Used for |
| --- | --- |
| Deadlock, installed through Steam | Choosing heroes, building and installing |
| [Blender](https://www.blender.org/) 4.2–4.5, 5.0, 5.2 LTS (recommended) or 5.3 | Preparing Blender, FBX, glTF and MMD models |
| [Source 2 Viewer CLI](https://github.com/ValveResourceFormat/ValveResourceFormat/releases) | Extracting and decompiling game assets |
| [Reduced CSDK 13](https://deadlockmodding.pages.dev/modding-tools/csdk-13) | Compiling the materials and the hero model |

Nothing else is needed: no separate model compiler, DepotDownloader, Counter-Strike 2 tools or Reduced CSDK 12. Older setups that use a downloaded model toolset keep working.

MikuMikuDance models (.pmx, .pmd) also need the free [MMD Tools](https://extensions.blender.org/add-ons/mmd-tools/) add-on in that Blender: Edit → Preferences → Get Extensions, search for MMD Tools, Install. Other models do not need it.

The app does not include Valve tools, game files or third-party character models.

## Installation

1. Download `DeadlockModBuilder-v<version>-windows-x64-setup.exe` from the [Releases](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases) page. Each release lists the installer's SHA-256.
2. Run the installer and start **Deadlock Mod Builder**.
3. On first start the new-user guide opens. Point the app at the four tools (**Detect tools** finds most of them), click **Save and check tools**, then **Test my setup**.

## Quick start

1. **Character & model:** choose the hero to replace and your model file (Blender, FBX, glTF/GLB, MMD .pmx/.pmd or a prepared DMX). Optionally choose a separate gun file. Preparation starts automatically.
2. **Prepare model:** usually finishes on its own; if it stops, it names what to decide (a joint match, a shape-key choice) with a button to each spot.

3. **Appearance & weapons:** check the gun fit in the 3D preview, review the materials and textures, and accept them.

   ![Gun fit preview](docs/images/gun-fit.png)
   *Appearance & weapons: the fit preview shows your gun over the hero's own, with arrows to drag it and buttons to turn, tilt and move it.*

4. **Mesh mapping:** choose which of your meshes each part of the hero shows in game. A live preview shows your model as the game will draw it, **Apply suggested mapping** usually settles it in one click, and **Analyze and continue** moves on.

5. **Physics & preview:** switch moving parts on or off, fine-tune their movement, and watch the character stand, run and jump.

   ![Physics & preview step](docs/images/physics-and-preview.png)
   *Physics & preview: look at your prepared character in 3D and choose how its moving parts move.*

6. **Build & install:** analyze, build and install, then check the character in Deadlock. The page lists what to look at in game.

   ![Build & install step](docs/images/build-and-install.png)
   *Build & install: the project checklist before building.*

Projects are saved as `.dmb.json` files. The full walkthrough is in [docs/MODEL_PREPARATION.md](docs/MODEL_PREPARATION.md); the [Handbook](docs/handbook/README.md) has a short, plain page for every page and choice of the app.

## Troubleshooting

- **A path is red in Settings:** use the **Use …** fix it offers, or **Fix all marked paths**, then **Test my setup**.
- **Preparation stops:** the Prepare model step names the object or joint and offers a button to it. Rigs driven by live controls may need a baked export.
- **A validation blocks the build:** fix the reported input; bypassing a check produces a broken or unchanged mod.
- **Wrong model in game:** check the hero's model path, the VPK slot (Analyze reports a slot another mod uses) and conflicting mods.
- **Movement differs in game:** the preview comes close to the game's cloth but is not exact; adjust the Fine-tune sliders, analyze and build again.

More in [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

## Privacy

- The app makes no network requests of its own: no telemetry, no update checks. Download links open in your browser. The optional model toolset download for older setups uses DepotDownloader with your own Steam account; the app never sees your password.
- Logs and **Copy for support** write your Windows user folder as `C:\Users\<you>`.
- Mods you build contain only your model, materials and textures.

## Documentation

| Document | Contents |
| --- | --- |
| [Website](https://overseeralbedo.github.io/deadlock-mod-builder/) | The download, tutorial, handbook, guide, troubleshooting and changelog as web pages |
| [Your first mod](docs/FIRST_MOD.md) | A step-by-step tutorial: from a character model to a mod in the game |
| [Handbook](docs/handbook/README.md) | Short, plain pages for newcomers: every page and choice of the app, which choice to take, a glossary and questions and answers |
| [Model preparation](docs/MODEL_PREPARATION.md) | The six steps, joint matches, textures, moving parts, the movement preview, gun customization, and the Extras (sounds, effects, item icons and names, ability objects, colors) |
| [Motion](docs/MOTION.md) | The hero's animations: playing, replacing, clips made from your own animation and moves taken from a game animation |
| [Projects and installed mods](docs/PROJECTS.md) | Undo and Redo, file windows, a copy for another hero, Settings preferences, the installed-mods list |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Compatibility limits and fixes for common failures |
| [Release notes](docs/RELEASE_NOTES.md) · [Changelog](CHANGELOG.md) | What changed in each release |
| [Development](docs/DEVELOPMENT.md) | Building, testing and the project structure |
| [Third-party notices](docs/THIRD_PARTY.md) | Licenses of bundled components |

## Building from source

The app is built with Tauri 2, Rust, React and TypeScript. You need Node.js 24, Rust 1.99.0 with the MSVC target, Visual Studio Build Tools with a Windows SDK, and PowerShell 7. The build and test commands and the project structure are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Contributing and support

Bug reports and feature requests go through the [issue templates](https://github.com/OverseerAlbedo/deadlock-mod-builder/issues/new/choose). Include the app version (the number at the bottom of the sidebar), the source file format, the hero and model, the steps, and the text from **Copy for support** (on the error's full details: **Show details**, or **Show full details** in Notifications). For code changes, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Security

See [SECURITY.md](SECURITY.md). The app runs Blender and the game's resource tools on files you choose and writes to your Deadlock installation's `addons` folder: only open source files and projects you trust.

## Credits

Powered by [Source 2 Viewer](https://s2v.app) ([ValveResourceFormat](https://github.com/ValveResourceFormat/ValveResourceFormat)): the app uses its command-line tool to extract and decompile game assets, and its library to read compiled models. The Source 2 file formats are Valve's; reading them is that project's work.

## License

The application source is licensed under the [GNU Affero General Public License v3.0 or later](LICENSE); see [NOTICE](NOTICE) for the copyright notice and the scope of the license. Versions up to and including 0.13.0 were published under the MIT License. Bundled third-party components keep their own licenses; see [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md). The license grants no rights to Valve assets or to users' models and textures.

This is an unofficial tool, not affiliated with or endorsed by Valve. Deadlock and its assets belong to their respective owners.
