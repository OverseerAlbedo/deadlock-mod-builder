# Select screen: Menu animations

On the hero select screen and other menu screens, the hero stands in a scene
and moves or holds a pose. The card **Menu animations** (part 1 of the
[Select screen](select-screen.md) page) replaces that animation.

![The Menu animations card with the clip player and the clip card](../images/handbook-menu-animations.png)
*Menu animations: the menu screens on the left, the player in the middle and the clip card below.*

## How it works today

1. Open **Select screen**. The card lists the hero's menu animations, for
   example "Menu screen: hero select". Held poses are listed first.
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
animation", "Your clip file"), and a badge when it is replaced, off or does not
fit.

## How it plays

A replacement made from your animation or taken from a game animation can
play at its own length on the places a player sees. The clip card then shows
**How it plays**, with only the ways that suit where the game plays the clip:

- **As the game plays it** (the default): your animation is fitted to the
  game's clip, as before.
- **Play once, then stop at the end**: while the hero is hovered on the hero
  selection screen, or at the moment the hero is picked.
- **Hold one moment**: while the hero is hovered. Choose the moment with the
  slider; the hero holds that pose.
- **Loop**: in the shop during a match.

The bar under the choice shows your whole animation, the game's own length and
the held moment; dragging its slider moves the player. The game never loops
while the hero is hovered, and at the moment of the pick the game's own
animation goes on afterwards.

A game animation held or played once while the hero is hovered also has
**Turn**: **As the animation is made**, or **Towards the camera**, which turns
the pose so its chest faces the camera of the hero selection screen. A small
drawing seen from above shows the turn.

Your own animation on a pose the hero holds while hovered has **Height of your
pose**: **Head where the hero's is** (the default, where the screen's camera
looks) or **Feet where the hero's are**, then **Higher or lower** (up to 48 in
either way). Some heroes stand on something in their menu scene: choose the
feet, or move the pose, when yours floats or sinks. With **Only the bones my
animation moves** and an animation that does not move the hips, the body stays
where the hero's is: these rows are greyed and say why.

## Good to know

- A one-frame pose is held still by the game, and by the player.
- The menu animations show while the hero is hovered on the hero selection
  screen, at the moment the hero is picked, and in the shop during a match.
- A mod built with an earlier version that holds a clip made from your
  animation needs a new build before it is installed again.

> **If it goes wrong**
>
> - A clip is marked **Does not fit**: see
>   [A clip does not fit](../TROUBLESHOOTING.md#a-clip-does-not-fit).
