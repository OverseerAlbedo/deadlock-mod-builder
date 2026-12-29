import { useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { StudioPlaces, type StudioPlaceGroup } from './StudioPlaces';

type Id = 'a' | 'b' | 'c' | 'd' | 'e';
const groups = (summary?: boolean): StudioPlaceGroup<Id>[] => [
  {id: 'steps', label: 'You set', numbered: true, places: [{id: 'a', label: 'Alpha', value: 'Ready', tone: 'ok'}, {id: 'b', label: 'Beta', value: 'Choose one', tone: 'attention'}]},
  {id: 'found', label: 'Found automatically', places: summary ? [] : [{id: 'c', label: 'Gamma', value: '3 matched', tone: 'ok'}], summary: summary ? <><p>All matched.</p><button type="button">Edit matches</button></> : undefined},
  {id: 'rare', label: 'Less used', quiet: true, places: [{id: 'd', label: 'Delta', value: 'Off', tone: 'quiet', control: <input type="checkbox" aria-label="Delta on"/>}]},
  {id: 'empty', label: 'Never shown', places: []},
];
function Row({summary, size, onKeys}: {summary?: boolean; size?: 'large' | 'small'; onKeys?: () => void}) {
  const [open, setOpen] = useState<Id>('a');
  return <div onKeyDown={onKeys}><StudioPlaces label="Sections" base="t" size={size} groups={size === 'small' ? [{id: 'g', places: groups()[0].places}] : groups(summary)} active={open} onSelect={setOpen}/></div>;
}

describe('StudioPlaces', () => {
  it('is one tab list across every group, with ids from the base and the arrow keys, Home and End', () => {
    render(<Row/>);
    const tabs = screen.getAllByRole('tab');
    expect(tabs.map(tab => tab.id)).toEqual(['t-tab-a', 't-tab-b', 't-tab-c', 't-tab-d']);
    expect(tabs[0]).toHaveAttribute('aria-controls', 't-panel-a');
    expect(screen.getAllByRole('tablist')).toHaveLength(1);
    tabs[0].focus();
    fireEvent.keyDown(tabs[0], {key: 'ArrowRight'});
    expect(screen.getByRole('tab', {name: /Beta/})).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByRole('tab', {name: /Beta/})).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, {key: 'End'});
    expect(screen.getByRole('tab', {name: /Delta/})).toHaveAttribute('aria-selected', 'true');
    fireEvent.keyDown(document.activeElement!, {key: 'ArrowRight'});
    expect(screen.getByRole('tab', {name: /Alpha/})).toHaveAttribute('aria-selected', 'true');
    fireEvent.keyDown(document.activeElement!, {key: 'ArrowLeft'});
    expect(screen.getByRole('tab', {name: /Delta/})).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, {key: 'Home'});
    expect(screen.getByRole('tab', {name: /Alpha/})).toHaveFocus();
    expect(screen.getAllByRole('tab').filter(tab => tab.tabIndex === 0)).toHaveLength(1);
  });

  it('numbers only a numbered group, names each box with its title and value, and describes it by its group', () => {
    const {container} = render(<Row/>);
    const alpha = screen.getByRole('tab', {name: 'Alpha Ready'});
    expect(alpha).toHaveAttribute('data-step', '1');
    expect(screen.getByRole('tab', {name: /Beta/})).toHaveAttribute('data-step', '2');
    expect(screen.getByRole('tab', {name: /Gamma/})).not.toHaveAttribute('data-step');
    expect(alpha).toHaveAccessibleDescription('You set');
    expect(screen.getByRole('tab', {name: /Gamma/})).toHaveAccessibleDescription('Found automatically');
    expect(container.querySelector('.studio-place.attention .studio-place-mark')).toHaveTextContent('!');
    expect(container).not.toHaveTextContent('Never shown');
  });

  it('draws a quiet group smaller, and a box control beside its tab, outside it', () => {
    const {container} = render(<Row/>);
    const delta = screen.getByRole('tab', {name: /Delta/});
    expect(delta).toHaveClass('in-quiet');
    expect(container.querySelector('.studio-places-label.quiet')).toHaveTextContent('Less used');
    const toggle = screen.getByRole('checkbox', {name: 'Delta on'});
    expect(delta).not.toContainElement(toggle);
    fireEvent.click(toggle);
    expect(delta).toHaveAttribute('aria-selected', 'false');
  });

  it('a summary takes the place of its group: its boxes are no tabs, its content is a group named by the label', () => {
    render(<Row summary/>);
    expect(screen.queryByRole('tab', {name: /Gamma/})).toBeNull();
    const summary = screen.getByRole('group', {name: 'Found automatically'});
    expect(summary).toHaveTextContent('All matched.');
    expect(screen.getByRole('button', {name: 'Edit matches'})).toBeInTheDocument();
    const tabs = screen.getAllByRole('tab');
    tabs[0].focus();
    fireEvent.keyDown(tabs[0], {key: 'End'});
    expect(screen.getByRole('tab', {name: /Delta/})).toHaveFocus();
  });

  it('the small size has no number and no mark, a dot for attention, and keeps its keys to itself', () => {
    const outside = vi.fn();
    const {container} = render(<Row size="small" onKeys={outside}/>);
    expect(container.querySelector('.studio-place-mark')).toBeNull();
    expect(container.querySelector('[data-step]')).toBeNull();
    expect(container.querySelectorAll('.studio-place-dot')).toHaveLength(1);
    const tabs = screen.getAllByRole('tab');
    tabs[0].focus();
    fireEvent.keyDown(tabs[0], {key: 'ArrowRight'});
    expect(tabs[1]).toHaveFocus();
    expect(outside).not.toHaveBeenCalled();
    fireEvent.keyDown(tabs[1], {key: 'Enter'});
    expect(outside).toHaveBeenCalledTimes(1);
  });

  it('takes other ids where one panel serves every box', () => {
    render(<StudioPlaces label="Groups" base="x" size="small" ids={{tab: id => `x-chip-${id}`, panel: () => 'x-chip-panel'}} groups={[{id: 'g', places: [{id: 'a', label: 'A', value: '1', tone: 'ok'}, {id: 'b', label: 'B', value: '2', tone: 'quiet'}]}]} active="a" onSelect={() => {}}/>);
    expect(screen.getAllByRole('tab').map(tab => [tab.id, tab.getAttribute('aria-controls')])).toEqual([['x-chip-a', 'x-chip-panel'], ['x-chip-b', 'x-chip-panel']]);
  });
});
