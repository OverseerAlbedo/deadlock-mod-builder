# Model preparation and gun customization

This guide explains how a character file becomes a Deadlock hero replacement. It
covers what each of the six steps does, what the preparation step fixes by
itself so that almost any rigged humanoid works, which choices are yours, and
where the limits are.

## The six steps

The sidebar leads through six numbered steps, and a check mark shows a finished
step. Motion, Select screen and Extras are optional (see [Motion](MOTION.md),
[Select screen](MOTION.md#select-screen), and the Extras
sections from [Hero sounds](#hero-sounds) to [Colors](#colors)); Step timings,
Logs and Settings are tools. Undo, Redo, copying a project to another hero and
the installed-mods list are in [Projects and installed mods](PROJECTS.md).
The [handbook](handbook/README.md) has a short, plain page for each step, tab
and choice.

| Step | What happens |
| --- | --- |
| Setup | Deadlock, Blender, Source 2 Viewer CLI and Reduced CSDK 13 (once, in Settings or the new-user guide). |
| 1. Character & model | Pick the hero model to replace, your model file and, optionally, a gun file. |
| 2. Prepare model | Turn your file into a DMX bound to the hero's exact skeleton. |
| 3. Appearance & weapons | Tabs for materials, the gun, face, and accessories and props; the model, mesh options, texture folder and (in Expert) saved inputs are menus in the page's head. |
| 4. Mesh mapping | Which of your meshes each part of the hero shows, with a live preview of the model as the game will show it; **Analyze and continue**. |
| 5. Physics & preview | Secondary motion (hair, cloth, breasts, gun charms) and a 3D view of the prepared character. |
| 6. Build & install | Inspect the project, compile the model and materials, pack the VPK and install it. |

Blender runs in the background as a geometry engine. Your own file is never
written.

The pages share one plan: the step and its state in the head, the page's parts,
where it has several, as a row of boxes that show their current value (called
tabs here), the 3D view on the left where the page has one (above the rest in a
narrow window), and the main button
in the bar at the foot. **Explanations** in the head chooses **Full** or **Short** explaining
text; Short folds it behind a **?**, while errors, warnings and values always
show.

### Simple and Expert

The switch in the top bar chooses Simple (the default) or Expert. Simple hides
advanced pages and tools, including the **Body roles** and **Joint matches**
tabs on Prepare model. Those tabs open by themselves when something needs a
choice, and **Edit matches** opens them on request. Required choices, such as unmatched joints,
shape key handling and red tool paths, are never hidden. Expert also adds
**Motion** and **Step timings** to the sidebar.

### 1. Character & model

The hero picker labels models from the installed game's hero definitions. The
model a hero definition loads is that hero's main target, and roster models the
game does not load are marked *Not used in game*. Each entry has a tag: *In
game*, *Alternate*, *Not playable yet* or *In development*. Analyze warns when a
project targets an *In development* model.

A Blender, FBX, glTF or MMD (.pmx, .pmd) model goes straight to step 2 and is
prepared automatically. A DMX is analyzed as it is.

**Setup progress**, under the three cards, shows which areas are ready. Its
**Replacement model** row reads **Needs attention** when a build would stop
because of the prepared model, with the reason and a button.

### 2. Prepare model

**Prepare automatically** inspects your file, applies the suggestions, checks
the result, converts it and uses the model in one go, then continues to step 3.
It stops only where a choice is needed. **Prepare model** does the same from the
review tabs: the click counts as your review, and the check runs again right
before converting. Choices that need a new inspection (the gun file, Scene
objects) run it again by themselves. A project that is already prepared, or that
started from a DMX, says so and offers to continue.

Before your model is checked, the page shows the model file, the optional gun
file and the start buttons. After the check, the head of the page names the file
with its bones, meshes and vertices, and holds its menus: **Model file &
orientation** (the file, the orientation and the start buttons), the
preparation mode, **Scene objects** and **Notes** (the inspection notes and
**Re-detect body mapping**). Anything that needs a look, such as a file without
a skeleton, is shown under the head. The tabs stand in two groups: **You set**
holds **Gun**, **Shape keys** (only for a model with shape keys), **Moving
parts** and **Fit & review**, and **Found automatically** holds **Body roles**
and **Joint matches**. Each shows a short status.

When you change a choice after the model was prepared, the bar at the foot says
that your choices changed since then, and a build waits until you click
**Prepare model** again. The page also names your model file when it, or an
image it uses, changed on disk.

Prepare model has one **3D view**, beside every tab (above it in a narrow
window), with three modes:
*Your model* (the source file and its own animation), *Joint check* (the
mapping viewer) and *Result* (the converted model). The Result view draws its
grid at the game's floor, not at the model's lowest point.

Once *Joint check* is loaded, the tabs label the character: **Body roles**
labels the joints of the chosen body region (and always the selected one; a
click selects that joint), **Joint matches** labels the selected bone, and
**Moving parts** labels each kept group (a click finds it in the list). The
surface the selected joint's or bone's bone moves lights up, also while a
movement test bends the model; the line at the top of the view says what is lit, or
that the bone moves no part of the model. **Show what it moves** turns this
off.

**Body roles** has one row per joint: the bone in your model (or its X, Y and
Z point for a model without a skeleton) and the bone on the hero, filtered by
body region. **Moving parts** has the switches for keeping moving parts,
automatic motion, breast and butt bones, and the list of detected groups.
**Joint matches** starts with two quick fixes (follow the pelvis, or each
bone's suggested joint, keeping offsets), then the remaining groups, the
filters (*Needs a match*, *Body-following*, *All*), tools to give several
bones one hero bone, and one row per weighted bone. **Shape keys**, shown
only for a model with shape keys, holds the shape key choice and, for an
expression, one slider per key with readable names, groups, search and a 3D
view of your model that follows the sliders. **Fit & review**
groups its choices as **Proportions** (Model fitting), **Feet** (Feet on the
floor, foot direction), **Legs** (Leg joints), **Arms & hands** (arm skinning, arm alignment, finger bend, finger
joints, skin influences) and, for a model with its own skeleton,
**Face in the game** (Beta); each box shows the current choice and opens
its group.

**Character size** (under **Proportions**, with **Preserve source proportions**)
makes the whole character smaller or larger, from 80% to 125%. 100% is the size
the app gives by itself, from the height of the head joint; hair and hats are
not counted. At another size the card names the **Leg joints** choice that keeps
the hips, knees and ankles on the hero's joints.

Preparation has two phases:

1. **Inspect.** The app copies your file into the project workspace (a `.blend`
   with its textures packed), reads the hero's skeleton and gun from the game
   files, lists your bones, meshes, shape keys, scene objects and gun
   candidates, and proposes a body role and a target for every weighted bone. A
   model that lies down is rotated upright and inspected again.
2. **Convert.** Each source bone is fitted to the hero from the reviewed body
   roles, the vertices are moved into the hero's rest pose, the weights are
   mapped to hero bones, and the result is exported and validated.

### Steps 3 to 6

Steps 3 to 6 are covered in the sections below. In step 3, **Apply gun
changes** prepares the model again in one click. In step 6, Build checks the
compiler's paths before compiling and says whether preparing again or a shorter
CSDK folder fixes a path that is too long.

After **Analyze project**, the list of what still needs a choice (detail
levels, materials, mesh mappings, meshes without skin weights) stays on Build &
install while you work; its mesh mapping and detail-level items open step 4. Choices you make tick their item off; mapping and mesh
results are checked again by the next Build or Analyze. When nothing is left
you can build directly, because the build checks the project again before it
starts. Choosing another model or hero clears the list.

**Installed mods**, a tab of its own on Build & install, lists every VPK in the game's
`addons` folder and what it changes; see
[Installed mods](PROJECTS.md#installed-mods).

## What the app handles in awkward source files

### Scene objects

The importer keeps the character and sets everything else aside. **Scene
objects** lists every object with a status and a reason; override any choice
there and inspect again.

| Found in the file | What happens |
| --- | --- |
| Cameras, lights, empties, light probes | Ignored. |
| Curves, text, metaballs, surfaces | Converted to meshes when attached to the character rig; otherwise set aside. |
| Grease pencil, hair curves, volumes, point clouds | Set aside (cannot be exported as character geometry). |
| Objects hidden from rendering or in excluded collections | Set aside. Included again if nothing visible remains. |
| Several characters | The most prominent one is kept; choose another **Character rig** to override. |
| Meshes bound to another rig but touching the character | Frozen at rest and attached to the character. |
| Part rigs of a modular character (separate face or hand rig) | Combined into the character rig. |
| Detached props on their own rig, away from the character | Set aside; keep one to attach it rigidly to the nearest bone. |
| Ground planes, backdrops, far-away props | Set aside. |
| Loose props held by the character | Rigidly attached to the nearest bone (finger and toe bones hand them to the hand or foot). |
| Loose accessories hugging the body | Weights copied from the nearest body surface. |
| Bone-parented or constraint-attached objects | Rigidly weighted to that bone at its rest-pose placement. |
| Subdivision, mirror, solidify and other generative modifiers | Applied. |
| Cloth, soft body, particle and other simulation modifiers | Removed; the rest shape is kept. |
| Mirrored (negative scale) objects | Transform baked into the geometry, normals recomputed. |
| Empty material slots | A placeholder material is assigned. |
| Vertices without bone weights | Copy the nearest weighted vertex. |
| Bone weights but no skeleton (the armature was deleted or not saved with the mesh) | A notice under the head of Prepare model and on **Body roles**. The file is prepared as a model without a skeleton: the saved weights are left out and new ones are made from joint positions estimated from the body's shape. Choose a file that includes the skeleton (an FBX or the original model), or add the skeleton back in Blender and save. |
| Collection instances, linked libraries | Made real and local in the workspace copy. |
| Multiple scenes in a `.blend` | The active scene is used. |
| Missing, generated or sequence textures | Warning; the material keeps a flat color. |

When your model has shape keys, **Shape key handling** (the **Shape keys**
tab) is a required choice: **Keep the saved shape (static)**, **Use the base
shape (static)**, or **Choose an expression (static)**, which shows a slider for
each shape key of your model file and bakes that expression into the prepared
model. The expression starts from the base shape. Changing it afterwards needs
**Prepare model** again, not a new check. Animated expressions are not exported.
The rows show a readable name from the app's word list with the file's own name
beside it, grouped as Brows, Eyes, Mouth and Other: by the panels MMD Tools
saved in the file when there are any, otherwise by the name. While the tab is
open, **Your model** in the 3D view follows the sliders at once (**Face** or
**Whole model**); Joint check and Result keep showing the saved and the
prepared shape.

### FBX textures and long paths

An FBX brings only the images it names, found by file name below its folder; an
FBX the app cannot read (ASCII or damaged) brings every image there.

When the model names an image that is not there but a file with the same name
and another image extension is (it asks for `Body.tga` or `Body.psd`, and
`Body.jpg` lies beside it), that file is used, and preparation says so: "The
model asks for Body.tga; Body.jpg was used." For an FBX the file is looked for
below the model's folder, for a glTF in the folder the glTF names. When several
such files exist (`Body.jpg` and `Body.png`), none is picked: they are offered
in Materials for you to choose. A JPEG never stands in for an opacity image,
since it has no transparency. An image that cannot be found at all is named in
the preparation's notes.

Blender cannot open a path of 260 characters or more. When a texture of an FBX
or glTF model would get such a path in the workspace, the app places its copy
beside the model, under its own name or, when that is still too long or taken,
under a short name, and Blender uses it; the texture keeps its name in the app.
You do not need to rename anything. Preparation stops only when the model file
itself, a glTF data file (.bin), or even a short name would be too long: choose
a shorter Workspace folder in Settings, for example `C:\DMB`. Images the model
does not use are skipped.

In Blender and MMD models, textures are packed from your own folder, so a
texture path there of 260 characters or more leaves that material with a flat
color: move the model's folder to a shorter path. The app itself has no
260-character limit.

### MikuMikuDance models (.pmx, .pmd)

MMD models can be dropped in or chosen directly, as the character or as a gun
file. They need the free
[MMD Tools](https://extensions.blender.org/add-ons/mmd-tools/) add-on in the
same Blender the app uses: in Blender, open Edit → Preferences → Get
Extensions, search for MMD Tools and click Install. The add-on is not part of
this app. Settings shows under the Blender path whether it is installed for
that Blender.

The app imports the model with the add-on's default settings, the same result
as importing it in Blender with MMD Tools and saving a `.blend` file, and then
prepares it like any other Blender file. The model's textures are found the way
the add-on finds them, next to the model; a texture it cannot find leaves that
material with a flat color. Preparing again later does not need the add-on.

### Bone names and body roles

Bone names are tried first (Mixamo, Unreal, Biped, VRM, MMD, DAZ, Character
Creator, Rigify DEF and common variants). When names are missing, ambiguous or
contradictory, the body is recognized from the shape of the skeleton; skirts or
hair that reach the floor are not taken for legs. Left and right come from side
tokens in the names (`.L`, `_l`, `Left`, `lShldr`, `左` and so on) when they
agree, otherwise from the direction the toes point. An MMD rig with every bone
renamed `node0` to `nodeN` is recognized the same as its named version. Your
choices in **Body roles** always win.

Extra leg bones that carry skin next to the legs (an MMD rig's 足D, ひざD and
足首D) move with the leg joint they belong to: a whole second chain beside the
leg, or any bone that takes the full rotation of a leg joint in your rig (the
rotation link MMD models store), wherever it sits. Bones that take only part of
a joint's rotation (twist helpers) keep following their body joint as before.

### Joint matches

Every other weighted bone follows its body joint (or the nearest one), so
helper, face or accessory bones never block a conversion. Hair, skirts and tails
detected as moving parts stay independent bones when **Moving parts** is on.
Everything stays editable in **Joint matches**, and the review confirmation
covers the loss of independent motion.

## Fitting choices

### Model fitting

**Model fitting** offers *Match hero proportions* and *Preserve source
proportions*. A model checked for the first time in a project starts on the
fit chosen in Settings → General → **Default fit for new models**
(*Preserve source proportions* unless you change it); a project checked before
keeps its own fit. Shiv (a long right forearm) and Wraith (short legs) have unusual
proportions, and preparation warns about them. For such heroes, Preserve source
proportions scales the torso evenly so the hips and neck land on the hero's, and
the legs follow the hero's leg joints. With **Align arms to hero joints**, the
elbow may sit up to 8% of the arm's length from the hero's elbow, and the hand
still lands on the hero's hand. Other heroes are unchanged.

### Arms: your model's own arms

Inside *Preserve source proportions*, **Arms** has two choices. **Your model's own
arms** (the default for new models) keeps your model's own shoulder width, arm
lengths and hands. **Arms fitted to the hero** puts the shoulders, elbows and
wrists on the hero's joints, as earlier versions did (with **Align arms to hero
joints** off, the arms keep their lengths and the hands do not follow the hero's).
With the own arms, your model's arms
get bones of their own beside the hero's. The hands follow the hero's hands, so a
gun sits in your model's palm (a smaller or larger palm is allowed for) and is put
away when the hero puts it away; the shoulders stay where your model has them, and
the upper arm and forearm bend to reach the hand from there. The fingers keep your
model's own joints and bend as the hero's do. The hero's own skeleton, guns and
attachments are not changed.

The elbow point is fitted once, when the model is prepared, from the hero's own
animations, and stored beside the prepared model; the build uses that record and
never fits again. Because your arms are longer or shorter than the hero's, the
forearm cannot always reach the hand exactly, and a small gap can show at the
wrist: in a typical pose it is under an inch, and in deep bends it can be a few
inches. The closer your arm lengths are to the hero's, the smaller it is.

With the own arms, **Align arms to hero joints** and **Put finger joints on the
hero's** do not apply: Arms & hands shows one line instead (their saved values
come back with Arms fitted to the hero). **Leg joints**, **Feet on the floor**, **Turn the feet
toward the hero's** and **Arm skinning** work as with Preserve source proportions.
Moving parts that hang from an arm (sleeves, bands) hang from your model's own arm
bones, and the automatic-motion arm colliders sit on them. The result notes give
your model's shoulder width beside the hero's and how many moving parts hang from
the own arms. The movement preview on Physics & preview and the Motion page's
player show the arms following the hero's hands.

Where the own arms cannot be made, the model is prepared with its arms fitted to
the hero, and Fit & review says why in one line: a model without its own
skeleton, a hero with a long or uneven arm (such as Shiv), a tested cloth setup
(Physics & preview → Replacement cloth setup), a hero whose arm bones are not
found, own arms whose hands stay more than 4 in from the hero's hands in half of
its animations, the hero's animations that could not be read, or own arms that
could not be made from the fitted model. The choice stays saved. A hero with short legs only
(such as Wraith) keeps your model's own leg lengths with the own arms. The hero's
arm bones are found by their body roles, also when their names carry a prefix. A
corrected Blender scene of a model prepared with its own arms cannot be
re-exported.

**Settings → General → Arms for new models** chooses the arms a model checked for the first
time gets. A project checked before keeps what it was prepared with: one saved
before this choice existed keeps the arms fitted to the hero, and Fit & review
recommends the own arms. Match hero proportions does not use the arms and keeps
the choice. Changing the arms needs a new preparation.

### Bend fingers like the hero

**Bend fingers like the hero** (Fit & review → Arms & hands, on by default) bends mapped
finger segments to the hero's resting direction, so they close around the gun. A
segment that would turn more than 100° is left as it is and reported (a finger
mapped to the wrong hero finger).

Some heroes have bones for one finger only besides the thumb (Vindicta). On such
a hand, your model's other fingers follow your model's finger on that chain
joint by joint, with its rest curl, so they close round the gun with it; the
thumb is matched as usual. A saved project gets this with **Refresh suggestions
using my roles** (Joint matches).

### Put finger joints on the hero's

**Put finger joints on the hero's** (Fit & review → Arms & hands, on by default,
shown with Preserve source proportions) places each mapped finger joint on the
hero's finger joint. The hero's animations bend the fingers at the hero's
knuckles, so this lets them bend your model's fingers at the right places and
wrap them around the gun. The skin between the palm and the first finger joints
stretches or shortens to reach the hero's knuckles, so a palm shorter than the
hero's looks a little longer. Turned off, your model's fingers keep their own
joints and ride with the hand; when your model's palm is longer or shorter than
the hero's, the fingers can then bend in the wrong places and splay on the gun.
It applies only with **Align arms to hero joints**, which puts the hand on the
hero's hand joint; with the arms not aligned the hand keeps its own place, so the
tick is shown grayed out and the fingers stay with the hand. Match hero
proportions always places the finger joints on the hero's. The result
notes say how far the joints moved and give both palm lengths. Projects prepared
before this choice existed keep their prepared model until you prepare it again.

### Feet on the floor

Both fits line up your character's ankles with the hero's, and the hero's soles
stand at the game's floor. Feet taller than the hero's (heels, thick soles)
therefore reach below the floor. **Feet on the floor** (Fit & review → Feet) chooses
the correction:

- **Line up the ankles:** nothing changes. The receipt notes how far
  the feet reach below or above the floor.
- **Shorten or lengthen the legs:** everything below the hips scales vertically
  about the hips. The hips, body and arms stay on the hero's joints, but your
  model's knees and ankles move off the hero's.
- **Move the whole character up or down:** nothing is stretched, but the body,
  arms and hands sit that much off the hero's joints (and the gun).
- **Shorten the shins:** offered with Preserve source proportions when Leg
  joints puts the legs on the hero's joints, for a model with its own skeleton.
  Only the shins get shorter (or longer) so the soles touch the floor; the hips
  and knees stay on the hero's joints and the foot keeps its size. The foot
  then turns about your model's own ankle: the prepared model gets an ankle
  bone of its own on each leg, which turns with the hero's ankle, so the leg
  enters the shoe cleanly when the ankle bends. Where the ankle bends far with
  the foot on the ground (a crouch), the sole sits a little differently from
  the hero's. The two choices above are not offered with these Leg joints
  choices, because they would take the legs off the hero's joints again.

The default (the card marked **default**, used while you have not chosen one)
is **Shorten the shins** wherever it is offered and the model's own ankles can
be added (not with a tested cloth setup for the hero), and **Line up the
ankles** everywhere else: with the legs on the hero's joints, lining up the
ankles puts shoes taller than the hero's feet through the floor. While no way
is chosen, the default follows Leg joints and Model fitting when you change
them. A way you chose stays; a chosen way the new Leg joints choice cannot use
is taken out with a note, and the default is used again. A project that has
Line up the ankles stored with the legs on the hero's joints keeps it (an
earlier version stored it when it set a way back, so a choice cannot be told
from that), and the page recommends Shorten the shins in one line.

A model prepared by an earlier version of the app, before this default, keeps its
prepared model and builds as it is. When preparing it again would use Shorten the
shins (no Feet on the floor way stored then or now), Prepare model shows the card
**Your model was prepared with an earlier version of the app.** with an **Earlier
version** badge, one line for each change that applies to the model, and the buttons
**Prepare model again**, **Continue to Appearance & weapons** and **Keep it as it is**; the
Prepare model step in the sidebar gets a dot. **Keep it as it is** takes the card
and the dot away for this project on this PC until another default changes.
The same card also appears, with a **Moving parts** line naming them, when long
panels that the earlier preparation hung from the upper arm would now be carried
by the chest (see the long panels under Moving parts); **Keep it as it is** then
holds for those panels until other moving parts are named.

Moving parts kept on a scaled leg stay rigid and follow their attachment point.
Within 0.05 in nothing is corrected. A scale outside 0.2 to 3 leaves the fit
alone with a note. Changing this choice needs a new conversion.

### Turn the feet toward the hero's

Most heroes stand with their feet turned outward (Venator about 27°, Vindicta
about 17°, Haze about 8°), and their animations are made for that. Most models
point their feet straight ahead. Your model's foot skin follows the hero's ankle
bone but keeps its own direction, so in every animation its toes point inward of
the hero's, and the soles look turned inward when the legs move.

**Turn the feet toward the hero's** (Fit & review → Feet, on by default, shown
with Preserve source proportions) turns each foot outward, about the upright line
through your model's own ankle joint, two thirds of the way from its own
direction to the hero's: the whole way would look strong when standing, and
two thirds keeps the run close to the hero's foot line. Nothing else of the foot
moves: the ankle stays where it was, and the sole keeps its height, so every
**Feet on the floor** choice works as before. Moving parts kept on the foot turn
with it.

The hero's direction is the line from its ankle bone to its toe bone. Your
model's is read from its sole (the lowest vertices that move with the foot),
because a model's toe bone can point away from its own foot. A side is left as
it is when its sole has too few vertices to measure, when the hero has no toe
bone, or when the turn would be more than 45°; the result notes say so. A turn
of less than half a degree is not made. The result notes give each turn.

Turned off, your model's feet keep their own direction; the soles can then look
turned inward when the legs move. Match hero proportions and models without a
skeleton keep their own foot direction. Changing this choice needs a new
conversion. Projects prepared before this choice existed keep their prepared
model until you prepare it again.

### Leg joints

With *Preserve source proportions* the body is placed by your model's pelvis
bone. When that bone sits away from the hip joints, or the legs are longer or
shorter than the hero's, the model's hips, knees and ankles end up off the
hero's joints, and the knees stretch in deep bends (jumping, crouching).
**Leg joints** (Fit & review → Legs), offered with Preserve source proportions,
chooses how to deal with that:

- **As before (body placed by the pelvis bone):** the default.
- **Hip joints, and legs on the hero's joints (no resizing), recommended if
  the knees stretch:** the body is placed and turned by its hips, and the
  hips, knees and ankles sit exactly on the hero's. Thighs and shins are
  lengthened or shortened to the hero's; their thickness and the rest of the
  character keep their size.
- **Place the body by the hip joints:** only the placement changes. Nothing is
  resized, so legs longer or shorter than the hero's still leave the knees a
  little off.
- **Hip joints, and resize the character to the hero's leg length:** the whole
  character is also scaled evenly so its legs are as long as the hero's. It
  becomes smaller or larger by that ratio.
- **Hip joints, resize, and legs on the hero's joints:** resized as above,
  with the legs on the hero's joints.

The two choices that resize the character can stretch the shoulders while the
arms are aligned to the hero's joints; try them only when the others do not
suit your character.

When your model's pelvis bone sits more than 5% of its height away from the
middle of its hip joints (some MMD rigs place it well behind the hips) and Leg
joints is on the default, the check results on Prepare model say so and offer
the recommended choice; nothing changes unless you choose it.

The more the legs follow the hero, the more the upper body moves relative to
the hero's skeleton, so the hands and head sit a little differently. After
preparing, the page shows how far the knees sit from the hero's knee joints,
the stretch that gives in a 90° bend, and the character's size. The two
choices that put the legs on the hero's joints cannot be combined with Feet on
the floor → Shorten or lengthen the legs or Move the whole character up or
down: both would take the legs off the hero's joints again (a project saved
with one of them keeps building as it is, says so and needs another choice
before it is prepared again). Heroes with unusual proportions keep their own
fit. Changing this choice needs a new conversion.

### Face in the game (Beta)

**Fit & review → Face in the game** (a model with its own skeleton) says what
can move on your model's face during a match. It carries the label **Beta**: it
is new in this version and may not look right on every model. Every row is off
until you tick it, so a project you do not change prepares and builds as
before.

- **Mouth follows the hero's jaw** and **Eyes follow the hero's eyes** (the
  hero's name is in the label) let your model's own jaw and eye bones move with
  the hero's own jaw and eye bones, wherever the hero's animations move them.
  What hangs below them, such as teeth, goes with them. The app finds the bones
  by name; you can choose others.
- **Blink** keys a blink, every few seconds, into the animations the app makes
  from your own animations (Motion page), on heroes with upper eyelid bones of
  their own. The game's own animations never blink. **Blink every (seconds)**,
  **Closed for (seconds)** and **How far the lids close (degrees)** set it.

Each row says, for the hero you mod, whether the game's animations move that
part (**Works in the game**, **Not moved by** the hero's animations, **Not
measured for** the hero, **Nothing to follow**, **Only in animations the app
makes**). The mouth does not follow talking. **Shape keys during a match**
stays as the expression chosen on the Shape keys tab: the game moves no shape key
during a match. A change here needs a new conversion.

## Materials and textures

### How base colors are found

Each material's base color comes from its node graph: the image feeding the
Principled BSDF base color, or, in game rips, an image wired straight into the
Material Output or into a Diffuse, Emission or Toon color. A material with a
single unsuffixed image uses it as the base color. Channel suffixes (`_n`,
`_nrm`, `_orm`, `_mask` and so on) choose the other slots.

A texture connected to the base color is not tinted: the material gets a white
tint, because Blender ignores the color behind a connected socket. Materials
without a base-color image keep their color.

An FBX or glTF material the model links no image to can take one by its file
name: an image below the model's folder whose name, without prefixes such as
`T_` and base-color endings such as `_D`, `_BaseColor` or `_Albedo`, is the
material's name without `MI_`, `M_` or `Mat_` (also when both names start with
the model's own name, as in `MI_Hair` and `T_Model_Hair.png`). Images with
other endings (`_N`, `_M`, `_Mask` ...) are never taken. The image is used only
when it is the one image that fits that material and fits no other one;
otherwise, and when the image the model links is missing, the fits are offered
in Materials. Only base colors are matched this way, and such a pick, like
every automatic pick, waits for your review in Materials.

The game textures with the first UV map, so the UV map a part's materials
actually use is moved to the front before export. Baked atlases often live on a
second map such as `BakeUV`.

### Metalness, both sides and transparency from the model's file

- **Metalness.** A material from an FBX file leaves out the file's plain
  reflection value (the import often makes it 1 on every material, which shows
  only tinted reflections in the game): the material's preset decides, unless
  it has a Metalness image. The same holds for an ability object made from an
  FBX file. **Prepare model again** replaces a Metalness that is still the one
  an earlier preparation set; a value you chose stays.
- **Both sides.** A material the file draws from both sides (an MMD material's
  Double Sided, a glTF material's double-sided setting) is drawn from both
  sides in the game and in the 3D views, so a single layer of cloth such as a
  skirt shows no holes from behind.
- **Transparency.** On MMD, glTF and Blender files, a material that takes its
  transparency from its color picture's alpha keeps it: hard edges are cut
  out, soft ones are drawn see-through. A material from an FBX file stays
  solid, because an FBX file's import joins a picture's alpha to the material
  whether or not the picture holds real transparency; make it see-through
  yourself on **Appearance & weapons → Materials** (the **transparent** surface
  preset or **Opacity on top**). A material you made see-through yourself keeps
  its own setting on every kind of file.

The materials of a gun chosen from another file follow the same three rules.
A model prepared with an earlier version gets these after **Prepare model
again**.

### MMD materials

MMD materials feed a base texture, a toon ramp and a sphere (shine) map into the
MMD shader. The toon ramp and the sphere map are never used as the color, and
such materials carry a review note that toon effects are not baked.

### Face details

A material the source shows fully transparent is a layer that an expression
fades in: blush, tears or other (sweat, effect quads). A game build has no
expressions, so these layers are hidden by default. **Appearance & weapons →
Face → Face details** shows them by kind (Hidden or Shown). A shown layer uses its color image's alpha as its
transparency, so the blush keeps its soft edges; an image without transparency
is drawn as it is. Switching a layer needs no new preparation; finding the
layers does.

### Preparing the same hero again

A material keeps what you changed. A texture or tint that is still the previous
preparation's automatic pick takes the new automatic pick.

### Material names

A prepared material's file name keeps at most 24 readable characters of the
Blender material name plus an 8-digit code from the full name, because Windows
tools fail on paths of 260 characters or more. Your material choices carry over
when a model prepared with longer names is prepared again. Non-English names are
spelled in Latin letters, so `头发` becomes `toufa_…` instead of `__…`. ASCII
names keep exactly the name they had. Bone names are not changed.

## Mesh mapping

![The Mesh mapping step with the live preview and the hero's parts in lanes](images/mesh-mapping.png)
*Mesh mapping: the live preview of your model as the game will show it on the left, the hero's parts in lanes and the opened part on the right.*

Mesh mapping is step 4, between Appearance & weapons and Physics & preview,
because the movement preview needs it: an Analyze that meets a part without a
choice stops before the moving parts. Every source mesh can be ticked for each
of the original model's render nodes. Prepared characters name their meshes after
your source (Body, Face), not after the hero's render nodes, so the page offers
a **suggested mapping**: all your meshes on the main body node and its lower
detail levels (also when only some of your meshes are named like the hero's
parts), the original's other parts hidden, and its weapon parts (whatever they
are named) and the things the hero carries (a turret being placed, a canister
in the hand) kept. Nothing is applied until you click **Apply suggested
mapping**, the green button above the hero's parts; it turns plain
once there is nothing left to apply.

Under it, **Parts of** the hero puts every part in a lane by what the game shows
of it: **Needs a choice**, **Your meshes**, **Kept from** the hero or **Switched
off**. Each part is a card with the buttons **Yours**, **Keep** and **Off**. One
part is always open under the lanes, with its **Action**, the meshes it shows,
your model's separate parts and the hero's own pieces. The strip **Not shown in
game** holds your meshes that no part uses; its button adds them to the main
node. A mesh the game draws as a plain shell (no image and no UV map) is marked
there and is not added by itself. A search finds parts by the hero's names and
by your meshes' names. The **Detail levels** strategy and its acknowledgement
are on the same page.

The preview shows how your model turns out with the mapping as it
stands, and follows every tick and **Action** change at once, without an
Analyze: your meshes in the accent color, meshes no part shows in red outline,
parts that still need a choice in yellow, and a part set to **Disable** gone
(faint with **Show switched-off parts**). The hero's own parts are drawn after
they are loaded once: with **Show <hero>'s own parts**, by themselves with **Load
3D previews automatically**, and by themselves whenever one of the hero's own
pieces is kept (see below); a part set to **Keep original** is drawn as the
hero's part. Pointing at a card lights its part, and clicking a part in the view
opens its card. Parts the hero shows only while carrying something (another body-group
choice) and a gun the game places by animation are not drawn; the page names
them. Lower detail levels are not drawn.

### The hero's own pieces of a part

On some heroes a weapon is not a part of its own but faces of the body's mesh
(Venator's crossbow, its bolt and his second gun; Doorman's gun; Mina's gun;
Paige's books; Violet's brush; the piece in Baba's off hand; the glass on
Deadman Danny's weapon), so a part that shows your meshes would lose it.
Analyze cuts each such part of the hero into its separable pieces (connected
faces whose skin is on bones of their own) and calls a piece a **weapon** only
from the game's data: nearly all of its skin is on bones the body does not use,
and either nearly all of it is on the hero's weapon bones or the hero's
animations move it onto a weapon bone (the crossbow from the back into the
hands). Bags, backpacks, a mechanical arm, eyes, teeth and the like are not
weapons and go with the body as before.

When a part that shows your meshes is open, **The hero's own pieces in this
part** lists every piece with its size, a **weapon** tag where the rule says so, and a
**Keep** switch. Weapons, and pieces the hero holds in a hand (tagged **held**),
are kept by default; every other piece is off and can be kept by hand. When you fitted your own gun file on the bones a built-in gun
uses, that gun is off by default so two guns are not drawn (a crossbow an
ability shows stays on). A kept piece is the hero's own geometry with its own
materials, moved by the hero's bones and animations as in the game, drawn beside
your meshes in every detail level that shows them; it is listed as kept in the
lane **Kept from** the hero and named by the suggestion, and the preview draws it as kept.
While a piece is kept (by default or by its switch), the page loads the hero's
own parts by itself when it opens, once; a load that fails is not repeated by
itself, and **Try again** loads them again.
The build checks that the compiled model draws each kept piece with the same
number of triangles per material as the hero's model. A mod built before on
such a hero gains the hero's weapon after a new build, and needs that new build
before it can be installed.

### Your model's separate parts

A model often comes as one mesh that also holds things you may not want in the
game: a large ornament on the back, a cape, a hat. Analyze finds the parts of
each of your meshes that are not connected to its main body. In the open part
of the hero that shows the mesh, **Your model's separate parts** lists them,
each with a **Keep** switch, on by default. The list is folded, with its count,
while every part is kept. Pointing at a part lights it in the preview; a part
switched off is gone from the preview (faint with **Show switched-off parts**),
and from the previews of Appearance & weapons and Physics & preview.

The parts are found on the prepared model the build compiles, from the mesh
alone. The piece with the most faces is the main body and gets no row. The
other connected pieces are joined into one part when one bone holds them still
(the layers of an ornament fixed to the back) or when they share a material the
main body does not use and touch each other (the strands of a hairdo). A part
with fewer than 30 vertices or less than 1% of its mesh's faces gets no row and
is always kept. A part is named by its materials as your model names them, the
most used first, with its size; the largest is listed first. The same model
gives the same parts and names at every Analyze; a saved switch for a part the
model no longer has is named in Analyze's notes and dropped at the next build.

A build leaves a switched-off part out at every detail level that shows the
mesh, and the materials and pictures only that part used are not packaged. Its
faces are cut out of a copy of the prepared model (your prepared file is not
changed), so its shape keys and bones stay and do no harm. A tested cloth setup
is made for your whole model: with a part switched off, Analyze stops and asks
you to switch the part back on or to choose another physics mode. Switching a
part off or on is a Mesh mapping change: Analyze again before building. A copy
for another hero keeps your switches.

**Analyze and continue** runs Analyze and goes on to Physics & preview. It is
the main (colored) button while the mapping, or anything else Analyze reads,
changed since the last Analyze; when the analysis is current a click just goes
on. When the new analysis still lists parts without a choice, the page stays
open. Before the first Analyze the page offers **Analyze**, which lists the
hero's parts and the suggestion. Nothing is analyzed by a tick, by opening the
page or by loading the preview. Build & install keeps the **Model mapping**
checklist row and one line with a link to step 4.

## Moving parts

### What counts as a moving part

A bone chain becomes a selectable moving part when it has existing physics
bindings, when it has a recognizable name (hair, ponytail, braid, ribbon, skirt,
cape, tail, robe, sash, scarf, shawl, mantle, cloak, tassel, veil, and Japanese
and Chinese equivalents), or when it is a long unnamed chain: at least three
weighted bones in a single line, hanging from the pelvis, spine, chest, neck or
head, spanning a quarter of the torso. Fingers and toes never qualify.

Bones the file gives no physics (an FBX or GLB file gives none) are also found
by their shape and a few more names: an unnamed piece hanging from an arm or a
leg joint that hangs down and stands clear of the limb (a joint along an arm's
or leg's line, away from its joints, is not taken as the root of a moving part;
fingers and toes never count), a piece with short side pieces, several chains
hanging from one shared joint, and pieces named coat or sleeve. Several single
joints hung side by side under a helper joint of an arm or leg, which together
carry one drape, are kept as one chain under the moving part above them; the
helper itself never moves. A pair carried by a joint with several weighted
bones can be the breasts, while bones named as collarbones are never breasts;
Breast motion stays as it was chosen. A project prepared before finds these
parts when the model is prepared again.

A long panel that hangs from the shoulder (its root in the upper half of the
upper arm, hanging within 30° of straight down and reaching below the hand,
such as the front panels of a cloak) is carried by the chest instead of the arm,
and keeps your model's own hanging direction, so it does not turn with the arms
when they are fitted to the hero's. A project prepared before gets this when the
model is prepared again; until then Prepare model names these panels in its card
**Your model was prepared with an earlier version of the app.**

New models keep every detected group. In projects with automatic motion, groups
detected for the first time are added, and groups you were shown and left off
stay off.

**On the game's menu screens.** The bones of your model's moving parts are in no
animation of the hero; only their cloth moves them. On a menu screen such as the
hero selection the game lets cloth settle once and then freezes it, which leaves
the parts behind when a menu animation moves the body. So a build that makes
motion for moving parts writes the game's own menu scene settings that keep cloth
moving into the hero's model, for the hero selection and the game's other menu
scenes, and keeps the other settings a scene has (its camera). The Logs page
names the number of scenes written.

### Part types

Build gives each moving part a type. You can change it under **Part type** on
**Physics & preview → Moving parts**; an explicit choice always wins.

- **Hair.** Named hair, unnamed strands on the head, and braids (including
  "plait"). Every strand has a limit on how far it can swing from its place
  and how high it can rise, so hair no longer floats up during a long fall.
  The root of each strand stays on the head and the next two joints stay
  close to it (firmer, and no further from their place than their distance
  to the body), so the head does not show through the hair when the
  character moves; the rest of the strand swings freely. A long strand that
  hangs clear of the body from its root (a tail that leaves the head there)
  instead may turn a little at its root, and the three joints below it are
  pulled a little more firmly toward their place, so it curves into its
  swing from the top instead of bending sharply further down. Hair has no drag.
  Short hair (up to half a torso length) has light gravity (a third of
  normal) below its root, so it settles downward; tiny strands and tufts
  (under an eighth of a torso length) have none, and longer hair moves as
  before: no gravity, until hair longer than 2.5 torso lengths gains gravity
  and drag and hangs like a streamer from 3. Hair buns (one round
  piece on one bone, or named bun, 団子, 丸子, 髻 or odango) are Rigid and follow the
  head.
- **Tail.** Named tails, and unnamed long, round strands on the hips (four or
  more weighted bones, not flat, not joined to other parts). A tail modeled
  level and straight past its base (as MMD models often are) hangs under
  gravity: its hold fades toward the tip and its travel allows a full hang.
- **Ear.** Ear groups. On ears with three or more weighted joints, the base of
  the ear stays on the head (its first joint moves only a tiny amount, and
  Swing range does not change that) and the rest of the ear is a little firmer
  than hair, so it wobbles and sways without flopping. The **Ear motion** switch (Physics & preview → Fine-tune) turns them off
  (anything hanging from them stays still too) and back to automatic.
- **Streamer.** Ribbons, tassels, cords and long thin strips. A sleeve named
  sleeve or 袖 on one thin, flat chain of at least 6 weighted joints is a
  streamer. Streamers can bend and swing freely but do not stretch or fold up.
  Streamers with more than 10 weighted joints get less drag.
- **Cloth.** Panels, for example a cloak. Long strips that hang from a cloak or
  cape (at least 0.6 torso lengths, at least twice as long as wide) move like
  streamers while the shared top keeps cloth values. Three or more short cloth
  or accessory pieces that hang all round one arm or leg segment (such as
  sleeve pieces round a forearm, each at most 0.6 of the segment's length) form
  a ring: a piece of two or more joints keeps its root on the limb, and each
  tip's travel limit is half the distance to its nearer neighbor's tip, so
  the pieces do not swing through each other (Swing range scales it).
- **Long skirt.** A panel that starts within 0.35 torso lengths of the pelvis,
  reaches 0.45 torso lengths below it and spans 0.6. A shorter panel (reaching
  0.4, spanning 0.5) joins the skirt when it shares mesh with it, panel by panel.
  Each skirt joint's travel is capped by the gap between its fabric and the
  body. A panel modeled flared out (its weighted line at least 30° from straight
  down, such as a cape spread out from the waist) may also travel 0.8 of each
  joint's distance to where it would hang straight down, so it can fall.
  A cloak hanging from the chest (from a body bone that carries the arms, its
  panels starting no higher than 0.1 torso lengths above that bone) is a long
  skirt too, and its panels always get that travel, since the chest tilts
  with the hero's stance; on Fine-tune it shows under Long skirts. Above the hip
  joints, where no collider stands, that travel stops where the way to the
  hang meets the body, so a flared panel does not sink into the waist.
- **Charm.** Names with charm, keychain, keyring, pendant, lanyard or dangle
  (and Japanese and Chinese equivalents) move wherever they hang. A charm word
  beats the rigid accessory words, so a dangle earring moves.
- **Rigid.** Halo, hat, cap, crown, tiara, horn, helmet, glasses, mask, earring,
  hairpin, clip, hair band, ornament and accessory (also 飾, 冠, 帽, 角, 眼鏡, 輪)
  never become moving parts from their names, so `HairPin` or `髪飾り` stay on the
  head. Other motion words still win: a ribbon on a hat moves. Rigid parts are
  not simulated; they follow their bone. A model whose every part is Rigid is
  refused with a message to turn movement off.
- **Breast** and **Butt.** See [Breast and butt
  motion](#breast-and-butt-motion).

Strands with more than 6 weighted bones move like a 5 to 6 bone strand.

### Body colliders

With automatic motion, Analyze measures capsules on the character's own thighs,
shins, upper arms, forearms, hips, neck and head, so skirts, coat tails, capes
and tails stop at the body. Two more lie along the back, and the hip capsules
reach the full depth of the butt, with one lower on the butt and one halfway
down the thigh, so a coat hung from the chest does not pass through the back
or the butt. Shoulders have none. An arm capsule is no thicker than a share of
its bone's length, so the skin of a wide sleeve does not swell it, and keeps
only the part of the bone it can clear of a piece hung on the arm. No moving
point starts inside a capsule. Colliders act on the part's joint line, not on
the visible panel around it. Strips anchored on an arm track the arm closely.

### Hanging pieces

Long pieces of cloth that hang, and pieces hung on an arm that hang straight
down (coat panels, sleeves, drapes), move as hanging pieces: a pull toward
their place that fades toward the hem, part of the way to the values the
game's own heroes give their sleeves and scarves, with a little drag, more
gravity on long strips and a travel limit that grows with the distance from
the root. Neighboring columns of cloth whose mesh joins them stay together,
sleeves and arm sheets get bend limits so they do not fold over themselves,
and the joints of such pieces take their turn from the columns beside them or
from the body bone they hang from, so the mesh on them does not twist or flip.
Plain cloth gets a travel limit, so a jump does not fling it; a long skirt's
hem keeps a pull toward its place, so it does not rise in a fall. A short,
solid piece standing out from a shoulder that nothing names (a spike, a
plate) follows its bone without moving on its own.

### Breast and butt motion

Breast motion and butt motion are separate options, and both are off for new
models. **Settings → General → Breast motion for new models** (off by default)
can start breast motion on instead, for a model checked for the first time in a
project or a new model file in a project that never had the choice, and only
when the check finds a chest pair. Off, such a model saves breast motion off.
With breast motion off or never set, no breast bone moves: not a pair the check
finds, not a breast-named pair that comes with the rig's own physics (also on a
joint of its own, and not that joint), and no part typed Breast. A pair that
hangs inside another moving part (a garment, or a joint with skin of its own
that moves) moves with that part. Nothing else
turns breast motion on; a saved choice is kept. With both switches, **Chest
pair found** (green) or **No chest pair found** (red) says whether the check of
the model found a chest pair, with breast motion on or off; on Physics &
preview it reads the check of the prepared model. A pair the check finds that
no rule makes a moving part (for example a named pair below a joint of its own,
without the rig's own physics) does not move with breast motion on either, and
the line under the switch says so instead of asking to prepare the model again.

- **In preparation:** **Keep or add breast bones** decides whether breast bones
  are in the converted model, and **Keep butt bones** does the same for butt
  bones. If the rig has no breast bones, the app adds a left and a right one
  under the chest when the chest clearly has breasts that mirror each other;
  flat, male and child chests and asymmetric clothing get none, and the receipt
  says why. A rig that already has weighted breast-named bones never gets extra
  bones. Breast names in Chinese pinyin count too (for example `Xiongbu.L`,
  `Xiong_R`, `RuFang_L`), also when each breast bone carries a base bone and a
  ring of surface bones; such a breast is kept as one breast part. A left and
  right pair named only "chest" and a side (`Chest_L` and `Chest_R`, `L_Chest`)
  counts as the model's own breast bones when it hangs from the upper chest and
  is not behind it, as many MMD models have them; kept with breast motion on,
  it moves as breasts. The word "chest" alone never makes a breast. When the
  app does add breast bones, the skin of the rig's own left and right bones on
  the front of the chest counts as chest skin, also when those bones have
  rigid bodies; bones that do not deform are left out.
- **A project that already uses added breast bones** on a model that has its
  own pair keeps them, exactly as before. Prepare model's check results then
  suggest **Use my model's breast bones**, which keeps the model's own pair as
  breasts instead, moves your breast settings to them and removes the added
  bones from your choices in one step (Undo takes it back). The next check or
  Prepare model reads the model again without adding bones.
- **On Physics & preview → Fine-tune:** the **Breast motion** and **Butt motion** switches
  decide whether those parts move, with one amount control for both sides.
  Turning a switch off makes the parts Rigid but leaves them in the model. This
  needs no new conversion. With Breast motion off or never set (a project from
  before Breast motion for new models), Analyze holds every part typed Breast
  still, and every kept part a breast rule takes on the prepared model's check,
  also in a model prepared before (a model prepared again since keeps no bones
  for them, and Analyze leaves them out); turning the switch on moves them. A
  project whose only kept moving parts are such breasts stops at Analyze with a
  message that says Breast motion is off and how to go on.
- **Breast motion:** a slow, soft bounce that lags the body and settles. Each
  breast is held only by its pull back to the pose, its damping and its travel
  limit: it is not tied to the chest or to the other breast, and the body
  colliders (arms, legs, hips) do not push it. **Stiffer** and **More
  movement** change the pull, damping and reach, and the Fine-tune sliders
  adjust from there. The travel never reaches the other breast, even with
  Swing range turned up.
- **Butt motion:** a short bounce, with the two sides moving together.
  **Stiffer** and **More movement** reduce or increase it.

A breast-named bone that carries a long part (more than half a torso, such as a
cape) moves as that part instead. The Breast motion switch leaves such groups
out and says why; choosing Breast for them on the **Moving parts** tab still
works.

### Source rig springs

Inspect reads the spring settings a rig already has: VRM spring bones (from a
`.blend` or from a `.vrm`, `.glb` or `.gltf` file; the VRM add-on is not needed)
and MMD rigid bodies. They are converted to the app's scale and used only when
**Start from your model's own MMD spring settings** (or VRM) on the
**Moving parts** tab is on. It is off by default.

## Fine-tune and the movement preview

### Fine-tune movement

Physics & preview has four tabs, with the character preview beside them (above
them in a narrow window):
**Physics mode**, **Fine-tune**, **Moving parts** and **Tested cloth setup**.
On **Physics mode**, **Default** stands on **Automatic secondary motion** when
the model keeps moving parts, and otherwise on **Preserve original physics**. Fine-tune and Moving
parts apply to **Automatic secondary motion**; in the other modes they say so
and offer to switch. On **Fine-tune**, pick a part type found in the model (hair,
streamers, tails, ears, cloth, long skirts, accessories, breasts, butt, gun
charms) to see its four sliders. Each runs from −100% to +100%, and the middle
is the automatic value. Drag in 5% steps, type an exact percentage in the box,
or click **Automatic** under a slider to put it back. A dot marks a part type
you changed. Breasts, butt, ears and gun charms also have their on/off switch
here; a type that is switched off keeps its place in the list, marked Off.
After an Analyze, the preview labels each part type on the character; click a
label to open that type (on the Moving parts tab, it marks the type's first
part). **Moving parts** lists every kept moving part with its part type and
Movement choice, with a filter for the parts you changed and a search.
**Bones** under a part lists its bones with a tick each. An unticked bone is
left out: it moves with the bone above it, and the bones below it keep moving.
The part's first bone stays ticked (untick the part to leave it all out). The
choice applies at the next Analyze and Build; the model is not prepared again.
A bone that is no longer in its part after the model is prepared again is
ignored, and Analyze says so.

| Slider | Effect |
| --- | --- |
| Stiffness | Moves the pull back to the pose up toward full or down to a quarter. |
| Damping | Moves damping up toward 0.5 or down to none. |
| Gravity | Moves gravity up toward 1.5 or down to none. |
| Swing range | Scales the travel limit between ×0.25 and ×2.5. A part that swings freely stays free. The root of a hair strand or ear that stays on the head is not changed, and the two hair joints below it can swing less but not further; so can the root of a long strand that may turn. The root of a piece in a ring round a limb is not changed either. |

The per-part Movement choice (**Stiffer**, **More movement**) is applied first.
The preset, **Saved presets**, **Save as preset** and **Reset all** sit in the
head of the page. **Reset all** puts every slider back to automatic. Before the first Analyze,
every common part type is listed.

The sliders are keyed by part type, not by moving part, so a saved preset fits
any model. **Saved presets** hold only the tuning (up to 50, names up to 40
characters), and applying one replaces the project's tuning. The reference
presets (**Reference hair and cloth**, **Tuned Haze conversion**) ignore tuning,
and the cloth rules added in version 0.16.0 are not applied to them: their
groups, parts and movement are made by the rules as they were.

### Movement preview

**Movement**, beside **Still** in the preview's bar, plays the hero's own
clips on your prepared character at 1×, 0.75×, 0.5× or 0.25× and moves the
moving parts with your Fine-tune values. The motions are **Stand**, **Run**,
**Back**, **Left**, **Right** (running backwards and to each side), **Stop**,
**Jump** and **Fall** (a long fall). The runs use the hero's own speeds and the
hero's own forward, backward and sideways lean, and the jump travels through
the air; the floor is hidden during a fall.

With **Automatic secondary motion**, Movement simulates the game's own cloth
model: the same points, links, limits and body colliders the game uses for
hair, cloth, tails and the other moving parts. They trail and settle much
closer to what you see in game than a simple swing, and a Fine-tune change
shows at once. The simulation comes from the last **Analyze project**; for a
project analyzed with an earlier version, or when that data cannot be read,
the parts swing by a simple approximation and a line under the view offers
**Analyze again**. The preview is still for tuning by eye: look at the
character in a match too.

Switching **Moving parts** on or off redraws the view at once, also while it is
paused. The line above the Fine-tune sliders and the Moving parts list says when
the sliders cannot be seen working (for example while the view is on Still) and
offers the button that fixes it: **Show my character**, **See it move** (which
analyzes first when needed) or **Go to Mesh mapping**. While the mesh mapping
changed since the last Analyze, the Movement notice and that line each show one
large **Analyze now** button (or **Go to Mesh mapping** while a part still needs
a choice): what swings until then is from the last Analyze.

After an Analyze, Fine-tune lists the part types in two rows, **In your model**
(with how many parts of each) and **Not in your model**; the values of the
second row are kept for a model that has them. The list stays the same when a
slider makes the analysis out of date.

Both views of the preview show the colors of your assigned base-color images,
with your color edits; face details that are switched off are not drawn.
**Solid** turns the textures off. The game's lighting, shaders and normal maps
are not part of the preview.

## Guns

Deadlock heroes carry their gun in one of three ways:

- **Part of the hero model:** render meshes skinned to weapon bones. The app
  finds them in the hero model together with their lower detail levels.
- **A gun in each hand** (Haze): every gun mesh is weighted to one hand's bones,
  and each hand's gun is measured on its own.
- **A separate weapon model:** the hero model has no gun mesh; the gun is its
  own `.vmdl`.

Your gun can be its own object, or part of one merged mesh (as in every MMD
model): a bone below a hand whose bones carry at least 200 vertices that move
with them alone is offered as a gun, named after that bone. When it is used,
those vertices and their materials are moved out of the body before the fit.

### The Gun tab

The Gun tab summarizes the hero's gun, your gun and what will happen, then
offers one choice as three cards:

| Choice | Result |
| --- | --- |
| Use my gun(s) instead of the hero's (recommended, preselected) | Your gun is fitted onto the original and replaces its meshes (all detail levels) in the mesh mapping. |
| Keep the hero's gun(s) | Your gun is left out of the character. |
| Keep my gun in the hand as an accessory | It follows the hand like any accessory, and the hero's gun stays too. |

While your gun replaces the hero's, the fit preview with its adjust buttons
takes the place of the page's 3D view, and the settings sit beside it, or under
it in a narrower window. The Gun
tab of Appearance & weapons shows the same panel.

For a dual-wield hero, **Right hand** and **Left hand** pick your gun for each.
The left hand can also use *A copy of the right-hand gun* or keep the hero's own
left gun. **Swap hands** exchanges the two with their adjustments.

### Fit preview and adjustments

A 3D preview updates by itself after every change: your right gun in amber, your
left gun teal, the hero's guns see-through, and arrows along the line of fire.
View buttons (Angled, Front, Side, Top) and Show buttons (**Gun**, or the hand
and **Both guns** for a hero with two guns, and **Whole body**) frame it.

Three colored arrows stand on your gun: forward, up and right. Drag one and the
gun follows the pointer along it, in steps of 0.25 inch; one drag is one Undo
step, and Esc during a drag puts the gun back.

**Pose: Holding / Rest** (Holding by default) shows the hero as it holds the gun
in game. The fit itself is measured in the rest pose.

The adjust buttons (**Flip direction**, **Turn ⟲ 90°** and **Turn ⟳ 90°**,
**Smaller**/**Bigger**, Back/Forward/Up/Down/Left/Right, **Reset**) change the
selected hand. **Both guns** moves a dual-wield hero's two guns together. Roll
turns the gun around its barrel; pitch tilts the muzzle up and yaw turns it to
the gun's right, both around the grip. **Advanced gun settings** holds size
mode, skinning, the weapon bone and **Join each gun's parts into one mesh**.
**Exact numbers** has the numbers per hand, with the parts list under it.

### How the fit works

Both guns are measured the same way: barrel axis, muzzle end, up direction, grip
and length. Part names count as whole words: Muzzle, Barrel, Nose, Front,
Emitter, Suppressor, Silencer and Compensator for the front; Rear, Back, Stock
and Butt for the rear; Grip, Handle and Handgrip for the grip. The fit line
shows how the front was found. **Flip direction** moves the muzzle to the other
end, and the app points out a flip that goes against the part names.

Your gun is rotated to match the original, scaled to its length (or kept at the
character's scale) and moved so the grips coincide. It takes the original gun's
skin weights, so it follows the same weapon bones (recoil, slide, magazine).
Muzzle attachments and hit detection stay on the original bones. Heroes without
gun meshes but with weapon or muzzle bones use those bones for the fit with
lower confidence; check the roll in the preview.

**Join each gun's parts into one mesh** is on by default; parts with shape keys
are left as they are. Gun parts that use identical materials share one game
material, so a gun baked to one atlas becomes one material instead of one per
part color.

### Gun from another file

The Gun tab of a character project, and step 1, offer an optional **Gun from
another file** (Blender, FBX, GLB, glTF or MMD .pmx/.pmd). Choosing, changing or clearing it
runs the inspection again by itself.

- Hidden objects, the gun's own rig, ground planes, backdrops and parts away
  from the gun are set aside, and each can be kept in **Scene objects**. Flat
  gun parts such as grip panels, rims or decals are never taken for the floor.
- The gun's grip is moved to the middle of the right hand unless the gun already
  sits there, and the gun is weighted rigidly to the hand. A rig without a right
  hand attaches it to the nearest weighted bone; an unrigged character keeps it
  where it is.
- **A pair of guns** in one file gives a right and a left gun. Parts are sorted
  by their hand from the object name (tags `[L]`/`[R]`, `(L)`, `.L`, `_R`, then
  the words left/right, l/r, 左/右) or from the gun rig bone they are weighted to.
  Mirrored halves of one gun stay one gun. A real pair posed overlapping in the
  file is taken for one gun; set one side aside in **Scene objects** to split
  it.
- Guns from the gun file are suggested before any gun in the character file. A
  gun-file gun that no hand uses is left out. A gun in the character file stays
  on the character unless you set it aside in **Scene objects**.
- Charm chains on the gun file's rig keep their bones and hang from the hand
  holding that gun, so they swing like charms on the character's own gun.
- A changed, cleared or newly chosen gun file needs a new inspection. A moved
  but identical file is accepted.

### Separate weapon models

When the hero's gun is a separate model, the Gun tab's **Use my gun instead
of the hero's** creates a gun project next to your project, prepares the gun and
links it, so one VPK holds the character and the gun. The same preview and
adjust buttons work on the gun project, and **Apply changes to …'s gun
model** makes the gun model again. **Appearance & weapons → Gun → Weapon model** (*Find this hero's weapon
models*, *Create weapon project*) remains for manual setups.

A weapon project's source may be a gun-only file. When no object is recognizable
as a gun (one unnamed, unrigged object such as `Cube`), the whole scene except
ground planes and backdrops is offered as the gun. Without a rig, parts touching
each other in a chain (barrel, suppressor) stay together.

### Charms on the gun

A chain hanging from a gun bone counts as a gun charm when it has two to four
bones in one line, its tip hangs below its top by at least 40% of its length,
and no bone in it is named as a gun part (slide, magazine, trigger, barrel and
so on). A strap hanging from a gun bone counts in any shape. A charm made of one
weighted bone has nothing to swing around and stays rigid. A chain hanging
straight from the hand bone is not a gun charm unless it is named as a charm.

| Gun choice | Charm |
| --- | --- |
| Replace the hero's gun | The charm's bones are kept, hang from the hero bone the fitted gun follows, and are placed like the gun. |
| Keep it in the hand | The charm hangs from the hand like any accessory. |
| Leave it out | The charm is left out with the gun, and offered again when the gun comes back. |

A charm's pivot stays on the gun and the rest swings with no gravity, so it
never sags into the gun when the gun is held sideways. The **Gun
charm motion** switch (Physics & preview → Fine-tune) turns the swing on or off (off keeps the charm still on
the gun) and sets one amount for all charms, without converting again. A gun
that copies the right-hand gun keeps the copied charm rigid.

Separate weapon models cannot carry charm motion. A gun from a separate gun file
keeps its charm bones when it replaces a gun that is part of the hero model.

## Hero sounds

**Extras → Sounds** is not part of preparation. It lists the hero's sounds with
tags: Hero (in the hero's own folders), Ability, Weapon and Voice. A sound can
carry several: a line said when using an ability is Hero, Ability and Voice.
Choosing several tags shows the sounds that have all of them. With Voice
chosen, voice lines can be narrowed to pings, emotes and efforts, ability
lines, match start, kills, hero select and lines other heroes say about this
hero. Lines other heroes say, and sounds other heroes also use, are marked
Shared and need **Include this shared replacement** before they are built.

To replace a sound, select it, listen to the original, and drop a WAV, MP3,
FLAC or OGG file in its panel or browse for one. **Include in build** keeps it
in the next build. Numbered copies of one sound are one row. Choose a variation
to replace it on its own, or use **Replace all N variations with one file**;
the page says which variations it could not set and why.

A sound can also be silenced: **Silence this sound** needs no file, and the
game then plays nothing for it (for example the cast sounds of an ability whose
main sound you replaced with a song). **Silence all N variations** does the
same for every variation. A silenced sound keeps its game length and loop
points, counts as a change like a replacement, and follows the same rules for
shared sounds and the 128 sounds per project.

### The sound editor

The game fixes the length of each of its sounds (and the loop points of a
looping one), so a replacement is always exactly that long. Without an edit,
**Sound timing** and the volume on the side panel decide how your file fills
that length (pad shorter audio, allow trimming longer audio, or the exact
source length). The editor lets you choose which part of a longer file plays;
a shorter file is followed by silence. Once a sound has a file, **Edit the
part, volume and fades** opens the editor; a file too long for the side
panel's timing shows **Choose the part that plays** instead. The editor opens songs and other long files, up
to 20 minutes.

- **Your file** shows its waveform with a frame as long as the game's sound.
  Drag the frame, or use **Starts at**, to choose the part that plays. Below it,
  *What the game will play* shows the result with your volume and fades, and
  the game's sound is drawn for comparison.
- **▶ The game's** and **▶ Yours** play the two; yours is exactly what the
  build writes, and changes are heard right away.
- **Volume** makes the part louder or quieter, in dB. **Match the game's
  loudness** sets it so the part that plays is about as loud as the game's
  sound. The volume never clips: when louder would clip, the loudest peak is
  held just below full scale and the page says so.
- **Fade in** and **Fade out** give a soft start and end. A fade longer than
  the part that plays is held to it. A looping sound has no fade out (it would
  dip on every loop), and its fade in ends where the loop starts.
- **Replace all N variations with this part** gives every variation the same
  file with the same start, volume and fades. **Reset edits** removes the edit,
  and **Back to sounds** returns to the list.

The edit is kept in the project; your file is not changed.

## Hero effects

**Extras → Effects** lists the hero's ability and weapon effects, grouped by
ability. An effect is made of parts, and each part shows the game's colors with
yours below them. An effect that is in its group only because of its file name
says "Grouped by its file name", so a wrong guess is easy to spot. Files the
game's data does not link to anything stay folded under "Other files". The
page has two views: **Edit colors** (below) and **Replace a file**.

In **Simple**, click a color (for example neon purple) or pick any color: the
effect's main color becomes it and the other colors follow. If the detected
main color is wrong, choose another with **Not the main color?**. **Advanced**
adds exact hue, saturation and brightness, a tick per part to keep that part's
game colors, and a color of its own for any single color of the effect.

**Size**, **Brightness** and **Opacity** change every flat or glowing part of
the effect and say how many parts they reach. On 3D models they change only a
size or opacity the part's file already sets; ground decals and lights are not
reached, and some parts have a size limit set by the game. Parts that keep
their own colors, such as ground decals and some 3D models, say so ("This part
keeps its own colors").

### Advanced: settings per part

In **Advanced**, each part says what it draws (*Line*, *Glow sprites*,
*Trail*, *3D model*, *Light*, or several of them) and how it follows your
colors:

- **Shown / Hidden** hides a part: it is not drawn, the rest of the effect is
  unchanged, and the parts below it keep working.
- **This part**, on a 3D model, holds its own **Size** and **Opacity**, which
  multiply on top of the effect-wide sliders (those reach a 3D model only where
  its file already sets the value). When the game's file gives
  the model no color of its own, it also offers a **Tint** that colors the
  whole object on top of the material the game draws it with. **Reset this
  part** clears them. A 3D model that may not follow your colors says so
  (*May keep its colors*).
- A part with its tick cleared keeps the game's look entirely: its colors,
  size, brightness and opacity.
- Lights take the effect's colors when you recolor it. **This part**, on a
  light, holds **Light brightness**: how strongly the light shines on the
  floor and walls around it, from 0 to 50 times the game's value. At 0 the
  light is dimmer but may not go out; hide the part to remove it. Some lights
  cannot be changed (the game sets their brightness while the effect plays,
  or their file holds no brightness value), and the part says so. The moving
  preview does not show light brightness.

Speed and duration of an effect cannot be changed.

### The moving preview

The effect you select plays above **Parts and their colors**. What you see as
yours is made from exactly the files the build will write, including parts
that another edited effect or your own replacement file decides, and it updates
while you drag a control. **Speed** and **Loop** change only the preview.
Switch on **Compare with the game effect** to see the game's version beside
yours, in step. Drag the picture to turn it and scroll to zoom. Background,
view brightness and frame rate only change the preview, never the mod; the
frame rate you choose is remembered. The preview is approximate: there is no
map lighting, the effect is not attached to the hero, and some parts (lights,
effects placed on a character, screen effects) cannot be shown; the page says
so under the picture. The player needs OpenGL 4.6; without it the page shows
the color strips alone and everything else works.

### Shared effects and replacing a file

An effect the game also uses elsewhere says so under **Also used by**: your
change shows there too.
Parts of an effect outside the hero's own folders, such as the default
bullet-impact debris, keep the game's look unless you tick them in Advanced.
Each says who else the game uses it for (other heroes, items, other game
effects, other game data) or that no other user is known; ticking one changes it there too.
When two edited effects share a part, the effect that comes first decides that
part. **Replace a file** swaps one effect file for your own compiled `.vpcf_c`
as before, and your own file wins for that part.

### Effects on a part the hero has

The list also holds the effects the hero's own abilities name that no other
hero's abilities name, such as Deadman Danny's jetpack thrust or overheat. Some
of them are drawn on a part of the hero (Danny's jetpack); with a replacement
model these are hidden by default, because the part is usually not there. A box above the list
(**Jetpack effects**) has a switch for each effect and **Turn all on** /
**Turn all off** for the group. Only the effects you switch on are saved; a
project without a replacement model keeps them as the game has them. When
Mesh mapping keeps the part (the body part kept with **Keep original**, or a
hero piece of the jetpack with its **Keep** switch on), the effects start shown
and only a choice that differs from that is saved; a saved choice stays as it
is. While an
effect is off, Advanced shows its parts as **Hidden** and the moving preview
plays it as your mod has it.

## Hero pictures

**Extras → Icons** lists the pictures of the hero your mod replaces. Each one is
named after what it is and says where the game shows it, from the game's own
data: the hero card in the bar at the top of a match (normal, gloating and
injured), the small portrait, the minimap icon, the background behind the hero
on the select screen and the weapon picture in the shop. A picture an
ability uses besides its own says which ability's definition names it. The
list is grouped the same way: the hero's pictures, the abilities in their
order, the weapon, then the other pictures the game names for the hero
(shared ones such as the weapon and melee pictures say which definition names
them). A picture the game's data does not name keeps a name
made from its file name. Search finds a picture by its name, by where it shows
or by its file name. The roster picture of the hero grid, the name picture
(the lettering of the hero's name, replaced by your own SVG drawn as vector
shapes) and each ability's own picture are replaced on the **Select screen**
page; other pictures an ability uses stay in this list.

## Item icons

**Extras → Items** lists the game's items from the game's own files: each
item's name, category, tier and price come from the installed game, so the page
follows game updates. Pick a category (Weapon, Vitality, Spirit, Legendary or
Misc), find the item in its tier or search for it, select it, and drop a PNG or
JPG in its panel (to the left of the items, or under them in a narrow window);
square pictures work best. The icon editor's choices apply: fit
inside, fill and crop, or stretch, **Include in build** and **Remove
replacement**. Legendary holds the Street Brawl items; those the game has
switched off are grayed out at the end and can still get an icon, ready in case
they come back. Misc holds the game's other item pictures, such as seasonal
ones, and is hidden when there are none. Nothing about items is read until you
open the page.

Item icons are the same for every hero, so a replacement shows for all heroes.
Item icons and item names are never put into a mod file: the app applies the
item changes of all your projects on this PC in one items file of its own in
the game's `addons` folder. A project's changes reach it when you click
**Apply item changes** on the page or install the project (no hero mod is
built again for it); when two projects change the same item, the one applied
later shows. The first time, the page is grayed under a notice that says so,
accepted once on this PC. **Build & install → Installed mods** lists every
applied change with its project, with **Back to the game's own** per change,
**Reset all to default…** (two warnings) and **Make an item pack…**, which
saves the applied changes as one mod file to give away (pictures and names, or
pictures only). Mods built by earlier versions with item changes inside keep
working; their project's next build and install moves the changes out.

### Item names

The same page renames an item. Select the item: its name is a field at the top
of its panel. Type the new name (up to 32 characters; the counter
shows how many) and click **Save** or press Enter; **Cancel** or Esc drops what
you typed. **Use the game's name** takes the rename off again. A renamed item
shows its new name in the list (its tooltip also gives the game's name), the
panel shows the game's name under the field, and the search finds it by either
name.

In the game, the item's card and tooltip title show the new name, the shop's
search finds it by the new name and by the game's own search words, and the
effect name shown while the item is working follows the new name too. The
description under the title stays the game's text, and so do voice lines and
other texts that spell an item's name out.

Good to know:

- Renamed items are the same for every hero while they are applied.
- The shop sorts each tier's items by name, so a renamed item moves.
- The game takes an item name list in place of its own. The items file
  therefore holds the game's whole list, in every language the game supports,
  with the names of all your projects changed. After a game update that adds
  or renames items, **Installed mods** says the items file is out of date, and
  **Apply item changes** writes it again from the game as it is now; the app
  never rewrites it by itself. An item pack holds the list as it was when it
  was made and cannot bring itself up to date.
- A file from elsewhere that holds the same item files is named on
  **Installed mods**; the app never touches it.

## Ability objects

**Extras → Objects** replaces an object that one of the hero's abilities
throws, shows or places (for example Haze's Sleep Dagger, Kelvin's Frost
Grenade or Holliday's Powder Keg) with a model of your own. It needs Blender
(to prepare your file) and Reduced CSDK 13 (to compile it), both set in
Settings, with the model compiler left on Auto.

The list is read from your game the first time the tab opens, with the hero's
objects grouped under their abilities. Two kinds can be replaced: objects an
effect draws, and objects the game places itself. Some of them have collision,
hit areas, attachment points, several materials, a glowing outline, versions
an effect switches between, or moving parts the game animates. Every object of
the hero's abilities is listed, and one that cannot be replaced yet says why
and is marked **Not offered yet** (a few objects whose cloth, skeleton or
parts a rebuild cannot keep as the game has them). A
model the game never draws is not offered either: some abilities use a model
only to block players, shots or sight, and what you see there is an effect
(Kelvin's Frozen Shelter dome is one), so a replacement would not show.
Plain shapes that many heroes share are never listed, because changing one
would change most of the game.

1. Pick an object in the list (**All**, or **Replaced** for the ones you
   changed) and click **Show this object**. The first time, the app reads the
   game's object from your game; that takes a moment.
2. Under **Your object**, **Choose file…** takes a `.blend`, `.fbx`, `.glb` or
   `.gltf` file with one object; it needs no skeleton. The app prepares it with
   Blender, and **Change file…** or **Prepare it again** do the same after you
   change the file.
3. Under **Fit**, choose the **Size**: **Match the game's object** (your
   model's longest side is laid along the game object's and scaled to its
   length) or **Keep my size**. **Adjust size** scales it further, in percent.
   For an object that stands on the ground, **Stands on** chooses **Centred on
   the game's** or **The game's base**. The **Turn** buttons (**Roll 90°**,
   **Tip up 90°**, **Turn round 90°**) turn it in quarter turns; **Reset**
   undoes the turns.
4. Leave **Include in build** on and build as usual (**Open Build & install**).
   Object replacements also build without a replacement model.

For an object the game animates (for example McGinnis's healing canister),
**How your model moves** chooses how your model follows the game object's
moving parts:

- **In one piece**: the whole model follows the object's main part. Nothing
  inside it moves.
- **By parts**: each separate object in your file follows one of the game
  object's moving parts. Under **Your parts** the app suggests a part for each
  of them, and you can change it.
- **My model has the same skeleton**: for a model you rigged on the object's
  own bones.

The animations stay the game's. The panel lists them, and the view can play
them on your model before you build. Some objects are animated in an older
way, without an animation graph (for example Venator's Snap Trap): the build keeps
the game's own animations for them unchanged, and when the view cannot play
those it says so and shows your model at rest.

The **Object view** shows **The game's** object as a dashed outline, **Yours**
fitted as it will be built, or **Both**. For an object with collision, the
game's collision (what blocks players and bullets) is drawn as amber dashes
(**Collision shown**), and the panel says how far your object sticks out of
it: keep your object close to it, or players are stopped by something they
cannot see. Custom-shaped collision (for example Viscous's Cube) is kept
exactly as the game has it and drawn as a box around it, not as its exact
shape; for a few such objects the view cannot draw the collision at all.

What changes is the object's shape and, usually, its look. **Stays the game's**
lists what the replacement keeps: when the object appears, how it moves and
what it hits, its trail and the effects around it, and, for the kinds that
have them, its collision, hit areas, attachment points and glowing outline.
Some models hold a second part that shows beside the object: your model
replaces the object, and the list names the part that stays the game's own
(McGinnis's Mini Turret keeps its range markers). The same goes for an object
made of several pieces that show together (Doorman's door): your model
replaces the first piece and the other pieces stay the game's own. For
Doorman's door, **Replace** chooses **The door only** (your model replaces the
two door leaves) or **The door and its frame**: each separate object in your
file then follows a door leaf or the frame, so choose **By parts** or **My
model has the same skeleton** under **How your model moves** (**In one piece**
cannot carry both, and the panel says so). The door's collision and its
glowing doorway plane stay the game's either way. In the green and red
placement preview your door takes the game's preview look, as the game's door
does. An object
whose shape the game changes while its animation plays (Kelvin's ice path,
Viscous's Puddle Punch) shows your model in its own shape throughout. An
object with cloth of its own (Rem's helper, Calico's cat form, Sinclair's
assistant) keeps the game's cloth: the parts
of your model that follow the bones the cloth moves swing like cloth, and the
rest of it does not. An object that breaks apart
when destroyed (for example Solomon's bishop) still breaks into the game's own
pieces, not into pieces of your model. An object with a glow around it
(Pocket's briefcase) keeps the glow: the app makes it from your model, a
little larger, in the game's own glow material. An object the game shows in
several states (Graves's gravestone, whole and cracked) shows your model in
every state; for such an object the app picks what your model follows in each
state, so **How your model moves** offers the ways without a bone to choose.
Your model's own colors and images show in game unless an effect draws the
object in a material of its own: the page then says that only your shape shows,
or that your colors show only in the effects that do not override the
material. The same goes for an object an effect draws in one of the game's own
looks of it (McGinnis's wall while it is being placed shows in the game's
see-through preview look): the page says so, and your shape shows there
without your colors.

A few objects are not named anywhere in the game's data, because the game
places them itself. The app lists such a model when it sits beside a listed
object and is named after it, and the panel says **Found by its file name**.
McGinnis's Spectral Wall is the example: the wall while it travels and the
wall as it stands are two models, listed separately, and replacing both
changes the whole wall.

The game uses some objects for more than one hero. The panel then says **Also
used by** those heroes: they show your object too, because the game uses one
file for all of them. A few objects are models from the game's scenery that
an ability's effect also draws (a rock, a beam, a tombstone); the panel then
says the model is part of the game's scenery, and if the map uses it too,
your object shows there as well. A project holds up to 32 object replacements. **Remove**
takes one off, and **Remove all replacements…** clears them all; your files
stay where they are.

## Colors

![Extras → Colors with a material of the model selected](images/extras-colors.png)
*Extras → Colors: the character in 3D, your model's materials, and the selected material's three tabs: Recolor parts, Whole material and Tint.*

**Extras → Colors** is not part of preparation. It shows the character in 3D
(or a material's base color on the Texture tab), lists the materials beside it
(under it in a narrow window), and edits the selected material in a panel of its own. Click a part of
the character to choose its material. Point at a material in the list and it
lights up on the character; point at a part of the character and its row is
marked in the list. The **Weapon** filter, beside **All** and **Changed** at the top of the
list, shows only the
materials the hero's weapon (or your own gun) is drawn with, and shows the
weapon in the 3D view. Without a prepared replacement model the page offers to
recolor the game's own hero instead.

The editor has three tabs, in the order they are applied: **Recolor parts**
(color ranges), **Whole material** (hue shift, saturation, brightness) and
**Tint**, which multiplies everything on top. Each tab says in one line what it
does now, and the tab you opened stays open when you choose another material
that has it. A new color is chosen in a color square with a hue strip; the
picker also takes a hex value and keeps your recent colors, and **Exact
values** holds the HSB or RGB sliders and typed values. Extras → Effects (the
main color, a single color's replacement and a 3D part's **Tint**) and the hero
tag colors of Select screen → Hero tags choose a color in the same square. **Undo** and **Redo** in the row above the character are the project's own
[Undo and Redo](PROJECTS.md#undo-and-redo) (Ctrl+Z, Ctrl+Y); a slider drag is
one step.

A tint whose darkest channel is below 40% darkens every other color of the
material. When a color range is in use the page says so, with **Back to the
original tint**.

### Hero colors (no replacement model)

Without a replacement model the page recolors the hero's **own** compiled
materials. Materials that other models also use are recolored only when you
allow it. Parts the game does not show by default, such as glow layers and a
gun that is not in the hand, are hidden until you choose **Show hidden parts**.
The 3D view approximates the game's shading; color ranges are shown exactly as
the build makes them.

The build changes only the tint, saturation and brightness values the material
already has, and only on `pbr.vfx` materials. Roughness, metalness, opacity and
emission are not offered, and a hue shift needs a color range. A material whose
tint mask is not a default texture tints only its masked areas; the page says
so.

### Your replacement model's colors

With a replacement model the page edits the replacement's materials: tint, hue
shift, saturation, brightness and color ranges. These are the same values as
the surface changes of a material on the Materials tab of Appearance & weapons,
which shows the color and links here (**Edit color in Extras → Colors**) and
keeps roughness, metalness, opacity and glow as **Changes on top**. Color ranges need a base-color image (PNG, JPEG, TGA, TIFF or EXR); a
plain base color takes the tint, hue, saturation and brightness. The preview
matches the build for 8-bit images and is approximate for plain colors and
16-bit or HDR images. Saved hero colors are used only when you build without a
replacement model.

### Color ranges

A material can have up to 8 color ranges. Making one needs no button: the
character is ready as soon as the page opens and, once a material is chosen,
while its **Recolor parts** tab is open. Point at it (or at the image in
the Texture tab, which shows the whole image at every window size): what a
click would recolor lights up on the part under the pointer (it is outlined on
the image), and a note at the pointer says which color it is, how much of its
material it covers and what the click does. Click it. This works on every
material: the one you clicked becomes the chosen material, unless its colors
cannot be picked (one flat color, 8 ranges already, no color ranges), in which
case the click only chooses it and the note says why. The pick reads a small
area under the pointer, not a single pixel, and a click on a see-through layer
of another material in front picks the selected material behind it. Everything
that color covers lights up, with how much of the material it is. Then choose
the new color and press **Done** or Enter; Esc cancels. Once the new color
differs from the picked one the light goes, so the character shows the new
color as it is; resting the pointer on another color offers to pick that one
instead. The page sets the range for you:

- It selects the clicked color's hue ±20°, its saturation ±35% (never below
  10%, so gray and white stay out) and its brightness ±45% (shading keeps the
  hue but changes brightness), with 25% softness.
- It shifts the hue to the new color's and scales saturation and brightness by
  new ÷ clicked. A range can make a color at most twice as saturated or bright;
  past that the page shows the closest color it can make. It can always make a
  color paler, darker, gray or black.
- A gray, white or black spot has no hue of its own to shift, so it is given
  the new color instead: the range selects the grays (or blacks) around the spot's
  brightness, sets the new color's hue and strength, and keeps the light and
  shade.
- A material whose image is one flat color has no color in it to pick out. The
  page says so and offers **Tint** and **Whole material** instead.

When the click lands on a part of the model, the new color can apply to **This
part only** (the connected piece of the model you clicked) or **Everywhere this
color** in the material; each choice shows how much of the material it
selects. Pieces that share the same area of the image change together (the
mirrored halves of a model often do), and some pieces are large, such as a
whole torso with the trousers. A spot on no part of the model recolors the
color everywhere. This part only needs a base-color image.

A project that uses a gray, white or black recolor or This part only is saved
in a form that 0.13.0 and older cannot open (they stop with "Unsupported
character extras version"); other projects are saved as before.

Each range card shows the two colors ("Blue → gold"), how much of the material
it selects, **Use** and **Remove**, **Pick another color on the character**
and **Change the new color…**. A range that selects nothing says why. Pointing
at a card, or dragging one of its "What it selects" sliders, lights its pixels
on the character (outlined on the Texture tab). **Fine-tune this range** holds
every value: what it selects (hue, hue width, saturation and brightness ranges,
softness) and what it changes it to (hue shift, saturation, brightness).
**Set a range by hand** adds one to set by hand.

Each range selects base-color pixels by hue, saturation and brightness, faded
by the softness, then shifts the hue and scales saturation and brightness.
Every range selects by the original color, and several ranges add up in order.
Hue alone is not enough for every material: Haze's orange clothes and her skin
share a hue but differ in saturation.

For a hero color, the build recolors a copy of the game's base-color texture
and packages it with the mod; the alpha channel, where Deadlock keeps
metalness, stays exact. Only BC7 textures are supported. The alternate reveal
texture is not recolored. For a replacement material, the ranges are applied to
its base-color image before the hue shift, saturation and brightness.

## Limits

- Automatic results still need an in-game check: grip, aim and muzzle position,
  elbow and knee bending, and clipping (for dual-wield heroes, also the two-gun
  animations).
- Non-humanoid bodies (quadrupeds, characters without two legs and two arms),
  models whose limbs are not separated in the rest pose, and live rig controls
  that change the rest shape still need a manual source copy.
- A separately modeled gun replaces the weapon model for every hero that shares
  that model.
- Gun charms move only on guns that are part of the hero model.
- Hero colors (without a replacement model) work only on `pbr.vfx` materials,
  and their color ranges only on BC7 textures.
