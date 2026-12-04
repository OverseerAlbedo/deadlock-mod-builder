# Prepare model: Shape keys

Shape keys are saved shapes of a mesh, such as a smile or closed eyes. The game
never moves shape keys during a match, so one shape is baked into your model.
This tab shows only when your model has shape keys.

![Prepare model on the Shape keys tab with Choose an expression and the face in the 3D view](../images/handbook-prepare-shape-keys.png)
*The Shape keys tab: Choose an expression, the keys in their groups with three of them moved, and the face following the sliders.*

## Which shape is kept

You must choose one:

- **Keep the saved shape (static)**: the shape as it is saved in your file.
- **Use the base shape (static)**: the shape with no shape key applied.
- **Choose an expression (static)**: a slider for each shape key, so you can
  set a smile or closed eyes. It starts from the base shape.

The tab shows the choice: **Expression**, **Saved shape** or **Base shape**. It
says **Needs your choice** until you pick one, and in Simple mode the page then
opens on it. **Clear this choice** takes it back.

## Choose an expression

The list has one row for each shape key: its name, the name saved in your file
in small letters beside it, a slider and a number.

- Names in your language come from the app's word list. A name the list does
  not know keeps the file's own name.
- The keys are grouped as **Brows**, **Eyes**, **Mouth** and **Other**. For a
  model made with MMD Tools the groups are the panels saved in your file;
  otherwise the app groups a key by its name. The chips above the list show one
  group, or **All**.
- Search finds a key by either name.
- **Changed only** shows the keys that are not at 0, with their count.
- **Reset all** puts every key back to 0. The button at the end of a changed
  row puts that key back to 0.

The list has its own box, so a model with many shape keys does not make the
page long: scroll the box, and each group's heading stays at the top.

If the expression names shape keys your model does not have (for example after
you chose another model file), a line counts them with **Remove them**.

## The 3D view on this tab

The 3D view shows **Your model**, and its face follows every slider at once.
**Face** turns the view to the head; **Whole model** shows the body. Before the
model is loaded, the view offers to load it; the sliders work without it.

**Joint check** shows the shape saved in your file, and **Result** shows the
prepared model with the shape it was prepared with: only **Your model** follows
the choice and the sliders. Click **Prepare model** to bake the new shape.

> **If it goes wrong**
>
> - Preparation stops because the model has shape keys: choose one of the three
>   choices above, then click **Prepare model** again.
> - The guide explains shape key handling with the other things the app handles
>   in a model file: [Scene objects](../MODEL_PREPARATION.md#scene-objects).
