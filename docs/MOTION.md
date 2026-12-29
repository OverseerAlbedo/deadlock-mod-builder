# Motion: the hero's animations

The **Motion** page is optional; it is in the sidebar in **Expert** mode (the
Simple / Expert switch is at the top of the window). Without it your character plays
the hero's own animations. On it you can look at every clip of the hero, play it
on your prepared character, and replace a clip in one of three ways: with a
compiled clip file, with a clip the app makes from your own animation, or with
an animation already in the game: another hero's move, or another of this hero's
own animations. The three tabs of a clip's card choose the way:
**A compiled clip file**, **Make it from my animation** or **A game animation**.

![The Motion page with a clip playing on the character](images/motion.png)
*Motion: the selected clip playing on your character, the hero's clips in groups, and the card of the selected clip.*

Opening the page, selecting a clip or switching a view never changes your
project. The animations of the hero's menu screens (the hero hovered and
picked on the hero selection screen, and the shop during a match) are not
listed here: they are on the [Select screen](#select-screen) page, which edits
them the same three ways.

## Browsing and playing clips

The list is read from your game when the page opens (**Load the animation
list** if it did not). Clips are grouped as **Movement**, **Jumping and
falling**, **Weapon**, **Abilities**, **Hits and deaths** and **Emotes and
other**, with readable names made from the game's clip names (the clip name is
shown under each), a search, and **All** / **Replaced**. A few game clips move
another way than the direction in their name: their name keeps that direction and
says how they move after it, as in "Zoomed crouch run, forward left (moves left)". Clips that no
animation graph of the hero names are folded at the end of their group.

