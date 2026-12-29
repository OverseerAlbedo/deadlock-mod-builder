# Glossary

The words Deadlock Mod Builder uses, in plain words, from A to Z.

## A

**Ability object**: something an ability places or throws, such as a turret or
a wall. See [Objects](objects.md).

**addons folder**: the folder `game\citadel\addons` in your Deadlock folder.
The game loads mods from there.

**All your mods** (mark): kept in one file for all your mods from this app,
which merges them; a mod file you give to someone else does not carry it. See
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero).

**Also used** (mark): the game uses this file for other heroes too, so they
show your change. See
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero).

**Analyze**: the app reads your project and the hero's game files and checks
that they fit together. **Analyze project** on Build & install; **Analyze
now** on Physics & preview; **Analyze →** on Mesh mapping.

**Animation**, **clip**: one movement of the hero, such as running or a menu
pose. See [Motion](motion.md).

**Armature**: Blender's word for a skeleton.

## B

**Base color**: the main color image of a material. Other images add detail: the **normal** map (small bumps), **roughness** (shiny or dull) and **metalness** (metal or not).

**Beta**: a label on a feature that is new in this version and may not look
right on every model. Today only **Face in the game** on Fit & review carries
it. See [Fit & review](fit-and-review.md#face-in-the-game-beta).

**Blender**: a free 3D program. The app runs it in the background to prepare
your model.

**Body role**: one of the 17 joints every humanoid has (pelvis, chest, head,
upper arm, shin and so on). See
[Body roles and Joint matches](body-roles-and-joint-matches.md).

**Bone**: one part of a skeleton. Bones move the mesh around them.

**Build**: turning your project into a mod file (a VPK). **Build mod** on
Build & install.

## C

**Collision**: the shape the game uses to know what an object hits. It is not
drawn in the game.

**Community SDK**: the folder of Reduced CSDK 13, the tools that compile your
model and materials.

**Compile**: turn a model, material or clip into the game's own format.

**Customization**: everything beyond the model: Extras, Select screen and
Motion. **Enable project customization** switches it on for a project.

## D

**Detail levels** (LOD): simpler versions of a model the game draws far from
the camera.

**DMX**: a game-ready model format. A DMX skips Prepare model.

## E

**Events**: marks in a clip that tell the game when to play a sound, a footstep or an effect.

**Every hero** (mark): the game uses one file for every hero, so the change
shows on every hero while your mod is installed. Item icons and item names
carry the mark too; the app applies them in its own items file, not in your
mod. See
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero).

**Every match** (mark): a picture of the map itself. The map is the same in
every match and in the hideout, so the change shows there on any hero, for
whoever plays on this PC. See
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero).

