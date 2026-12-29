import { useState } from 'react';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ActionCards, AddUnused, addToMainNode, effectiveMappings, inGame, MeshTicks, nodesNeedingChoice, propsLeftOut, suggestedMappings, SuggestionText, unusedSourceMeshes, type Mappings } from './MeshMapping';
import type { Project } from '../models';
import type { InspectionReport } from './models';
import { t } from '../i18n';

/** The editor's pieces as Mesh mapping puts them together: the suggestion with its Apply button, the button for
 * your unused meshes, and each part's Action and meshes. */
function MeshMapping({ report, meshes, busy, update, strategy = 'choose' }: { report: InspectionReport; meshes: Mappings; busy: boolean; update: (meshes: Mappings) => void; strategy?: string }) {
  const suggestion = suggestedMappings(report, meshes, strategy);
  return <>
    {Object.keys(suggestion).length > 0 && <div className="mesh-suggestion"><SuggestionText report={report} meshes={meshes} suggestion={suggestion}/><button disabled={busy} onClick={() => update({ ...meshes, ...suggestion })}>{t('Apply suggested mapping')}</button></div>}
    <AddUnused report={report} meshes={meshes} busy={busy} update={update}/>
    {report.model.meshes.map(node => <div key={node.name}><ActionCards report={report} meshes={meshes} node={node.name} busy={busy} set={(name, value) => { const next = { ...meshes }; if (value === undefined) delete next[name]; else next[name] = value; update(next); }}/><MeshTicks report={report} meshes={meshes} node={node.name} busy={busy} set={(name, value) => { const next = { ...meshes }; if (value === undefined) delete next[name]; else next[name] = value; update(next); }}/></div>)}
  </>;
}


const node = (name: string, lower_lod = false) => ({ name, filename: null, lower_lod });
const report = {
  model: { meshes: [node('ghost'), node('ghost_armglow'), node('gun'), node('ghost_lod1', true), node('gun_lod1', true), node('ghost_lod2', true)], lod_groups: 3, attachments: 0, ag2: [] },
  dmx: { meshes: [{ name: 'Body', element: 'a' }, { name: 'Face', element: 'b' }] },
  project_mappings: {},
} as unknown as InspectionReport;
// The project as saved after choosing Body in the old single-looking list.
const saved = { ghost: 'Body', ghost_lod1: 'Body', ghost_lod2: 'Body', ghost_armglow: '@disable', gun: '@disable', gun_lod1: '@disable' };

function Harness({ start, strategy }: { start: Record<string, string | string[]>; strategy?: string }) {
  const [meshes, setMeshes] = useState(start);
  return <><MeshMapping report={report} meshes={meshes} busy={false} update={setMeshes} strategy={strategy} /><output data-testid="meshes">{JSON.stringify(meshes)}</output></>;
}
const current = () => JSON.parse(screen.getByTestId('meshes').textContent!);

