# Deadlock Mod Builder 0.16.0

Menu animations can now keep playing while the hero is hovered on the selection screen, and the hero's own cloth keeps moving under a replaced menu animation. **Automatic secondary motion** moves coats, sleeves, capes and skirts more like the game's own heroes' cloth and finds more moving parts, materials keep the both-sided drawing and the transparency their file gives them, **Extras → Colors** works by pointing and clicking, the animation card is laid out again, and a project name may be written in any language.

## New

- **Select screen → Menu animations → Loop while hovered**: the animation the game plays while the hero is hovered can repeat at its own speed. The mod then also carries a copy of the hero's menu file with that one clip set to repeat; build it again after a game update that changes that file.
- **Select screen → Menu animations: Play once and Loop on a single-frame hover pose**: where the game stores the pose a hero holds while hovered as a single frame, a game animation taken for it can play once or loop at its own length, not only hold one moment.
- **The hero's cloth keeps moving under a replaced menu animation**: in a project that keeps the hero's own model, a menu animation that moves the body no longer leaves straps, hair or coat tails behind. The mod carries a copy of the hero's own model with that one setting changed (a few megabytes); the animation's card explains it and has a switch to turn it off.
- **Game view** in the clip player of the hero selection screen's animations: your character seen from that screen's own camera, in a 16:9 picture with the game's fade and the hero grid marked.
- **Installed mods** says when a game update made what such a mod carries (the menu file or the hero's own model) old, so it should be built again.
- **Settings → General → Breast motion for new models**, off by default, and a line beside the Breast motion switches that says **Chest pair found** or **No chest pair found**.
- **Prepare model → Fit & review → Legs → Smoother hips**, marked recommended and ticked for a new model: three fixes that keep the shape of the top of the thigh by the hip when the thigh is raised. The **Legs** chip shows whether it is on. The hip helper fix also finds helper joints hung one joint below the pelvis, as many MMD models have them. **Prepared output** says which were applied and how many hip helper joints were found.
- **Prepare model → Fit & review** suggests putting the legs on the hero's joints when the last conversion left the knees far from the hero's.
- **Step timings → Run**: the latest run and the last 10 runs of the open project.
- **Notes** on fully metal materials without a Metalness image (Appearance & weapons → Materials) and on shown meshes the game draws as a plain shell (Mesh mapping).

## Changed

- **Automatic secondary motion: coats, sleeves, capes and skirts move more like the game's own heroes' cloth.** Long hanging pieces swing from a pull that fades toward the hem, neighbouring columns of cloth stay together, plain cloth no longer flies out on the first frame of a jump, a long skirt's hem no longer rises and folds in a fall, new capsules keep a coat off the back and the hips, and a short solid piece on a shoulder follows the arm. Build the mod again to get it.
- **Prepare model finds more moving parts** on bones the model's file gives no physics: an unnamed piece hanging clear of an arm or a leg, a piece with short side pieces, several chains from one joint, parts named coat or sleeve, and a drape carried by single joints side by side. **Prepare model again** to get them.
- **A project keeps up to 1,024 moving-part groups** instead of 128.
- **Materials drawn from both sides, and transparency from the color picture.** A material the model's file draws from both sides is drawn from both sides in the game and in the 3D views. On MMD, glTF and Blender files, transparency taken from the color picture's alpha is kept: hard edges are cut out, soft ones are drawn see-through. A material from an FBX file stays solid unless you make it see-through yourself on **Appearance & weapons → Materials**. The materials of a gun chosen from another file follow these rules too.
- **Breast motion off keeps every breast bone still**, also a pair that comes with the rig's own physics and a part typed Breast; a pair inside another moving part moves with that part.
- **Extras → Colors**: point at a color on the character (or on the texture), click it and choose the new color in a color square. **Recolor parts**, **Whole material** and **Tint** are tabs.
- **Extras → Effects and Select screen → Hero tags** choose their colors in the same color square; **Exact values** keeps the sliders.
- **The animation card** on Motion and Select screen: the three ways to replace a clip are tabs, one drop-down chooses whose animation to take, and **How it plays** is one list with a drawing for each way, also for **Make it from my animation**. The player's preview-only button reads **Repeat preview**, and the switch that blends the end of your animation into its start reads **Blend the end into the start**.
- **A game animation that moves another way than its name says** keeps its name and adds how it moves.
- **Save as…** to another file saves a copy of its own, which is prepared again.
- **Physics & preview**: the two motion presets are called **Reference hair and cloth** and **Tuned Haze conversion**. **Preserve original physics** says how many of your model's kept moving parts stay still in that mode and offers **Use Automatic secondary motion**.
- **Build & install**: the item about meshes without skin weights has its own tick, **I have reviewed the meshes without skin weights**.
- **Deadman Danny's jetpack effects**: the burst on an air dash and a wall jump joins the group, and the effects start shown when Mesh mapping keeps his jetpack.
- **Settings → Storage** names each project to remove with its saved file and when it was saved.
- **More of the Chinese interface is in Chinese**: Extras → Effects, the Prepare model check list, every kind of run in Step timings, the gun fit notes, Build & install's analysis notes, the first line of more errors, and the Chinese handbook's glossary in pinyin order.
- Wording: **Prepare model again**, **I have reviewed the detail levels**, the full page names in the texture notes, and no main menu or matchmaking screen named where the game has none.

## Fixed

- **A project name in Chinese or any other language** can be saved (1 to 41 characters, letters and numbers of any language).
- **A model or an ability object from an FBX file** no longer comes out fully metal in the game: the file's plain reflection value is left out and the material's preset decides (also for a gun chosen from another FBX file). **Prepare model again** to get it; a Metalness you chose stays.
- **A long skirt joint bent too sharply** no longer stops the build: it keeps its own turn, and the build's log names it as Physics & preview names it.
- **A gun chosen inside the model** no longer stops the preparation with "Every polygon must have a named material slot" (issue #14).
- **Prepare model → Shorten the shins** gives the real reason when it leaves the feet as they were (no knee or ankle joint with skin of its own found).
- **A face layer with a TGA picture** no longer stops the build, and a face layer's build errors have their own help.
- **A picture the 3D preview could not load** is named in plain words and stays in Notifications until dismissed, as do the short problem notices.
- **The still 3D views** no longer tint a model by its vertex colour layer, and **Physics & preview** leaves out meshes no render node uses.
- **Extras → Effects**: the moving preview no longer holds the game's main package file open.
- **Extras → Build options** can be reached in a narrow window; the sidebar and Mesh mapping's view bar fit at 1280 pixels.
- **Installed mods and Build & install**: another maker's mod in front of the hero tags file is named, Choose free slot keeps a number free for it, the list follows a rebuild of the tags file, and the last build reads installed after Validate and install. A refused install on a taken slot no longer leaves a wrong hero tags warning, installing a VPK built earlier replaces the project's own installed build as **Build mod** does, and the **Output** line no longer says "will be replaced" while Install is unticked.
- **Prepare model**: Use my model's breast bones keeps the check list; a mapping preset saved in 0.14.6 with Move the whole character up or down and the legs on the hero's joints loads again, and Re-export corrections works for a model prepared that way; the gun items of the check list name the Gun tab's choices as they read now; Setup progress names a chosen model that is not prepared yet.
- A hero whose own animations cannot be carried (Kelvin) has them greyed with the reason.
- Under **How it plays**, a screen reader reads the chosen way's sentence.
- **Dates and times** on Step timings, Settings → Storage and Build & install, and in the log, are written in the app's language, not in Windows'.
- **Two stops have help**: a picture chosen for a material that cannot be read as a picture (Build mod), and a motion preset made for the Haze conversion chosen for another hero (Analyze project).

## After updating the app

- **A project on Automatic secondary motion that was built with an earlier version** is built again before it is installed: its moving parts are set up by the new cloth rules, so Install asks for a new build. The new cloth rules are not applied to projects on the two motion presets, **Reference hair and cloth** and **Tuned Haze conversion**: their groups, parts and movement are made by the rules as they were.
- **Breast motion off holds the chest still.** It is what a project that never chose it has: a chest pair stays still, also one that came with the model's own physics or was typed Breast by hand. Switch **Breast motion** on for the project to move it, then Analyze and Build again (click **Prepare model again** first if the model was prepared again while it was off). A project whose only moving parts are the chest pair is asked to switch Breast motion on or to choose **Preserve original physics**.
- **Smoother hips stays unticked in a project made with an earlier version.** If the top of a thigh loses its shape at the hip when the thigh is raised, tick it on **Prepare model → Fit & review → Legs** and click **Prepare model again**.
- **Transparency from the color picture** is taken on MMD, glTF and Blender files, not on FBX files: a material from an FBX file stays solid unless you make it see-through yourself on **Appearance & weapons → Materials** (the **transparent** surface preset or **Opacity on top**).
- **Prepare model again** for a model prepared with an earlier version, to get materials from an FBX file that are no longer fully metal, both-sided drawing and transparency from the color picture, and the moving parts the wider check now finds (the same for an ability object made from an FBX file).
- **A mod with a replaced menu animation of a hero whose cloth the game holds still**, built with an earlier version, is built again before it is installed (or the cloth switch on its card turned off).
- **A Deadman Danny mod with a replacement model, or one that keeps his jetpack**, is built again before it is installed.
- Going back to 0.15.1: keep a copy of the project with **Save as…** first. A project whose name uses letters outside plain English is not opened by 0.15.1 or earlier.
