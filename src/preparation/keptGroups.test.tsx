import { useState } from 'react';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { FAMILY_ROW_MIN, PhysicsBoneChoices } from './PhysicsBoneChoices';
import { MAX_KEPT_GROUPS, groupFamilies, groupStem, type PhysicsGroup } from './secondary-bones';
import type { PreparationOptions } from './models';
import stems from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/group-stems.json';

// A model with many one-bone groups: ribbons under one arm, a few strands of hair, and two ears.
const group = (root: string, anchor: string): PhysicsGroup => ({root, source_anchor: anchor, target_anchor: anchor, source_bones: [root], weighted_bones: [root]});
const ribbons = Array.from({length: MAX_KEPT_GROUPS - 3}, (_, i) => group(`ribbon_L_${String(i).padStart(3, '0')}`, 'arm_lower_L'));
const hair = Array.from({length: FAMILY_ROW_MIN}, (_, i) => group(`hair_${i}`, 'head'));
const groups = [...ribbons, ...hair, group('ear_L', 'head'), group('ear_R', 'head')];
const all: PreparationOptions = {preserve_physics_bones: true, automatic_secondary_motion: true, physics_roots: groups.map(g => g.root)};
function Harness({start = all, spy}: {start?: PreparationOptions; spy?: (values: Partial<PreparationOptions>) => void}) {
  const [value, setValue] = useState(start);
  return <PhysicsBoneChoices groups={groups} options={value} busy={false} change={change => {spy?.(change); setValue({...value, ...change});}}/>;
}
const groupLine = () => document.querySelector('.prep-kept-groups');

afterEach(cleanup);

describe('Name stems of groups', () => {
  it('follow the cases shared with secondary_bones.rs', () => {
    for (const [root, stem] of stems.cases) expect(groupStem(root), root).toBe(stem);
  });
  it('make families of one anchor bone and one stem, the largest first', () => {
    expect(groupFamilies(groups).map(f => [f.stem, f.anchor, f.roots.length])).toEqual([['ribbon_L', 'arm_lower_L', ribbons.length], ['hair', 'head', FAMILY_ROW_MIN], ['ear_L', 'head', 1], ['ear_R', 'head', 1]]);
  });
});

describe('Kept groups count and families on the Moving parts tab', () => {
  it('lists parts named with a side after the number as one family a side, and unticks that side only', () => {
    const spy = vi.fn();
    const sleeve = (side: string) => Array.from({length: FAMILY_ROW_MIN}, (_, i) => group(`Sleeve${i}_0.${side}`, 'chest'));
    const sleeves = [...sleeve('L'), ...sleeve('R')];
    render(<PhysicsBoneChoices groups={sleeves} options={{...all, physics_roots: sleeves.map(g => g.root)}} busy={false} change={spy}/>);
    fireEvent.click(screen.getByRole('button', {name: 'Untick all Sleeve.R groups on chest'}));
    expect(screen.getByRole('button', {name: 'Untick all Sleeve.L groups on chest'})).toBeEnabled();
    expect(spy).toHaveBeenCalledWith(expect.objectContaining({physics_roots: sleeve('L').map(g => g.root), reviewed: false}));
  });
  it('counts the kept groups against the limit of automatic motion, as a warning over it that disables nothing', () => {
    const over = groups.length - MAX_KEPT_GROUPS;
    render(<Harness/>);
    expect(screen.getByText(`Kept groups: ${groups.length} of ${MAX_KEPT_GROUPS}`)).toBeVisible();
    expect(screen.getByText(`${over} groups over the limit of automatic motion. Unticking a family brings it down.`)).toBeVisible();
    expect(groupLine()).toHaveClass('over');
    for (const box of screen.getAllByRole('checkbox')) expect(box).toBeEnabled();
    // The kept bones line is unchanged beside it.
    expect(screen.getByText(`Kept bones: ${groups.length} of 1024`)).toBeVisible();
  });
  it('counts the Physics & preview selection of the kept groups, as Analyze does, and says so', () => {
    const chosen = [...groups.slice(0, MAX_KEPT_GROUPS).map(g => g.root), 'chest_L'];
    const {rerender} = render(<PhysicsBoneChoices groups={groups} options={all} busy={false} change={vi.fn()} motionRoots={chosen}/>);
    expect(screen.getByText(`Moving groups: ${MAX_KEPT_GROUPS} of ${MAX_KEPT_GROUPS} (chosen on Physics & preview)`)).toBeVisible();
    expect(groupLine()).not.toHaveClass('over');
    expect(screen.queryByText(/over the limit of automatic motion/)).not.toBeInTheDocument();
    // A selection none of which is kept narrows nothing: every kept group counts.
    rerender(<PhysicsBoneChoices groups={groups} options={all} busy={false} change={vi.fn()} motionRoots={['chest_L']}/>);
    expect(screen.getByText(`Kept groups: ${groups.length} of ${MAX_KEPT_GROUPS}`)).toBeVisible();
    expect(groupLine()).toHaveClass('over');
  });
  it('keeps a made-up model of 200 groups within the limit, more than the 128 automatic motion once took', () => {
    const many = Array.from({length: 200}, (_, i) => group(`ribbon_${String(i).padStart(3, '0')}`, 'head'));
    render(<PhysicsBoneChoices groups={many} options={{...all, physics_roots: many.map(g => g.root)}} busy={false} change={vi.fn()}/>);
    expect(MAX_KEPT_GROUPS).toBeGreaterThan(200);
    expect(screen.getByText(`Kept groups: 200 of ${MAX_KEPT_GROUPS}`)).toBeVisible();
    expect(groupLine()).not.toHaveClass('over');
    expect(screen.queryByText(/over the limit of automatic motion/)).not.toBeInTheDocument();
  });
  it('has no group count without automatic motion', () => {
    render(<Harness start={{...all, automatic_secondary_motion: false}}/>);
    expect(groupLine()).toBeNull();
    expect(screen.queryByText(/^Kept groups:/)).not.toBeInTheDocument();
  });
  it('unticks and ticks a whole family in one change, keeping every other choice', () => {
    const spy = vi.fn();
    render(<Harness spy={spy}/>);
    const families = screen.getByRole('group', {name: 'Families of groups'});
    // Only families with enough groups get a row.
    expect(within(families).getAllByRole('button', {name: /^Untick all /})).toHaveLength(2);
    fireEvent.click(within(families).getByRole('button', {name: 'Untick all ribbon_L groups on arm_lower_L'}));
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy.mock.calls[0][0].physics_roots).toEqual([...hair, group('ear_L', 'head'), group('ear_R', 'head')].map(g => g.root));
    expect(screen.getByText(`Kept groups: ${groups.length - ribbons.length} of ${MAX_KEPT_GROUPS}`)).toBeVisible();
    expect(groupLine()).not.toHaveClass('over');
    expect(within(families).getByRole('button', {name: 'Untick all ribbon_L groups on arm_lower_L'})).toBeDisabled();
    fireEvent.click(within(families).getByRole('button', {name: 'Tick all ribbon_L groups on arm_lower_L'}));
    expect(spy).toHaveBeenCalledTimes(2);
    expect(spy.mock.calls[1][0].physics_roots).toEqual([...hair, group('ear_L', 'head'), group('ear_R', 'head'), ...ribbons].map(g => g.root));
    expect(within(families).getByRole('button', {name: 'Tick all ribbon_L groups on arm_lower_L'})).toBeDisabled();
  });
});