describe('Mesh mapping', () => {
  it('finds source meshes no render node uses and adds them to the main node and its detail levels', () => {
    expect(unusedSourceMeshes(report, saved)).toEqual(['Face']);
    const { meshes, node: main } = addToMainNode(report, saved, ['Face']);
    expect(main).toBe('ghost');
    expect(meshes).toMatchObject({ ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], ghost_lod2: ['Body', 'Face'], gun: '@disable', ghost_armglow: '@disable' });
  });

  it('shows every source mesh as a checkbox and offers a one-click fix for missing meshes', () => {
    render(<Harness start={saved} />);
    // The suggestion offers the same addition to the rows Analyze saved.
    expect(document.querySelector('.mesh-suggestion')).toHaveTextContent('Suggested mapping: adds 1 of your meshes that no part shows to ghost and its 2 lower-detail levels.');
    fireEvent.click(screen.getByRole('button', { name: 'Add it to ghost and its lower-detail levels' }));
    expect(current()).toMatchObject({ ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], ghost_lod2: ['Body', 'Face'] });
    expect(screen.queryByRole('button', { name: /Add it to/ })).not.toBeInTheDocument();
    const ghost = screen.getByRole('group', { name: 'Replacement meshes for ghost' });
    const face = ghost.querySelectorAll('input[type=checkbox]')[1] as HTMLInputElement;
    expect(face).toBeChecked();
    fireEvent.click(face);
    expect(current().ghost).toBe('Body');
  });

  it('offers the fix for an unused mesh while a suggestion is still pending (issue #6)', () => {
    // Custom detail levels: two lower-detail rows have no choice yet, so a suggestion is
    // pending; Face (the moving parts' mesh) is used by no render node.
    const partial = { ghost: 'Body', ghost_armglow: '@disable', gun: '@disable', gun_lod1: '@disable' };
    render(<Harness start={partial} strategy="custom" />);
    expect(screen.getByRole('button', { name: 'Apply suggested mapping' })).toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Add it to ghost and its lower-detail levels' }));
    // The rows without a choice follow the main node.
    expect(current()).toMatchObject({ ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], ghost_lod2: ['Body', 'Face'] });
  });

  it('labels analysis suggestions and makes a changed suggestion explicit', () => {
    const suggested = { ...report, project_mappings: { ghost: ['Body', 'Face'], ghost_armglow: '@disable' } } as unknown as InspectionReport;
    function Suggested() { const [meshes, setMeshes] = useState<Record<string, string | string[]>>({}); return <><MeshMapping report={suggested} meshes={meshes} busy={false} update={setMeshes} /><output data-testid="meshes">{JSON.stringify(meshes)}</output></>; }
    render(<Suggested />);
    // What Analyze suggested is chosen until a row is set.
    expect(within(screen.getByRole('radiogroup', { name: 'Action for ghost_armglow' })).getByRole('radio', { name: /Disable/ })).toBeChecked();
    fireEvent.click(within(screen.getByRole('radiogroup', { name: 'Action for ghost_armglow' })).getByRole('radio', { name: /Keep original/ }));
    expect(current()).toEqual({ ghost_armglow: '@keep' });
  });

  it('proposes a full mapping for a fresh prepared character and applies it only when chosen', () => {
    expect(suggestedMappings(report, {}, 'reuse')).toEqual({ ghost: ['Body', 'Face'], ghost_armglow: '@disable', gun: '@keep', ghost_lod1: ['Body', 'Face'], ghost_lod2: ['Body', 'Face'], gun_lod1: '@keep' });
    expect(suggestedMappings(report, {}, 'preserve')).toMatchObject({ ghost_lod1: '@keep', ghost_lod2: '@keep' });
    // Sources named like the hero's render nodes keep the classic name matching.
    const named = { ...report, dmx: { meshes: [{ name: 'ghost', element: 'a' }] } } as unknown as InspectionReport;
    expect(suggestedMappings(named, {}, 'reuse')).toEqual({});
    render(<Harness start={{}} strategy="reuse" />);
    expect(current()).toEqual({});
    fireEvent.click(screen.getByRole('button', { name: 'Apply suggested mapping' }));
    expect(current()).toMatchObject({ ghost: ['Body', 'Face'], gun: '@keep', ghost_armglow: '@disable' });
    expect(screen.queryByRole('button', { name: 'Apply suggested mapping' })).not.toBeInTheDocument();
  });

  it('suggests the other parts and the left-over meshes when only one source is named like a render node', () => {
    const parts = ['body', 'face', 'gun', 'turret_carry', 'healing_canister'];
    // Analyze marks the hero's carried objects, detail levels included.
    const carried = (name: string) => /^(turret_carry|healing_canister)/.test(name) ? { carried: true } : {};
    const nodes = [...parts.map(name => node(name)), ...parts.flatMap(name => [1, 2, 3].map(level => node(`${name}_lod${level}`, true)))]
      .map(item => ({ ...item, ...carried(item.name) }));
    const analysed = {
      body: 'Body', body_lod1: 'Body', body_lod2: 'Body', body_lod3: 'Body',
      gun: '@keep', gun_lod1: '@keep', gun_lod2: '@keep', gun_lod3: '@keep',
    };
    const partly = {
      model: { meshes: nodes, lod_groups: 4, attachments: 0, ag2: [] },
      dmx: { meshes: [{ name: 'Body', element: 'a' }, { name: 'Hair', element: 'b' }] },
      project_mappings: analysed,
    } as unknown as InspectionReport;
    const suggestion = suggestedMappings(partly, {}, 'reuse');
    const expected: Record<string, string | string[]> = {};
    for (const name of ['body', 'body_lod1', 'body_lod2', 'body_lod3']) expected[name] = ['Body', 'Hair'];
    const levels = (part: string) => [part, `${part}_lod1`, `${part}_lod2`, `${part}_lod3`];
    for (const name of levels('face')) expected[name] = '@disable';
    for (const part of ['turret_carry', 'healing_canister']) for (const name of levels(part)) expected[name] = '@keep';
    expect(suggestion).toEqual(expected);
    // Without the flag the same parts are disabled, as before.
    const unmarked = { ...partly, model: { ...partly.model, meshes: nodes.map(({ name, filename, lower_lod }) => ({ name, filename, lower_lod })) } } as unknown as InspectionReport;
    const plain = suggestedMappings(unmarked, {}, 'reuse');
    for (const part of ['face', 'turret_carry', 'healing_canister']) for (const name of levels(part)) expect(plain[name]).toBe('@disable');
    const applied = { ...suggestion };
    expect(unusedSourceMeshes(partly, applied)).toEqual([]);
    const effective = effectiveMappings(partly, applied);
    expect(nodes.filter(item => effective[item.name] === undefined)).toEqual([]);
    // The callout no longer claims that every suggested row is without a choice.
    function Partly() { const [meshes, setMeshes] = useState<Record<string, string | string[]>>({}); return <><MeshMapping report={partly} meshes={meshes} busy={false} update={setMeshes} strategy="reuse" /><output data-testid="meshes">{JSON.stringify(meshes)}</output></>; }
    render(<Partly />);
    expect(document.querySelector('.mesh-suggestion p')).toHaveTextContent(/^Suggested mapping: adds 1 of your meshes that no part shows to body and its 3 lower-detail levels\. For 12 render nodes without a choice: 8 will keep the hero’s original; 4 will be switched off\.$/);
    fireEvent.click(screen.getByRole('button', { name: 'Apply suggested mapping' }));
    expect(current()).toEqual(expected);
    expect(screen.queryByRole('button', { name: 'Apply suggested mapping' })).not.toBeInTheDocument();
  });

  it('in the real flow (Analyze saved its matches as the project\'s rows) one click leaves nothing unused and no row without a choice', () => {
    const parts = ['body', 'face', 'gun', 'turret_carry'];
    const nodes = [...parts.map(name => node(name)), ...parts.flatMap(name => [1, 2].map(level => node(`${name}_lod${level}`, true)))]
      .map(item => /^turret_carry/.test(item.name) ? { ...item, carried: true } : item);
    // What Analyze matched by name, and what it then saved in the project (App: project.meshes = project_mappings).
    const analysed = { body: 'Body', body_lod1: 'Body', body_lod2: 'Body', gun: '@keep', gun_lod1: '@keep', gun_lod2: '@keep' };
    const after = {
      model: { meshes: nodes, lod_groups: 3, attachments: 0, ag2: [] },
      dmx: { meshes: [{ name: 'Body', element: 'a' }, { name: 'Hair', element: 'b' }] },
      project_mappings: analysed,
    } as unknown as InspectionReport;
    function Real() { const [meshes, setMeshes] = useState<Record<string, string | string[]>>({ ...analysed }); return <><MeshMapping report={after} meshes={meshes} busy={false} update={setMeshes} strategy="reuse" /><output data-testid="meshes">{JSON.stringify(meshes)}</output></>; }
    render(<Real />);
    fireEvent.click(screen.getByRole('button', { name: 'Apply suggested mapping' }));
    const applied = current();
    expect(unusedSourceMeshes(after, applied)).toEqual([]);
    expect(nodes.filter(item => effectiveMappings(after, applied)[item.name] === undefined)).toEqual([]);
    expect(applied).toMatchObject({ body: ['Body', 'Hair'], body_lod1: ['Body', 'Hair'], body_lod2: ['Body', 'Hair'], gun: '@keep', face: '@disable', turret_carry: '@keep' });
    expect(screen.queryByRole('button', { name: 'Apply suggested mapping' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Add it to/ })).not.toBeInTheDocument();
    // A row the user set to Keep or Disable, and what a row shows, are never replaced or removed.
    const chosen = { ...analysed, body_lod2: '@disable', face: '@keep', body: ['Body', 'Extra'] };
    const withExtra = { ...after, dmx: { meshes: [...after.dmx.meshes, { name: 'Extra', element: 'c' }] } } as unknown as InspectionReport;
    const suggestion = suggestedMappings(withExtra, chosen, 'reuse');
    expect(suggestion.body).toEqual(['Body', 'Extra', 'Hair']);
    expect(suggestion).not.toHaveProperty('body_lod2');
    expect(suggestion).not.toHaveProperty('face');
    expect(suggestion).not.toHaveProperty('gun');
  });

  it('the button for unused meshes leaves out plain shells beside others, and adds them when only they are left', () => {
    const three = { ...report, dmx: { meshes: [...report.dmx.meshes, { name: 'Outline', element: 'c' }] } } as unknown as InspectionReport;
    const press = (shells: string[], name: string) => {
      cleanup(); const update = vi.fn(); render(<AddUnused report={three} meshes={saved} busy={false} update={update} shells={shells}/>);
      fireEvent.click(screen.getByRole('button', { name })); return update.mock.calls[0][0].ghost;
    };
    expect(press(['Outline'], 'Add the other mesh to ghost and its lower-detail levels')).toEqual(['Body', 'Face']);
    expect(press(['Face', 'Outline'], 'Add them to ghost and its lower-detail levels')).toEqual(['Body', 'Face', 'Outline']);
    expect(press([], 'Add them to ghost and its lower-detail levels')).toEqual(['Body', 'Face', 'Outline']);
  });

  it('does not add a plain shell to rows that show meshes, and puts it on a main node without a choice', () => {
    const three = { ...report, dmx: { meshes: [...report.dmx.meshes, { name: 'Outline', element: 'c' }] } } as unknown as InspectionReport;
    expect(suggestedMappings(three, saved, 'reuse', ['Outline'])).toEqual({ ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], ghost_lod2: ['Body', 'Face'] });
    // The only mesh left over: nothing to suggest.
    const both = ['Body', 'Face'];
    expect(suggestedMappings(three, { ...saved, ghost: both, ghost_lod1: both, ghost_lod2: both }, 'reuse', ['Outline'])).toEqual({});
    // A shell a row shows stays there while others are added.
    expect(suggestedMappings(three, { ...saved, ghost: ['Body', 'Outline'] }, 'reuse', ['Outline']).ghost).toEqual(['Body', 'Outline', 'Face']);
    // The first fill, with no choice yet, is the same with and without the shell.
    expect(suggestedMappings(three, {}, 'reuse', ['Outline'])).toEqual(suggestedMappings(three, {}, 'reuse'));
    expect(suggestedMappings(three, {}, 'reuse', ['Outline']).ghost).toEqual(['Body', 'Face', 'Outline']);
  });

  it('the suggestion names the part and its numbers also when the part’s rows differ or some have no choice', () => {
    const text = (meshes: Mappings) => { cleanup(); render(<SuggestionText report={report} meshes={meshes} suggestion={suggestedMappings(report, meshes, 'reuse')}/>); return document.querySelector('p')!.textContent; };
    const more = { ...report, dmx: { meshes: [...report.dmx.meshes, { name: 'Hair', element: 'c' }] } } as unknown as InspectionReport;
    const differ = { ...saved, ghost: ['Body', 'Face'], ghost_lod1: 'Body', ghost_lod2: 'Body' };
    render(<SuggestionText report={more} meshes={differ} suggestion={suggestedMappings(more, differ, 'reuse')}/>);
    expect(document.querySelector('p')).toHaveTextContent(/^Suggested mapping: adds 1 of your meshes that no part shows to ghost and its 2 lower-detail levels\.$/);
    // One detail level without a choice beside rows that already show meshes: both are said.
    const { ghost_lod2: _none, ...open } = saved;
    expect(text(open)).toBe('Suggested mapping: adds 1 of your meshes that no part shows to ghost and its lower-detail level. For 1 render node without a choice: 1 lower-detail level of ghost will show 2 of your meshes.');
  });

  it('a mesh that only lower-detail levels name is not shown; the suggestion gives it to the part and leaves those rows', () => {
    const lower = { ...saved, ghost_lod1: ['Body', 'Face'], ghost_lod2: 'Body' };
    expect(unusedSourceMeshes(report, lower)).toEqual(['Face']);
    expect(suggestedMappings(report, lower, 'reuse')).toEqual({ ghost: ['Body', 'Face'], ghost_lod2: ['Body', 'Face'] });
  });
  it('counts a mesh that only a lower-detail level shows where those levels keep their own rows', () => {
    const own = { ...saved, ghost_lod1: ['Body', 'Face'] };
    for (const strategy of ['custom', 'preserve', 'disable']) {
      expect(unusedSourceMeshes(report, own, strategy), strategy).toEqual([]);
      expect(suggestedMappings(report, own, strategy), strategy).toEqual({});
      expect(inGame(report, own, {}, strategy), strategy).toMatchObject({ missing: [], yours: ['Body', 'Face'] });
      cleanup(); render(<AddUnused report={report} meshes={own} strategy={strategy} busy={false} update={vi.fn()}/>);
      expect(screen.queryByRole('button'), strategy).toBeNull();
    }
    const reused = inGame(report, own, {}, 'reuse');
    expect(reused).toMatchObject({ missing: ['Face'], yours: ['Body'] });
    // What each row shows follows the part too, and only then.
    expect(reused.shows.ghost_lod1).toEqual(['Body']);
    expect(inGame(report, own, {}, 'custom').shows.ghost_lod1).toEqual(['Body', 'Face']);
    // A part without a choice gives its levels nothing: their own rows stand.
    const { project_mappings: _none, ...bare } = report;
    expect(unusedSourceMeshes(bare as InspectionReport, { ghost_lod1: ['Body', 'Face'] }, 'reuse')).toEqual([]);
  });
  it('finds the attached props that a build would refuse: the analysis says it, and after a change the rows do', () => {
    const PROP = 'prop_01_Hat';
    const known = { ...report, dmx: { meshes: [...report.dmx.meshes, { name: PROP }] }, attached_props: [PROP] } as unknown as InspectionReport;
    const project = (meshes: object, more: object = {}) => ({ lod_strategy: 'reuse', customization: { enabled: true }, meshes: { ...saved, ...meshes }, ...more }) as unknown as Project;
    const left = { ...known, attached_props_left_out: [PROP] };
    expect(propsLeftOut(left, project({}), true)).toEqual([PROP]);
    expect(propsLeftOut(known, project({}), true)).toEqual([]);
    expect(propsLeftOut(left, project({ ghost: ['Body', PROP] }), false)).toEqual([]);
    expect(propsLeftOut(known, project({}), false)).toEqual([PROP]);
    // Reused levels follow their part; with another strategy the build takes their own rows.
    expect(propsLeftOut(known, project({ ghost_lod1: ['Body', PROP] }), false)).toEqual([PROP]);
    expect(propsLeftOut(known, project({ ghost_lod1: ['Body', PROP] }, { lod_strategy: 'custom' }), false)).toEqual([]);
    // An accessory that is replaced by the prop's mesh shows it.
    const equipment = { enabled: true, meshes: [{ target: 'gun', action: 'replace', sources: [PROP] }] };
    expect(propsLeftOut(known, project({}, { customization: { enabled: true, equipment } }), false)).toEqual([]);
    expect(propsLeftOut(known, project({}, { customization: { enabled: true, equipment: { ...equipment, enabled: false } } }), false)).toEqual([PROP]);
    // A model without props, and a report of before.
    expect(propsLeftOut(report, project({}), false)).toEqual([]);
  });
  it('never adds left-over meshes to a gun, by its name or as a gun part', () => {
    // Before the suggestion is applied the gun is the first node that shows meshes.
    const named = {
      model: { meshes: [node('weapon'), node('body'), node('weapon_lod1', true), node('body_lod1', true)], lod_groups: 2, attachments: 0, ag2: [] },
      dmx: { meshes: [{ name: 'Weapon', element: 'a' }, { name: 'Body', element: 'b' }, { name: 'Hair', element: 'c' }] },
      project_mappings: { weapon: 'Weapon', weapon_lod1: 'Weapon' },
    } as unknown as InspectionReport;
    const mapped = { weapon: 'Weapon', weapon_lod1: 'Weapon' };
    const added = addToMainNode(named, mapped, unusedSourceMeshes(named, mapped));
    expect(added.node).toBe('body');
    expect(added.meshes).toMatchObject({ weapon: 'Weapon', weapon_lod1: 'Weapon', body: ['Body', 'Hair'] });
    const bow = { ...named, model: { ...named.model, meshes: [{ ...node('bow'), gun_part: true }, node('body')] }, project_mappings: { bow: 'Weapon' } } as unknown as InspectionReport;
    expect(addToMainNode(bow, { bow: 'Weapon' }, ['Body', 'Hair']).node).toBe('body');
    render(<MeshMapping report={named} meshes={mapped} busy={false} update={() => undefined} />);
    expect(screen.getByRole('button', { name: 'Add them to body and its lower-detail levels' })).toBeVisible();
  });

  describe('parts of the gun whose names do not say so', () => {
    // A hero whose gun carries ammunition pieces (one switched, one shown by default) and whose
    // first render node is a bow-like gun part; Analyze marks the gun parts, detail levels included.
    const gunPart = (name: string) => /^(bow|ammo_)/.test(name) ? { gun_part: true } : {};
    const names = ['bow', 'body', 'face', 'hero_weapon_model', 'ammo_01', 'ammo_full'];
    const nodes = [...names.map(name => node(name)), ...names.map(name => node(`${name}_lod1`, true))]
      .map(item => ({ ...item, ...gunPart(item.name), ...(/^hero_weapon_model/.test(item.name) ? { gun_part: true } : {}) }));
    const hero = {
      model: { meshes: nodes, lod_groups: 2, attachments: 0, ag2: [] },
      dmx: { meshes: [{ name: 'Body', element: 'a' }, { name: 'Gun', element: 'b' }] },
      project_mappings: {},
    } as unknown as InspectionReport;
    const pieces = ['bow', 'bow_lod1', 'ammo_01', 'ammo_01_lod1', 'ammo_full', 'ammo_full_lod1'];

    it('keeps them with the hero\'s own gun, and never makes one the main body node', () => {
      const suggestion = suggestedMappings(hero, {}, 'reuse');
      expect(suggestion.body).toEqual(['Body', 'Gun']);
      for (const name of pieces) expect(suggestion[name]).toBe('@keep');
      expect(suggestion).toMatchObject({ hero_weapon_model: '@keep', hero_weapon_model_lod1: '@keep', face: '@disable', face_lod1: '@disable' });
      // A gun node the analysis keeps still counts as the hero's own gun.
      const analysed = { ...hero, project_mappings: { hero_weapon_model: '@keep' } } as unknown as InspectionReport;
      for (const name of pieces) expect(suggestedMappings(analysed, {}, 'reuse')[name]).toBe('@keep');
      // Without the flag the same pieces are disabled, as before (the bow then becomes the main node).
      const unmarked = { ...hero, model: { ...hero.model, meshes: nodes.map(({ name, filename, lower_lod }) => ({ name, filename, lower_lod })) } } as unknown as InspectionReport;
      const plain = suggestedMappings(unmarked, {}, 'reuse');
      for (const name of ['ammo_01', 'ammo_full']) expect(plain[name]).toBe('@disable');
    });

    it('disables them when the user\'s gun replaces the hero\'s or the hero\'s gun is disabled', () => {
      const fitted = { hero_weapon_model: 'Gun', hero_weapon_model_lod1: 'Gun' };
      const suggestion = suggestedMappings(hero, fitted, 'reuse');
      for (const name of pieces) expect(suggestion[name]).toBe('@disable');
      expect(suggestion.body).toBe('Body');
      // The same when the fitted gun is only the analysis' carried-over mapping.
      const analysed = { ...hero, project_mappings: fitted } as unknown as InspectionReport;
      for (const name of pieces) expect(suggestedMappings(analysed, {}, 'reuse')[name]).toBe('@disable');
      const removed = suggestedMappings(hero, { hero_weapon_model: '@disable' }, 'reuse');
      for (const name of pieces) expect(removed[name]).toBe('@disable');
      // A node only named as a gun (a holstered copy, not on weapon bones) decides nothing when disabled.
      const holstered = { ...hero, model: { ...hero.model, meshes: [...nodes, node('gun_on_hip')] } } as unknown as InspectionReport;
      expect(suggestedMappings(holstered, { gun_on_hip: '@disable' }, 'reuse').ammo_01).toBe('@keep');
      // A detail level the LOD strategy disables does not decide it.
      const levels = suggestedMappings({ ...hero, project_mappings: { hero_weapon_model_lod1: '@disable' } } as unknown as InspectionReport, {}, 'reuse');
      expect(levels.ammo_01).toBe('@keep');
    });

    it('never changes a saved row', () => {
      // A fitted gun from Prepare model writes the user's gun meshes on every gun part itself.
      const saved = { hero_weapon_model: 'Gun', hero_weapon_model_lod1: 'Gun', ammo_01: 'Gun', ammo_01_lod1: 'Gun', ammo_full: '@keep', bow: '@keep' };
      const suggestion = suggestedMappings(hero, saved, 'reuse');
      for (const name of Object.keys(saved)) expect(suggestion).not.toHaveProperty(name);
      expect(suggestion).toMatchObject({ ammo_full_lod1: '@keep', bow_lod1: '@keep' });
      expect({ ...saved, ...suggestion }).toMatchObject(saved);
      const kept = suggestedMappings(hero, { ammo_01: '@disable' }, 'reuse');
      expect(kept).not.toHaveProperty('ammo_01');
      expect(kept).toMatchObject({ ammo_full: '@keep', ammo_01_lod1: '@disable' });
    });
  });
});
describe('Parts that still need a choice', () => {
  it('reads an older report without its own rows by what it resolved', () => {
    const older = { ...report, project_mappings: undefined, mappings: { ghost: 'Body', ghost_armglow: '@disable', gun: '@keep', ghost_lod1: 'Body', gun_lod1: '@keep', ghost_lod2: 'Body' } } as unknown as InspectionReport;
    expect(nodesNeedingChoice(older, {})).toEqual([]);
    expect(nodesNeedingChoice(report, {})).toEqual(['ghost', 'ghost_armglow', 'gun', 'ghost_lod1', 'gun_lod1', 'ghost_lod2']);
    expect(nodesNeedingChoice(report, saved)).toEqual([]);
  });
});
