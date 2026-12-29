# Extras

**Extras** changes more of the hero than its model: its pictures, sounds and
effects, its colors, the shop's items and the objects of its abilities. All of
it is optional. Extras also work without a replacement model.

![Extras on the Icons tab with one icon replaced](../images/handbook-extras.png)
*Extras, Icons: the chosen icon and its replacement on the left, the library on the right.*

## Before you start

1. Choose the hero on [Step 1: Character & model](character-and-model.md).
2. Open **Extras** in the sidebar.
3. Click **Load character assets** at the top of the page. The app reads the
   hero's pictures, sounds, effects and materials from the game. It changes
   nothing. Afterwards the button reads **Reload assets**: it reads them again,
   for example after a game update.

## The tabs

The tabs are seven boxes in two groups. **In the hero's mod** has Icons,
Sounds, Effects, Colors and Objects: what you change there goes into your mod
file. **For every hero · applied on this PC** has Items and Map textures, which
the app applies by itself on this PC.

| Tab | What you change | Page |
| --- | --- | --- |
| **Icons** | Pictures of the hero and its weapon. | [Icons](icons.md) |
| **Sounds** | Voice lines, ability and weapon sounds. | [Sounds](sounds.md) |
| **Effects** | Colors of ability and weapon effects. | [Effects](effects.md) |
| **Colors** | Colors of the hero's or your model's materials. | [Colors](colors.md) |
| **Items** | Icons and names of the shop's items. | [Items](items.md) |
| **Objects** | Your own model on an ability's object. | [Objects](objects.md) |
| **Map textures** | Pictures in the hideout and on the match map. | [Map textures](map-textures.md) |

Each box says how many entries it has and how many you changed. An amber box
has a change that needs you; the bar at the bottom says which and why.

## The same three steps everywhere

The top of the page shows them: **Choose an asset**, **Preview &
replace** and **Build & install**.

1. Pick the original in the list. Search, or show only what you changed.
2. Drop your file beside it, or change the colors. Compare **Original** and
   **Your replacement**.
3. Click **Build & install** in the bar at the bottom and build the mod on
   [Step 6: Build & install](build-and-install.md).

## Pause, include, remove

- **Include in build**: on by default. Off pauses one change; it is kept but
  left out of the next build, and shows **Paused**.
- **Remove replacement**: takes the change out.
- **Pause all extras** in the bar at the bottom pauses every change at once;
  **Resume all extras** brings them back.
- **Build options** beside it has **Enable project customization** and
  **Include replacement model and textures**. Untick the last one to build only
  the extras, without a replacement model.

## When a change needs you

- **File not found**: your file was moved, renamed or deleted. Put it back or
  choose it again. **Not a picture** means the app cannot read the file as a
  picture.
- **Changed by a game update**: the game's own file is a new one since you
  replaced it. Analyze and the build stop until you decide. Compare the two,
  then click **Keep my replacement** (**Keep my color** on Colors) or choose
  another. When several are marked, one button over the list keeps them all.
- A picture you save again in another program shows when you come back to the
  app.

## Shared game files

Some sounds and pictures are used by other heroes too. They are marked
**Shared**. Changing one can change those heroes as well, so the app asks you
to tick that you want that. A material other models use is marked **Also
used** and asks the same (see [Colors](colors.md)).

## Where the hero select screen went

The roster picture, the name picture and the ability pictures are on the
[Select screen](select-screen.md) page, with the hero tags and the menu
animations.

> **If it goes wrong**
>
> - A change is missing in game: see
>   [Extras or Select screen changes are missing in game](../TROUBLESHOOTING.md#extras-or-select-screen-changes-are-missing-in-game).
> - Pictures look dark or view-only: see
>   [Icons shown as view-only or too dark](../TROUBLESHOOTING.md#icons-shown-as-view-only-or-too-dark).
