import { describe, expect, it } from 'vitest';
import { inspected, reviewedProject } from './testFixtures';
import { buildRefused, keptAnalysis, mappingChanged, mappingEdited, modelEnabled, projectReadiness, testedPhysicsEnabled } from './readiness';
import { REFERENCE_PRESET, TUNED_HAZE_PRESET, type Project } from '../models';
import type { InspectionReport } from './models';

// The last Analyze saw the LOD acknowledgement off and one material unconfirmed.
const analyzed = { ...reviewedProject, review_lods: false, materials: { 'body.vmat': { mode: 'generate', confirmed: false } } } as unknown as Project;
const report: InspectionReport = { ...inspected, needs_review: true, materials: analyzed.materials };
const kept = (project: Project, inspection: InspectionReport = report, from: Project = analyzed, verified = false) => projectReadiness(project, inspection, false, null, false, { analyzed: from, verified });
const states = (state: ReturnType<typeof projectReadiness>) => Object.fromEntries(state.items.map(item => [item.key, item.state]));

describe('The list of the last analysis is kept until Analyze runs again', () => {
  it('is kept for the same model, hero and mode and dropped for another', () => {
    const edited = { ...analyzed, review_lods: true };
    expect(keptAnalysis(edited, analyzed)).toBe(true);
    expect(kept(edited).kept).toBe(true);
    for (const other of [{ ...edited, dmx: 'C:\\Models\\Other.dmx' }, { ...edited, original_model: 'models/heroes/other.vmdl' }]) {
      const dropped = kept(other as Project);
      expect(dropped.kept).toBe(false);
      expect(dropped.items).toEqual([]);
      expect(dropped.ready).toBe(false);
      expect(dropped.title).toBe('Project changed · analyze again');
    }
    // Another mode (model switched off) never keeps a model report.
    const extras = { ...edited, customization: { enabled: true, model_enabled: false } } as unknown as Project;
    expect(keptAnalysis(extras, analyzed)).toBe(false);
    expect(kept(extras).kept).toBe(false);
    // Without the analyzed project (Character & model), a stale report only asks for Analyze, as before.
    const before = projectReadiness(edited, report, false);
    expect(before).toMatchObject({ kept: false, items: [], ready: false, title: 'Project changed · analyze again' });
  });
  it('ticks the LOD acknowledgement off live and reads materials from the live project', () => {
    const lod = kept({ ...analyzed, review_lods: true });
    expect(states(lod)).toEqual({ materials: 'open', lod: 'done' });
    expect(lod.open).toBe(1);
    expect(lod.ready).toBe(false);
    expect(lod.issues.map(issue => issue.text)).toEqual(['1 material assignment needs review.']);
    // The checklist's Materials row says it in the same number.
    expect(lod.rows.find(row => row.key === 'materials')?.value).toBe('1 needs review');
    // The report's own copy of the materials is frozen; the live project's is what counts.
    const both = kept({ ...analyzed, review_lods: true, materials: { 'body.vmat': { mode: 'generate', confirmed: true, ambiguous: [] } } } as unknown as Project);
    expect(states(both)).toEqual({ materials: 'done', lod: 'done' });
    // The frozen needs_review adds no "native analysis notes" item.
    expect(both.issues).toEqual([]);
    expect(both.ready).toBe(true);
    expect(both.title).toBe('Ready to build');
    expect(both.description).toContain('Build checks it again before it starts');
    // A choice still ambiguous keeps the material item open.
    expect(states(kept({ ...analyzed, materials: { 'body.vmat': { mode: 'generate', confirmed: true, ambiguous: ['normal'] } } } as unknown as Project)).materials).toBe('open');
  });
  it('ticks meshes without skin weights off only through the acknowledgement', () => {
    const unskinned = { ...report, unskinned_meshes: ['prop'], materials: reviewedProject.materials };
    const from = { ...analyzed, materials: reviewedProject.materials, review_lods: true, allow_unskinned: false };
    expect(states(kept({ ...from, name: 'Renamed' }, unskinned, from))).toEqual({ unskinned: 'open' });
    expect(states(kept({ ...from, allow_unskinned: true }, unskinned, from))).toEqual({ unskinned: 'done' });
    // Its list depends on the selected meshes: changed mappings wait for the next check.
    expect(states(kept({ ...from, meshes: { body: 'body', prop: 'prop' } } as unknown as Project, unskinned, from))).toEqual({ unskinned: 'changed' });
  });
  it('stops being ready after the build itself refused, until Analyze', () => {
    const handled = { ...analyzed, review_lods: true, materials: reviewedProject.materials };
    const state = projectReadiness(handled, report, false, null, false, { analyzed, refused: true });
    expect(state).toMatchObject({ kept: true, refused: true, open: 0, ready: false, title: 'Needs attention' });
    expect(state.description).toBe('The last build found something that still needs a choice. Analyze to see what is left.');
    expect(states(state)).toEqual({ materials: 'done', lod: 'done' });
    // Only the two refusals of the build's own check count, matched like the help rule.
    expect(buildRefused({ kind: 'validation', message: 'Review mesh mappings, materials, LODs and unskinned meshes before building. Inspection: C:\\w\\inspection.json', details: '' })).toBe(true);
    expect(buildRefused({ kind: 'validation', message: 'Operation failed', details: 'Model compilation stopped by vertex preflight:\nSkinned DMX mesh "Body"' })).toBe(true);
    expect(buildRefused({ kind: 'tool', message: 'Compiler stopped', details: 'resourcecompiler failed' })).toBe(false);
    expect(buildRefused({ kind: 'cancelled', message: 'Cancelled', details: '' })).toBe(false);
  });
  it('never keeps an assets-only report: that build does not analyze again first', () => {
    const extras = { ...reviewedProject, dmx: '', customization: { enabled: true, model_enabled: false } } as unknown as Project;
    const components = { model_enabled: false as const, icons: [], animations: [], effects: [], audio: [], clothing: null, native_compile_required: true, warnings: [], native_validated: false as const, in_game_validated: false as const };
    const state = projectReadiness({ ...extras, name: 'Renamed' }, components, false, null, false, { analyzed: extras });
    expect(state).toMatchObject({ kept: false, ready: false, title: 'Project changed · analyze again' });
  });
  it('lists open items that were not on the list (a LOD strategy chosen again)', () => {
    const from = { ...analyzed, materials: reviewedProject.materials, review_lods: true };
    const state = kept({ ...from, lod_strategy: 'choose' } as Project, { ...report, needs_review: false, materials: from.materials }, from);
    expect(states(state)).toEqual({ lod: 'open' });
    expect(state.ready).toBe(false);
  });
  it('never ticks backend results off: changed inputs wait for the next check and do not block', () => {
    const from = { ...analyzed, materials: reviewedProject.materials, review_lods: true, meshes: { body: 'body', hair: 'hair' } } as unknown as Project;
    const unresolved = { ...report, unresolved_meshes: ['face'], secondary_meshes_left_out: ['skirt'], materials: from.materials, vertex_preflight: { ...report.vertex_preflight, errors: ['Body exceeds vertex limit'] } };
    // An unrelated edit, and the same mappings in another key order, leave them open.
    const same = kept({ ...from, name: 'Renamed', meshes: { hair: 'hair', body: 'body' } } as unknown as Project, unresolved, from);
    expect(states(same)).toEqual({ 'preflight:0': 'open', unresolved: 'open', 'left-out': 'open' });
    expect(same.ready).toBe(false);
    const mapped = kept({ ...from, meshes: { body: 'body', hair: 'hair', face: 'face' } } as unknown as Project, unresolved, from);
    expect(states(mapped)).toEqual({ 'preflight:0': 'changed', unresolved: 'changed', 'left-out': 'changed' });
    expect(mapped.issues).toEqual([]);
    expect(mapped.ready).toBe(true);
    // Vertex preflight also depends on automatic splitting.
    expect(states(kept({ ...from, auto_split: !from.auto_split }, unresolved, from))).toEqual({ 'preflight:0': 'changed', unresolved: 'open', 'left-out': 'open' });
    // A build checked the live project since: its own analysis passed them.
    expect(states(kept({ ...from, meshes: { body: 'body', hair: 'hair', face: 'face' } } as unknown as Project, unresolved, from, true))).toEqual({ 'preflight:0': 'done', unresolved: 'done', 'left-out': 'done' });
  });
  it('names meshes left out of the build on a current analysis too', () => {
    const state = projectReadiness(reviewedProject, { ...inspected, needs_review: true, secondary_meshes_left_out: ['skirt'] }, true);
    expect(state.issues.map(issue => issue.text)).toEqual([expect.stringContaining('only in meshes left out of the build: skirt')]);
  });
  it('names an attached prop that no part shows, and leaves it to the next check once the mapping changed', () => {
    const found = { ...inspected, needs_review: true, attached_props_left_out: ['prop_01_Hat'] };
    const [issue] = projectReadiness(reviewedProject, found, true).issues;
    expect([issue.text, issue.page]).toEqual(['No part of the hero shows your attached prop: prop_01_Hat. Add it in Mesh mapping.', 'mapping']);
    const mapped = { ...reviewedProject, meshes: { ...reviewedProject.meshes, body: ['body', 'prop_01_Hat'] } } as unknown as Project;
    expect(projectReadiness(mapped, found, false, undefined, false, { analyzed: reviewedProject }).items.find(item => item.key === 'props')?.state).toBe('changed');
    expect(buildRefused({ message: 'Map prepared attached prop mesh before building: prop_01_Hat' })).toBe(true);
  });
  it('an attached prop that no part shows needs attention in the row of the mapping, by its name, until a part shows it', () => {
    const PROP = 'prop_01_Hat', sentence = `No part of the hero shows your attached prop: ${PROP}. Add it in Mesh mapping.`;
    const row = (state: ReturnType<typeof projectReadiness>) => { const { tone, value } = state.rows.find(item => item.key === 'mapping')!; return [tone, value]; };
    const known = { ...inspected, attached_props: [PROP] }, found = { ...known, needs_review: true, attached_props_left_out: [PROP] };
    const shown = { ...reviewedProject, meshes: { ...reviewedProject.meshes, body: ['body', PROP] } } as unknown as Project;
    expect(row(projectReadiness(reviewedProject, found, true))).toEqual(['attention', sentence]);
    expect(row(projectReadiness(shown, known, true))[0]).toBe('ready');
    // After a change of the mapping the rows tell: shown now, or unticked again.
    expect(row(projectReadiness(shown, found, false, null, false, { analyzed: reviewedProject }))[0]).not.toBe('attention');
    const unticked = projectReadiness(reviewedProject, known, false, null, false, { analyzed: shown });
    expect(row(unticked)).toEqual(['attention', sentence]);
    expect(unticked.items.find(item => item.key === 'props')?.state).toBe('open');
    expect(unticked.ready).toBe(false);
  });
  it('keeps the live VPK slot check on the kept list', () => {
    const slot = reviewedProject.vpk_number;
    const state = projectReadiness({ ...analyzed, review_lods: true, materials: reviewedProject.materials }, report, false, { configured_slot: slot, configured_slot_occupied: true, available_slot: 7 }, false, { analyzed });
    expect(state.items.find(item => item.state === 'open')?.action).toBe('Choose free slot');
    expect(state.ready).toBe(false);
  });
});

