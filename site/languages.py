"""The site's languages: pages, sources and every piece of interface text.

site/build.py reads only this table to know which languages exist. English is
the site's main language: its pages live at the site root and are the
x-default of every page that exists in more than one language. Another
language lives below its own URL prefix ("zh-cn/") and needs:

- a Language entry below, added to LANGUAGES: URL prefix, BCP 47 code (used for
  <html lang> and hreflang), og:locale, its README and the README's section
  names, the punctuation its README uses, the title and description bounds,
  all interface text, the home page's questions and documentation links;
- its README (README.<lang>.md at the repository root, same structure as
  README.md) and its tutorial (docs/<lang>/FIRST_MOD.md).

Pages a language does not have stay English; a link to one from that language's
pages must be followed by `foreign_note` (the build checks it).
"""

from __future__ import annotations

import html
import unicodedata
from dataclasses import dataclass, field


def esc(text: str) -> str:
    return html.escape(text, quote=True)


def display_width(text: str) -> int:
    """Width in Latin letters: East Asian wide characters count 2."""
    return sum(2 if unicodedata.east_asian_width(ch) in ("W", "F") else 1 for ch in text)


@dataclass(frozen=True)
class Page:
    path: str  # URL path below the site root: "" for home, "guide/" ...
    title: str  # <title>
    description: str
    nav: str = ""  # nav key, for aria-current
    label: str = ""  # used as link text when Markdown links show a file name
    toc: bool = False
    key: str = ""  # the same page in every language has the same key
    lang: str = "en"  # Language.code


@dataclass(frozen=True)
class Language:
    code: str  # BCP 47: <html lang>, hreflang
    prefix: str  # URL path prefix of this language's pages
    name: str  # the language's own name, shown in the language menu
    og_locale: str
    readme: str  # repository path of this language's README
    home: Page
    docs: dict  # repository path of a Markdown source -> Page
    # README section names the home page reads, keyed by the English name.
    # Every section of README.md must be listed here, in README.md's order.
    sections: dict
    pitch_prefix: str  # "<name> is " at the start of the README's first sentence
    sentence_end: str  # what ends the README's first sentence
    step: str  # regex for a quick start step: groups name, orig (optional), text
    formats: str  # regex for the model formats in parentheses in step 1
    quick_steps: int  # how many items the README's Quick start lists (one per step of the app)
    # Bounds checked by the build, in display width: a wide (CJK) character
    # counts 2, everything else 1, so for English this is the character count.
    title_width: int
    description_range: tuple  # (shortest, longest) description
    foreign_note: str  # follows every link to a page that is not in this language
    text: dict = field(default_factory=dict)  # interface text (may hold HTML)
    faq: object = None  # (context dict) -> list of (question, answer HTML)
    doc_links: object = None  # (context dict) -> list of (href, title, text)


# ---------------------------------------------------------------- English

