# Step 2: Prepare model

Deadlock moves a hero with the hero's own skeleton. In this step the app fits
your model to that skeleton, so your character moves with the hero's
animations. Most models are ready in one click. Your file is never changed.

![Prepare model after a check, with the Joint check view and the tabs](../images/handbook-prepare-model.png)
*Prepare model after a check: the file and its state at the top, the Joint check view and the tabs below.*

## Prepare in one click

1. Your model file is already in **Model file & orientation** when you come from
   step 1. If not, choose it in **Model file**.
2. Click **Prepare automatically**.
3. The app checks the model, matches its joints to the hero's, fits it and
   converts it. A bar at the bottom of the window shows how far it got.
4. In Simple mode the app goes on to
   [Step 3: Appearance & weapons](appearance-and-weapons.md) by itself.

It stops only where it needs your choice. Then it says what to decide, with a
button to the right tab.

**Load and check only** checks the model without preparing it, so you can look
through the tabs first. **Preview the model and animation** shows your file in
3D as it is.

## When your model lies down or faces the wrong way

Open **Model orientation** under the file and turn the model with the
**Source rotation X**, **Y** and **Z** fields (in degrees). Models that lie
down are turned upright by themselves.

## The page after a check

The top bar shows your file's name and a short status: **Checked**, **Needs
your choice** or **No skeleton**. Its menus:

- **Model file & orientation**: choose another file, or check it again.
- The preparation mode, such as **Rigged humanoid**. The check sets it; change
  it only when the check chose the wrong kind of model.
- **Scene objects**: what was kept from your file (the character) and what was
  set aside (cameras, lights, scenery, other characters). Change a tick, then
  **Inspect again with these choices**.
- **Notes**: what the check found.

## The 3D view

The 3D view stays on the left. Its switch has three views:

- **Your model**: your file as it is.
- **Joint check**: your model with the joint matches. Click a label to select a
  joint, and try **Turn head**, **Left arm**, **Left knee** and the other
  movement tests.
- **Result**: the converted model, after preparing.

Drag to turn the view, scroll to zoom. **Reset view** brings it back.
**Light backdrop** makes the background light.

## The tabs

| Tab | What it is for | Page |
| --- | --- | --- |
| **Body roles** | Which bone of your model is each body joint. | [Body roles and Joint matches](body-roles-and-joint-matches.md) |
| **Moving parts** | Keep the hair, cloth and tail bones of your rig. | [Moving parts](prepare-moving-parts.md) |
| **Joint matches** | Where every other bone of your model goes. | [Body roles and Joint matches](body-roles-and-joint-matches.md) |
| **Gun** | Your gun in the hero's hand. | [Gun](prepare-gun.md) |
| **Shape keys** | Which shape of your model is kept, or an expression set with a slider per key. Shows only when your model has shape keys. | [Shape keys](prepare-shape-keys.md) |
| **Fit & review** | How your model is fitted to the hero. | [Fit & review](fit-and-review.md) |

Each tab shows a short status, such as ✓ or **Needs your choice**. In Simple
mode, Body roles and Joint matches show only when something needs a choice, or
after you click **Edit matches**.

## The buttons at the bottom

- **Check for problems**: checks your choices without converting.
- **Prepare model**: checks, converts and uses the model in one click. If the
  check finds problems, it stops and lists them, each with **Open section**.
- After preparing: **Preview the result** and **Continue to Appearance &
  weapons**.

When you changed something after preparing, click **Prepare model again** on
**Fit & review**.

## Prepared output

After preparing, the card **Prepared output** lists the files the app made.
**Show the result in the 3D view** switches the view to Result.

## Coming back later

When the project already has a prepared model, the page says "Your model is
prepared." Click **Continue to Appearance & weapons**, or **Change the
preparation** to change the fit, the gun or the moving parts.
**Reopen the last preparation** loads the saved one again.

### Prepared with an earlier version

Sometimes the app has learned to prepare a model like yours better since you
prepared it. The page then says "Your model was prepared with an earlier
version of the app." and lists what is better now, and **Prepare model** in the
sidebar gets a small dot. Your prepared model still works and builds as it is.
The list can name the feet (Shorten the shins) and moving parts: long panels,
such as the front of a cloak, that hung from the upper arm and are now carried
by the chest, with their names from your model.

- **Prepare model again** prepares it with the current version. Your other choices
  stay as they are.
- **Continue to Appearance & weapons** goes on with the model as it is.
- **Keep it as it is** hides the card and the dot for this project.

![Prepare model with the card about a model prepared with an earlier version](../images/handbook-earlier-version.png)
*Prepare model after an update: the card on what the app now prepares better, and the dot on step 2 in the sidebar.*

> **If it goes wrong**
>
> - "This file has no skeleton": see
>   [The model has no skeleton](../TROUBLESHOOTING.md#the-model-has-no-skeleton).
> - Preparation stops on a joint or an object: see
>   [Models and mapping](../TROUBLESHOOTING.md#models-and-mapping).
> - Knees stretch or the feet sit in the floor: see
>   [Knees stretch or the feet sit in the floor](../TROUBLESHOOTING.md#knees-stretch-or-the-feet-sit-in-the-floor).