describe('Readiness is based on current native evidence', () => {
  it('never equates populated saved settings or an old inspection with a ready build', () => {
    expect(projectReadiness(reviewedProject, null, false).ready).toBe(false);
    const stale = projectReadiness(reviewedProject, inspected, false);
    expect(stale.ready).toBe(false);
    expect(stale.title).toContain('analyze again');
    expect(stale.rows.find(row => row.key === 'skeleton')?.tone).toBe('neutral');
    expect(projectReadiness(reviewedProject, inspected, true).ready).toBe(true);
  });
  it('reports a VPK slot another mod uses as an issue once the slot scan has run', () => {
    const slot = reviewedProject.vpk_number;
    const taken = projectReadiness(reviewedProject, inspected, true, {configured_slot: slot, configured_slot_occupied: true, available_slot: 7});
    expect(taken.ready).toBe(false);
    expect(taken.issues.map(issue => issue.text)).toContainEqual(expect.stringContaining(`slot ${slot} is in use by another mod`));
    expect(taken.issues.find(issue => issue.action === 'Choose free slot')?.text).toContain('slot 7 is free');
    expect(taken.rows.find(row => row.key === 'output')?.tone).toBe('attention');
    const free = projectReadiness(reviewedProject, inspected, true, {configured_slot: slot, configured_slot_occupied: false, available_slot: slot});
    expect(free.ready).toBe(true);
    expect(free.rows.find(row => row.key === 'output')?.value).toContain('slot free');
    // The project's own installed build in its slot is not another mod: the line says the install replaces it.
    const own = projectReadiness(reviewedProject, inspected, true, {configured_slot: slot, configured_slot_occupied: false, configured_slot_own_install: true, available_slot: slot});
    expect(own.ready).toBe(true);
    expect(own.rows.find(row => row.key === 'output')?.value).toContain('slot holds your installed build, will be replaced');
    expect(own.rows.find(row => row.key === 'output')?.tone).toBe('neutral');
    // With Install unticked the build replaces nothing: the line only says what the slot holds.
    const buildOnly = projectReadiness({ ...reviewedProject, install: false }, inspected, true, {configured_slot: slot, configured_slot_occupied: false, configured_slot_own_install: true, available_slot: slot});
    expect(buildOnly.ready).toBe(true);
    expect(buildOnly.rows.find(row => row.key === 'output')?.value).toBe(`pak${String(slot).padStart(2, '0')}_dir.vpk · build only · slot holds your installed build`);
    expect(buildOnly.rows.find(row => row.key === 'output')?.tone).toBe('neutral');
    // A scan of another slot (the project changed slot since) says nothing.
    expect(projectReadiness(reviewedProject, inspected, true, {configured_slot: slot + 1, configured_slot_occupied: true, available_slot: null}).ready).toBe(true);
    // Replace an existing installed VPK (Build's choice) keeps the note but not the block.
    const replacing = projectReadiness(reviewedProject, inspected, true, {configured_slot: slot, configured_slot_occupied: true, available_slot: 7}, true);
    expect(replacing.ready).toBe(true);
    expect(replacing.rows.find(row => row.key === 'output')?.value).toContain('will be replaced');
    // Replace ticked but Install unticked: a build only replaces nothing, so the line only says the slot is in use.
    const replaceBuildOnly = projectReadiness({ ...reviewedProject, install: false }, inspected, true, {configured_slot: slot, configured_slot_occupied: true, available_slot: 7}, true);
    expect(replaceBuildOnly.rows.find(row => row.key === 'output')?.value).toBe(`pak${String(slot).padStart(2, '0')}_dir.vpk · build only · slot in use by another mod`);
  });
  it('shows native blockers and review actions without hiding them behind a ready badge', () => {
    const report = { ...inspected, needs_review: true, unresolved_meshes: ['body'], materials: { 'body.vmat': { mode: 'generate', confirmed: false } }, vertex_preflight: { ...inspected.vertex_preflight, errors: ['Body exceeds vertex limit'] } };
    const state = projectReadiness({ ...reviewedProject, review_lods: false }, report, true);
    expect(state.ready).toBe(false);
    expect(state.issues.map(issue => issue.text).join(' ')).toMatch(/Body exceeds vertex limit.*mapping.*material.*detail-level/);
    // A strategy is chosen and only the review box is open: the link goes to that box.
    expect(state.issues.find(issue => issue.text.includes('detail-level'))).toMatchObject({ page: 'mapping', section: 'lod-review' });
  });
  it('does not claim compiled skeleton compatibility when the backend defers that check', () => {
    const state = projectReadiness(reviewedProject, { ...inspected, source_identity: { identity: { required: true, passed: false }, extension: null } }, true);
    expect(state.rows.find(row => row.key === 'skeleton')).toMatchObject({ tone: 'neutral', value: 'Compiled skeleton check required' });
  });
  it('respects the backend master switch and rejects a report for another project mode', () => {
    const inactive = { ...reviewedProject, customization: { enabled: false, model_enabled: false, physics: { enabled: true, source: 'saved.vmdl_c' } } };
    expect(modelEnabled(inactive)).toBe(true);
    expect(testedPhysicsEnabled(inactive)).toBe(false);
    const components = { model_enabled: false as const, icons: [], animations: [], effects: [], audio: [], clothing: null, native_compile_required: true, warnings: [], native_validated: false as const, in_game_validated: false as const };
    expect(projectReadiness(inactive, components, true).ready).toBe(false);
    expect(projectReadiness({ ...inactive, dmx: '', customization: { enabled: true, model_enabled: false } }, components, true).ready).toBe(true);
  });
});

