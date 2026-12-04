# Select screen: Name picture

On the hero select screen, the hero's name is a picture, not text. The card
**Name picture** (part 3 of the [Select screen](select-screen.md) page) puts
your own picture there.

![The Name picture card with a picture chosen and Fit selected](../images/handbook-name-picture.png)
*Name picture: Fit chosen, the Size slider and the Place picker, and the name area drawn to scale above the tag boxes.*

## Use your own picture

1. Open **Select screen** and find the card **Name picture**.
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

- **Size**: 30 to 100 %.
- **Place**: one of nine points, such as **Top left**, **Middle** or
  **Bottom**.

The drawing below shows the hero's own name area, to scale, with your picture
as the build writes it and the tag boxes under it.

## When the picture cannot be measured

If the page says "The app cannot measure this picture", only **As drawn**
works. The SVG has text, styles, transforms, effects or a drawing program's own
data in it. Turn text into shapes, apply the transforms and save as plain SVG.

## Good to know

- Empty margins around your artwork are cropped when the SVG is made only of
  plain shapes, so the name is drawn as large as the area allows.
- **Include in build** pauses the picture; **Remove replacement** takes it out.
- Build and install the mod again after a change.
- When the card shows **Cannot be replaced yet**, this copy of the app does
  not write name pictures; the game's own picture is shown so you know where
  the name comes from.

> **If it goes wrong**
>
> - See [The name picture is drawn as it is](../TROUBLESHOOTING.md#the-name-picture-is-drawn-as-it-is).