The **Clip player** plays the selected clip on your prepared character, so
prepare the model first (step 2); the list, replacing and the checks work
without it. Click **Show my character** to load it. The bar over the view
chooses **The game's clip**, **Your clip** (**Your animation** for one made
from your animation, **Yours** for a game animation) or **Both**,
where yours plays in full and the game's clip is a see-through figure in step.
Under the view are Play and Pause, the speeds 1×, ½× and ¼×, the time bar
(its marks are the clip's events) and **Repeat preview**. The clip plays in place, and hair and cloth are not
simulated here; [Physics & preview](MODEL_PREPARATION.md#movement-preview) shows
them moving.

**About this clip**, a folded line on the card, gives its length and frames, bone tracks, events, whether it
is an additive layer (the game plays it over another pose) and whether it ends
where it starts.

## Replacing a clip with a compiled clip file

1. Select the clip and keep the tab **A compiled clip file**.
2. Drop a compiled clip (`.vnmclip_c`), or a `.vnmclip` that names your
   animation DMX, or choose it with **Choose a file…**. The clip must be made
   for this hero's skeleton, with the same length, events and root motion as
   the original: only the poses may differ.
3. **Does it fit the original?** lists the checks. The build stops on a clip
   that does not fit. A `.vnmclip` is compiled at build, so its last checks run
   then.
4. Leave **Include in build**, at the top of the card, on. A clip that other heroes' own animations play
   too is marked **Also used**, with their names: the game uses one file for
   them all, so they show your replacement as well.

## Making a clip from your own animation

The app can turn an animation you made in Blender (or in another program,
saved as FBX or glTF) into the hero's clip, so that it looks in game as it
does in your animation. Blender, FBX and glTF files (`.blend`, `.fbx`, `.glb`,
`.gltf`) are accepted; each take or animation in a file is one animation.

1. Prepare your model (step 2). A project prepared with an earlier version of
   the app needs **Prepare model** once more before a clip can be made. The
   model must be a rigged one the app prepared: a ready-made DMX or a model
   prepared as Unrigged humanoid cannot be animated this way.
2. Animate the file you prepared, or a copy of it (for example
   `my_character_wave.blend`): the armature must have the same bones and rest
   pose as your prepared character, or the page names a bone that differs.
3. On the Motion page, select the clip and choose **Make it from my animation**.
4. Under **Animation file**, **Choose file…** (or **Use my model's own file**).
   The page reads the file's animations with Blender and confirms the skeleton.
5. Choose the **Animation**. The app makes the clip with Blender; this takes a
   moment. Animations that move none of your character's bones cannot be
   chosen.

The clip keeps the game's length, events and root motion, so it always fits
(a menu clip can instead play at your animation's own length: see
[How a menu clip plays](#how-a-menu-clip-plays)). When your animation moves the
body's position, the app raises or lowers the whole body once, so the feet
reach the floor as they do in the game's clip; **What the app makes** says by
how much. On a pose the hero holds on the hero selection screen the body is
placed instead where the hero's own pose has it, with the head at the same
height; **Height of your pose** chooses **Head where** the hero's is or **Feet
where** the hero's are, and **Higher or lower** moves it up to 48 in either way
(a menu scene may have the hero stand on something). With **Only the bones my
animation moves** and an animation that does not move the hips, the body stays
where the hero's is: the height rows are grayed and say why. These choices
shape it:

- **How it plays:** one list, as for a game animation: **Fit it to this
  animation's length**, or **Play a part at its own speed**, where you drag
  where the part starts. The chosen way says in one sentence what it does and
  holds its own controls.
- **Blend the end into the start** (under the chosen way, also under **Loop** on
  a menu clip): blends the last part of your animation into its start, so a
  repeat has no jump; **Blend length** sets how long.
- **Stay in place** (on by default): travel across the floor is removed,
  because the game moves the hero itself; crouching and hopping stay.
- **How your pose is carried over:** **As it looks** (arms, legs and head point
  the way they do in your animation) or **Change from my rest pose** (for a rig
  that rests in the hero's own pose: the change from your rest pose is added to
  the hero's).
- **Which bones follow your animation:** **Every matched bone** (the whole
  body; the hero's own stance and footwork are replaced, so feet may slide) or
  **Only the bones my animation moves** (the rest keeps the game's motion; good
  for a wave or a head turn). An FBX or glTF export usually has keys for every
  bone, so for those files the second choice moves every bone too.

On a gun held with both hands, such as Vindicta's rifle, the game places the
off hand on the gun by itself. An animation that moves the chest or that arm
far from the gun therefore does not wave the arm: the hand stays on the gun
and the arm can take an odd shape to reach it.

**What the app makes** lists what the clip changes. The player's **Your
animation** and **Both** show exactly the clip the build writes. If you change
the animation file, the animation or the prepared model afterwards, the page
says so; click **Make it again**. Building needs no Blender.

Some clips cannot be made from an animation: additive clips (a lean the game
adds on top of other clips), clips that hold a single pose, clips whose bones
the game samples in the model's space, clips with a bone whose size changes
while they play, and clips where a bone your animation moves has a size of its
own in the game's clip or hangs below a bone that has one. The page says
why, and a compiled clip file can still replace them (**Use a compiled clip file
instead**).

## Taking a move from another hero

A clip can be replaced with an animation already in the game: another hero's,
for example to give your hero another hero's dash or run, or another of this
hero's own, for example its melee hit as its hero select pose. It needs neither
Blender nor a prepared model; only the player needs your prepared character to
show the result.

1. Select the clip and choose **A game animation**.
2. Under **Animation**, the first button opens the list of heroes: choose whose animation to take, this
   hero's **own** (the first entry) or another hero. Heroes whose body cannot
   be carried over to this hero are grayed out with the reason.
3. The second button opens that hero's animations: choose one. The same move is listed
   first (**Same move**, suggested first), then similar moves, the same group
   and the others; animations that cannot be used are at the end with the
   reason. This hero's own animations are listed by kind (menu screens,
   movement, weapon, abilities and so on, each with its count; the buttons over
   the search show one kind), without the clip being replaced and without the
   layers; the search finds a name or a file name.
4. **Arms and hands** (another hero only): **From** the other hero (its arms and
   hands pose as if holding that hero's own weapon) or **Keep** this hero's
   **own** (for this hero's grip on its own weapon). With this hero's own
   animation the whole body follows it.
5. **How it plays:** **Fit it to this animation’s length** plays the whole
   animation faster or slower to fill the clip; **Play a part at its own
   speed** plays it at its own speed from **Starts at**, for as long as the
   clip lasts. The chosen way says in one sentence what it means for this
   animation.

The clip keeps this hero's length, events, sounds and travel (how far and how
fast the move goes), so it always fits the game's clip; **What you get** lists
what comes from the animation and what stays. Only the body is carried: the
fingers keep the replaced clip's own motion, also with this hero's own
animation. A move the game makes of several animations (a dash is five, a slide
three) says so, and **Take all** takes every one of them from the other hero in
one step.

The body is placed so the feet stand on this hero's floor, except on the menu
poses the game plays once and holds (hero select, hero reveal and the menu
pose some heroes use for them; not the shop and hero info,
which loop). There the body is placed where this hero's own menu pose has it:
the head at the same height and the hips over the same spot, so the camera of
this hero's menu scene frames it. Another hero's menu pose may sit or stand on
something in its own scene; on this hero it then sits or stands on nothing, and
**What you get** says so when the feet end well above or below this hero's own.

A menu pose the game stores as a single frame (several heroes' hero select or
menu pose) holds the last pose of the other hero's animation; it has no timing
to choose, and the player shows it still. Where the hero is hovered, the
animation can also play there once or in a loop at its own length (see below).

### How a menu clip plays

On a menu clip, a clip made from your animation or taken from a game animation
can also play at its own length. **How it plays** then lists the ways that suit
where the game plays the clip, after the ones that keep the game's length
(**Fit it to this animation's length**, the default, and **Play a part at its
own speed**):
**Play once, then stop at the end** (while the hero is hovered on the hero
selection screen, or at the moment the hero is picked), **Loop** (while the
hero is hovered, and in the shop during a match) and **Hold one moment** (while
the hero is hovered; a slider chooses the moment). Once and Loop play the whole
animation at its own speed and length. For a loop while the hero is hovered the
mod also carries a copy of the hero's menu file from the game with that one
clip set to repeat: build the mod again after a game update that changes that
file. A bar under the chosen way shows the whole animation, the game's own
length and the held moment. A game animation held, played once or looped while
the hero is hovered can also be turned **Towards the camera** under **Turn**,
so its chest faces the camera of the hero selection screen; **What you get**
says by how much it was turned. For a hero whom that screen's map places leaning
by more than 5 degrees, the turn also stands the pose upright.

Some clips cannot be taken: additive clips (a lean or a layer the game adds on
top of other clips), and clips the game stores as a single pose (other than the
held menu poses above), with bones sampled in the model's space, with a bone
whose size changes while the clip plays, or with a body bone that has a size of
its own or hangs below a bone that has one. A prop with a fixed size of its own
in the game's clip (shrunk out of sight in a menu pose, for example) is written
as the game has it. The page says why a clip cannot be taken, and a
compiled clip file can still replace them (**Use a compiled clip file
instead**). If the other hero or its animation leaves the game after an update,
the build says so; choose another one on the Motion page.

## The page's other controls

- **Switch all replacements off** keeps your saved replacements but plays the
  game's clips; **Remove all replacements…** removes them (your files stay where
  they are).
- **Animation graph handling** holds the animation policy and the animation
  graph mode. Leave them on their defaults unless a build tells you otherwise.
- **Other saved rows** lists saved replacements the list cannot show, such as a
  clip this hero does not have.
- Saved replacements are used only while project customization is on (Extras).
- Clip replacements are not carried by
  [Make a copy for another hero](PROJECTS.md#make-a-copy-for-another-hero),
  because they belong to the first hero's clips.

## Select screen

![The Select screen page with its numbered drawing, its five boxes and the menu animations](images/select-screen.png)
*Select screen: the small drawing of the hero select screen in the head, the five parts as numbered boxes, and the hero's menu pose playing on your character.*

The **Select screen** page (in the sidebar under More customization, in Simple
and Expert mode) gathers what a mod can change on the game's hero select
screen. In its head is a small drawing of that screen with its parts numbered:
**1** the hero in the scene, **2** the roster picture, **3** the name picture,
**4** the hero tags and **5** the ability pictures. The five boxes under the head
carry the same numbers; click a box, or the part in the drawing, to open it. Opening the page or
selecting a part never changes your project.

- **Menu animations** lists the clips the game's menu animation graph plays for
  this hero: the poses it plays once and holds (hero select) and the moving
  ones (hero info, shop). A hero has only the ones the game gives it; an
  animation the game is not known to show on any screen is listed only while
  your project replaces it. Each is replaced exactly as on the Motion page, with
  the same player and the same three ways.
- **Roster picture** is the hero's picture in the hero grid on the left of the
  screen. Replace it with a picture of your own as in Extras → Icons (drop a file,
  choose how it fits). The normal, gloat and injured card pictures stay in
  Extras → Icons.
- **Name picture** is the lettering of the hero's name. Replace it with your own
  SVG file: it is written on its own page (moved so that the page starts at
  0 0) for every language of the game. The game fits the page into the name's
  area, keeping its shape and centering it: a wide, flat picture is drawn wide
  and low, a tall one narrow, and only the page's shape counts, not its
  numbers. When the SVG is made only of paths and basic shapes, with colors
  and strokes set on the elements themselves, the page is cropped to the
  shapes, so the name is drawn as large as the area allows. Otherwise (a style
  sheet, classes or `style` attributes, transforms, filters, markers, text, or
  a frame or background drawn along the page's edge) the page is kept as it
  is, and empty margins around the lettering make the name smaller: to draw
  the name larger, make the page fit the lettering closely. Draw the lettering as
  vector shapes (text turned into paths): the game does not draw a picture
  inside the name picture, so an SVG that holds an embedded or linked picture
  is refused. No scripts, no links to other files, no animation; at most 2 MB.
  You can choose a PNG instead: the app traces its lettering (by transparency
  when at least a tenth of the picture is transparent, otherwise by brightness)
  into plain paths in one color, the lettering's own, and keeps that SVG in its
  own folder, so the PNG can change or move afterwards. A PNG over 4096 pixels
  on its longer side is traced at that size, with a notice; one over 64
  megapixels or 512 MiB is refused.
  Under **How the picture sits in the name area** choose one of four ways,
  each shown with a small drawing of the result:
  - **Fit** (the default, as above): the whole drawing as large as the area
    allows.
  - **Fill**: the drawing covers the whole area; what sticks out at the sides
    or at the top and bottom is cut off.
  - **Stretch**: the drawing pulled to the area's shape (lines running across
    the stretch get thicker).
  - **As drawn**: your own page with its margins, not cropped.

  For Fit and As drawn, **Size** (from 30 %; past 100 % the hero's name area
  grows with the picture, in its shape, up to the largest area the game's box
  holds, and **Name area** below makes the area larger or moves it)
  and **Place**
  (nine points: a corner, the middle of a side or the center) draw the picture
  smaller or move it inside the area; Fill and Stretch always cover the whole
  area, so these are grayed out for them. When a picture is drawn smaller or
  placed to a side, shapes that reach beyond your page's edge can become
  visible, because the page gets larger than your own. The area is the hero's
  own (the game gives some heroes a taller one), read from the game's files for
  the page's preview and when the mod is built; when they cannot be read,
  500 × 160 is used and the page says so. The preview draws the area as a box
  of that shape with the picture as the build writes it, and the tags and
  ability icons under it (a drawing, not the game's screen). A picture the app
  cannot measure (one with text, a style sheet, classes, `style` attributes,
  transforms, filters, masks, markers, patterns, reused shapes (`use`) or a
  drawing program's own data) is drawn as it is, with its own margins, whatever
  way is saved: Fit, Fill and Stretch are grayed out, and Size and Place still
  work. To use them, turn text into shapes, apply the transforms and save as
  plain SVG in your drawing program. Fill, Stretch, a smaller size and a place
  change only your own picture: every other mod and the game's own names stay
  as they are.
- **Hero tags** are the three short words under the hero's name. Type your own
  (up to 24 characters each); an empty field keeps the game's text, shown faded,
  and **Use the game's text** puts it back. Nothing is written until **Save**.
  The same text is written for every language of the game. The tag words of
  all your mods from this app show together, from one shared hero tags file
  the app writes at every install (for the same hero, the mod installed last
  wins); a mod from elsewhere that changes the hero text does not show its text
  while that file is installed. After a game update, or whenever the file is
  out of date, this part and Installed mods offer **Rebuild the tags file**. Under **Colors**, **Tag background**, **Tag words** and
  **Ability icons** each take a color of your own (the game's is shown beside
  it; **Game color** puts it back); the same shared file carries them, and a
  notice says when the words may be hard to read on the background.
- **Ability pictures** are each ability's own picture, at its place 1 to 4 in
  the ability bar. Choose an ability and replace its picture as in
  Extras → Icons. A hero shows only the pictures the game's data names for it.
  Other pictures an ability uses, the background behind the hero and the stat
  icons stay in Extras → Icons.
