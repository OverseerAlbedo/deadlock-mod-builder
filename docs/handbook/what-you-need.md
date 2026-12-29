# What you need and the first start

This page lists what you need before your first mod, and walks you through
the first start of the app.

## What you need

- A Windows 11 PC (64-bit). Windows 10 (64-bit) should also work.
- **Deadlock**, installed through Steam.
- **Blender** 4.2 to 4.5, 5.0, 5.2 LTS or 5.3. Take 5.2 LTS if you can. The app
  runs Blender in the background to prepare your model; you do not need to
  open it yourself.
- **Source 2 Viewer CLI**: a small program that reads the game's files.
- **Reduced CSDK 13**: the tools that compile your model and its materials for
  the game.
- Your character model: a Blender, FBX, glTF/GLB or MikuMikuDance (.pmx, .pmd)
  file with a skeleton, or a game-ready DMX file.
- For a MikuMikuDance model only: the free **MMD Tools** add-on in your Blender.

You do not need Python, .NET or any other program. The app does not come with
game files or character models: you bring your own model.

The page [Settings: Folders and tools](folders-and-tools.md) has the download
link of each tool.

## Install the app

1. Open the
   [Releases page](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases/latest)
   of the project on GitHub.
2. Download the file that ends in `windows-x64-setup.exe`.
3. Run it and follow the installer.
4. Start **Deadlock Mod Builder** from the Start menu.

## The first start: New-user setup

On the first start the app opens **New-user setup**. It has five steps, shown
as buttons at the top. **Next** and **Back** move between them.

![New-user setup on its first step, Welcome](../images/handbook-new-user-setup.png)
*New-user setup on its first step: the language card and the five steps.*

### 1. Welcome

- **Choose your language**: English or 简体中文. The app starts in your Windows
  display language. You can change it later in **Settings → General**.
- **Start with your project**: if you already have a mod project, click
  **Open existing project…**. Otherwise click **Set up programs**.

### 2. Game and tools

This is the one step you must finish. The page lists what to do, in order:

1. Install Deadlock through Steam.
2. Install Blender with its installer.
3. Download Source 2 Viewer CLI and extract it (right-click the ZIP, then
   **Extract All**), for example to `C:\Tools\Source2Viewer`.
4. Download Reduced CSDK 13 and extract the whole ZIP to a short folder outside
   OneDrive, such as `C:\CSDK13`.
5. Click **Detect tools**. The app looks for each tool and fills in the paths.
6. Click **Save and check tools**, then **Test my setup**.

Every path field checks itself. Green means right. Red says what is wrong and
often offers the right path with a **Use …** button.

Setup is finished when nothing is red. Only a red Blender path does not hold it
up, but you need Blender for Blender, FBX, glTF and MMD models. Then click
**Continue to first project** to go on with the guide, or **Done for now** to
start on your own.

### 3 to 5. Your first mod (optional)

The last three steps explain the six steps of a mod (**Character and model**),
hair and cloth movement (**Hair and cloth**) and building (**Build**). You can
skip them and use the sidebar.

**Done** on the last step hides New-user setup from the sidebar. To see it
again, open **Settings → General → Open new-user setup**.

## What next

Go to [Step 1: Character & model](character-and-model.md). If you want to know
the window first, read [The app window](the-app-window.md).

> **If it goes wrong**
>
> - A path stays red: see [Setup](../TROUBLESHOOTING.md#setup) and
>   [Settings: Folders and tools](folders-and-tools.md).
> - **Test my setup** fails: each failed check shows what to do. Click
>   **Copy for support** when you ask for help.
