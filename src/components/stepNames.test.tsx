import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { OPERATIONS, SKIP_REASONS, STEP_TEMPLATES, operationName, stepMatches, stepName, stepReason } from './stepNames';
import { Timings } from './Timings';
import type { TimingReport, TimingStep } from '../models';

const crate = (name: string, files: string[]) => files.map(file => `src-tauri/crates/${name}/src/${file}.rs`);
const RUST = [
  ...crate('deadlock-components', ['service']),
  ...crate('deadlock-pipeline', ['ability_objects', 'build', 'bundle', 'cloth_authoring', 'compilation', 'inspect', 'model_compile', 'motion', 'package', 'prepare', 'secondary_motion', 'sources']),
  ...crate('deadlock-preparation', ['service']),
  ...crate('deadlock-preview', ['gltf', 'lib']),
  ...crate('deadlock-tools', ['acquisition', 'compiler', 'validation']),
  ...['app', 'catalogs', 'diagnostics', 'installed_mods', 'made_clips', 'map_pictures', 'name_trace', 'objects', 'preparation', 'setup', 'setup_test', 'storage', 'vpk_slots', 'workflows'].map(file => `src-tauri/src/${file}.rs`),
];
/** Every operation name the app's own Rust gives (`operation`, `waiting_operation`, `with_pipeline` and the items
 * and map wrappers), with the names chosen by an `if` or a `match` before the closure; test modules left out. */
