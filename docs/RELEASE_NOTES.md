# Deadlock Mod Builder 0.14.6

Despite the small version number, this is a larger release: two new pages (**Mesh mapping** as its own step and **Select screen**), the steps renumbered from five to six, a third way to fit your model (your model's own arms), better feet, fingers, cloaks and skirts, and builds that work with Source 2 Viewer CLI 21.2. Some mods must be built again before they can be installed: see "After updating the app". See `CHANGELOG.md` for every change.

## New

- **Mesh mapping is its own step**, step 4 of 6 between Appearance & weapons and Physics & preview (Ctrl+1 … Ctrl+6 open the steps). A live preview shows how your model turns out with the mapping as it stands and follows every change at once, without an Analyze. The **In game** list says which of your meshes are not shown in game, which parts need a choice, and which of the hero's own parts are kept or switched off. **Analyze and continue** analyzes and goes on to Physics & preview. The detail levels moved here too.
- **Select screen**, a new page beside Motion and Extras, gathers what a mod changes on the game's hero select screen under a small numbered drawing of that screen: the hero's menu animations (moved here from Motion), the roster picture of the hero grid (moved here from Extras → Icons), the hero's three tags (your own words, up to 24 characters each, for every language of the game) and the **name picture**: your own SVG lettering of the hero's name, drawn as vector shapes.
- **Preserve source proportions, own arms** (Prepare model → Fit & review → Proportions → Model fitting): your model keeps its own shoulder width, arm lengths and hands, the hands follow the hero's hands (guns sit in your model's palms), and the arms bend to reach them from your model's own shoulders. Moving parts on the arms follow them, and the previews show the arms as they will move. Not yet for heroes with unusual proportions, models without a skeleton or a tested cloth setup.
- **A hero's weapon that is part of its body mesh is kept** (Venator's crossbow, its bolt and his second gun; Doorman's gun; Mina's gun; Paige's books; Violet's brush; the piece in Baba's off hand; the glass on Deadman Danny's weapon). Mesh mapping lists the hero's own pieces with a **Keep** switch: weapons on, everything else off.
- **Extras → Objects → Doorman's door** can replace the door's frame too.
- **Extras → Effects** notices effects the hero plays all the time that hang from parts your model leaves out (a censer, a cigar, keys on a belt) and hides them with one click.
- **Physics & preview** explains more: Fine-tune says when a part type is held by its travel limit rather than by its pull, Moving parts marks parts that are **Not simulated**, and a large **Analyze now** button appears while the mapping changed since the last Analyze.
- **Extras → Icons** says what each of the hero's pictures is and where the game shows it.

## Changed

- **Fingers wrap the gun.** With Preserve source proportions, finger joints are placed on the hero's finger joints, so the hero's grip bends your model's fingers at the right knuckles. A tick on Fit & review → Arms & hands turns it off.
- **Feet point like the hero's.** With Preserve source proportions, each foot is turned two thirds of the way toward the hero's foot direction. A tick on Fit & review → Feet turns it off.
- **Capes and skirts.** A cape or skirt modelled flared out from the waist now hangs; long panels that hang from the shoulders (such as a cloak's front panels) are carried by the chest; small hem pieces below a long skirt no longer spin round; mirrored left and right pieces get the same part type.
- **Models from MMD and similar rigs:** extra leg bones that copy the leg joints move with them (no more knees bending inward), a gun that is part of the model's one merged mesh is found, and a model's own `Chest_L` / `Chest_R` pair counts as its breast bones.
- A cloak lined with an inward-facing copy is no longer wrapped in the lining's colour.
- **Another hero's animation** also works on one-frame menu poses, and a menu pose taken from another hero stands at the hero's own height.
- The app is listed in Windows as **Deadlock Mod Builder** (it was "Deadlock Mod Builder Rust"). Installing this version removes the older entry, its shortcuts and its program folder; your settings, projects and workspaces are kept.

## Fixed

- **Builds work with Source 2 Viewer CLI 21.2** (GitHub issue 13): a build on Vindicta, Bebop, Mirage, Vyper or Ivy no longer stops with "Unsupported ModelDoc30 source format/GUID". Source 2 Viewer CLI 21.1 keeps working.
- A moving part unticked on Prepare model no longer stops Analyze, and more than 128 moving-part groups is caught on Prepare model with a way to untick a whole family.
- Textures up to 8192 × 8192 get a material thumbnail and show on the textured 3D preview.
- **About this build** opens in Simple mode too, and many small faults on Prepare model, Appearance & weapons, Build & install and the new-user guide are fixed (see `CHANGELOG.md`).

## After updating the app

- **Build these mods again before installing them:** a mod of Venator, Doorman, Mina, Paige, Violet, Baba or Deadman Danny (it now keeps the hero's built-in weapon, and the app refuses to install the older build), and a mod with a menu pose taken from another hero. Build Doorman's door again to get its placement colours.
- **Automatic motion:** the movement preview of every project with Automatic secondary motion asks for **Analyze** again. A project whose long skirt has small hem pieces, or a flared cape, or mirrored pieces, changes after that Analyze and needs a new build.
- **Prepare model again** to get the finger joints, the turned feet, the leg bones that copy the leg joints, and the chest-carried panels on an existing project. Projects keep working without it.
- The steps are renumbered: Mesh mapping is step 4 and Physics & preview step 5. Menu animations are on the new Select screen page, no longer on Motion, and the roster picture is there too, no longer in Extras → Icons. Your saved choices are unchanged.
- Text added in this version is in English also when the interface is in Simplified Chinese: the new pages, and the new text on existing pages.
- Coming from 0.13.0 or earlier? The large changes are in 0.14.0: see its [release notes](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases/tag/v0.14.0).

## Known issues

- A name picture whose SVG page does not start at zero (a `viewBox` that begins with other numbers than `0 0`) sits too low on the hero select screen, with its lower part cut off. Export the SVG with its page starting at 0 0, the lettering inside the page.
- After you opened **Motion** or **Select screen**, the app keeps the game's `pak01_dir.vpk` open for reading until you close it, and Steam cannot update Deadlock meanwhile (Steam reports a locked content file). Close Deadlock Mod Builder, let Steam finish the update, then open the app again. Earlier versions behave the same.

## License

Deadlock Mod Builder is licensed under the GNU Affero General Public License v3.0 or later (see `LICENSE` and `NOTICE`). Versions up to and including 0.13.0 stay under the MIT License.
