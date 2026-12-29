# Select screen: Menu animations

On the hero select screen and in the shop during a match, the hero stands in a
scene and moves or holds a pose. The box **Menu animations** (part 1 of the
[Select screen](select-screen.md) page) replaces that animation.

![Menu animations with the clip player, the list and the clip card](../images/handbook-menu-animations.png)
*Menu animations: the player on the left, the list of menu screens in the middle and the clip card on the right.*

## How it works today

1. Open **Select screen** and click the box **Menu animations**. It lists the
   hero's menu animations, for example "Menu screen: hero select". Held poses
   are listed first.
2. Click one. The player shows it on your character, and the clip card shows
   how to replace it.
3. Choose how the replacement is made:
   - **A compiled clip file**: a clip made for this hero's skeleton.
   - **Make it from my animation**: your own animation from a Blender, FBX or
     glTF file.
   - **A game animation**: an animation the game already has, one of the
     hero's own or another hero's. For example, a melee hit as the select
     screen pose.
4. Look at it in the player: **The game's clip**, **Your clip** (**Your
   animation** for one made from your animation, **Yours** for a game
   animation) or **Both**.

The clip card works exactly as on the [Motion](motion.md) page. That page
explains each way in detail.

Each row shows what it holds now ("The game's own pose", "Made from your
animation", "Your clip file"), and a badge when it is replaced, off, does not
fit, has to be made again or its file is not found.

## Game view

For an animation of the hero selection screen (hovered or picked), the player
has **Free view** and **Game view**. **Game view** shows your character from
that screen's own camera, in a picture the shape of a 16:9 screen. Where the
camera stands, where it looks and how wide it sees come from the game's files
for this hero. The left side fades as in the game, and a dashed box marks
where the hero grid lies. Use it to see whether a pose faces the camera, and
whether an animation that travels leaves the picture.

The view cannot be turned in **Game view**. The game also sways its camera a
little with the mouse, and a screen of another shape shows more or less at the
sides. The shop has another camera, so the choice
is offered for the hero selection screen only. For a hero whose camera is not
found in the game's files, **Game view** is grayed.

## How it plays

A replacement made from your animation or taken from a game animation can
play at its own length on the places a player sees. **How it plays** on the
clip card then also lists the ways that suit where the game plays the clip:

- The default keeps the game's length: **Fit it to this animation's length** or
  **Play a part at its own speed**.
- **Play once, then stop at the end**: while the hero is hovered on the hero
  selection screen, or at the moment the hero is picked.
- **Hold one moment**: while the hero is hovered. Choose the moment with the
  slider; the hero holds that pose.
- **Loop**: while the hero is hovered on the hero selection screen, and in the
  shop during a match. The game plays the hovered clip once, so the mod then
  also carries a copy of the hero's menu file from the game with that one
  clip set to repeat: build the mod again after a game update that changes
  that file. A clip the game also plays at the moment the hero is picked
  repeats only while hovered. Where the game stores the hover pose as a
  single frame, a game animation can also play once or loop there.

The bar under the chosen way shows your whole animation, the game's own length and
the held moment; dragging its slider moves the player. At the moment of the
pick the game's own animation goes on afterwards.

A game animation held, played once or looped while the hero is hovered also has
**Turn**: **As the animation is made**, or **Towards the camera**, which turns
the pose so its chest faces the camera of the hero selection screen. **What you
get** says by how much the pose was turned. The game places some heroes leaning
on that screen: there **Towards the camera** also stands the pose upright, and a
pose left as the animation is made leans as the hero does.

Your own animation on a pose the hero holds while hovered has **Height of your
pose**: **Head where the hero's is** (the default, where the screen's camera
looks) or **Feet where the hero's are**, then **Higher or lower** (up to 48 in
either way). Some heroes stand on something in their menu scene: choose the
feet, or move the pose, when yours floats or sinks. With **Only the bones my
animation moves** and an animation that does not move the hips, the body stays
where the hero's is: these rows are grayed and say why.

## Good to know

- A one-frame pose is held still by the game, and by the player.
- The menu animations show while the hero is hovered on the hero selection
  screen, at the moment the hero is picked, and in the shop during a match.
- The game holds a hero's cloth still on its menu screens. When your project
  keeps the hero's own model and a menu animation you replaced moves the
  body, loose parts such as straps, hair or coat tails would stay where they
  were. So the mod then also carries a copy of the hero's own model from the
  game with that one setting changed, and the cloth keeps moving; the
  animation's card says so. This makes the mod a few megabytes bigger. Build
  it again after a game update that changes the hero, and do not use it
  together with another mod that replaces that hero's model. The switch on
  the card turns this off, and the card then says that the cloth can stay
  behind. In a match the cloth moves as usual either way. One held moment
  carries no model. A build that makes the motion of your replacement
  model's moving parts keeps their cloth moving there by itself.
- A mod built with an earlier version that holds a clip made from your
  animation needs a new build before it is installed again. So does one that
  moves a menu animation of a hero with cloth, unless you switch the cloth
  choice off on the animation's card.

> **If it goes wrong**
>
> - A clip is marked **Does not fit**: see
>   [A clip does not fit](../TROUBLESHOOTING.md#a-clip-does-not-fit).
