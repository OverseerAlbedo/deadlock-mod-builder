# Deadlock Mod Builder 0.17.0

The pages have a new design: the 3D view on the left, a page's parts as boxes that show their current value, and the main button in a bar at the foot. The gun can be dragged into place in the 3D view, a character can be made smaller or larger, and the app now says beforehand what would stop a build: a file that is gone, a model that has to be prepared again, or an extra that the game changed.

## New

- **Drag the gun in its 3D view**, on **Prepare model → Gun** and **Appearance & weapons → Gun**: three colored arrows move it forward, up and right. The buttons stay for fine steps.
- **Prepare model → Fit & review → Proportions: Character size**: a number box and a slider make the whole character smaller or larger, from 80% to 125%.
- **Explanations: Full or Short**: a box at the head of the pages chooses how much explaining text the pages show. **Short** folds explanations behind a **?**; errors, warnings and values always show.
- **Settings → General: App volume**: how loud the app itself plays sounds, with a button that plays one of the game's voice lines to judge it by. Your mod does not change.
- **The app says when the prepared model would stop a build**, on **Character & model** and in the project checklist of **Build & install**, with a button to the page that fixes it.
- **Keep my replacement** after a game update: **Reload assets** marks each icon, sound, effect file, item icon, name picture and hero color whose game file the update changed, and one click keeps yours. Until now you had to remove the replacement and choose your file again.
- **File not found**: a file of yours that was moved, renamed or deleted is marked on the pages that use it, and the mark goes when the file is back.
- **After the PC may have run out of memory**, the next start says so.

## Changed

- **The pages are laid out anew.** Settings, choices and what a build receives are the same as before.
  - **Prepare model**: six boxes in two groups, **You set** and **Found automatically**, beside the joint view, and small drawings for the fit choices.
  - **Mesh mapping**: the hero's parts stand in lanes (**Needs a choice**, **Your meshes**, **Kept from** the hero, **Switched off**), each part a card with **Yours**, **Keep** and **Off**.
  - **Physics & preview**: the three physics modes are cards. **Default** stands on **Automatic secondary motion** when your model keeps moving parts.
  - **Build & install**: the project checklist comes first; **Installed mods** and the compiler tools are boxes of their own.
  - **Extras**: the seven categories are boxes in two groups, those in the hero's mod and those for every hero on this PC.
  - **Motion**, **Select screen**, **Appearance & weapons** and **Settings** follow the same plan.
- **Extras → Objects**: the 3D view draws your object with its own pictures and colors.
- **Mesh mapping**: the suggested mapping is one short sentence that says what it adds and where.
- **Error messages name the file, the reason and the place.** When Blender cannot use a model, a garment, a prop or a gun, the message says why, and the button in its help opens the page and the row it is about.
- **Analyze finds an extra that would stop the build** before the model is compiled, also with a replacement model.
- **The side menu's ticks** say what a build would accept, and the one on **Build & install** follows the last build.

## Fixed

- **Prepare model → Moving parts**: thumbs, fingers and toes are no longer offered as moving parts and no longer swing like cloth. **Use the detected groups** no longer loses the moving parts found since a project was saved.
- **A choice changed after the model was prepared** is no longer forgotten: the app says what changed, and a build waits until you prepare the model again. It also says when your model file or its images changed on disk.
- **The Model orientation** you typed stays with the project, and a lying model with a typed turn is stood upright too.
- **A mirrored part with shape keys** is no longer turned inside out.
- **Another hero for a project** keeps the choices about your model.
- **Undo** works after a change that makes **Prepare model** check the model.
- **Automatic secondary motion**: a long hair strand that ends in two equal short tips moves as hair.
- **Automatic secondary motion on Baba**: hair, hanging pieces, long skirts, the back and shoulder pieces follow the same rules as on the other heroes.
- **Analyze** no longer stops at a moving part's bone without length, at an ear part you unticked, at stiff shoulder pieces beside a held breast pair, or at an attached prop that no part of the hero shows yet.
- **Select screen → Menu animations**: **Towards the camera** works for Infernus and Yamato, and stands the pose upright for a hero whom that screen places leaning. The choices of an animation can be used at once, and the card never shows the lines of the choice before.
- **While the game is being updated**: a build, an install, **Installed mods → Update** and the item and map texture files stop and say so where some of the game's files cannot be read, and leave what is installed as it is. Lists that were read at such a moment are read again without a restart.
- **Item changes, map texture changes and hero tags** that could not be applied are shown as a warning, no longer under a green line.
- **Extras → Objects**: a changed file or picture of your object is noticed, and a large object with small pieces can be prepared and is drawn whole.
- **Extras → Colors**: an open color choice stays with its own range, and the tab opens faster.
- **Extras → Sounds**: only the newest click plays.
- **Extras → Effects**: the game can update while the moving preview is open.
- **Extras → Map textures**: the picture book in the hideout can be replaced again.
- **Save as…** and **Make a copy for another hero**: the copy keeps its material choices and Physics & preview settings and makes its own gun, and a project's files are kept while another project uses them.
- **An error on one page** no longer empties the whole window.
- **A wrong Blender path** and **a game archive that cannot be read** are named, with a button to the field in **Settings**.
- **A Blender file in a deeply nested folder** can be used, and a path that is too long is named.
- **More of the Chinese interface is in Chinese**: Joint matches, the gun fit notes, the notes on Extras, and what New-user setup still needs.

## After updating the app

- **Click Prepare model again** for a model prepared with an earlier version, to get the moving parts found since the project was saved, thumbs and fingers that no longer move as cloth, and mirrored parts with shape keys on their right side.
- **A choice you changed after the last preparation and saved without preparing** now asks for **Prepare model** before the next build. Until now the build used the model as it was.
- **Build the mod again** to get the new movement of a long hair strand that ends in two equal short tips, and of moving parts on a model made for Baba.
- **An animation turned Towards the camera** for Infernus or Yamato, or for a hero whom the hero selection screen places leaning, keeps its old pose in a mod built before, until you build it again. The app does not ask for that build.
- **An object or a clip prepared by an earlier version** is used as it is, also when a picture or a .bin beside its file changed, until you choose its file again. After **Prepare model again**, a clip made from your animation may have to be made again.
- **Going back to 0.16.0:** before you save a project with this version, keep a copy of its project file. In a project saved by this version, 0.16.0 does not find a name picture chosen as an SVG file on the project's drive; choose the picture again.
