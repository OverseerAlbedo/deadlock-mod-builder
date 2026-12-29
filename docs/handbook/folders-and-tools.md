# Settings: Folders and tools

The app needs to know where Deadlock and three tools are. You set this once,
in **Settings → Folders and tools**. New-user setup shows the same fields.

![Settings, Folders and tools, with the Test my setup panel](../images/handbook-folders-and-tools.png)
*Folders and tools: every path checked, and Test my setup after a run.*

## Get the tools

Open **Get programs and download links** at the end of the section. Each row
has a button that opens the publisher's page in your browser:

| Tool | Button | What to do with it |
| --- | --- | --- |
| Deadlock | **Open Deadlock on Steam** | Install it through Steam. |
| Blender 5.2 LTS | **Get Blender 5.2 LTS** | Install it with its installer. |
| Source 2 Viewer CLI | **Get Source 2 Viewer CLI** | Take the Windows x64 command-line download and extract it. |
| Reduced CSDK 13 | **Get Reduced CSDK 13** | Extract the whole folder to a short path outside OneDrive, such as `C:\CSDK13`. |

If a tool does not start, open **Windows runtimes (only if a tool will not
start)** for the Visual C++ runtime and WebView2.

## Fill in the paths

1. Click **Detect tools** at the top of the section. The app looks in the usual
   places and fills in what it finds.
2. If a tool is somewhere else, click **Search a folder…** and pick the folder,
   or use the field's **Browse…** button.
3. Look at each field. A green check means the path is right. A red line says
   what is wrong. When the app knows the right path, it offers **Use …** to
   take it in one click, or **Fix all … marked paths** for every field at once.
4. Click **Save settings** in the bar at the bottom. Paths are used only after
   you save.

**Every build needs these** holds six of the fields; **Blender executable**
stands below them, together with the model compiler and its test.

- **Workspace folder**: where your projects are built. Detect tools fills in a
  good default.
- **Deadlock installation**: the Deadlock folder that holds `game`. In Steam,
  right-click Deadlock → **Manage** → **Browse local files** to find it.
- **Deadlock game archive**: the file `pak01_dir.vpk` inside `game\citadel`
  (not `pak01_000.vpk`).
- **Blender executable**: `blender.exe`. Needed to prepare Blender, FBX, glTF
  and MMD models.
- **Source 2 Viewer CLI**: `Source2Viewer-CLI.exe` (not `Source2Viewer.exe`).
- **Community SDK**: the extracted Reduced CSDK 13 folder. The right folder
  holds `game` and `content` directly. The ZIP has a second folder of the same
  name inside; Detect tools finds the right one.
- **Resource compiler**: `resourcecompiler.exe` inside the SDK's
  `game\bin\win64` folder.

## Test my setup

Click **Test my setup** under **Model compiler**. In about ten seconds it checks every
path, compiles one small test material and asks the model compiler which format
it reads. Nothing is kept.

- "Your setup works." means you are ready. Build your first hero once to be
  sure the model compiles. When Blender is not set, the test still passes and
  says so: Blender, FBX, glTF and MMD models cannot be prepared until it is.
- "Something needs fixing before the first build." lists each failed check with
  what to do.

The sidebar's **Notifications** also say whether the test passed.

## Good to know

- The box **Folders and tools** at the top of Settings shows how many paths need
  fixing.
- **Path check** below the fields lists what the last **Check paths** found.
- Paths for older setups (Reduced CSDK 12 with a model toolset downloaded from
  Steam) are under **Settings → Advanced**. You do not need them with Reduced
  CSDK 13.

> **If it goes wrong**
>
> - A path stays red after **Use …**: see [Setup](../TROUBLESHOOTING.md#setup).
> - The app says Reduced CSDK 12 is in use: the notification lists the steps to
>   move to Reduced CSDK 13.
> - For a MikuMikuDance model, Blender needs the MMD Tools add-on: see
>   [What you need](what-you-need.md).