# The handbook: a hub page (docs/handbook/README.md) and many short pages, one per
# page, step or choice of the app. Simplified Chinese has every page too
# (docs/zh-CN/handbook/, CHINESE_HANDBOOK_PAGES below); site/build.py fails when an
# English page has no Chinese twin or the twin lacks one of its headings (not for the
# glossary, which each language lists in its own order: OWN_ORDER_PAGES), pictures
# or Handbook links (check_handbook_pairs).
# (file name without .md, name in the page title, description)
HANDBOOK_PAGES = [
    ("what-you-need", "What you need and the first start",
     "What you need before your first Deadlock mod, how to install Deadlock Mod Builder and what the New-user setup asks on the first start."),
    ("folders-and-tools", "Settings: Folders and tools",
     "How to tell Deadlock Mod Builder where Deadlock, Blender, Source 2 Viewer CLI and Reduced CSDK 13 are, and how Test my setup checks them."),
    ("the-app-window", "The app window",
     "The sidebar, the top bar, the parts of a page, Explanations, Simple and Expert, Notifications, Logs and Step timings of Deadlock Mod Builder."),
    ("projects", "Projects",
     "New, Open, Save and Save as for Deadlock Mod Builder projects, Undo and Redo, customization presets and a copy of a project for another hero."),
    ("character-and-model", "Step 1: Character & model",
     "Step 1 of a Deadlock mod: choose the hero your mod replaces and your model file, and name the project."),
    ("prepare-model", "Step 2: Prepare model",
     "Step 2 of a Deadlock mod: the app fits your model to the hero's skeleton. What Prepare automatically does and what to do when it stops."),
    ("body-roles-and-joint-matches", "Prepare model: Body roles and Joint matches",
     "The Body roles and Joint matches tabs of Prepare model: which bone of your model is each joint, and where its other bones go."),
    ("prepare-moving-parts", "Prepare model: Moving parts",
     "The Moving parts tab of Prepare model: keep the hair, cloth and tail bones of your rig, and add breast or butt bones for bounce."),
    ("prepare-gun", "Prepare model: Gun",
     "The Gun tab of Prepare model: use your gun instead of the hero's, keep the hero's gun, or hold both; fit it by dragging or with the buttons."),
    ("prepare-shape-keys", "Prepare model: Shape keys",
     "The Shape keys tab of Prepare model: keep the saved shape, use the base shape, or set an expression with a slider per key while your model follows."),
    ("fit-and-review", "Prepare model: Fit & review",
     "The Fit & review tab of Prepare model: proportions and arms, feet, legs, hands, Face in the game (Beta) and the buttons."),
    ("appearance-and-weapons", "Step 3: Appearance & weapons",
     "Step 3 of a Deadlock mod: check the materials and their images, the face layers, the gun and the accessories of your prepared model."),
    ("mesh-mapping", "Step 4: Mesh mapping",
     "Step 4 of a Deadlock mod: choose which of your meshes each part of the hero shows in game, keep the hero's own pieces, then Analyze."),
    ("physics-and-preview", "Step 5: Physics & preview",
     "Step 5 of a Deadlock mod: choose how hair and cloth move and watch your character stand, run and jump in the movement preview."),
    ("fine-tune", "Physics & preview: Fine-tune",
     "The Fine-tune tab of Physics & preview: Stiffness, Damping, Gravity and Swing range for each part type, and the breast, butt and charm switches."),
    ("physics-moving-parts", "Physics & preview: Moving parts",
     "The Moving parts tab of Physics & preview: which parts of your model move, their part type and movement, and the Tested cloth setup tab."),
    ("build-and-install", "Step 6: Build & install",
     "Step 6 of a Deadlock mod: the project checklist, Analyze, the VPK slot, Build mod, the mod's size, installing, and what to check in game."),
    ("installed-mods", "Installed mods and the hero tags file",
     "The Installed mods list of Build & install: every VPK in the addons folder, labels, Update, and the app's own files for hero tags, items and map textures."),
    ("extras", "Extras",
     "The Extras page of Deadlock Mod Builder: replace the hero's icons, sounds and effects, recolor it, and change items, ability objects and map pictures."),
    ("icons", "Extras: Icons",
     "The Icons tab of Extras: replace a picture of the hero with your own PNG or JPG, choose how it fits, pause it or remove it."),
    ("sounds", "Extras: Sounds",
     "The Sounds tab of Extras: replace or silence the hero's voice lines, ability and weapon sounds, and choose the part of your file that plays."),
    ("effects", "Extras: Effects",
     "The Effects tab of Extras: give the hero's ability and weapon effects new colors in Simple or Advanced, or replace an effect file."),
    ("colors", "Extras: Colors",
     "The Colors tab of Extras: recolor the hero's own materials or your model's by clicking a color on the character, then tune or tint it."),
    ("items", "Extras: Items",
     "The Items tab of Extras: give the shop's items new icons and new names for every hero, applied on this PC in the app's own file."),
    ("objects", "Extras: Objects",
     "The Objects tab of Extras: put your own model on an object of the hero's abilities, fit it and choose how it moves."),
    ("map-textures", "Extras: Map textures",
     "The Map textures tab of Extras: replace the pictures in the hideout and the posters, ads and banners of the match map, applied on this PC in the app's own file."),
    ("select-screen", "Select screen",
     "The Select screen page: what your mod changes on the hero select screen, from the menu animations and the roster picture to the ability pictures."),
    ("name-picture", "Select screen: Name picture",
     "The Name picture box of the Select screen page: use your own SVG or PNG for the hero's name and choose how it sits in the name area."),
    ("hero-tags", "Select screen: Hero tags",
     "The Hero tags box of the Select screen page: the three short words under the hero's name, their limits and colors, and the shared hero tags file."),
    ("ability-pictures", "Select screen: Roster and ability pictures",
     "The Roster picture and Ability pictures boxes of the Select screen page: replace the hero's card in the hero grid and its ability pictures."),
    ("menu-animations", "Select screen: Menu animations",
     "The Menu animations box of the Select screen page: what the hero does on the menu screens, and how to replace it with another animation."),
    ("motion", "Motion",
     "The Motion page: play the hero's animations on your character and replace a clip with a clip file, your own animation or a game animation."),
    ("settings", "Settings",
     "The Settings page of Deadlock Mod Builder: General, Appearance and its themes, Folders and tools, Storage, Advanced, Shortcuts and about."),
    ("choose-model-fitting", "Which choice: Model fitting",
     "Match hero proportions or Preserve source proportions: which Model fitting to choose for your character, and what each one changes."),
    ("choose-leg-joints", "Which choice: Leg joints",
     "The five Leg joints choices of Prepare model explained: when the default is right and what to try when knees stretch in deep bends."),
    ("choose-feet-on-the-floor", "Which choice: Feet on the floor",
     "Line up the ankles, Shorten the shins, Shorten or lengthen the legs, or Move the whole character: which Feet on the floor way to take."),
    ("choose-own-arms", "Which choice: Own arms",
     "Your model's own arms, the default, or arms fitted to the hero: what own arms keeps, when the app falls back, and when to take fitted arms."),
    ("choose-moving-parts", "Which choice: Moving parts and cloth",
     "The three physics modes, the part types, Rigid and the movement choices: how to choose how hair, cloth, tails and capes move."),
    ("glossary", "Glossary",
     "Every word Deadlock Mod Builder uses, explained in plain words: from addons folder and Analyze to VPK slot and Swing range."),
    ("faq", "Questions and answers",
     "Short answers to the questions newcomers ask most about Deadlock Mod Builder: models, heroes, guns, moving parts, installing and updates."),
    ("whats-new", "What is new in this version",
     "What is new in this version of Deadlock Mod Builder and the versions before it: the biggest changes in plain words, with links to the pages on them."),
]


