# 如何制作 Deadlock 角色模组

本教程带你从一个角色模型做出 Deadlock 中的模组。完成后，游戏的 `addons` 文件夹中会有一个 VPK，用你的模型替换某个英雄的模型。Deadlock Mod Builder 是一款开源的 Windows 应用，会带你完成六个步骤。Blender 在后台运行，负责准备模型，无需另外安装 Python。

本页介绍最快的做法。[手册](handbook/README.md)为应用的每个页面、每个选项卡和每个选择都提供了一页简短易懂的说明，[模型准备指南](../MODEL_PREPARATION.md)（英文）详细说明了每个步骤。

本页在中文名称后面的括号里给出英文界面中的名称，图片显示的是英文界面。

## 所需环境

- Windows 11 x64。Windows 10 x64 应该也可以使用。
- [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。如果缺少，安装程序会自动添加。
- 以下四个工具：

  | 工具 | 用途 |
  | --- | --- |
  | Deadlock，通过 Steam 安装 | 选择英雄、构建和安装 |
  | [Blender](https://www.blender.org/) 4.2–4.5、5.0、5.2 LTS（推荐）或 5.3 | 准备 Blender、FBX、glTF 和 MMD 模型 |
  | [Source 2 Viewer CLI](https://github.com/ValveResourceFormat/ValveResourceFormat/releases) | 提取和反编译游戏资源 |
  | [Reduced CSDK 13](https://deadlockmodding.pages.dev/modding-tools/csdk-13) | 编译材质和英雄模型 |

- 一个绑定了骨骼的人形角色模型：Blender、FBX、glTF/GLB、MikuMikuDance（.pmx、.pmd）或已准备好的 DMX 文件。使用 Mixamo、Rigify、DAZ、Character Creator、MMD 或 ValveBiped 命名的骨骼都可以，不常见的骨骼名称也可以。非人形的身体（例如四足动物）仍然需要手动制作源文件副本（见[限制](../MODEL_PREPARATION.md#limits)（英文））。
- 仅限 MikuMikuDance 模型：在应用使用的 Blender 中安装免费的 [MMD Tools](https://extensions.blender.org/add-ons/mmd-tools/) 插件。在 Blender 中打开 Edit → Preferences → Get Extensions（中文界面为 编辑 → 偏好设置 → 获取扩展），搜索 MMD Tools，然后点击 Install（安装）。

本应用不包含 Valve 的工具、游戏文件或第三方角色模型：模型需要你自备。本应用会对你选择的文件运行 Blender 和游戏的资源工具，并写入你的 Deadlock 安装目录中的 `addons` 文件夹，所以只打开你信任的源文件和项目。

## 安装与设置

1. 从 [Releases](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases) 页面下载 `DeadlockModBuilder-v<version>-windows-x64-setup.exe`。每个版本都列出了安装程序的 SHA-256。
2. 运行安装程序，然后启动 **Deadlock Mod Builder**。
3. 首次启动时会打开“新手引导”（New-user setup）页面。在它的第一张卡片上选择语言（以后可以在**设置 → 常规**（Settings → General）中更改）。然后为应用指定这四个工具的位置（**检测工具**（Detect tools）能找到其中的大部分），点击**保存并检查工具**（Save and check tools），然后点击**测试我的设置**（Test my setup）。

顶栏中的开关用来选择简单（Simple）或专家（Expert）模式。默认是简单模式，只显示第一个模组需要的内容。你必须做出的选择永远不会被隐藏。页面顶部的**说明**（Explanations）用来选择显示多少说明文字：**完整**（Full），或把说明收进 **?** 里的**简短**（Short）。

这些页面的布局是一致的：顶部是步骤和它的状态；分为几个部分的页面接着有一排方框（页面的各个选项卡）；有 3D 视图的页面把它放在左侧；主按钮在底部的栏中。

**设置 → 外观**（Settings → Appearance）用来更改应用的颜色：三个内置主题和二十个新主题，其中七个是浅色主题。每个 3D 视图都有一个**浅色背景**（Light backdrop）按钮，可以换成更亮的背景。

## 第 1 步：角色与模型（Character & model）

选择要替换的英雄模型和你的模型文件。英雄选择器按英雄名称列出游戏实际加载的模型，并把游戏不加载的名单模型标为“游戏中未使用”（Not used in game）。除非你想要另一个变体，否则请选择英雄的主模型。

如果你的枪械在单独的文件中，也可以在这里选择可选的**另一文件中的枪械**（Gun from another file）。

Blender、FBX、glTF 或 MMD 模型会直接进入第 2 步，并自动准备。回到本页时，**设置进度**（Setup progress）会显示哪些已经就绪，哪些还需要你处理。

![“角色与模型”步骤](../images/character-and-model.png)
*角色与模型：选择要替换的英雄和你的模型文件。本页的图片使用一个简单的示例模型，显示的是英文界面。*

## 第 2 步：准备模型（Prepare model）

这一步把你的模型适配到英雄的骨架上。**自动准备**（Prepare automatically）会一次完成检查你的文件、应用建议、检查结果、转换并使用该模型，然后进入第 3 步。你自己的文件永远不会被改写。

准备通常会自行完成。如果中途停下，它会指出需要你决定的内容（例如关节匹配或形态键的选择），并提供直达每一处的按钮。如果你的模型带有形态键，**形态键处理**（Shape key handling）是必选项（在**形态键**（Shape keys）选项卡上）：保留已保存的形状、使用基础形状，或者用每个形态键的滑块选择一个表情。

检查完成后，页面顶部会显示你的文件名，并提供它的菜单，例如**模型文件与朝向**（Model file & orientation，用于选择另一个文件或重新检查）和**场景对象**（Scene objects）。你在各个选项卡之间切换时，3D 视图始终留在左侧。选项卡是一排方框，分为两组：**由你设置**（You set）包括**枪械**（Gun）、**形态键**（Shape keys，模型带有形态键时）、**活动部件**（Moving parts）和**适配与检查**（Fit & review）；**自动找到**（Found automatically）包括**身体部位**（Body roles）和**关节匹配**（Joint matches），简单模式只在有内容需要你选择时，或在你点击**编辑匹配**（Edit matches）之后才显示这两个。每个方框都会显示简短的状态。加载“关节检查”（Joint check）视图，就能在角色上看到标签：在**身体部位**中点击某个关节的标签即可选中它，你的模型中由该骨骼带动的部分会亮起来。在**枪械**选项卡上，枪械的适配预览和它的调整按钮会代替 3D 视图。

在**适配与检查**中，默认设置适合大多数模型。选择**保留原模型比例**（Preserve source proportions，默认）时，你的模型会保留自己的手臂：肩部和手臂长度保持不变，手则跟随英雄的手，让枪械落在掌心（**手臂 → 适配到英雄的手臂**（Arms → Arms fitted to the hero）会改为把手臂放到英雄的关节上）。如果膝盖在深度弯曲时被拉伸，可以试试**腿部关节 → 按髋关节放置，腿放在英雄的关节上（不缩放）**（Leg joints → Hip joints, and legs on the hero’s joints (no resizing)）。如果鞋子伸到地面以下，**双脚贴地 → 缩短小腿**（Feet on the floor → Shorten the shins）只缩短小腿，让鞋底站在地面上；只要提供了这个选项，它就是默认选项。如果你的角色应该比应用给出的更小或更大，请调整**比例 → 角色大小**（Proportions → Character size，在模型保留自己的比例时提供）。手册中的[该选哪一项](handbook/choose-feet-on-the-floor.md)页面解释了每个选择。

打开用旧版本应用准备的项目时，“准备模型”可能会显示卡片“你的模型是用旧版本的应用准备的。”（Your model was prepared with an earlier version of the app.）你的模型仍然可以照原样构建；**重新准备模型**（Prepare model again）会用上应用现在做得更好的地方。

## 第 3 步：外观与武器（Appearance & weapons）

在 3D 预览中检查枪械的适配，检查材质和贴图，然后接受它们。页面有一排方框，共四个选项卡（**材质**（Materials）、**枪械**、**面部**（Face）、**配饰与道具**（Accessories & props）），页面顶部有它的菜单：**模型**（Model，替换或分析模型、导入源文件包）、**网格选项**（Mesh options）、**贴图文件夹**（Texture folder），以及专家模式中的**已保存的输入**（Saved inputs）。

- 枪械：如果你的模型包含枪械，**枪械**选项卡会让你选择把它适配到英雄的枪械上、不使用它，或者让它留在手中。推荐用你的枪械代替英雄的枪械，这一项也是默认选中的。预览会把你的枪械叠在英雄自己的枪械上显示。拖动枪械上三个彩色箭头中的一个，就能移动它。如果枪械朝向后方，请使用**翻转方向**（Flip direction）；其他按钮可以按小步旋转、倾斜和移动它。**应用枪械更改**（Apply gun changes）只需一次点击就会重新准备模型。
- 材质：贴图会从你模型的材质中找到。在**材质**选项卡上，点击列表中的某个材质或 3D 视图中角色的某个部分，检查它的图片，然后勾选**我已检查此材质选择**（I have reviewed this material choice）；**下一个待检查**（Next to review）会跳到下一个，**全部接受**（Accept all）会一次接受所有已解决的选择。颜色在**附加内容 → 颜色**（Extras → Colors）中修改。

![枪械适配预览](../images/gun-fit.png)
*外观与武器：适配预览把你的枪械叠在英雄自己的枪械上显示，并提供用来拖动它的箭头，以及旋转、倾斜和移动它的按钮。*

## 第 4 步：网格映射（Mesh mapping）

这一步决定英雄的每个部分在游戏中显示你的哪些网格。你的网格以源文件中的名称命名（Body、Face），而不是英雄的渲染节点名称，所以页面会提供**建议的映射**（suggested mapping）：**应用建议的映射**（Apply suggested mapping）只需一次点击，就会把所有未被渲染节点使用的网格放到身体上，保留英雄的武器部件和英雄携带的物品，并关闭英雄的其他部件。在你点击它之前，不会应用任何更改。左侧的预览会按当前的映射显示你的模型的效果。右侧把英雄的部件分栏显示：**需要选择**（Needs a choice）、**你的网格**（Your meshes）、**保留的英雄部件**（Kept from）和**已停用**（Switched off）。每个部件有三个按钮：**你的**（Yours）、**保留**（Keep）和**关闭**（Off）。**游戏中不显示**（Not shown in game）会列出你的哪些网格在游戏中会缺失，并提供把它们添加到主节点的按钮。

在某些英雄身上，武器是身体网格的一部分；页面会在打开的部件中列出英雄自己的部件，每个都带有**保留**（Keep）开关，武器会被保留。**分析并继续**（Analyze and continue）会分析项目并进入第 5 步。

## 第 5 步：物理与预览（Physics & preview）

头发、尾巴、耳朵、裙子、布料和飘带可以自行摆动。如果你的模型保留了这样的部件，“准备模型”已经在**物理模式**（Physics mode）选项卡上选好了**自动物理摆动**（Automatic secondary motion）（否则请在那里选择它）；然后在**微调**（Fine-tune）中调整它们的动态效果，在**活动部件**中打开或关闭各个部件。角色预览始终显示在每个选项卡旁边；点击角色上的标签，即可微调这一类部件。

预览栏中**静止**（Still）旁边的**动态**（Movement）会在你的角色上播放英雄自己的动画片段：站立、奔跑（向前、向后和向两侧）、停下、跳跃和下落。使用自动物理摆动时，它会模拟游戏自己的布料模型，因此活动部件的摆动会更接近你在游戏中看到的效果；但仍然需要在对局中检查。

从胸部垂下的斗篷或披风会作为长裙来摆动，因此奔跑时它的后摆会向外扬起，站立时又会落下；它在**微调**中归在**长裙**之下。

![“物理与预览”步骤](../images/physics-and-preview.png)
*物理与预览：在 3D 中查看准备好的角色，并选择它的活动部件如何摆动。*

## 第 6 步：构建与安装（Build & install）

分析、构建并安装。应用会检查项目、编译模型和材质、打包 VPK 并安装它。本页的检查清单会列出仍需要你做出选择的内容；其中的网格映射一行会打开第 4 步。

如果某项检查阻止了构建，请修正报告中指出的输入。绕过检查只会得到损坏的或没有任何变化的模组。分析（Analyze）还会报告被其他模组占用的 VPK 槽位。

![“构建与安装”步骤](../images/build-and-install.png)
*构建与安装：构建前的项目检查清单。*

构建完成后，**上次完成的构建**（Last completed build）会显示模组的大小以及占用空间的内容；如果你的贴图比英雄自己的大很多，会有一条提示说明。

项目保存为 `.dmb.json` 文件。

本页单独的选项卡**已安装的模组**（Installed mods）列出游戏 `addons` 文件夹中的每个 VPK。第一行是应用共享的英雄标签文件：它保存你所有模组的标签文字，所以多个模组的标签会一起显示。当它不再匹配时（例如游戏更新之后），点击**重新生成标签文件**（Rebuild the tags file）。见[已安装的模组和英雄标签文件](handbook/installed-mods.md)。

## 在游戏中检查

在 Deadlock 中检查角色。“构建与安装”页面会列出需要在游戏中查看的内容。构建成功和预览都不能代替在对局中查看角色。请查看：

- 握持、瞄准和枪口位置（射击和枪口火光来自原有的枪口骨骼）；
- 肘部和膝部的弯曲；
- 穿模；
- 对于双手各持一把枪的英雄，双枪动画；
- 活动部件的摆动。

## 出现问题时

- **设置（Settings）中有路径显示为红色**：使用它提供的 **使用…**（Use …）修复，或点击**修复所有标记的路径**（Fix all marked paths），然后点击**测试我的设置**。见[设置](../TROUBLESHOOTING.md#setup)（英文）。
- **准备中途停下**：“准备模型”步骤会指出相关的对象或关节，并提供直达它的按钮。由实时控制器驱动的骨架可能需要先烘焙再导出。见[模型与映射](../TROUBLESHOOTING.md#models-and-mapping)（英文）。
- **枪械朝向后方或上下颠倒**：在适配预览中翻转或滚转它，然后在游戏中检查瞄准和握持。见[枪械](../TROUBLESHOOTING.md#guns)（英文）。
- **游戏中的模型不对**：检查英雄的模型路径、VPK 槽位和互相冲突的模组。见[枪械](../TROUBLESHOOTING.md#guns)（英文），那里也介绍了如何选择英雄的主模型。
- **游戏中的动态效果与预览不同**：预览接近游戏中的布料效果，但并不完全一致；调整微调滑块，然后重新分析和构建。见[物理](../TROUBLESHOOTING.md#physics)（英文）。
- **需要帮助**：使用**日志**（Logs）和**步骤耗时**（Step timings）找到失败的阶段，然后附上**复制支持信息**（Copy for support）得到的文本报告问题。见[日志](../TROUBLESHOOTING.md#logs)（英文）。

## 后续步骤

- [简单与专家模式](../MODEL_PREPARATION.md#simple-and-expert)（英文）：专家模式会显示哪些内容。
- [枪械](../MODEL_PREPARATION.md#guns)（英文）：持两把枪的英雄、另一文件中的枪械，以及枪械挂饰。
- [活动部件](../MODEL_PREPARATION.md#moving-parts)（英文）和[动态预览](../MODEL_PREPARATION.md#fine-tune-and-the-movement-preview)（英文）：部件类型、微调滑块和已保存的预设。
- [颜色](../MODEL_PREPARATION.md#colors)（英文）：在角色上点击一种颜色，为英雄自己的服装或你的替换模型的材质重新着色。
- 其他附加内容：[声音](../MODEL_PREPARATION.md#hero-sounds)（英文）、[特效](../MODEL_PREPARATION.md#hero-effects)（英文）、[物品图标](../MODEL_PREPARATION.md#item-icons)（英文）、[物品名称](../MODEL_PREPARATION.md#item-names)（英文）、[技能物体](../MODEL_PREPARATION.md#ability-objects)（英文）和[地图纹理](handbook/map-textures.md)。
- [动作](../MOTION.md)（英文）：在你的角色上播放英雄的动画并替换动画片段，也可以用你自己的动画或游戏中的动画（另一位英雄的动画，或这位英雄自己的动画）来替换。
- [选择界面](handbook/select-screen.md)：侧边栏中为英雄选择界面单独设的页面：菜单动画、选人卡片图片、名称图片（SVG 或 PNG）、英雄的三个标签和技能图片。
- [项目与已安装的模组](../PROJECTS.md)（英文）：撤销和重做、为另一位英雄制作项目副本，以及已安装模组的列表。
- [手册](handbook/README.md)：每个页面和每个选择都有一页简短的说明，还有术语表和常见问题的解答。
- [故障排除](../TROUBLESHOOTING.md)（英文）：兼容性限制和常见故障的解决方法。
