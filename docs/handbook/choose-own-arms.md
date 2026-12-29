# Which choice: Own arms

Your character's arms may be longer or shorter than the hero's, and its
shoulders wider or narrower. There are two ways to fit them.

The choice is on **Prepare model → Fit & review → Proportions**. It shows as
**Arms**, inside the **Preserve source proportions** card, while that card is
chosen. **Match hero proportions** does not use it.

![Fit & review with the Arms rows of Preserve source proportions](../images/handbook-choose-own-arms.png)
*The two Arms rows of Preserve source proportions, Your model's own arms marked default.*

## The two ways

### Your model's own arms

Your model keeps its own shoulder width, arm lengths and hands. The hands follow
the hero's hands, so:

- guns sit in your model's palms;
- guns are put away when the hero puts them away;
- the arms bend to reach the hands from your model's own shoulders.

Its fingers keep their own joints and bend as the hero's do. Because your arms
are not the hero's length, a small gap can show at the wrist in deep bends.

This is the default for new projects.

### Arms fitted to the hero

The shoulders, elbows and wrists are put on the hero's joints. Each arm keeps
its thickness but takes the hero's lengths. The hero's animations fit the arms
exactly; the arms can look longer or shorter than in your file.

With this choice, **Arms & hands** shows **Align arms to hero joints** and
**Put finger joints on the hero's**. With your model's own arms they do not
apply, and Arms & hands shows one line instead.

## The short answer

- Keep **Your model's own arms** (the default) when you want your character to
  look as in your file.
- Take **Arms fitted to the hero** when the hands should match the hero's
  animations exactly, or when the wrist gap shows too much in game.

## The default for new projects

**Settings → General → Arms for new models** sets which arms a model gets the
first time it is checked in a project. The row with the word **default**
follows it. Projects you already have keep their own choice. A project saved
before this choice existed keeps the arms fitted to the hero; Fit & review then
says that your model's own arms are recommended.

## When the app fits the arms to the hero instead

Your model's own arms cannot be chosen when:

- your model has no skeleton of its own;
- the hero has a very long arm, or arms of uneven length;
- the project uses a tested cloth setup for this hero (**Replacement cloth
  setup** on Physics & preview).

A line under the Arms rows says why. In rarer cases the reason only shows after
**Prepare model**: your model's hands could not reach the hero's hands in its
animations (a hand stayed more than 4 inches away), the hero's animations
could not be read, or the own arms could not be made from your model. The app then prepares the model with its arms
fitted to the hero and says so in the same place. Your choice stays saved.

## After changing it

Click **Prepare model** again. The change needs a new conversion. With your
model's own arms and **Proportions** open, **Last conversion** in the bar at the
bottom says how far apart your model's shoulders are, and the hero's.

Moving parts that hang from the arms (sleeves, ribbons) follow your model's own
arms. A cloak that hangs from the arm far below the hand is carried by the
chest instead.

> **If it goes wrong**
>
> - The hands miss the gun, or the arms clip: try the other way, prepare again
>   and look in game.
> - The long explanation is in the guide's
>   [own arms](../MODEL_PREPARATION.md#arms-your-models-own-arms)
>   section.
