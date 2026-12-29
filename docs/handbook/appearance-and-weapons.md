# Step 3: Appearance & weapons

In this step you check how your prepared model looks: its materials and their
images, its face, its gun and its accessories.

![Appearance & weapons on the Materials tab](../images/handbook-appearance.png)
*The Materials tab: labels on the character, the list with each material reviewed, and one material open on the right.*

## The 3D view

The view on the left shows your model.

1. Click **Load preview** (it loads by itself when **Load 3D previews
   automatically** is on in Settings).
2. Drag to turn, right-drag to move, scroll to zoom.
3. **Show**, beside the view or under it in a narrower window, switches between
   **Solid**, **Textures** and **Skin weights**. **Skeleton**, **Wireframe**
   and **Material labels** show or hide those.

The view does not show the game's lighting or cloth movement.

## The tabs

The tabs are the boxes under **You set**. Each shows its state, such as how many
materials still need review or what your character holds.

### Materials

A material is the surface of one part of your model, with its images (base
color, normal map and the like). The app finds the images by itself.

1. Click a material in the list, or a part of the character.
2. Look at its images under **Images**: **Base color**, **Normal**,
   **Roughness**, **Metalness**. Where several images were found, pick one.
3. Tick **I have reviewed this material choice**.
4. Click **Next to review →** to go on.

When every material looks right, **Accept all** takes them all at once. If the
images were not found, set the **Texture folder** at the top of the page and
click **Analyze materials**. When an image you chose is no longer on the disk,
its material and its field say **File not found**.

An open material has two more parts beside **Images**. **Surface** sets how it
is made (for example the **Surface preset**: cloth, metal, skin, hair).
**Changes on top** changes roughness, metalness, opacity or glow over the
material. Colors are changed in
[Extras → Colors](colors.md).

### Face

- **Face details**: blush, tears and other layers your model keeps hidden until
  an expression shows them. They stay hidden unless you show them here.
- **Static expression**: bake one expression into the model with the shape
  key sliders. The shape keys are chosen on
  [Prepare model → Shape keys](prepare-shape-keys.md).

### Gun

The same choices as [Prepare model → Gun](prepare-gun.md): use your gun, keep
the hero's, or hold both, with the **Gun fit** view, its arrows and its
buttons.
After a change, the note "Your gun changes are not in the model yet." appears:
click **Apply gun changes**. It prepares the model again (about a minute).

### Accessories & props

- **Weapons and accessories**: keep, hide or replace the hero's accessories.
- **Attached props**: put an extra model on one of the hero's bones, with its
  position, rotation and scale.
- **Alternate forms**: a hero's other form uses its own project.

## The menus at the top

The card with your model file at the top of the page has these menus:

- **Model**: replace the model (**Replace…**), read it again (**Analyze
  model**) or import a source package.
- **Mesh options**: automatic splitting of large meshes and the detail levels.
- **Texture folder**: the folder where your images are.
- **Saved inputs** (Expert only): the saved texture folder and how many material
  assignments and model mappings the project holds.

## Next

Click **Continue to Physics & preview →** in the bar at the bottom, or go to
[Step 4: Mesh mapping](mesh-mapping.md) in the sidebar.

> **If it goes wrong**
>
> - The model shows gray or with the wrong pictures: set the **Texture folder**
>   and click **Analyze materials**. See the guide's
>   [Materials and textures](../MODEL_PREPARATION.md#materials-and-textures).
> - The gun points the wrong way: see [Guns](../TROUBLESHOOTING.md#guns).
