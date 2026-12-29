# Prepare model: Fit & review

This tab says how your model is fitted to the hero. The defaults suit most
models, so you can prepare without changing anything. Come back here when
something looks wrong in the game.

Every change here needs **Prepare model** (or **Prepare model again**) before you see
it.

![Fit & review with the Proportions group open](../images/handbook-fit-and-review.png)
*Fit & review, Proportions: Preserve source proportions chosen, with its two Arms rows.*

## The groups

The row of small boxes at the top opens one group at a time. Each box shows the
current choice. A group's choices are cards with a small drawing of what they
do; the ones you rarely need are under **Less used**.

| Box | Heading | What it decides | Help with the choice |
| --- | --- | --- | --- |
| **Proportions** | **Model fitting** | Your model's own body shape, or the hero's, whose arm lengths, and the Character size. | [Model fitting](choose-model-fitting.md), [Own arms](choose-own-arms.md) |
| **Feet** | **Feet on the floor** | How the soles reach the floor. | [Feet on the floor](choose-feet-on-the-floor.md) |
| **Legs** | **Leg joints** | Where the hips, knees and ankles go, and Smoother hips (recommended; the box shows whether it is on). | [Leg joints](choose-leg-joints.md) |
| **Arms & hands** | **Arm skinning** | Arm weights, arm alignment and fingers. | See below |
| **Face in the game** | **Face in the game** (Beta) | Whether the mouth and eyes follow the hero's. | See below |

**Face in the game** shows only for a model with its own skeleton. Which shape
of your model is kept is chosen on its own tab:
[Shape keys](prepare-shape-keys.md).

## Arms & hands

- **Smooth twist weights (reference style)** or, under **Less used**, **Keep
  mapped source weights**: how arm movement spreads over the hero's twist
  bones. Take the first.
- **Bend fingers like the hero (recommended)**: the hero's grip closes your
  model's fingers around the gun.
- **Maximum skin influences**: leave it at 4.

With **Arms fitted to the hero** (under Proportions) two more switches show:

- **Align arms to hero joints (recommended)**: puts the shoulders, elbows and
  wrists on the hero's. Turn it off only to keep your arm lengths (elbows can
  then clip).
- **Put finger joints on the hero's (recommended)**: fingers bend at the
  hero's knuckles and wrap the gun.

With **Your model's own arms** they do not apply: your model keeps its own arm
lengths and finger joints, and one line says so.

## Face in the game (Beta)

This group says what can move on your model's face during a match. It carries
the label **Beta**: it may not look right on every model. Everything in it is
off until you tick it.

- **Mouth**: tick **Mouth follows …'s jaw** (with your hero's name). Your
  model's jaw bone then moves with the hero's jaw. The mouth opens only if your
  model's lips follow its jaw bone. On some models the jaw bone holds only the
  chin: then the chin moves and the lips stay shut. The row measures this with a
  shape key that opens the mouth and says **Moves the chin only** when the lips
  do not follow and something moves the jaw (the hero's animations or the
  app). Without such a shape key it says that it could not check.
- **Eyes**: tick **Eyes follow …'s eyes**. Your model's eye bones then move
  with the hero's eyes.
- **Blink**: the upper eyelids close now and then. Set how often, how long and
  how far they close.

The app finds your model's jaw, eye and eyelid bones by their names and shows
them under each row; you can pick another bone.

Each row says whether it works for your hero:

- **Works in the game**: the hero's own animations move this part, so yours
  moves too.
- **Not moved by** the hero's animations: the hero has the bone, but no
  animation moves it. Your model's part stays as it is.
- **Not measured for** the hero: the app does not know how far it moves; it
  moves wherever the hero's animations move it.
- **Nothing to follow**: the hero has no such bone.
- **Only in animations the app makes**: the blink. The hero's own animations
  never blink, so a blink is added only to animations made from your own
  animations on the **Motion** page (Expert), and only for heroes with eyelid
  bones of their own.