def handbook_docs() -> dict:
    docs = {
        "docs/handbook/README.md": Page(
            path="handbook/",
            title="Handbook – Deadlock Mod Builder",
            description=(
                "The Deadlock Mod Builder handbook: short, plain pages on every page, step and choice of the app, "
                "in the order a newcomer meets them."
            ),
            nav="handbook",
            label="the handbook",
            key="handbook",
        ),
    }
    for name, title, description in HANDBOOK_PAGES:
        # The app's name when the title has room for it (60 characters), else "Handbook".
        full = f"{title} – Deadlock Mod Builder"
        docs[f"docs/handbook/{name}.md"] = Page(
            path=f"handbook/{name}/",
            title=full if len(full) <= 60 else f"{title} – Handbook",
            description=description,
            nav="handbook",
            label=title,
            toc=True,
            key=f"handbook:{name}",
        )
    return docs


def english_faq(c: dict) -> list:
    repo, issues = c["repo"], c["issues"]
    return [
        ("What does Deadlock Mod Builder do?",
         "<p>It makes a model swap for Deadlock: your own character replaces a hero's model in the game, "
         "with its guns, materials and moving hair and cloth. People also call this a hero replacement mod "
         "or a custom skin. The result is a VPK file that the app installs in the game's "
         "<code>addons</code> folder.</p>"),
        ("Is it a mod manager?",
         "<p>No. A mod manager downloads and installs mods that other people made. Deadlock Mod Builder "
         "makes a mod from your own model file and installs the mods you build with it.</p>"),
        ("Can it change more than the character model?",
         "<p>Yes. The Extras replace hero icons, ability images and sounds, recolor ability and weapon "
         "effects, put your own models on ability objects and give the shop's items new icons and names. "
         "Motion replaces a hero's animation clips.</p>"),
        ("Is Deadlock Mod Builder free?",
         f'<p>Yes. It is open source under the <a href="{c["license"]}">GNU Affero General Public License v3.0 or later</a>, '
         f'and the source code is on <a href="{repo}">GitHub</a>.</p>'),
        ("Where is the official download?",
         f'<p>Installers are published only on the <a href="{repo}/releases/latest">Releases page</a> of '
         f'the GitHub repository <a href="{repo}">{esc(c["repo_name"])}</a>. '
         "Other Deadlock tools with similar names are separate projects.</p>"),
        ("Which model files can I use?",
         f"<p>{esc(c['formats'])}. You can also add a gun from a separate file.</p>"),
        ("Which Blender versions work?",
         f"<p>Blender {esc(c['blender'])}.</p>"),
        ("Do I need to install Python?",
         "<p>No. Blender runs in the background to prepare the model; no separate Python installation is needed.</p>"),
        ("Does it include game files or character models?",
         "<p>No. The app does not include Valve tools, game files or third-party character models. "
         "You install Deadlock and the tools listed above yourself, and bring your own model.</p>"),
        ("Does the app send any data?", c["privacy"]),
        ("Is this an official Valve tool?",
         "<p>No. This is an unofficial tool, not affiliated with or endorsed by Valve. "
         "Deadlock and its assets belong to their respective owners.</p>"),
        ("Where do I report a problem?",
         f'<p>Use the <a href="{issues}">issue templates</a> on GitHub. Include the app version '
         "(Settings → About this build), the model's file format, the hero, the steps, and the text from "
         f"<strong>Copy for support</strong>. The <a href=\"{c['troubleshooting']}\">troubleshooting page</a> "
         "covers common problems.</p>"),
    ]


