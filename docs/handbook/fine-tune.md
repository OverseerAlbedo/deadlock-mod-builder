# Physics & preview: Fine-tune

**Fine-tune** sets how each kind of moving part moves: hair, tails, skirts and
so on. It works with **Automatic secondary motion** (see
[Step 5: Physics & preview](physics-and-preview.md)).

![The Fine-tune tab with Hair chosen and Gravity moved](../images/handbook-fine-tune.png)
*Fine-tune with Hair chosen: Gravity moved off Automatic, the part type boxes above.*

## Choose a part type

The boxes at the top are the part types: **Hair**, **Streamers and ribbons**,
**Tails**, **Ears**, **Cloth**, **Long skirts**, **Accessories**, **Breasts**,
**Butt**, **Gun charms**. **Sheets** joins them on a model with cloth made of
many bones side by side.

After an Analyze they stand in two rows. **In your model** holds the types your
model has, each with how many parts. The types under **Not in your model** keep
their values for a model that has them. A dot means you changed it.

## The four sliders

Each slider starts in the middle, at **Automatic**, the value the app picked.
Move it left for less, right for more (down to −100%, up to +100%).

| Slider | Less | More |
| --- | --- | --- |
| **Stiffness** | swings freely | holds its shape |
| **Damping** | keeps swinging | settles faster after a move |
| **Gravity** | floats | hangs and falls |
| **Swing range** | swings less far | may swing further |

To go back: double-click the slider, or click **↺ Automatic**. **Reset …**
resets the whole type.

You can also type a number in the box, such as `37`, `+37%` or `auto`.

## When a slider seems to do nothing

Some joints are held mostly by their travel limit, which keeps them off the
body. The page then says so under the sliders: **Stiffness** changes little
there, and **Swing range** widens the limit.

## The switches

Some types have a switch above their sliders:

- **Breast motion**: on or off, and **Breast movement**: **Automatic bounce**,
  **More movement** or **Stiffer**. The model needs breast bones; see
  [Prepare model: Moving parts](prepare-moving-parts.md). Under the switch,
  **Chest pair found** (green) when the check of the prepared model found a
  chest pair, with the switch on or off, or **No chest pair found** (red) when
  it found none. With the switch off, no breast bone moves, also not a pair
  that came with the model's own physics or a part typed Breast; a pair inside
  another moving part (a garment) moves with that part. A project whose only
  moving parts are breasts then stops at Analyze: turn **Breast motion** on
  (on Prepare model → Moving parts, then **Prepare model** again) or choose
  **Preserve original physics**.
- **Butt motion**: off by default.
- **Gun charm motion**: a light swing for charms on the gun.
- **Ear motion**: on by default; off holds the ears still.

While a switch is off, its sliders do nothing.

## Presets

**Save as preset** keeps your slider values under a name, on this PC.
**Saved presets** applies or deletes one. Presets are kept by part type, so
they fit any model. **Reset all…** puts every slider back to automatic.

## When the change shows

The movement preview shows slider changes at once. The game uses them after
the next **Analyze** and build.

> **If it goes wrong**
>
> - Hair that should stay on the head swings away: see
>   [Physics](../TROUBLESHOOTING.md#physics).
> - The guide explains each part type in
>   [Part types](../MODEL_PREPARATION.md#part-types).
