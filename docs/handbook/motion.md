# Motion

The **Motion** page plays the hero's animations on your character and replaces
them. An animation is called a clip. The page is in the sidebar under **More
customization** in **Expert** mode.

The hero's menu-screen animations are on the
[Select screen](menu-animations.md) page instead.

![The Motion page with a clip playing on the character](../images/handbook-motion.png)
*Motion: a run clip playing on the character, the list of animations and the clip's card.*

## Find and play a clip

1. Open **Motion**. The page reads the hero's animations from the game. The
   player is on the left and the list **Animations** beside it; the card of the
   chosen clip is on the right, or below them in a narrower window.
2. Pick a group: **Movement**, **Jumping and falling**, **Weapon**,
   **Abilities**, **Hits and deaths**, **Emotes and other**. Or type in
   **Search animations…**.
3. Click a clip. The **Clip player** plays it on your prepared character.
4. Use **Play**, **Pause**, **Speed** (1×, ½×, ¼×), **Repeat preview** and the
   time slider. Marks on the time bar are the clip's events, such as sounds and
   footsteps.

The player needs your prepared model (step 2). Click **Show my character**.

## Replace a clip

The clip's card has three tabs, one for each way to make the replacement. In
the two tabs that make a clip from an animation, numbered steps take you
through it.

### A compiled clip file

Drop a compiled clip (`.vnmclip_c`), or a `.vnmclip` that names your animation
DMX, or click **Choose a file…**. It must be made for this hero's skeleton,
with the same length, events and travel as the game's clip: only the poses may
differ. **Does it fit the original?** lists the checks.

### Make it from my animation

Animate your prepared character in Blender (or save it from another program as
FBX or glTF).

1. Under **Animation file**, click **Choose file…**, or **Use my model's own
   file**.
2. Under **Animation**, pick the animation in the file.
3. **How it plays**: fit it to the clip's length, or play a part at its own
   speed. Under the chosen way, **Blend the end into the start** blends the last
   part of your animation into its start, so a repeat has no jump.
4. Choose **Stay in place** (on: the game moves the hero itself) and which bones
   follow your animation.
5. The app makes the clip with Blender.

The clip keeps the game's length, events and travel, so it always fits.

### A game animation

Take the move from an animation the game already has.

1. **Animation**: choose whose animation to take, the hero's **own** or
   another hero's, then the animation. For another hero, the same move is
   suggested first.
2. **Arms and hands** (another hero only): from the other hero, or the hero's
   own.
3. **How it plays**: fit it to the clip's length, or play a part at its own
   speed.

It keeps the game's length, events and travel, so it always fits.

## Compare

The player's switch shows **The game's clip**, **Your clip** (**Your
animation** for one made from your animation, **Yours** for a game animation),
or **Both** (yours, with the game's clip as a see-through figure).

## Good to know

- **Include in build**, at the top of the clip's card, pauses a replacement.
- **Switch all replacements off** and **Remove all replacements…** are at the
  top of the page. They do not touch the menu-screen clips.
- A row says **Replaced** when all is well. **Make again** means your animation
  file, or something else the clip is made from, changed since: open the clip
  and click **Make it again**. **File not found** means your file was moved,
  renamed or deleted, and **Does not fit** that the build would stop there.
- A clip you save again in another program shows when you come back to the app.
- **Other saved rows**, under the list, holds what the list cannot show, such
  as a clip this hero does not have after you changed the project's hero.
- A clip other heroes play too is marked **Also used**, with their names: your
  replacement shows on them as well (see
  [Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero)).
- A project holds up to 128 clip replacements.
- **Animation graph handling** at the top of the page: leave it on its defaults
  unless a build tells you otherwise.
- **Open Build & install** in the bar at the bottom takes you to the build.

> **If it goes wrong**
>
> - See [A clip does not fit](../TROUBLESHOOTING.md#a-clip-does-not-fit).
> - The full details are in [Motion: the hero's animations](../MOTION.md).