describe('Where the mesh mapping is set', () => {
  it('sends its items and its checklist row to step 4, and says when the mapping changed since an analysis', () => {
    const open = projectReadiness(reviewedProject, { ...inspected, unresolved_meshes: ['body'], needs_review: true }, true);
    expect(open.issues.find(issue => issue.text.includes('model mapping'))).toMatchObject({ page: 'mapping', section: 'mesh-mapping' });
    expect(open.rows.find(row => row.key === 'mapping')).toMatchObject({ page: 'mapping', section: 'mesh-mapping' });
    const lods = projectReadiness({ ...reviewedProject, lod_strategy: 'choose' } as Project, inspected, true);
    expect(lods.issues.find(issue => issue.section === 'build-settings')?.page).toBe('mapping');
    expect(mappingChanged(reviewedProject, reviewedProject)).toBe(false);
    expect(mappingChanged({ ...reviewedProject, meshes: { body: ['body', 'face'] } } as Project, reviewedProject)).toBe(true);
    expect(mappingChanged({ ...reviewedProject, lod_strategy: 'single' } as Project, reviewedProject)).toBe(true);
    // A separate part of your model switched off changes what Analyze cuts.
    expect(mappingChanged({ ...reviewedProject, own_parts: { body: { hat: false } } } as Project, reviewedProject)).toBe(true);
    // A Fine-tune change is not a mapping change.
    expect(mappingChanged({ ...reviewedProject, customization: { ...reviewedProject.customization, secondary_motion: { enabled: true, tuning: { hair: { stiffness: .5 } } } } } as unknown as Project, reviewedProject)).toBe(false);
  });
});

