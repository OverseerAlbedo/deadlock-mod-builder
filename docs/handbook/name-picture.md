# Select screen: Name picture

On the hero select screen, the hero's name is a picture, not text. The box
**Name picture** (part 3 of the [Select screen](select-screen.md) page) puts
your own picture there.

![The Name picture part with a picture chosen and Fit selected](../images/handbook-name-picture.png)
*Name picture: Fit chosen, the Size slider and the Place picker, and the name area drawn to scale above the tag boxes.*

## Use your own picture

1. Open **Select screen** and click the box **Name picture**.
2. Drop an SVG or PNG on **Drop your SVG or PNG here**, or click **Choose
   file**.
3. Compare **Original** and **Your replacement**.

Your picture is used for the name in every language of the game.

### An SVG

The SVG must be made of shapes only: turn text into paths in your drawing
program. A picture inside the SVG, scripts, links to other files and animation
are refused. At most 2 MB.

### A PNG

A PNG is traced into vector shapes when you choose it. The lettering is found
by its transparency (or, without transparency, by its brightness) and drawn in
one color. The app keeps the traced result, so you can move or change the PNG
afterwards. Choose it again to trace it again.

## How the picture sits in the name area

Under **How the picture sits in the name area**, choose one of four ways:

- **Fit**: the whole drawing, as large as the area allows (the default).
- **Fill**: covers the area; what sticks out is cut off.
- **Stretch**: pulled to the area's shape.
- **As drawn**: your page as it is, with its margins.

With **Fit** and **As drawn** you can also set:

- **Size**: from 30%. Up to 100% the picture grows inside the game's name
  area. Past 100% the name area grows with the picture, in the picture's
  shape, up to the largest area the game's box holds; the hint under the
  slider says that size. Beside the hero badge the game may squeeze the
  name a little narrower.
- **Place**: one of nine points, such as **Top left**, **Middle** or
  **Bottom**.

## The name area: larger or moved

**Name area** shows the hero's name area to scale, with your picture as the
build writes it and the tag boxes and ability circles under it. Make the area larger or move it in three ways that set the same
values:

1. A ready-made area: **Game's area**, **Taller**, **Larger** or **Lower, to
   the right**.
2. The drawing: drag the top edge or a top corner to make the area larger;
   drag inside it to move it. Arrow keys move it by 10; with Shift they make it
   larger or smaller.
3. **Fine-tune the numbers**: **Height**, **Width**, **Up or down** and **To
   the right**, each with the game's own value under it.

The game draws the name in a box beside the hero badge, so the width and the
move to the right together end at that box's width. At that edge the game
squeezes the name smaller; it does not cut it off. Moved down, the name goes
under the tags, which the game draws on top. For a hero whose name the game
fades toward its right end, the drawing shows the fade.

The name area is written into the app's own file for every hero (see
[Installed mods](installed-mods.md)). If another mod with a lower number
also changes the game's style files for the hero's name, Installed mods says
so: the game reads that mod's copy and your name area does not show.

## When the picture cannot be measured

If the page says "The app cannot measure this picture", only **As drawn**
works. The SVG has text, styles, transforms, effects or a drawing program's own
data in it. Turn text into shapes, apply the transforms and save as plain SVG.

## Good to know

- Empty margins around your artwork are cropped when the SVG is made only of
  plain shapes, so the name is drawn as large as the area allows.
- **Include in build** pauses the picture; **Remove replacement** takes it out.
- Build and install the mod again after a change.
- **File not found** means your file was moved, renamed or deleted: choose it
  again. **Changed by a game update** means the game's own name picture is a new
  one: compare the two, then click **Keep my replacement** or choose another.
- When the page shows **Cannot be replaced yet**, this copy of the app does
  not write name pictures; the game's own picture is shown so you know where
  the name comes from.

> **If it goes wrong**
>
> - See [The name picture is drawn as it is](../TROUBLESHOOTING.md#the-name-picture-is-drawn-as-it-is).
