# Which choice: Moving parts and cloth

Hair, skirts, capes and tails can swing in the game. This page helps with the
three choices that decide how: the physics mode, the part type and the
movement.

## 1. The physics mode

![Physics & preview on the Physics mode tab](../images/handbook-choose-physics-mode.png)
*Physics mode: the three choices, with Automatic secondary motion chosen.*

On **Physics & preview → Physics mode**:

| Mode | What moves | Take it when |
| --- | --- | --- |
| **Preserve original physics** | The hero's own hair and cloth, which moves only parts on the hero's own cloth joints. Your model's own hair and clothes stay still. | Your model has no loose parts, or you want them still. |
| **Automatic secondary motion** | Your model's hair, ears, tail and clothes, with movement the app makes. | Your model has hair, a skirt, a cape or a tail. Most models. |
| **Replacement cloth setup** | A tested hair and cloth setup made for your model. | You have such a setup. Rare. |

The short answer: take **Automatic secondary motion** when your model has
anything that should swing.

## 2. The part type

The app gives each part a type on **Physics & preview → Moving parts**. Change
it when the part moves like the wrong thing:

- Hair that flies too much: is it set to **Streamer / ribbon**? Take **Hair**.
- A skirt panel that folds sharply: try **Long skirt** for a long skirt, **Cloth**
  for a short one.
- A cape or cloak: when it hangs from the chest the app already moves it as a
  **Long skirt**, so its back swings out when running and falling and settles
  when standing. Capes that hang from the waist move as before.
- A halo, hat, hairpin or anything hard that should not swing: take
  **Rigid — follows its bone**.
- A charm on the gun: **Charm (light swing)**.

## 3. The movement

Each part also has a **Movement**: **Automatic for this part**, **Balanced**,
**Stiffer** or **More movement**. Then the **Fine-tune** sliders apply to the
whole type. Start with the part's Movement; use the sliders for the finer
change.

## A good order

1. Choose **Automatic secondary motion**.
2. Play **Run** and **Jump** in the **Movement** preview.
3. Fix a part that moves like the wrong thing with its **Part type**.
4. Make a whole type stiffer or freer on **Fine-tune**.
5. **Analyze**, build, and look in a match.

> **If it goes wrong**
>
> - See [Moving parts do not move](../TROUBLESHOOTING.md#moving-parts-do-not-move)
>   and [Physics](../TROUBLESHOOTING.md#physics).
> - The guide explains each type in [Part types](../MODEL_PREPARATION.md#part-types).