function rustOperations(): string[] {
  const folder = join(process.cwd(), 'src-tauri', 'src');
  const names = new Set<string>();
  for (const file of readdirSync(folder).filter(name => name.endsWith('.rs'))) {
    const text = readFileSync(join(folder, file), 'utf8').replace(/\r\n/g, '\n').split(/#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)?mod /)[0];
    for (const call of text.matchAll(/\b(?:operation|waiting_operation|with_pipeline|items_operation|maps_operation)\(([^|]*)\|/g)) {
      for (const literal of call[1].matchAll(/"([^"\\]*)"/g)) names.add(literal[1]);
    }
  }
  return [...names];
}
/** Every step name and skip reason the Rust code of the app and its crates gives (`measure`, `start_step`, `step`,
 * `child`, `skip_step`; a `format!` text with its holes as `X`); test modules, `tests` folders and `*_tests.rs` left
 * out. `setup_test.rs` is left out too: its `step` names the rows of Test my setup, not timed steps. */
function rustSteps(): { steps: Map<string, string>; reasons: Map<string, string> } {
  const root = join(process.cwd(), 'src-tauri');
  const files: string[] = [];
  const walk = (dir: string) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) { if (!['target', 'tests', 'examples', 'benches', 'gen', 'resources'].includes(entry.name)) walk(path); }
      else if (entry.name.endsWith('.rs') && !entry.name.endsWith('_tests.rs') && entry.name !== 'setup_test.rs') files.push(path);
    }
  };
  walk(join(root, 'src'));
  walk(join(root, 'crates'));
  const steps = new Map<string, string>(), reasons = new Map<string, string>();
  const shown = (literal: string) => literal.replace(/\\(["\\])/g, '$1').replace(/\{[^}]*\}/g, 'X');
  for (const path of files) {
    const text = readFileSync(path, 'utf8').replace(/\r\n/g, '\n').split(/#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)?mod /)[0];
    const where = path.slice(root.length + 1);
    for (const call of text.matchAll(/\b(?:measure|start_step|step|child)\(\s*(?:[\w&.]+\s*,\s*)?(?:&?format!\(\s*)?"((?:\\.|[^"\\])*)"/g)) steps.set(shown(call[1]), where);
    for (const call of text.matchAll(/skip_step\(([\s\S]*?)\)\s*;/g)) {
      const [name, reason] = [...call[1].matchAll(/"((?:\\.|[^"\\])*)"/g)].map(literal => shown(literal[1]));
      if (name) steps.set(name, where);
      if (reason) reasons.set(reason, where);
    }
  }
  return { steps, reasons };
}
const step =(id: string, name: string): TimingStep => ({id, name, parent_id:null, status:'succeeded', started_utc:'2026-10-06T00:00:00Z', finished_utc:'2026-10-06T00:00:10Z', inclusive_ns:1e9, exclusive_ns:1e9, error:null, reason:null});
const report: TimingReport = {schema_version:1, operation:'Prepare model', run_id:'run', started_utc:'2026-10-06T00:00:00Z', finished_utc:'2026-10-06T00:00:10Z', status:'succeeded', total_ns:2e9, events:[],
  steps:[step('a','Verify Blender launch'), step('b','Build material: materials/body.vmat'), step('c','A step the app does not know')]};

afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('step names', () => {
  it('match the names the back end gives its steps', () => {
    expect(missingInRust(STEP_TEMPLATES, RUST)).toEqual([]);
  });

  it('skip reasons and operation names match the back end, and read in Chinese', async () => {
    expect(missingInRust(SKIP_REASONS, RUST)).toEqual([]);
    expect(missingInRust(OPERATIONS, RUST)).toEqual([]);
    const operations = rustOperations();
    expect(operations.length).toBeGreaterThan(50);
    expect(operations.filter(name => !(OPERATIONS as readonly string[]).includes(name))).toEqual([]);
    expect(stepReason('Installation is disabled')).toBe('Installation is disabled');
    await act(() => setLanguage('zh-CN'));
    expect(stepReason('Installation is disabled')).not.toMatch(/[A-Za-z]/);
    expect(operationName('Build project')).not.toMatch(/[A-Za-z]/);
    expect(operationName('Resume preparation review')).toBe('继续检查准备结果');
    expect(operations.filter(name => /[A-Za-z]/.test(operationName(name).replace(/Blender|Steam|DepotDownloader|VPK|3D/g, '')))).toEqual([]);
    expect(stepReason('Something else')).toBe('Something else');
    render(<Timings report={{ ...report, operation: 'Build project', steps: [{ ...step('s', 'Install'), status: 'skipped', reason: 'Installation is disabled' }] }} openReport={() => undefined} busy={false}/>);
    expect(screen.queryByText('Build project')).not.toBeInTheDocument();
    expect(screen.queryByText('Installation is disabled')).not.toBeInTheDocument();
  });

  it('every step name and skip reason the Rust code gives reads in Chinese', async () => {
    const { steps, reasons } = rustSteps();
    expect(steps.size).toBeGreaterThan(200);
    expect(reasons.size).toBeGreaterThan(5);
    // Steps of the crates are read as well as those of the app.
    for (const name of ["Find your model's separate parts", "Keep the hero's cloth moving on the menu screens", 'Verify Blender launch']) expect(steps.has(name), name).toBe(true);
    await act(() => setLanguage('zh-CN'));
    const english = (shown: string) => !/[㐀-鿿]/.test(shown);
    expect(english(stepName('A step the app does not know'))).toBe(true);
    expect([...steps].filter(([name]) => english(stepName(name))).map(([name, where]) => `${name} (${where})`)).toEqual([]);
    expect([...reasons].filter(([reason]) => english(stepReason(reason))).map(([reason, where]) => `${reason} (${where})`)).toEqual([]);
  });

  it('read in Chinese with their values, and as they came in English', async () => {
    expect(stepName('Verify Blender launch')).toBe('Verify Blender launch');
    await act(() => setLanguage('zh-CN'));
    expect(stepName('Verify Blender launch')).toBe('检查 Blender 能否启动');
    expect(stepName('Build material: materials/body.vmat')).toBe('构建材质：materials/body.vmat');
    expect(stepName('Discover character effects')).toBe('查找角色特效');
    expect(stepName('A step the app does not know')).toBe('A step the app does not know');
    expect(stepMatches('Verify Blender launch', 'blender')).toBe(true);
    expect(stepMatches('Verify Blender launch', '启动')).toBe(true);
  });

  it('show in Step timings in Chinese, found by either name', async () => {
    await act(() => setLanguage('zh-CN'));
    render(<Timings report={report} openReport={() => {}} busy={false}/>);
    expect(screen.getByText('检查 Blender 能否启动')).toBeInTheDocument();
    expect(screen.getByText('A step the app does not know')).toBeInTheDocument();
    fireEvent.change(screen.getByRole('textbox'), {target:{value:'Verify'}});
    expect(screen.getByText('检查 Blender 能否启动')).toBeInTheDocument();
    fireEvent.change(screen.getByRole('textbox'), {target:{value:'构建材质'}});
    expect(screen.getByText('构建材质：materials/body.vmat')).toBeInTheDocument();
    expect(screen.queryByText('检查 Blender 能否启动')).toBeNull();
  });
});
