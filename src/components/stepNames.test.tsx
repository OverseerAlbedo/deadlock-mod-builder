import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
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
  ...['app', 'catalogs', 'diagnostics', 'made_clips', 'name_trace', 'objects', 'preparation', 'setup', 'storage', 'vpk_slots', 'workflows'].map(file => `src-tauri/src/${file}.rs`),
];
const step = (id: string, name: string): TimingStep => ({id, name, parent_id:null, status:'succeeded', started_utc:'2026-10-06T00:00:00Z', finished_utc:'2026-10-06T00:00:10Z', inclusive_ns:1e9, exclusive_ns:1e9, error:null, reason:null});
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
    expect(stepReason('Installation is disabled')).toBe('Installation is disabled');
    await act(() => setLanguage('zh-CN'));
    expect(stepReason('Installation is disabled')).not.toMatch(/[A-Za-z]/);
    expect(operationName('Build project')).not.toMatch(/[A-Za-z]/);
    expect(stepReason('Something else')).toBe('Something else');
    render(<Timings report={{ ...report, operation: 'Build project', steps: [{ ...step('s', 'Install'), status: 'skipped', reason: 'Installation is disabled' }] }} openReport={() => undefined} busy={false}/>);
    expect(screen.queryByText('Build project')).not.toBeInTheDocument();
    expect(screen.queryByText('Installation is disabled')).not.toBeInTheDocument();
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