The mouth does not follow talking. **Shape keys during a match** always says
**Stays as the expression**: the face keeps the shape chosen on the
[Shape keys](prepare-shape-keys.md) tab.

A change here needs a new conversion.

### Movement the app adds (Abrams)

On Abrams the app can also move the face in his own animations, which
otherwise leave it still:

- Under **Mouth**, tick **The app moves the mouth**: the mouth opens a little
  now and then. **How far the mouth opens** sets it in degrees. If your
  model's lips do not follow its jaw bone, choose its open-mouth shape key under
  **Mouth from your model's shape key**: the points it moves then follow the
  hero's jaw, and the jaw bone's hold on the chin goes back to the head, so the
  chin stays in place. It is an approximation: the lower lip opens, the upper
  lip stays, and the inside of the mouth may not follow. It is made for **How far
  the mouth opens**, so changing that or the shape key needs a new conversion.
- Under **Eyes**, tick **The app moves the eyes**: the eyes look around a
  little now and then. **How far the eyes move** sets it in degrees.
- **Blink** then works in his own animations too. If your model has no
  eyelid bones, choose its blink shape key under **Blink from your model's
  shape key**: the app makes the nearest blink it can from it. Only the upper
  lids move, and up close the lid turns as one piece, so its edge can cut a
  little into the eye or leave a gap at the corners. The lid turns about the
  hero's own eye: where your model's eyes sit higher or wider than his, it
  closes only part of the way and slides forward a little. For this blink **How
  far the lids close** starts at 60 degrees, the most it allows; a smaller value
  closes it less. Choosing it needs a new conversion.
- After **Prepare model**, if your character's eyes sit more than 5 inches from
  his, the **Eyes** and **Blink** rows show **Not used** with the distance,
  unticked and grayed. **Prepare model** then converts the model once more with
  the eyes and lids following the head, so a far fit takes one more pass, and
  the build leaves out the eyes the app moves and the blink; the mouth still
  moves. The two rows stay so until the next **Prepare model**, whatever else
  you change. Your choices are kept: once a later preparation
  brings the eyes nearer, the rows are as you left them.

A part the app moves says **Moved by the app**. These are build choices: a new
build is enough. What to expect: while he moves, the face moves less than when
he stands still, because most of his movement animations are too short for a
calm movement, and a blink can show as half a blink. A mod that replaces
Abrams's animations cannot be used together with this, and the mod grows by
about 3 MB. For every other hero the rows stay as described above.

![Fit & review with Face in the game open and the Eyes row ticked](../images/handbook-face-in-the-game.png)
*Face in the game (Beta): the Mouth, Eyes and Blink rows with their states, the eye bones found by name.*

## Last conversion

After preparing, **Last conversion** at the left of the bar at the bottom says
what the fit measured. With **Legs** open it is how far the knees are from the
hero's and how long the thighs and shins became; with **Proportions** or
**Arms & hands** open and own arms, how wide the shoulders are.

## The buttons

They are in the bar at the bottom. While the prepared model is in use and
nothing changed, they are on the card **What Prepare model confirms**.

- **Check for problems**: looks for problems without converting. Each problem
  has **Open section**. Some problems have a one-click fix, such as **Refresh
  the matches** or **Use the detected groups**.
- **Prepare model** (on the card **Prepare model again**): prepares with the
  current choices.

**Check for problems** can also suggest a better choice without stopping you,
for example a Leg joints choice when your model's pelvis bone sits away from
its hips, or when the hero's legs are much shorter than your model's while it
keeps its own arms. Its button, such as **Choose it in Fit & review → Legs**, opens the
group.

> **If it goes wrong**
>
> - Knees stretch or shoes go through the floor: see
>   [Knees stretch or the feet sit in the floor](../TROUBLESHOOTING.md#knees-stretch-or-the-feet-sit-in-the-floor).
> - The long explanation of each choice is in the guide's
>   [Fitting choices](../MODEL_PREPARATION.md#fitting-choices).