def english_doc_links(c: dict) -> list:
    repo = c["repo"]
    return [
        (c["tutorial"], "Step-by-step tutorial",
         "How to make your first Deadlock character mod, from installing the tools to checking it in game."),
        (c["handbook"], "Handbook",
         "Short, plain pages for newcomers: every page, tab and choice of the app, which choice to take, "
         "a glossary and answers to common questions."),
        (c["guide"], "Model preparation guide",
         "The six steps, joint matches, textures, moving parts, the movement preview, gun customization "
         "and the Extras (sounds, effects, items, ability objects, colors)."),
        (c["troubleshooting"], "Troubleshooting", "Compatibility limits and fixes for common failures."),
        (c["changelog"], "Changelog", "What changed in each release."),
        (c["issues"], "Report a problem", "Bug reports and feature requests on GitHub."),
        (f"{repo}/releases", "All releases", "Installers and checksums for every version."),
        (repo, "Source code", "The app's source, licensed under the GNU AGPL v3.0 or later."),
    ]


ENGLISH = Language(
    code="en",
    prefix="",
    name="English",
    og_locale="en_US",
    readme="README.md",
    home=Page(
        path="",
        title="Deadlock Mod Builder – make Deadlock model swap mods",
        description=(
            "Free, open-source Windows app for Deadlock model swaps: it turns a Blender, FBX, glTF or MMD "
            "character into a hero replacement mod and installs it as a VPK."
        ),
        key="home",
    ),
    docs={
        "docs/FIRST_MOD.md": Page(
            path="make-a-deadlock-character-mod/",
            title="How to make a Deadlock character mod (model swap tutorial)",
            description=(
                "Step-by-step Deadlock model swap tutorial: replace a hero's model with your own Blender, "
                "FBX, glTF or MMD character and install the mod as a VPK."
            ),
            nav="tutorial",
            label="the step-by-step tutorial",
            toc=True,
            key="tutorial",
        ),
        "docs/MODEL_PREPARATION.md": Page(
            path="guide/",
            title="Model preparation guide – Deadlock Mod Builder",
            description=(
                "How Deadlock Mod Builder turns a character model into a Deadlock hero mod: the six steps, "
                "joint matches, textures, moving parts, your own gun and the Extras."
            ),
            nav="guide",
            label="the model preparation guide",
            toc=True,
            key="guide",
        ),
        "docs/TROUBLESHOOTING.md": Page(
            path="troubleshooting/",
            title="Troubleshooting – Deadlock Mod Builder",
            description=(
                "Fixes for common Deadlock Mod Builder problems: tool setup, Blender versions, joint matches, "
                "guns, physics, disk space, logs and the October 2026 camera fix."
            ),
            nav="troubleshooting",
            label="the troubleshooting page",
            toc=True,
            key="troubleshooting",
        ),
        **handbook_docs(),
        "CHANGELOG.md": Page(
            path="changelog/",
            title="Changelog – Deadlock Mod Builder",
            description=(
                "Release history of Deadlock Mod Builder, the Windows app that builds Deadlock hero model "
                "replacement mods: what is new and fixed in each version."
            ),
            nav="changelog",
            label="the changelog",
            key="changelog",
        ),
    },
    sections={name: name for name in (
        "Features", "What you need", "Installation", "Quick start", "Troubleshooting", "Privacy",
        "Documentation", "Building from source", "Contributing and support", "Security", "Credits", "License",
    )},
    pitch_prefix="{name} is ",
    sentence_end=". ",
    step=r"\*\*(?P<name>.+?):\*\*\s*(?P<text>.+)",
    formats=r"\(([^()]*DMX[^()]*)\)",
    quick_steps=6,
    title_width=60,
    description_range=(70, 160),  # what search results show of an English description
    foreign_note="",
    text={
        "skip": "Skip to content",
        "nav_label": "Main",
        "nav_tutorial": "Tutorial",
        "nav_handbook": "Handbook",
        "nav_guide": "Guide",
        "nav_troubleshooting": "Troubleshooting",
        "nav_changelog": "Changelog",
        "nav_github": "GitHub",
        "nav_download": "Download",
        "language": "Language",
        "language_label": "Language: ",  # read before the language name on the button
        "footer": (
            '<p>Deadlock Mod Builder is open source under the <a href="{license}">GNU Affero General Public License v3.0 or later</a>. '
            'Source code and releases are on <a href="{repo}">GitHub</a>.</p>\n'
            "    <p>Unofficial tool, not affiliated with or endorsed by Valve. Deadlock and its assets belong to their respective owners.</p>"
        ),
        "toc": "On this page",
        "table": "Table",
        "og_image_alt": "Deadlock Mod Builder: the app's Character & model step next to its name",
        "download_windows": "Download for Windows",
        "view_github": "View on GitHub",
        "release_meta": "Version {version} &middot; Windows x64 installer &middot; free and open source (AGPL-3.0-or-later)",
        "steps_title": "A Deadlock model swap, step by step",
        "tutorial_button": "Step-by-step tutorial",
        "features_title": "Features",
        "requirements_title": "What you need",
        "install_title": "Installation",
        "faq_title": "Questions",
        "docs_title": "Documentation and help",
    },
    faq=english_faq,
    doc_links=english_doc_links,
)