**Explanations**: the box at the top of the pages that chooses how much
explaining text you see, **Full** or **Short**. See
[The app window](the-app-window.md#explanations-full-or-short).

**Expert**: the mode that shows every page, table and tool. See
[The app window](the-app-window.md).

**Extras**: the hero's pictures, sounds, effects, colors, items and objects,
and pictures of the map.
See [Extras](extras.md).

## F

**Fine-tune**: the sliders that set how each kind of moving part moves. See
[Fine-tune](fine-tune.md).

**Fit**: how your model is shaped and placed to match the hero. See
[Fit & review](fit-and-review.md).

**Follow**: a bone that follows a joint moves with that joint and keeps its
place, without moving on its own.

## G

**Game archive**: the file `pak01_dir.vpk` that holds the game's own files.

**Group** (moving part): one part that can swing, such as one hair strand.

## H

**Hue**: which color something is (red, green, blue), apart from how light or strong it is.

**Hero tags**: the three short words under a hero's name on the hero select
screen. See [Hero tags](hero-tags.md).

**Hero tags file** (shared): one small file the app writes into the `addons`
folder with the tag words of all your mods. See
[Installed mods and the hero tags file](installed-mods.md).

## I

**Include in build**: the switch that puts one change into the next build. Off
means **Paused**.

**Install**: copy the built mod into the `addons` folder.

## J

**Joint**: a point where the skeleton bends, such as the knee.

**Joint matches**: where each bone of your model goes on the hero's skeleton.

## L

**Leg joints**: the choice of where the hips, knees and ankles go. See
[Which choice: Leg joints](choose-leg-joints.md).

## M

**Material**: the surface of one part of a model, with its images.

**Menu animations**: what the hero does on the menu screens. See
[Menu animations](menu-animations.md).

**Mesh**: the shape of one part of your model (body, hair, coat).

**Mesh mapping**: which of your meshes each part of the hero shows. See
[Step 4: Mesh mapping](mesh-mapping.md).

**MMD**: MikuMikuDance, a model format (.pmx, .pmd). Needs the MMD Tools add-on
in Blender.

**Mod**: a file that changes the game. Here, a VPK in the `addons` folder.

**Model fitting**: Match hero proportions or Preserve source proportions. See
[Which choice: Model fitting](choose-model-fitting.md).

**Moving parts**: hair, cloth, tails and other parts that swing.

## N

**Name picture**: the picture of the hero's name on the hero select screen. See
[Name picture](name-picture.md).

**Notifications**: the list in the sidebar of what finished or failed.

## O

**Own arms**: your model keeps its own arm lengths and shoulders. The default
for new models. See [Which choice: Own arms](choose-own-arms.md).

## P

**Preset**: saved choices you can apply again, such as Fine-tune slider values or customization choices.

**Part type**: what kind of moving part something is (Hair, Cloth, Tail…). See
[Which choice: Moving parts and cloth](choose-moving-parts.md).

**Paused**: a change that is kept but left out of the next build.

**Physics mode**: how hair and cloth move: Preserve original physics, Automatic
secondary motion or Replacement cloth setup.

**Prepare**: fit and convert your model to the hero's skeleton. See
[Step 2: Prepare model](prepare-model.md).

**Project**: one character on one hero, saved as a `.dmb.json` file.

## R

**Rest pose**: the pose a model has when nothing moves it, usually standing with the arms out.

**Root motion**, **travel**: how far a clip moves the hero across the floor.

**Rebuild**: write the shared hero tags file again.

**Render node**: one part of the hero's model in the game, such as the body or
the gun.

**Rig**, **rigged**: a model with a skeleton.

**Roster picture**: the hero's card in the hero grid.

## S

**Skinning**: how a mesh is fixed to the bones that move it; see skin weights.

**Scene objects**: what your file holds besides the character (cameras,
lights, scenery). The app sets them aside.

**Shape keys**: saved shapes of a mesh, such as a smile.

**Shared**: a game file other heroes use too. Changing it changes them.

**Shorten the shins**: a Feet on the floor way. See
[Which choice: Feet on the floor](choose-feet-on-the-floor.md).

**Simple**: the default mode, with the six steps and the recommended settings.

**Skeleton**: the bones inside a model that move it.

**Skin weights**: how strongly each bone moves each part of the mesh.

**Slot**: see VPK slot.

**Source 2 Viewer CLI**: a tool that reads the game's files.

**Swing range**: how far a moving part may swing. A Fine-tune slider.

## T

**Tint**: a color a material is multiplied by. It darkens or colors the whole material.

**Toolset**: a set of compiler files. Only older setups need one; Reduced CSDK 13 has its own.

**Travel limit**: how far a moving part may go before it stops, so it stays off the body.

**Twist bones**: extra arm bones that spread a turn of the wrist along the forearm.

**Texture**: an image used by a material.

**Theme**: the app's colors. The twenty new themes also draw a faint pattern
and gradient behind the pages. See [Settings](settings.md).

## V

**Variation**: one of several versions of a sound; the game picks one at random.

**Vector picture**, **paths**: a picture made of shapes instead of pixels. Text in it must be turned into paths (shapes).

**VPK**: the game's file format for a package of files. A mod is a VPK.

**VPK slot**: the two-digit number in the mod's name, `pakNN_dir.vpk`, from 02
to 99.

## W

**Wireframe**: a view that draws the edges of the mesh.

**Workspace folder**: where the app builds your projects.
