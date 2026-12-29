import { act, cleanup, render, screen, fireEvent } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { FieldCheck, Project, Settings, SetupTest } from '../models';
import { SettingsPage, SetupTestPanel } from '../components/SettingsPage';
import { setLanguage } from '../i18n';
import { namesBlender } from '../askedRow';
import { OnboardingPage } from './OnboardingPage';
import { missingInRust } from '../i18n/backendTextRust';
import { FIELD_LINES, TEST_LINES, shownSetupLine } from './setupLines';

// The setup's back-end lines (the path check under each tool field and the steps of Test my setup)
// are drawn in Chinese in the Chinese interface; what the back end wrote stays English underneath.
const RUST = ['src-tauri/crates/deadlock-tools/src/setup_checks.rs', 'src-tauri/crates/deadlock-tools/src/toolchain.rs', 'src-tauri/src/setup_test.rs', 'src-tauri/src/blender_check.rs'];
const NOT_SET = 'The model compiler is not set up. Choose Reduced CSDK 13 as the Community SDK in Settings: it compiles the hero model too, so nothing else needs installing.';
const BLENDER = 'Blender is not set. It is needed to prepare Blender, FBX, glTF and MMD models; Detect tools finds an installed Blender.';
const empty: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const checks: FieldCheck[] = [
  {field:'workspace',state:'ok',message:'Folder found.'},
  {field:'deadlock',state:'problem',message:String.raw`Choose the Deadlock game folder (the one that contains the game folder), for example C:\Program Files (x86)\Steam\steamapps\common\Deadlock. Click Detect tools to find it through Steam.`},
  {field:'pak',state:'problem',message:String.raw`Choose pak01_dir.vpk from the game, for example C:\Program Files (x86)\Steam\steamapps\common\Deadlock\game\citadel\pak01_dir.vpk.`},
  {field:'blender',state:'warning',message:BLENDER},
  {field:'mmd_tools',state:'optional',message:'MMD Tools is not installed for Blender 5.2. Only MMD models (.pmx, .pmd) need it: in Blender 5.2, open Edit → Preferences → Get Extensions, search for MMD Tools and click Install.'},
  {field:'source2viewer',state:'problem',message:String.raw`Choose Source2Viewer-CLI.exe from the Windows x64 command-line download (cli-windows-x64.zip), for example C:\Tools\Source2Viewer\Source2Viewer-CLI.exe.`},
  {field:'csdk',state:'problem',message:String.raw`Choose the extracted Reduced_CSDK_13 folder (it contains the folders game and content), for example C:\CSDK13.`},
  {field:'resourcecompiler',state:'problem',message:String.raw`Choose resourcecompiler.exe in the SDK's game\bin\win64 folder, for example C:\CSDK13\game\bin\win64\resourcecompiler.exe.`},
  {field:'cswin',state:'problem',message:NOT_SET},
];
const failed: SetupTest = {passed:false, steps:[
  {name:'Paths in Settings',passed:false,detail:'Settings has a wrong path. Fix the paths marked in red in Settings (Fix all marked paths can help).',error:{kind:'validation',message:'Settings has a wrong path. Fix the paths marked in red in Settings (Fix all marked paths can help).',details:'Community SDK: …'} as never},
  {name:'Material compiler (Community SDK)',passed:false,detail:'Choose the Community SDK folder in Settings.',error:{kind:'tool',message:'Choose the Community SDK folder in Settings.',details:''} as never},
  {name:'Model compiler (Reduced CSDK 13 or model toolset)',passed:true,detail:'The Community SDK compiles the models: its compiler answers and reads ModelDoc format 37. No separate model toolset is needed. Compile your hero once to be sure it builds.'},
]};
const noop = () => undefined;

afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('The setup guide', () => {
  const project = {name:'New mod',original_model:'',dmx:'',preparation_source:'',customization:{}} as unknown as Project;
  const files = {Deadlock:true,'Original VPK':true,CSDK:true,'Resource compiler':true,'Source 2 Viewer CLI':true};
  it.each([
    ['tools that are not found', {files_found:{...files,Deadlock:false,'Original VPK':false,'Source 2 Viewer CLI':false},model_status:'',model_files_found:false}, '', '仍需设置：Deadlock 安装位置、Deadlock 游戏资源包、Source 2 Viewer CLI、模型编译器、工作区文件夹。', 'Still needed: Deadlock, Original VPK, Source 2 Viewer CLI, Model compiler, Workspace folder.'],
    ['no Community SDK', {files_found:{...files,CSDK:false},model_status:'',model_files_found:false}, 'C:\\Work', '仍需设置：Reduced CSDK 13（社区 SDK）。', 'Still needed: Reduced CSDK 13 (Community SDK).'],
    ['wrong paths', {files_found:files,model_status:'',model_files_found:true,fields:['deadlock','resourcecompiler','cswin_resourcecompiler'].map(field => ({field,state:'problem' as const,message:'x'}))}, 'C:\\Work', '仍需设置：Deadlock 安装位置（路径错误）、资源编译器（路径错误）、模型编译器可执行文件（路径错误）。', 'Still needed: Deadlock installation (wrong path), Resource compiler (wrong path), Model compiler executable (wrong path).'],
  ])('names what is still needed in the interface language: %s', async (_what, status, workspace, chinese, english) => {
    render(<OnboardingPage startStep={1} active project={project} settings={{...empty, workspace}} busy={false} dirty={false} status={status}
      updateSettings={noop} saveSettings={noop} detect={noop} check={noop} verify={noop} fail={noop} go={noop} openProject={noop} chooseModel={noop} analyze={noop}/>);
    expect(screen.getByText(/^Still needed/).textContent).toBe(english);
    await act(() => setLanguage('zh-CN'));
    expect(screen.getByText(/^仍需设置/).textContent).toBe(chinese);
  });
});