# ---------------------------------------------------------------- Simplified Chinese

# The handbook in Chinese: the same file names as HANDBOOK_PAGES, below docs/zh-CN/handbook/.
# (file name without .md, name in the page title, description)
CHINESE_HANDBOOK_PAGES = [
    ("what-you-need", "所需环境与首次启动",
     "制作第一个 Deadlock 模组之前需要准备什么，如何安装 Deadlock Mod Builder，以及首次启动时新手引导会询问哪些内容。"),
    ("folders-and-tools", "设置：文件夹与工具",
     "如何告诉 Deadlock Mod Builder 去哪里找 Deadlock、Blender、Source 2 Viewer CLI 和 Reduced CSDK 13，以及“测试我的设置”如何检查它们。"),
    ("the-app-window", "应用窗口",
     "Deadlock Mod Builder 的侧边栏、顶栏、页面的各个部分、说明、简单与专家模式、通知、日志和步骤耗时。"),
    ("projects", "项目",
     "Deadlock Mod Builder 项目的新建、打开、保存和另存为，撤销和重做，自定义预设，以及为另一位英雄制作项目副本。"),
    ("character-and-model", "第 1 步：角色与模型",
     "制作 Deadlock 模组的第 1 步：选择你的模组要替换的英雄和你的模型文件，并为项目命名。"),
    ("prepare-model", "第 2 步：准备模型",
     "制作 Deadlock 模组的第 2 步：应用把你的模型适配到英雄的骨架上。介绍“自动准备”做了什么，以及它停下时该怎么办。"),
    ("body-roles-and-joint-matches", "准备模型：身体部位和关节匹配",
     "“准备模型”的“身体部位”和“关节匹配”选项卡：你的模型的哪根骨骼是哪个关节，其他骨骼放到哪里。"),
    ("prepare-moving-parts", "准备模型：活动部件",
     "“准备模型”的“活动部件”选项卡：保留你的骨架中头发、布料和尾巴的骨骼，并为弹动添加胸部或臀部骨骼。"),
    ("prepare-gun", "准备模型：枪械",
     "“准备模型”的“枪械”选项卡：用你的枪械代替英雄的枪械、保留英雄的枪械或两把都拿，并通过拖动或按钮适配它。"),
    ("prepare-shape-keys", "准备模型：形态键",
     "“准备模型”的“形态键”选项卡：保留保存时的形状、使用基础形状，或用每个形态键一个滑块设置表情，你的模型会跟随变化。"),
    ("fit-and-review", "准备模型：适配与检查",
     "“准备模型”的“适配与检查”选项卡：比例和手臂、双脚、腿部、双手、游戏中的面部（测试版）以及各个按钮。"),
    ("appearance-and-weapons", "第 3 步：外观与武器",
     "制作 Deadlock 模组的第 3 步：检查准备好的模型的材质及其图片、面部图层、枪械和配饰。"),
    ("mesh-mapping", "第 4 步：网格映射",
     "制作 Deadlock 模组的第 4 步：选择英雄的每个部分在游戏中显示你的哪些网格，保留英雄自己的部件，然后进行分析。"),
    ("physics-and-preview", "第 5 步：物理与预览",
     "制作 Deadlock 模组的第 5 步：选择头发和布料如何摆动，并在动态预览中观看你的角色站立、奔跑和跳跃。"),
    ("fine-tune", "物理与预览：微调",
     "“物理与预览”的“微调”选项卡：每种部件类型的硬度、阻尼、重力和摆动范围，以及胸部、臀部和挂饰的开关。"),
    ("physics-moving-parts", "物理与预览：活动部件",
     "“物理与预览”的“活动部件”选项卡：你的模型的哪些部件会摆动、它们的部件类型和摆动方式，以及“已验证的布料配置”选项卡。"),
    ("build-and-install", "第 6 步：构建与安装",
     "制作 Deadlock 模组的第 6 步：项目检查清单、分析、VPK 槽位、构建模组、模组的大小、安装，以及需要在游戏中检查的内容。"),
    ("installed-mods", "已安装的模组和英雄标签文件",
     "“构建与安装”中的“已安装的模组”列表：addons 文件夹中的每个 VPK、标签、更新，以及本应用用于英雄标签、物品和地图纹理的文件。"),
    ("extras", "附加内容",
     "Deadlock Mod Builder 的“附加内容”页面：替换英雄的图标、声音和特效，为它重新着色，并更改物品、技能物体和地图图片。"),
    ("icons", "附加内容：图标",
     "“附加内容”的“图标”选项卡：用你自己的 PNG 或 JPG 替换英雄的图片，选择它的摆放方式，暂停或移除它。"),
    ("sounds", "附加内容：声音",
     "“附加内容”的“声音”选项卡：替换英雄的语音、技能和武器声音或将其静音，并选择你的文件中要播放的那一段。"),
    ("effects", "附加内容：特效",
     "“附加内容”的“特效”选项卡：在简单或高级模式中为英雄的技能和武器特效换上新颜色，或替换特效文件。"),
    ("colors", "附加内容：颜色",
     "“附加内容”的“颜色”选项卡：点击角色上的颜色，为英雄自己的材质或你的模型的材质重新着色，再调整或染色。"),
    ("items", "附加内容：物品",
     "“附加内容”的“物品”选项卡：为商店中的物品换上新的图标和名称，对每位英雄都生效，通过本应用自己的一个文件在这台电脑上应用。"),
    ("objects", "附加内容：技能物体",
     "“附加内容”的“技能物体”选项卡：把你自己的模型放到英雄技能的物体上，适配它，并选择它如何运动。"),
    ("map-textures", "附加内容：地图纹理",
     "“附加内容”的“地图纹理”选项卡：替换藏身处的图片以及对局地图上的海报、广告和横幅，通过本应用自己的一个文件在这台电脑上应用。"),
    ("select-screen", "选择界面",
     "“选择界面”页面：你的模组会改变英雄选择界面上的哪些内容，从菜单动画、选人卡片图片到技能图片。"),
    ("name-picture", "选择界面：名称图片",
     "“选择界面”页面的“名称图片”方框：用你自己的 SVG 或 PNG 作为英雄的名称，并选择它在名称区域中的位置。"),
    ("hero-tags", "选择界面：英雄标签",
     "“选择界面”页面的“英雄标签”方框：英雄名称下方的三个短词、它们的限制和颜色，以及共享的英雄标签文件。"),
    ("ability-pictures", "选择界面：选人卡片图片和技能图片",
     "“选择界面”页面的“选人卡片图片”和“技能图片”方框：替换英雄网格中英雄的卡片及其技能图片。"),
    ("menu-animations", "选择界面：菜单动画",
     "“选择界面”页面的“菜单动画”方框：英雄在菜单界面上做什么，以及如何用另一段动画替换它。"),
    ("motion", "动作",
     "“动作”页面：在你的角色上播放英雄的动画，并用动画片段文件、你自己的动画或游戏中的动画替换某个动画片段。"),
    ("settings", "设置",
     "Deadlock Mod Builder 的“设置”页面：常规、外观及其主题、文件夹与工具、存储、高级、快捷键和关于此版本。"),
    ("choose-model-fitting", "该选哪一项：模型适配",
     "匹配英雄比例还是保留原模型比例：你的角色该选哪种模型适配，以及每一种会改变什么。"),
    ("choose-leg-joints", "该选哪一项：腿部关节",
     "“准备模型”中五种腿部关节选择的说明：什么时候默认选项合适，以及膝盖在深度弯曲时被拉伸该试什么。"),
    ("choose-feet-on-the-floor", "该选哪一项：双脚贴地",
     "对齐脚踝、缩短小腿、缩短或拉长腿部，还是整体移动角色：鞋子伸到地面以下或悬空时，双脚贴地该选哪种方式。"),
    ("choose-own-arms", "该选哪一项：自带的手臂",
     "你的模型自带的手臂（默认）还是适配到英雄的手臂：自带的手臂保留什么，应用何时改用适配，何时该选适配的手臂。"),
    ("choose-moving-parts", "该选哪一项：活动部件和布料",
     "三种物理模式、部件类型、刚性和摆动方式：如何选择头发、布料、尾巴和披风的摆动方式。"),
    ("glossary", "术语表",
     "用简单的话解释 Deadlock Mod Builder 使用的每个词，按汉语拼音排列：从 addons 文件夹、安装和摆动范围到准备和自定义。"),
    ("faq", "问答",
     "新手最常问的 Deadlock Mod Builder 问题的简短回答：模型、英雄、枪械、活动部件、安装和更新。"),
    ("whats-new", "本版本的新内容",
     "Deadlock Mod Builder 本版本及之前几个版本的新内容：用简单的话说明最大的变化，并链接到介绍它们的页面。"),
]


