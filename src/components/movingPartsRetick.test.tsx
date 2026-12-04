// A bone of a moving part unticked and ticked again on Physics & preview → Moving parts: what is saved, and what the
// part's type choice shows while the last Analyze is (or is no longer) current.
import { useState } from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { PhysicsPage } from './CustomizationPages';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project } from '../models';
import type { ProjectInspection } from '../build/models';
import { inspected } from '../build/testFixtures';
vi.mock('../api',()=>({api:{validateAssetPath:vi.fn(),movingPartBones:vi.fn(async()=>[{root:'hair',bones:[{name:'hair',parent:null},{name:'hair_1',parent:'hair'},{name:'hair_2',parent:'hair_1'}]}])},basename:(s:string)=>s}));
vi.mock('@tauri-apps/plugin-dialog',()=>({open:vi.fn()}));

const original=structuredClone(reference.cases[0].expected) as unknown as Project;
const report={...inspected,secondary_motion:{preset:'automatic',source_sha256:'source',proxy_sha256:'proxy',proxy_positions:18,
  groups:[{source_root:'hair',root:'hair',anchor:'head',bones:['hair','hair_1','hair_2'],weighted_bones:['hair']}],
  parts:[{root:'hair',kind:'hair',reason:'Consistent hair names',roll_locked:true,review_recommended:false}]}} as unknown as ProjectInspection;
/** The project as Analyze hands it back: what the back end writes (no absent field), parsed again. */
function analyzedProject(customization:Record<string,unknown>):Project{
  return JSON.parse(JSON.stringify({...original,preparation_options:{preserve_physics_bones:true,physics_roots:['hair']},customization})) as Project;
}
/** The page as the app shows it: the last Analyze counts as current while the project equals the analyzed one
 * (App.tsx `fresh`), and as the last report of this prepared model after that (`lastReport`). */
function Harness({start}:{start:Project}){
  const [analyzed]=useState(()=>JSON.stringify(start));
  const [project,update]=useState(start);
  const fresh=JSON.stringify(project)===analyzed;
  return <><PhysicsPage project={project} update={update} disabled={false} fail={vi.fn()} summary={null} report={report} fresh={fresh} lastReport={report}/>
    <output data-testid="saved">{JSON.stringify(project)}</output><output data-testid="fresh">{String(fresh)}</output></>;
}
const tab=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(`^${name}`)}));
const partType=()=>screen.getByLabelText('Part type for hair') as HTMLSelectElement;
const shownType=()=>partType().selectedOptions[0].textContent;

describe('Moving parts: a bone unticked and ticked again',()=>{
  for(const [name,customization] of [
    ['a project saved with its extras version',{schema:1,enabled:true,secondary_motion:{enabled:true}}],
    ['a project without an extras version (a new project as the back end writes it)',{enabled:true,secondary_motion:{enabled:true}}],
  ] as const){
    it(`saves exactly what was analyzed again, and the part keeps its detected type (${name})`,async()=>{
      const start=analyzedProject(customization);
      render(<Harness start={start}/>);
      tab('Moving parts');
      await act(async()=>{});
      expect(shownType()).toBe('Automatic — hair');
      fireEvent.click(screen.getByRole('button',{name:/^Bones/}));
      const tick=screen.getByRole('checkbox',{name:'hair_1'});
      fireEvent.click(tick);
      expect(screen.getByTestId('fresh')).toHaveTextContent('false');
      // Still the type the last Analyze of this prepared model found, and its reason, while the change waits for the next one.
      expect(shownType()).toBe('Automatic — hair');
      expect(screen.getByText(/Consistent hair names/)).toBeInTheDocument();
      // The count keeps together on one line (workspace.css .moving-parts-bones-count).
      expect(screen.getByText('1 of 3 bones left out')).toHaveClass('moving-parts-bones-count');
      fireEvent.click(screen.getByRole('checkbox',{name:'hair_1'}));
      const after=JSON.parse(screen.getByTestId('saved').textContent!) as Project;
      expect(after.customization.secondary_motion).toEqual(start.customization.secondary_motion);
      expect(after.customization.secondary_motion?.part_kinds).toBeUndefined();
      expect(screen.getByTestId('fresh')).toHaveTextContent('true');
      expect(shownType()).toBe('Automatic — hair');
      expect(partType().value).toBe('automatic');
      expect(screen.getByText(/Consistent hair names/)).toBeInTheDocument();
    });
  }
});
