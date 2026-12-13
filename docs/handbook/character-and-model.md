# Step 1: Character & model

In this step you choose two things: the hero your mod replaces, and your model
file. Everything after that is set up for you where it can be.

![Character & model with a hero and a model file chosen](../images/handbook-character-and-model.png)
*Character & model with a hero and a model chosen; the Next step card points on.*

## Choose the hero

1. Under **Hero to replace**, click **Choose character…**.
2. Type part of the hero's name in **Search characters or model paths…**.
3. Click the hero. Its name appears under Hero to replace.

Each entry has a tag:

- **In game**: the model the game uses for this hero. Take this one.
- **Alternate**: another model of the hero that may not show in a normal match.
- **Not playable yet** or **In development**: a hero you cannot pick in a match
  yet, so your mod would not be seen.

Some heroes have unusual proportions (very long arms or short legs). The page
then shows a note: check the arms in game after your first build.

## Choose your model

1. Under **Your model**, click **Choose model file…**. You can also drag the
   file onto the window.
2. Pick your Blender, FBX, glTF, GLB, MikuMikuDance (.pmx, .pmd) or DMX file.
3. The first time, the app asks: "Is your gun in a separate file?"
   - If your gun is in its own file, click **Choose gun file…** and pick it.
   - Otherwise click **No, prepare now**.

What happens next:

- A Blender, FBX, glTF, GLB or MikuMikuDance file goes to
  [Step 2: Prepare model](prepare-model.md), and preparing starts by itself.
- A DMX file is already game-ready. It is read and goes to
  [Step 3: Appearance & weapons](appearance-and-weapons.md).

## Name the project

Type a name in **Project name**. Start with a letter or a number, in any
language; use up to 41 characters, without `\ / : * ? " < > |`. Then click
**Save** in the top bar.

## The Next step card

The card **Next step** always shows the one thing to do now, with a button:
**Choose character**, **Choose model file…**, **Go to Prepare model →**,
**Go to Appearance & weapons →** or **Go to Build & install →**.

**Setup progress** below it shows how many parts of the project are ready.

## More on this page

- **Make a copy for another hero…**: the same character on a second hero, as a
  new project. See [Projects](projects.md).
- **Customization presets**: save or load your choices. See
  [Projects](projects.md).
- **Advanced project details**: where the project is saved, the hero's model
  path and the project's id.

> **If it goes wrong**
>
> - The hero list is empty: the **Deadlock game archive** path is wrong. See
>   [Settings: Folders and tools](folders-and-tools.md).
> - Your mod does not show on the hero in game: you may have picked a model the
>   game does not load. See [Guns](../TROUBLESHOOTING.md#guns), which also
>   covers choosing the hero's main model.