def chinese_handbook_docs() -> dict:
    docs = {
        "docs/zh-CN/handbook/README.md": Page(
            path="zh-cn/handbook/",
            title="手册 – Deadlock Mod Builder",
            description=(
                "Deadlock Mod Builder 手册：用简短易懂的页面介绍应用的每个页面、步骤和选择，"
                "按新手遇到它们的顺序排列。"
            ),
            nav="handbook",
            label="手册",
            key="handbook",
            lang="zh-Hans",
        ),
    }
    for name, title, description in CHINESE_HANDBOOK_PAGES:
        full = f"{title} – Deadlock Mod Builder"
        docs[f"docs/zh-CN/handbook/{name}.md"] = Page(
            path=f"zh-cn/handbook/{name}/",
            title=full if display_width(full) <= 60 else f"{title} – 手册",
            description=description,
            nav="handbook",
            label=title,
            toc=True,
            key=f"handbook:{name}",
            lang="zh-Hans",
        )
    return docs


def chinese_faq(c: dict) -> list:
    repo, issues, note = c["repo"], c["issues"], c["note"]
    return [
        ("Deadlock Mod Builder 能做什么？",
         "<p>它为 Deadlock 制作模型替换：用你自己的角色替换游戏中某个英雄的模型，包括它的枪械、材质，"
         "以及会摆动的头发和布料。这类模组也被称为英雄替换模组或自定义皮肤。制作结果是一个 VPK 文件，"
         "应用会把它安装到游戏的 <code>addons</code> 文件夹中。</p>"),
        ("它是模组管理器吗？",
         "<p>不是。模组管理器用来下载和安装别人制作的模组。Deadlock Mod Builder "
         "用你自己的模型文件制作模组，并安装你用它构建的模组。</p>"),
        ("除了角色模型，还能改别的吗？",
         "<p>可以。附加内容（Extras）可以替换英雄图标、技能图片和声音，为技能和武器特效重新着色，"
         "把你自己的模型放到技能物体上，还能为商店中的物品换上新的图标和名称。"
         "动作（Motion）可以替换英雄的动画片段。</p>"),
        ("Deadlock Mod Builder 免费吗？",
         f'<p>免费。它是开源软件，采用 <a href="{c["license"]}">GNU Affero 通用公共许可证 v3.0 或更高版本</a>'
         f'（AGPL-3.0-or-later），源代码在 <a href="{repo}">GitHub</a> 上。</p>'),
        ("官方下载在哪里？",
         f'<p>安装程序只发布在 GitHub 仓库 <a href="{repo}">{esc(c["repo_name"])}</a> 的 '
         f'<a href="{repo}/releases/latest">Releases 页面</a>上。名称相似的其他 Deadlock 工具都是独立的项目。</p>'),
        ("可以使用哪些模型文件？",
         f"<p>{esc(c['formats'])}。还可以从单独的文件添加枪械。</p>"),
        ("支持哪些 Blender 版本？",
         f"<p>Blender {esc(c['blender'])}。</p>"),
        ("需要安装 Python 吗？",
         "<p>不需要。Blender 在后台运行来准备模型，无需另外安装 Python。</p>"),
        ("它包含游戏文件或角色模型吗？",
         "<p>不包含。本应用不包含 Valve 的工具、游戏文件或第三方角色模型。"
         "Deadlock 和上面列出的工具需要你自己安装，模型也需要你自备。</p>"),
        ("应用会发送数据吗？", c["privacy"]),
        ("这是 Valve 的官方工具吗？",
         "<p>不是。这是一个非官方工具，与 Valve 无关，也未获得 Valve 的认可。"
         "Deadlock 及其资源归各自的所有者所有。</p>"),
        ("在哪里报告问题？",
         f'<p>请使用 GitHub 上的<a href="{issues}">问题模板</a>。请附上应用版本'
         "（设置（Settings）→ 关于此版本（About this build））、模型的文件格式、英雄、操作步骤，"
         "以及<strong>复制支持信息</strong>（Copy for support）得到的文本。"
         f'<a href="{c["troubleshooting"]}" hreflang="en">故障排除页面</a>{note}介绍了常见问题。</p>'),
    ]


