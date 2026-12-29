# Projects

A project is one character on one hero. It holds every choice you make, from
the model file to the colors. It is saved as a file that ends in `.dmb.json`.
Your model file itself is never changed.

## Start, open and save

The four buttons are in the top bar:

- **New** starts an empty project. If the open project has unsaved changes,
  the app asks first.
- **Open…** opens a saved project.
- **Save** saves the project. The first time, it asks where.
- **Save as…** saves it under a new name or in another folder. To another
  file it saves a copy that is a project of its own: the copy does not share
  the prepared model of the project it was saved from, so prepare the model
  again for the copy. Its gun, ability objects, reload door and clips made from
  your animation keep their choices but not what was prepared for them:
  prepare those again too. The project you saved it from and its files stay
  as they were.

A dot ● next to the project's name means there are unsaved changes; it goes
when Undo brings you back to what is saved. When a model file or a turn you
chose on **Prepare model** is not checked yet, saving does not keep it: a line
**Project saved** under Notifications says so. When you close the window with
unsaved changes, the app asks **Close without saving** or **Keep editing**.

Keys: **Ctrl+S** saves, **Ctrl+Shift+S** saves as, **Ctrl+O** opens and
**Ctrl+N** starts a new project.

Every file window starts in the folder you last used for that kind of file.

## Undo and Redo

The arrows ↶ and ↷ next to the project's name take back a change and do it
again. The keys are **Ctrl+Z** (Undo) and **Ctrl+Y** or **Ctrl+Shift+Z**
(Redo).

- A slider drag is one step. Up to 100 steps are kept.
- Undo stops at the last preparation, Analyze or build, and when you open or
  start a project or choose another hero. A check of the model that a change on
  **Prepare model** starts does not stop it.
- Settings are not part of a project, so they are not undone.

## The project's name

The **Project name** field is on **Character & model**. Start with a letter or
a number, in any language; use up to 41 characters, without `\ / : * ? " < > |`.

## Choose another hero

You can also change the hero of the open project on **Character & model**. The
choices about your model stay: body roles, moving parts, fit, the gun file,
materials and the Physics & preview settings. What belongs to the hero is made
or chosen again: the joint matches, the mesh mapping, the gun's fit and the
movement of the face. To keep the project for the first hero, make a copy
instead (see below).

## Customization presets

**Customization presets** on **Character & model** saves your choices to reuse
them in another project:

- **Save preset…** writes a file that ends in `.outfit.json`.
- **Load preset…** reads one into the open project. Look over its choices
  afterwards.

## Make a copy for another hero

To put the same character on a second hero:

1. Open the project and go to **Character & model**.
2. Click **Make a copy for another hero…** and choose the hero.
3. The copy opens as a new project at **Prepare model** and starts preparing.
   It gets a free VPK slot. The first project is not changed.
4. Save the copy as its own file.

A notice lists what came with the copy, what did not (sounds, effects, hero
colors and the like belong to the first hero) and what is made again for the
new hero (the joint matches, the mesh mapping and the prepared model).

A project that started from a game-ready DMX cannot carry its model: choose
your model file again in the copy.

## Where the files go

Projects are built in the workspace folder you set in
[Settings: Folders and tools](folders-and-tools.md). **Settings → Storage**
shows how much space each project uses and clears what the app can make again;
see [Settings](settings.md).

> **If it goes wrong**
>
> - The disk fills up: see [Disk space](../TROUBLESHOOTING.md#disk-space).
> - The details of copies and Undo are in
>   [Projects and installed mods](../PROJECTS.md).