describe('A physics choice is not a mapping edit', () => {
  it('counts the customization switch a physics choice turns on as changed inputs, not as an edited mapping', async () => {
    const { changeSecondaryMotion } = await import('../components/customization');
    const off = { ...reviewedProject, customization: {} } as unknown as Project;
    const automatic = changeSecondaryMotion(off, { enabled: true });
    expect(mappingChanged(automatic, off)).toBe(true);
    expect(mappingEdited(automatic, off)).toBe(false);
    expect(mappingEdited({ ...off, meshes: { body: ['body', 'face'] } } as Project, off)).toBe(true);
  });
});

describe('Setup progress: the replacement model row', () => {
  const row = (project: Project) => projectReadiness(project, null, false).rows.find(item => item.key === 'model')!;
  it('asks to prepare a chosen model that is not prepared yet, and to add one only when none is chosen', () => {
    const chosen = row({ ...reviewedProject, dmx: '', preparation_source: 'C:\\Models\\Sample.fbx' } as Project);
    expect(chosen.value).toBe('Sample.fbx · prepare it first');
    expect(chosen.tone).toBe('attention');
    expect([chosen.page, chosen.action, chosen.section]).toEqual(['prepare', 'Prepare model', undefined]);
    const none = row({ ...reviewedProject, dmx: '', preparation_source: '' } as Project);
    expect(none.value).toBe('Add a model');
    expect([none.page, none.action, none.section]).toEqual(['appearance', 'Add model', 'replacement-model']);
    const prepared = row({ ...reviewedProject, preparation_source: 'C:\\Models\\Sample.fbx' } as Project);
    expect(prepared.value).not.toContain('prepare it first');
    expect(prepared.page).toBe('appearance');
  });
});

