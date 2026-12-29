# The app window

This page shows the parts of the app's window.

![The app window with the sidebar, the top bar and a step page](../images/handbook-app-window.png)
*The window: the steps in the sidebar, Simple and Expert in the top bar, the page's boxes across the top and its main button in the bar at the foot.*

## The sidebar

The sidebar on the left has four groups:

- **Getting started**: **New-user setup**, until you press **Done** on its last
  step.
- **Make your mod**: the six steps, numbered 1 to 6. A number turns into a ✓
  when that step is done. It comes off when something in the step needs you
  again, for example when a file is not found. On **Build & install** the ✓
  stands for the last build of the project as it is now: it comes off when
  something changed since.
  1. **Character & model**
  2. **Prepare model**
  3. **Appearance & weapons**
  4. **Mesh mapping**
  5. **Physics & preview**
  6. **Build & install**
- **More customization**: **Motion** (Expert), **Select screen** and
  **Extras**. These are optional.
- **Tools**: **Step timings** (Expert), **Logs** and **Settings**.

Under the groups is **Notifications**. At the bottom are the app's version and
**About this build**.

## The top bar

- On the left: the project's name. A dot ● means there are unsaved changes.
  The arrows ↶ and ↷ are Undo and Redo. After the slash is the name of the page
  you are on.
- **Simple** and **Expert**: see below.
- **New**, **Open…**, **Save** and **Save as…**: see [Projects](projects.md).

## A page and its parts

The pages are laid out in much the same way, from top to bottom. Only New-user
setup looks different: it has its five steps at the top and no bar at the
bottom.

- **The top of the page**: the step and the page's name, the hero, what is most
  important now, and the box **Explanations**.
- **A row of boxes**, where a page has several parts: the parts of the page,
  also called its tabs. Each box shows what is set there now, and a mark when
  the part is done or needs you. Click a box to open its part.
- **The part itself**: where a page has a 3D view, it stands on the left and the
  settings beside it, or below it in a narrower window.
- **The bar at the bottom**: what comes next, with the page's main button. In a
  tall window it stays in sight while you scroll; in a lower one it stands at
  the end of the page.

## Explanations: Full or Short

The box **Explanations** chooses how much explaining text the pages show:

- **Full** shows every explanation. Simple mode starts with it.
- **Short** folds explanations behind a **?**: point at it or click it to read.
  Expert mode starts with it.

Errors, warnings, notes and values always show. Once you choose, the choice
stays in both modes. **Settings → Appearance** has the same choice.

## Simple and Expert

The switch in the top bar has two choices:

- **Simple** (the default): the six steps with the recommended settings.
  Choices you must make are never hidden.
- **Expert**: every page, table and tool. It adds **Motion** and **Step
  timings** to the sidebar, the **Body roles** and **Joint matches** tabs at all
  times, saved mapping presets, the Physics presets, raw inspection data and
  the compiler choices in **Settings → Advanced**.

The app remembers your choice.

## 3D views

Several pages show your character in a 3D view. Drag to turn it and scroll to
zoom. The bar of each view ends with **Light backdrop**: it turns the
background of every 3D view light, or dark again, so a dark model is easier to
see. The choice is kept. **Settings → Appearance → 3D view backdrop** shows it
and sets it back to **Follow the theme**.

## Notifications

When something finishes or fails, a line appears under **Notifications** in the
sidebar: a ✓ for success, ! for a warning, ✕ for an error.

1. Click a line to open it.
2. Read what happened. A button takes you to the right page, for example
   **Open Build & install**.
3. For an error, click **Show full details** to see the whole message, the
   steps under **What to do**, and **Copy for support**.

**×** removes one line, **Clear** removes them all. The list is kept only while
the app runs.

## The status bar

The line at the very bottom of the window says **Ready**, or which step is
running with how far it got and about how long is left. **Cancel** stops an
operation that can be stopped.

## Logs

**Logs** shows everything the app and its tools wrote.

- **Search logs…** finds a word; the level list shows only warnings or errors.
- **Copy session log** copies this run's log.
- **Save complete log…** saves everything to a file, for a bug report. The first line of the file says when it was saved, and the name the window offers carries the date and time.
- **Complete tool output** lists the compiler's and Blender's own output.

## Step timings (Expert)

**Step timings** shows how long each step of an operation took: the last one,
or an earlier run of the open project. It is useful when something is slow or
stops halfway.

**Run** under the page title lists the latest run and the last 10 runs of the open project (analyze, prepare,
build and the like), newest first, by date, time and kind of run. Choose one to see its summary and full list.
The previews and reads that pages make on their own are not kept.

It opens on **Summary**: the total time and the result, a bar of where the time went by phase (Analyze,
Prepare, Compile, Package & install, and the like) with **Not measured** for the time between steps, the five
slowest steps that have ended with the slowest piece inside each, and every step folded by phase. The times of
the phases are their parts of the bar, so with **Not measured** they add up to the total. A slow step that did
not succeed shows its result. Click a phase, then a step with steps inside, to open it in place: its steps inside
and its own work. Why a step was skipped and **Error details** for a step that failed show in its row. A run that
failed or was stopped shows the step under **Where it stopped**, with the steps around it as its path. While an
operation runs, the times still growing say **so far**.

**Full list** beside **Open timing report…** shows every step in one table, as before. The page keeps your choice
until you close the app.

## Errors

When something fails, a red line appears at the top of the page, for example
"Build failed: …". Click **Show details** to open the full error. It has:

- **What to do**: numbered steps to fix it, and often a button to the right
  page;
- **Technical details**: the full message;
- **Copy for support**: copies the message without your Windows user name, to
  paste into a bug report.

When a single page stops because of an error, the rest of the app goes on:
save the project, then click **Try the page again**. When the app closed by
itself because the PC may have run out of memory, the next start says so.

> **If it goes wrong**
>
> - See [Logs](../TROUBLESHOOTING.md#logs) for what to include in a bug report.
> - Keyboard shortcuts are listed on the [Settings](settings.md) page.
