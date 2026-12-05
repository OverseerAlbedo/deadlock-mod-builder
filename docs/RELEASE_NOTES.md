# Deadlock Mod Builder 0.15.1

A smaller release after 0.15.0. Hair, tails and other moving parts no longer stay behind when a menu animation moves the hero on the selection screen, **Mesh mapping** can switch off single parts of your own model and single pieces of a gun kept whole, the hero's **name area** on the selection screen can be made larger or moved, Deadman Danny's jetpack effects no longer float behind a replacement model, and **Step timings** opens on a summary.

## New

- **Mesh mapping → Your model's separate parts**: the pieces of your mesh that are not connected to its body (an ornament on the back, a cape, a hat) each get a **Keep** switch. A part switched off goes from the 3D previews at once, and the build leaves it out together with the materials and pictures only it used.
- **Mesh mapping → The hero's own pieces in this part**: under a hero's gun kept with **Keep original**, each connected piece of the gun has a **Keep** switch. A piece switched off is left out of the build; the rest of the gun stays as it is.
- **Select screen → Name picture → Name area**: make the hero's name area larger or move it, with a ready-made area, a drag on the drawing, or a number each for height, width, up or down and to the right. **Size** now goes past 100 %: the area grows with the picture, up to the largest area the game's box holds. **Installed mods** says when another mod with a lower number also changes the style files for the hero's name, so that your name area does not show.
- **Extras → Effects → Jetpack effects** (Deadman Danny): a box above the effect list with a switch for each effect his abilities draw on his jetpack, and **Turn all on** and **Turn all off**.

## Changed

- **Deadman Danny's jetpack effects are hidden by default with a replacement model.** A replacement model usually leaves his jetpack out, and its fire, thrust, overheat and lockout effects then floated behind the model. Switch them on under Extras → Effects → **Jetpack effects**. A project without a replacement model keeps them as the game has them.
- **Extras → Effects lists every effect a hero's own abilities name**, also the ones only the game's ability records name (a jetpack's thrust, an overheat, a status effect on the targets) and the effect an ability plays on the hero all the time. They sit in their ability's group and can be changed like the others.
- **Step timings opens on a summary**: the total and the result, a bar of where the time went by phase, the five slowest steps, and every step folded by phase. **Full list** shows every step in one table as before.
- **A saved log says when it was saved**: Logs → **Save complete log…** writes the date and time as the first line of the file, and the name the save window offers carries them too.
- **After a game update, Select screen and Extras load the hero's assets again by themselves**, where a preview used to stop with "Preview unavailable" until you clicked **Reload assets**.

## Fixed

- **Hair, tails and other moving parts left behind on the hero selection screen.** With a menu animation that moves the body (a flip on the selection hover, for example), the moving parts kept from your model stayed where they were and stretched in long streaks. The build now writes the game's own menu scene settings that keep their cloth moving, so they stay on the hero. Build the mod again to get it.
- **A hair strand that splits into two long branches** swings like the hair around it; it used to hang almost still. Physics & preview → Moving parts says the part forks into strands that each move as hair, instead of asking you to review it.
- **The 3D view of a model with an 8192 × 8192 picture** loads; it stopped with "Preview texture exceeds 64 megapixels".
- **Select screen → Name picture: the drawing of the name area has the game's proportions.** The hero tags and the ability icons under the name were drawn about half as large as the game draws them.
- **Extras → Effects**: a part outside the hero's folders says who else uses it (other heroes, items, other game effects, or no known user); **Size**, **Brightness** and **Opacity** work on an effect whose drawn parts all lie outside the hero's folders once you include one; the moving preview plays by itself after **Open…**; in the Chinese interface, what a part draws and why it keeps its colors are in Chinese.
- **Help for a replacement picture that was moved or deleted** says so, names where the picture is chosen and says to choose it again or to remove the replacement.

## After updating the app

- **Build a mod with hair, a tail or other moving parts again** to get the selection screen fix and the new movement of forked hair strands.
- **A Deadman Danny mod with a replacement model** is built again before it is installed: its jetpack effects are hidden until you switch them on under Extras → Effects → **Jetpack effects**.
- Going back to 0.15.0: keep a copy of the project with **Save as…** first. The older version may not keep this version's new choices (parts switched off in Mesh mapping, the name area, the jetpack switches) when it saves a project.