describe('Setup progress: the physics row with kept moving parts', () => {
  const row = (project: Project) => projectReadiness(project, null, false).rows.find(item => item.key === 'physics')!;
  const keptParts = (customization: object) => ({ ...reviewedProject, preparation_options: { ...reviewedProject.preparation_options, preserve_physics_bones: true, physics_roots: ['hair_a', 'skirt_1'] }, customization } as unknown as Project);
  it('needs attention in Preserve original physics, which moves none of the parts kept at preparation', () => {
    const preserve = row(keptParts({ enabled: true }));
    expect(preserve.value).toBe('Preserve original physics · 2 moving parts of your model stay still');
    expect(preserve.tone).toBe('attention');
    expect(row(keptParts({ enabled: true, secondary_motion: { enabled: true } })).value).toBe('Automatic secondary motion');
    // Without kept parts, or with the original model kept, the row is as before.
    expect(row({ ...reviewedProject, customization: { enabled: true } } as unknown as Project)).toMatchObject({ value: 'Preserve original physics', tone: 'ready' });
    expect(row(keptParts({ enabled: true, model_enabled: false })).value).toBe('Original physics kept');
  });
  it('names either reference preset, and Automatic for a project on Automatic', () => {
    const motion = (secondary_motion: object) => row({ ...reviewedProject, customization: { enabled: true, secondary_motion: { enabled: true, ...secondary_motion } } } as unknown as Project).value;
    expect(motion({ preset: REFERENCE_PRESET })).toBe('Reference hair and cloth');
    expect(motion({ preset: TUNED_HAZE_PRESET })).toBe('Tuned Haze conversion');
    expect(motion({ preset: 'automatic' })).toBe('Automatic secondary motion');
    expect(motion({})).toBe('Automatic secondary motion');
    // With the analysis's moving-part groups checked, the name leads the line.
    const checked = projectReadiness({ ...reviewedProject, customization: { enabled: true, secondary_motion: { enabled: true, preset: REFERENCE_PRESET } } } as unknown as Project, { ...inspected, secondary_motion: {} } as unknown as InspectionReport, true).rows.find(item => item.key === 'physics')!;
    expect(checked.value).toBe('Reference hair and cloth · groups checked');
  });
});