describe('The setup lines of the back end', () => {
  it('match the English the Rust code writes', () => {
    expect(missingInRust([...FIELD_LINES, ...TEST_LINES], RUST)).toEqual([]);
  });

  it('read in Chinese with their values in place, and as they came in English', async () => {
    expect(shownSetupLine('Folder found.')).toBe('Folder found.');
    await act(() => setLanguage('zh-CN'));
    expect(shownSetupLine('Folder found.')).toBe('已找到文件夹。');
    expect(shownSetupLine(checks[1].message)).toBe(String.raw`请选择 Deadlock 游戏文件夹（其中包含 game 文件夹），例如 C:\Program Files (x86)\Steam\steamapps\common\Deadlock。点击“检测工具”可通过 Steam 找到它。`);
    expect(shownSetupLine(checks[2].message)).toBe(String.raw`请选择游戏中的 pak01_dir.vpk，例如 C:\Program Files (x86)\Steam\steamapps\common\Deadlock\game\citadel\pak01_dir.vpk。`);
    expect(shownSetupLine(BLENDER)).toBe('尚未设置 Blender。准备 Blender、FBX、glTF 和 MMD 模型时需要它；“检测工具”可找到已安装的 Blender。');
    expect(shownSetupLine(checks[5].message)).toBe(String.raw`请选择 Windows x64 命令行下载包（cli-windows-x64.zip）中的 Source2Viewer-CLI.exe，例如 C:\Tools\Source2Viewer\Source2Viewer-CLI.exe。`);
    expect(shownSetupLine(checks[6].message)).toBe(String.raw`请选择解压后的 Reduced_CSDK_13 文件夹（其中包含 game 和 content 文件夹），例如 C:\CSDK13。`);
    expect(shownSetupLine(checks[7].message)).toBe(String.raw`请选择 SDK 的 game\bin\win64 文件夹中的 resourcecompiler.exe，例如 C:\CSDK13\game\bin\win64\resourcecompiler.exe。`);
    expect(shownSetupLine(NOT_SET)).toBe('尚未设置模型编译器。请在设置中将 Reduced CSDK 13 选为社区 SDK：它也能编译英雄模型，无需另外安装。');
    expect(shownSetupLine(checks[4].message)).toContain('Blender 5.2 尚未安装 MMD Tools。');
    // Lines put together from two sentences, and names inside a line.
    expect(shownSetupLine(String.raw`This is a folder inside the SDK. The SDK itself is C:\CSDK13.`)).toBe(String.raw`这是 SDK 里面的一个文件夹。SDK 本身是 C:\CSDK13。`);
    expect(shownSetupLine(String.raw`This file is not a readable game archive: choose pak01_dir.vpk in game\citadel, or let Steam verify the game files.`)).toBe(String.raw`此文件不是可读取的游戏资源包：请选择 game\citadel 中的 pak01_dir.vpk，或让 Steam 验证游戏文件。`);
    expect(shownSetupLine(String.raw`game\citadel\pak01_dir.vpk in this folder is not a readable game archive. Let Steam verify the game files, or choose the folder that Steam runs the game from.`)).toBe(String.raw`此文件夹中的 game\citadel\pak01_dir.vpk 不是可读取的游戏资源包。请让 Steam 验证游戏文件，或选择 Steam 运行游戏所用的文件夹。`);
    expect(shownSetupLine('VPK tool found.')).toBe('已找到 VPK 工具。');
    expect(shownSetupLine('This is not blender.exe.')).toBe('这不是 blender.exe。');
    expect(shownSetupLine('This is not Blender.')).toBe('这不是 Blender。');
    expect(shownSetupLine('This program could not be started.')).toBe('无法启动此程序。');
    // The notes of Test my setup, also behind the step's sentence, and the field they lead to.
    for (const note of TEST_LINES.filter(line => line.includes('as Blender in Settings'))) {
      const shown = shownSetupLine(`Every required path in Settings points at the right file or folder. ${note}`);
      expect(shown.replace(/blender\.exe|Blender|FBX|glTF|MMD/g, ''), note).not.toMatch(/[A-Za-z]/);
      expect(namesBlender(note)).toBe(true);
    }
    expect(shownSetupLine('This is Blender 4.1.2, which the app does not support. Supported: Blender 4.2–4.5, 5.0, 5.2 LTS or 5.3.')).toBe('这是 Blender 4.1.2，应用不支持此版本。支持的版本：Blender 4.2–4.5、5.0、5.2 LTS 或 5.3。');
    expect(shownSetupLine(failed.steps[2].detail)).toContain('读取 ModelDoc 格式 37。');
    expect(shownSetupLine('The cswin model compiler answers and reads an unknown format. Compile your hero once to be sure it builds.')).toBe('cswin 模型编译器有响应，读取未知格式。请编译一次你的英雄，确认能够构建。');
    expect(shownSetupLine('Something the list does not know.')).toBe('Something the list does not know.');
  });

  it('read the model toolset\'s missing files in Chinese, with the path and the reason in place', async () => {
    const tail = ' Open Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…, download or verify the toolset, then click Use this toolset in settings and save.';
    const compiler = String.raw`C:\Tools\cs2\game\bin\win64\resourcecompiler.exe`;
    const plain = `Model compiler is missing: ${compiler}.${tail}`;
    const elsewhere = String.raw`Model compiler is missing: ${compiler}. The toolset itself is C:\Tools\cs2; choose that folder.` + tail;
    const game = String.raw`Model game configuration is missing: C:\Tools\cs2\game\csgo\gameinfo.gi. The toolset is incomplete; run Verify existing acquisition in Set up model compiler… and download again if files are missing.`;
    await act(() => setLanguage('zh-CN'));
    expect(shownSetupLine(plain)).toBe(`缺少模型编译器：${compiler}。请打开“设置 → 高级 → 下载的模型工具集（旧版设置） → 设置模型编译器…”，下载或验证工具集，然后点击“在设置中使用此工具集”并保存。`);
    expect(shownSetupLine(elsewhere)).toContain(String.raw`${compiler}。工具集本身是 C:\Tools\cs2；请选择那个文件夹。请打开`);
    expect(shownSetupLine(game)).toBe(String.raw`缺少模型的游戏配置：C:\Tools\cs2\game\csgo\gameinfo.gi。工具集不完整；请在“设置模型编译器…”中运行“验证已获取的文件”，如有文件缺失请重新下载。`);
  });

  it('are drawn in Chinese under the tool fields', async () => {
    await act(() => setLanguage('zh-CN'));
    render(<SettingsPage update={noop} persist={noop} busy={false} dirty={false} fail={noop} detect={noop} check={noop} settings={empty} status={null} fields={checks}/>);
    expect(screen.getByText('已找到文件夹。')).toBeInTheDocument();
    expect(screen.getByText('尚未设置 Blender。准备 Blender、FBX、glTF 和 MMD 模型时需要它；“检测工具”可找到已安装的 Blender。')).toBeInTheDocument();
    expect(screen.getByText(/^Blender 5\.2 尚未安装 MMD Tools。/)).toBeInTheDocument();
    expect(screen.getAllByText('尚未设置模型编译器。请在设置中将 Reduced CSDK 13 选为社区 SDK：它也能编译英雄模型，无需另外安装。').length).toBeGreaterThan(0);
    expect(screen.queryByText(/Choose|is not set/)).toBeNull();
  });

  it('name the steps of Test my setup and their first lines in Chinese, with nothing empty above a failed step’s card', async () => {
    await act(() => setLanguage('zh-CN'));
    render(<SetupTestPanel test={async () => failed} busy={false}/>);
    await act(async () => { fireEvent.click(screen.getByRole('button', {name:'测试我的设置'})); });
    expect(await screen.findByText('✕ 设置中的路径')).toBeInTheDocument();
    expect(screen.getByText('✕ 材质编译器（社区 SDK）')).toBeInTheDocument();
    expect(screen.getByText('✓ 模型编译器（Reduced CSDK 13 或模型工具集）')).toBeInTheDocument();
    expect(screen.getByText('设置中有错误的路径。请修正设置中标红的路径（“修复所有标记的路径”可以帮忙）。')).toBeInTheDocument();
    expect(screen.getByText('请在设置中选择社区 SDK 文件夹。')).toBeInTheDocument();
    // The technical details keep the English for support; the drawn names and first lines do not.
    expect([...document.querySelectorAll('.setup-test-steps strong')].map(el => el.textContent).filter(text => /[A-Za-z]{4} [a-z]/.test(text ?? '') && !/Reduced CSDK/.test(text ?? ''))).toEqual([]);
    for (const item of document.querySelectorAll('.setup-test-steps li.failed')) {
      expect([...item.children].filter(child => !child.textContent && !child.children.length)).toEqual([]);
    }
  });
});