def chinese_doc_links(c: dict) -> list:
    repo, note = c["repo"], c["note"]
    return [
        (c["tutorial"], "分步教程",
         "如何制作你的第一个 Deadlock 角色模组：从安装工具到在游戏中检查。"),
        (c["handbook"], "手册",
         "写给新手的简短易懂的页面：应用的每个页面、选项卡和选择，该选哪一项，"
         "还有术语表和常见问题的解答。"),
        (c["guide"], "模型准备指南" + note,
         "六个步骤、关节匹配、贴图、活动部件、动态预览、枪械自定义，以及附加内容"
         "（声音、特效、物品、技能物体、颜色）。"),
        (c["troubleshooting"], "故障排除" + note, "兼容性限制和常见故障的解决方法。"),
        (c["changelog"], "更新日志" + note, "每个版本的更改内容。"),
        (c["issues"], "报告问题", "在 GitHub 上提交错误报告和功能请求。"),
        (f"{repo}/releases", "所有版本", "每个版本的安装程序和校验值。"),
        (repo, "源代码", "应用的源代码，采用 GNU AGPL v3.0 或更高版本授权。"),
    ]


CHINESE = Language(
    code="zh-Hans",
    prefix="zh-cn/",
    name="简体中文",
    og_locale="zh_CN",
    readme="README.zh-CN.md",
    home=Page(
        path="zh-cn/",
        title="Deadlock Mod Builder – 制作 Deadlock 模型替换模组",
        description=(
            "免费开源的 Windows 应用，用于制作 Deadlock 模型替换：把 Blender、FBX、glTF 或 MMD "
            "角色做成英雄替换模组，并以 VPK 形式安装。"
        ),
        key="home",
        lang="zh-Hans",
    ),
    docs={
        "docs/zh-CN/FIRST_MOD.md": Page(
            path="zh-cn/make-a-deadlock-character-mod/",
            title="如何制作 Deadlock 角色模组（模型替换教程）",
            description=(
                "Deadlock 模型替换分步教程：用你自己的 Blender、FBX、glTF 或 MMD 角色替换英雄的模型，"
                "并以 VPK 形式安装模组。"
            ),
            nav="tutorial",
            label="分步教程",
            toc=True,
            key="tutorial",
            lang="zh-Hans",
        ),
        **chinese_handbook_docs(),
    },
    sections={
        "Features": "功能",
        "What you need": "所需环境",
        "Installation": "安装",
        "Quick start": "快速上手",
        "Troubleshooting": "故障排除",
        "Privacy": "隐私",
        "Documentation": "文档",
        "Building from source": "从源代码构建",
        "Contributing and support": "参与贡献与支持",
        "Security": "安全",
        "Credits": "致谢",
        "License": "许可证",
    },
    pitch_prefix="{name} 是",
    sentence_end="。",
    # **角色与模型**（Character & model）：…  The bold ends before the full-width
    # parenthesis and colon: CommonMark does not close ** right after punctuation
    # that is followed by a letter.
    step=r"\*\*(?P<name>.+?)\*\*(?P<orig>（[^（）]*）)?：\s*(?P<text>.+)",
    formats=r"（([^（）]*DMX[^（）]*)）",
    quick_steps=6,
    title_width=60,
    # Search results show roughly 80 Chinese characters of a description, each
    # about twice as wide as a Latin letter: 40 to 80 Chinese characters, that
    # is a width of 80 to 160 (Latin letters and digits in it count 1).
    description_range=(80, 160),
    foreign_note="（英文）",
    text={
        "skip": "跳到正文",
        "nav_label": "主导航",
        "nav_tutorial": "教程",
        # The guide, troubleshooting and changelog are English only: the Chinese name with the foreign note.
        "nav_handbook": "手册",
        "nav_guide": '指南<span class="nav-note">（英文）</span>',
        "nav_troubleshooting": '故障排除<span class="nav-note">（英文）</span>',
        "nav_changelog": '更新日志<span class="nav-note">（英文）</span>',
        "nav_github": "GitHub",
        "nav_download": "下载",
        "language": "语言",
        "language_label": "语言：",
        "footer": (
            '<p>Deadlock Mod Builder 是开源软件，采用 <a href="{license}">GNU Affero 通用公共许可证 v3.0 或更高版本</a>'
            '（AGPL-3.0-or-later）。源代码和各个版本发布在 <a href="{repo}">GitHub</a> 上。</p>\n'
            "    <p>非官方工具，与 Valve 无关，也未获得 Valve 的认可。Deadlock 及其资源归各自的所有者所有。</p>"
        ),
        "toc": "本页内容",
        "table": "表格",
        "og_image_alt": "Deadlock Mod Builder：应用名称旁是应用的“角色与模型”步骤",
        "download_windows": "下载 Windows 版",
        "view_github": "在 GitHub 上查看",
        "release_meta": "版本 {version} &middot; Windows x64 安装程序 &middot; 免费开源（AGPL-3.0-or-later）",
        "steps_title": "分步完成 Deadlock 模型替换",
        "tutorial_button": "分步教程",
        "features_title": "功能",
        "requirements_title": "所需环境",
        "install_title": "安装",
        "faq_title": "常见问题",
        "docs_title": "文档与帮助",
    },
    faq=chinese_faq,
    doc_links=chinese_doc_links,
)

LANGUAGES = [ENGLISH, CHINESE]
