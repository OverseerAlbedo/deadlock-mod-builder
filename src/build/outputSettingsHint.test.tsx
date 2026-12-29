// Build & install → Customize build → Output settings: the line under the title says what the ticks below will do.
import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { BuildPage } from './BuildPage';
import { StudioModeProvider } from '../studio/Explanations';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: { validateAssetPath: vi.fn(), preparationHandoffCheck: vi.fn(async () => ({ state: 'passes' })) } }));
const initial = reference.cases[1].expected as unknown as Project;
function hint(changes: Partial<Project>) {
  const project = { ...initial, vpk_number: 18, compile_model: true, build_vpk: true, install: true, ...changes } as Project;
  const view = render(<BuildPage project={project} update={vi.fn()} inspect={vi.fn()} prepare={vi.fn()} validateOriginal={vi.fn()} build={vi.fn()} install={vi.fn()} prepared={null} original={null} busy={false} result={null} installed={null} report={null} fresh={false}/>);
  const text = screen.getByText('Output settings', { selector: 'summary > span' }).closest('summary')!.textContent;
  view.unmount();
  return text;
}
describe('The slot line in Short', () => {
  it('keeps the file, the slot state and the "?" together, the "?" last', () => {
    localStorage.setItem('dmb.explanations', 'short');
    try {
      const slots = { configured_slot: 18, configured_slot_occupied: true, configured_slot_own_install: false, available_slot: 4, occupied_slots: [18], previous_outputs: [], scanned_folders: [] };
      const { container } = render(<StudioModeProvider expert><BuildPage project={{ ...initial, vpk_number: 18 } as Project} slots={slots} update={vi.fn()} inspect={vi.fn()} prepare={vi.fn()} validateOriginal={vi.fn()} build={vi.fn()} install={vi.fn()} prepared={null} original={null} busy={false} result={null} installed={null} report={null} fresh={false}/></StudioModeProvider>);
      const line = container.querySelector('.build-slot-line')!;
      expect(line).toHaveTextContent('pak18_dir.vpk');
      expect(line).toHaveTextContent('In use by another VPK in the game’s addons folder');
      expect(line.lastElementChild).toHaveClass('studio-explain');
    } finally { localStorage.removeItem('dmb.explanations'); }
  });
});
describe('The Output settings line', () => {
  it('follows the ticks: install, build only, no VPK, source preparation only', () => {
    expect(hint({})).toContain('Slot 18 · compilation, packaging and installation');
    expect(hint({ install: false })).toContain('Slot 18 · compilation and packaging');
    expect(hint({ install: false })).not.toContain('installation');
    expect(hint({ build_vpk: false })).toContain('Slot 18 · Compile only · no VPK');
    expect(hint({ compile_model: false })).toContain('Slot 18 · Source preparation only');
  });
});
