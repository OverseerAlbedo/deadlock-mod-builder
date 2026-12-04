# Deadlock Mod Builder 0.15.0

A large release: a new **Map textures** tab for the pictures of the map itself, **Face in the game (Beta)** for a mouth and eyes that move with the hero's, much more on the **Select screen** page (name pictures from a PNG, tag colours, menu animations that play once, hold or loop), a **Shape keys** tab with a static expression, twenty new themes, the size of each mod, and hero tags, item changes and map textures kept in the app's own files so that several mods can show them together. The interface, its error help and the new Handbook on the website are in Simplified Chinese as well. Some mods must be built again: see "After updating the app". See `CHANGELOG.md` for every change.

## New

- **Extras → Map textures**: replace the hideout's pictures and the posters, ads and banners of the match map, each labelled by where it hangs, with **Fit**, **Fill** or **Stretch**. A change shows in every match and in the hideout, on any hero, for whoever plays on this PC. The app applies them in one map textures file of its own (**Apply map texture changes**, and every install); **Installed mods** lists every picture with **Use the game's own**, **Reset all to default…** and **Make a map texture pack…** to give them away.
- **Prepare model → Fit & review → Face in the game (Beta)**: your model's own jaw and eye bones can move with the hero's wherever the hero's animations move them; on Abrams the mouth can also be made from your model's open-mouth shape key, and on heroes with eyelid bones of their own a blink can be added to the animations the app makes from your own. Beta: new in this version, it may not look right on every model; every row is off until you switch it on.
- **Select screen**:
  - **Name picture**: a PNG can be chosen as well as an SVG (the app traces its lettering), and four ways to place it (**Fit**, **Fill**, **Stretch**, **As drawn**), with a size and a place, drawn in the hero's own name area.
  - **Hero tags → Colors**: the tag background, the tag words and the ability icons take colours of your own; **Reset to default…** puts a project's tag words and colours back to the game's.
  - **Menu animations**: a clip can play once, hold one moment or loop where the game shows it; a game animation held on the hero selection screen can turn **Towards the camera**; your own animation on the hero selection pose stands at the hero's height, with **Height of your pose**.
  - Menu and match animations whose game clip resizes a prop (Graves's jar, Doorman's door, Billy's bottle and more) can now be replaced: 104 of the game's 106 menu animations are offered, and 776 more animations played in a match.
- **Prepare model → Shape keys** is a tab of its own, with a third choice, **Choose an expression (static)**: one slider per shape key, with readable names, groups and search, baked into the prepared model. Your model in the 3D view follows the sliders at once.
- **Prepare model → Fit & review → Feet → Shorten the shins**: only the shins get shorter, so taller shoes stand on the floor while the hips and knees stay on the hero's joints. It is the default where it is offered. A model prepared by an earlier version gets a card on Prepare model when the app now prepares it better.
- **Settings → Appearance: twenty new themes**, thirteen dark and seven light, with a new theme chooser. Each new theme draws a faint pattern and its gradient behind the pages (Effect, Strength, movement and gradient can be turned down or off). Every 3D view follows the theme, dark or light, and its **Light backdrop** button switches them all.
- **Build & install: the size of a mod** and what takes it, after each build and on every row of **Installed mods**, with a note when its textures are much larger than the hero's own.
- **Physics & preview → Moving parts: a tick per bone**: leave one bone of a moving part out while the rest keeps moving.
- **Extras → Objects → Reload door**: Doorman's little door at a reload is now left out with its glowing outline; it can be **The game's door** or **Your own object** instead.
- **Marks** show where a change reaches beyond the hero: **All your mods**, **Every hero**, **Also used** and **Every match**, each explained when you hold the pointer on it; **Beyond this hero** on Build & install lists them for the next build.
- **A Handbook on the website**, in English and Simplified Chinese: a short, plain page for every page and choice of the app, a glossary and questions and answers.
- Smaller additions: **Material labels** can be hidden on Appearance & weapons; **Mesh mapping** draws the hero's own pieces you keep in the preview; **Settings → Storage** removes several projects at once.

## Changed

- **Your model's own arms is the default for new models** (Prepare model → Fit & review → Model fitting → Preserve source proportions → **Arms**); **Settings → General → Arms for new models** sets it. Where the own arms cannot be made or cannot reach the hero's hands, the arms are fitted to the hero and Fit & review says why. For a hero with much shorter legs, **Check for problems** suggests a Leg joints choice.
- **Hero tags of several mods show together.** A mod no longer carries the game's hero text: the app writes the tag words and colours of all your installed mods into one hero tags file of its own. **Installed mods** lists it first, says when it no longer matches your mods or the game, with **Rebuild the tags file**, and offers **Reset all to default…**. The first change on Select screen → Hero tags shows a notice once.
- **Item pictures and renamed items no longer go into a hero mod.** The app applies the item changes of all your projects in one items file of its own (**Apply item changes** on Extras → Items, and every install); **Installed mods** lists every change, with **Back to the game's own**, **Reset all to default…** and **Make an item pack…**.
- **Settings shows one section at a time**: General (with the language), Appearance, Folders and tools, Storage, Advanced, and Shortcuts and about.
- **Select screen** runs in the order of its numbers, 1 to 5, and the ability pictures moved here from Extras → Icons. The **name picture** keeps its own shape, and empty margins round simple artwork are cropped away, so the name is drawn as large as the area allows.
- **"Another hero's animation" is now "A game animation"** (Motion and Select screen), and **Take it from** can choose the hero's own animations, for example a melee hit as the select pose.
- **Mesh mapping**: a piece the hero holds in a hand (such as Nurse Harrow's bag) is kept by default.
- **Joint matches**: on a hero hand with one finger chain (Vindicta), every finger of your model bends with it.
- **Error messages** begin with the step that stopped ("Build failed: …"), name the pages and buttons the app has today, and say what is wrong and what to do: a project or model file that cannot be opened, too many moving bones for automatic motion, Extras, Installed mods, Build & install and Prepare model.
- **The Chinese interface covers this version's new pages and texts**, error help and its steps, the tool checks, ability names and hero tags as the game writes them in Chinese, and search by the game's own Chinese search words in the hero picker and the item search.
- Smaller changes: the moving part labels can be hidden on Physics & preview; the detail-level item on Build & install has its own tick.

## Fixed

- **A name picture is no longer cut off or drawn too low** when its SVG page does not start at 0 0 (a known issue of 0.14.6). Build and install the mod again.
- **The open app no longer keeps Steam from updating the game** (a known issue of 0.14.6): the app holds the game's archive only while it reads it.
- **Installing a mod you built earlier** works again for a project whose moving parts the app made: after **Build mod** (build only), **Validate and install this VPK** stopped with "Invalid JSON: i128 is not supported" and installed nothing.
- **A mod whose materials share large pictures** no longer fails at 2 GiB: a picture goes into the mod once. A mod still too large says so early and names what takes the space.
- **Arms that stayed out at the sides** on rigs that carry the arm skin on a second set of arm bones now follow the hero's arms.
- **A fitted gun no longer comes out upside down** on heroes who hold their gun at the back of its barrel (Lady Geist) or by a handle on top (McGinnis).
- **Prepare model finds Baba's body joints by itself.**
- **A build with kept moving parts beside the hero's own cloth** no longer stops on heroes whose cloth bones the compiler renames (Lady Geist).
- **Automatic motion:** a long tail, ponytail or braid swings from just below its root; short pieces all round one arm or leg no longer swing through each other; a cloak that hangs from the chest swings at its back; a cape or skirt flared from the waist no longer sinks into the waist.
- The 3D preview of a model with many shape keys loads; choosing another hero no longer keeps a model prepared for the old one; **Open…** no longer opens a JSON file that is not a project; an exported log hides your Windows user name everywhere; and many smaller faults (see `CHANGELOG.md`).

## After updating the app

- **The first build of each existing project takes longer once:** every material is compiled again, because materials now share their pictures.
- **Build these mods again before installing them:** a mod with a clip made from your own animation (the app refuses to install the older build), and a mod built by 0.14.6 that carries hero tags. Build a name picture mod again to get its corrected place and size, and a Doorman mod to leave out the reload door (or choose **The game's door** on Extras → Objects).
- **Hero tags, item changes and map textures are kept in the app's own files** in the addons folder, shared by all your mods from this app and applied on this PC; a mod file you give to someone else does not carry them (use **Make an item pack…** or **Make a map texture pack…**). A mod built by 0.14.6 keeps its own tag words and item changes until it is built again; the first start that finds such mods says once, in Notifications ("Hero tags: one file now"), what happens to their tag words.
- **Prepare model:** a model prepared by an earlier version keeps building as it is; where the app now prepares it better (the feet, cloak panels hung from the chest), a card on Prepare model says so, with **Prepare again**, **Continue to Appearance & weapons** or **Keep it as it is**, and the Prepare model step in the sidebar has a dot until then. A project that combines legs on the hero's joints with **Move the whole character up or down** keeps building, but needs another **Feet on the floor** choice before it is prepared again. New models keep their own arms by default (**Settings → General → Arms for new models**); projects prepared before keep their fit.
- **A gun you turned over by hand** on the Gun tab (Turn 90° twice) to make up for the upside-down fit (see Fixed) needs **Reset** there.
- **A model whose arm skin sits on a second set of arm bones** is stopped when you prepare it again: **Check for problems** says why, and **Refresh the matches** fixes it in one click.
- Some new rules apply at the next Analyze and Build without preparing the model again (a piece held in a hand is kept, long hair, short pieces round a limb, a cloak hung from the chest): an older project's mod changes when you build and install it again.
- Going back to 0.14.6: it does not keep this version's new choices when it saves a project. Keep a copy with **Save as…** first.
- Coming from 0.13.0 or earlier? The large changes are in 0.14.0: see its [release notes](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases/tag/v0.14.0).

## License

Deadlock Mod Builder is licensed under the GNU Affero General Public License v3.0 or later (see `LICENSE` and `NOTICE`). Versions up to and including 0.13.0 stay under the MIT License.
