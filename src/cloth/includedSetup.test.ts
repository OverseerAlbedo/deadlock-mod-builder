import { expect, it } from 'vitest';
import baseline from '../../physics-references/Vindicta-R12-Balanced/baseline.json';
import { inspected, reviewedProject } from '../build/testFixtures';
import type { Project } from '../models';
import { qualifiedIncludedCloth } from './includedSetup';
// How the included reference is spelled when it is selected, in a project opened again, and in Analyze's report: src-tauri/tests/chosen_file_paths.rs.
import paths from '../../src-tauri/tests/fixtures/included-cloth-paths.json';

it.each([['selected', paths.selected], ['opened again', paths.opened]])('the included cloth reference is known in the report when it is %s', (_, source) => {
  const project = { ...reviewedProject, original_model: 'models/heroes_staging/hornet_v3/hornet.vmdl', customization: { enabled: true, physics: { enabled: true, source } } } as Project;
  const report = (reference: string) => ({ ...inspected, original: { tested_physics: { reference, source_sha256: inspected.source_sha256, selection: { reference_sha256: baseline.reference_sha256 } } } });
  expect(qualifiedIncludedCloth(project, report(paths.analyzed), true)).toBe(true);
  expect(qualifiedIncludedCloth(project, report(paths.analyzed.replace('cloth.', 'other.')), true)).toBe(false);
});
