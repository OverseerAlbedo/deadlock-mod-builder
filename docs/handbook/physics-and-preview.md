# Step 5: Physics & preview

In this step you choose how your character's hair, cloth, tails and other
moving parts move, and you watch your character stand, run and jump.

![Physics & preview in Movement with Run playing](../images/handbook-physics-movement.png)
*Physics & preview in Movement: Run playing, the animation tiles under the view and Fine-tune on the right.*

## Choose the physics mode

The tabs are the row of boxes at the top. The first, **Physics mode**, asks "How
should hair, cloth and other parts move?". Choose one:

- **Preserve original physics** (the default when your model keeps no moving
  parts, and with the hero's own model): the hero's own hair and cloth
  movement stays. It moves only parts on the hero's own cloth joints, so your
  model's own hair and clothes stay still. When your model kept moving parts
  in Prepare model, the page says how many stay still and offers **Use
  Automatic secondary motion**, and the Physics row of Build & install shows
  **Needs attention**.
- **Automatic secondary motion** (the default when your model keeps moving
  parts: Prepare model switches it on): the app makes movement for your model's
  hair, ears, tail and clothes. Take this one when your model has such parts.
- **Replacement cloth setup**: a tested hair and cloth setup made for your
  model, set up on the **Tested cloth setup** tab. Rarely needed.

You can change it at any time. The next build uses it. See
[Which choice: Moving parts and cloth](choose-moving-parts.md).

## The other tabs

With Automatic secondary motion:

- [Fine-tune](fine-tune.md): how stiff, heavy and free each kind of part is.
- [Moving parts](physics-moving-parts.md): which parts move, and how.

## See your character

The view on the left has two modes:

- **Still**: your character in 3D, with its gun and colors.
- **Movement**: the hero's own clips played on your character, with the moving
  parts swinging.

1. Click **Show my character**.
2. Switch to **Movement**. If the moving parts were not analyzed yet, the app
   analyzes them first.
3. Pick a clip from the tiles under the view: **Stand**, **Run**, **Back**,
   **Left**, **Right**, **Stop**, **Jump** or **Fall**.
4. **Play** and **Pause** are beside the tiles, or under them in a narrower
   window; **Speed** slows it down to 0.25×. **Moving parts**, under **Show**,
   switches the swinging on or off.

The preview comes close to the game's own cloth, but it is not the game. Always
look at your character in a match.

## When the page asks you to analyze

The moving parts are read by **Analyze**. The page says when that is needed:

- "Moving parts not analyzed yet" or "Your choices changed since the last
  analysis": click **Analyze now**.
- "Mesh mapping needs a choice": click **Go to Mesh mapping** first.

## Labels on the character

With Automatic secondary motion, labels on the character name each kind of
moving part. Click one to open it on **Fine-tune**. Untick **Moving part
labels** under the view's **Show** to hide them; they stay hidden in
**Still** and in **Movement** until you tick it again.

## Next

Click **Continue to Build & install →** in the bar at the bottom.

> **If it goes wrong**
>
> - Parts do not move: see
>   [Moving parts do not move](../TROUBLESHOOTING.md#moving-parts-do-not-move).
> - Movement in game differs from the preview: see
>   [Physics](../TROUBLESHOOTING.md#physics).
> - The view stays empty: see
>   [The 3D view stays empty](../TROUBLESHOOTING.md#the-3d-view-stays-empty).
