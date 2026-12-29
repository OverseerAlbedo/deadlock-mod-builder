import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { StudioOptionCards, type StudioOption } from './StudioChoices';

const options: StudioOption<'a' | 'b' | 'c' | 'd'>[] = (['a', 'b', 'c', 'd'] as const).map(value => ({value, title: `Card ${value}`}));
const fold = {label: 'Less used', values: ['c', 'd'] as const};
const details = () => screen.getByText('Less used').closest('details')!;

describe('Option cards with a fold of less used cards', () => {
  it('keeps every card in one radio group in its order, the folded ones last and closed', () => {
    render(<StudioOptionCards label="Pick" name="pick" options={options} value="a" onChange={() => {}} fold={fold}/>);
    const radios = within(screen.getByRole('radiogroup', {name: 'Pick'})).getAllByRole('radio') as HTMLInputElement[];
    expect(radios.map(radio => radio.value)).toEqual(['a', 'b', 'c', 'd']);
    expect(details()).not.toHaveAttribute('open');
    expect(details()).toHaveTextContent('Less used2');
  });
  it('is open while the value is one of the folded cards, also when it becomes one later', () => {
    const {rerender} = render(<StudioOptionCards label="Pick" name="pick" options={options} value="d" onChange={() => {}} fold={fold}/>);
    expect(details()).toHaveAttribute('open');
    // Closed by hand, then another folded value (for example by Undo): open again.
    details().open = false;
    rerender(<StudioOptionCards label="Pick" name="pick" options={options} value="c" onChange={() => {}} fold={fold}/>);
    expect(details()).toHaveAttribute('open');
    // A value outside the fold leaves it as it is.
    rerender(<StudioOptionCards label="Pick" name="pick" options={options} value="a" onChange={() => {}} fold={fold}/>);
    expect(details()).toHaveAttribute('open');
  });
  it('chooses a folded card as any other', () => {
    const change = vi.fn();
    render(<StudioOptionCards label="Pick" name="pick" options={options} value="a" onChange={change} fold={fold}/>);
    fireEvent.click(screen.getByRole('radio', {name: 'Card c'}));
    expect(change).toHaveBeenCalledWith('c');
  });
  it('draws no fold without one', () => {
    render(<StudioOptionCards label="Pick" name="pick" options={options} value="c" onChange={() => {}}/>);
    expect(screen.queryByText('Less used')).toBeNull();
  });
});

describe('Option cards: the drawn radio always follows the value', () => {
  const two = [{value: 'a' as const, title: 'A'}, {value: 'b' as const, title: 'B'}];
  it('two groups given the same name do not uncheck each other', () => {
    render(<><StudioOptionCards label="First" name="hold" options={two} value="a" onChange={() => {}}/><StudioOptionCards label="Second" name="hold" options={two} value="a" onChange={() => {}}/></>);
    const [first, second] = screen.getAllByRole('radiogroup');
    const firstA = within(first).getByRole('radio', {name: 'A'}) as HTMLInputElement;
    const secondB = within(second).getByRole('radio', {name: 'B'}) as HTMLInputElement;
    expect(firstA.name).not.toBe(secondB.name);
    fireEvent.click(secondB);
    expect(firstA.checked).toBe(true);
  });

  it('a click the page turns back leaves the value\'s radio checked; turning disabled on and off keeps it', () => {
    const change = vi.fn();
    const {rerender} = render(<StudioOptionCards label="Pick" name="pick" options={two} value="a" onChange={change}/>);
    const a = screen.getByRole('radio', {name: 'A'}) as HTMLInputElement, b = screen.getByRole('radio', {name: 'B'}) as HTMLInputElement;
    fireEvent.click(b);
    expect(change).toHaveBeenCalledWith('b');
    rerender(<StudioOptionCards label="Pick" name="pick" options={two} value="a" onChange={change}/>);
    expect(a.checked).toBe(true); expect(b.checked).toBe(false);
    b.checked = true; // the browser's own state drifting from the value
    rerender(<StudioOptionCards label="Pick" name="pick" options={two} value="a" onChange={change} disabled/>);
    expect(a.checked).toBe(true); expect(b.checked).toBe(false);
    rerender(<StudioOptionCards label="Pick" name="pick" options={two} value="a" onChange={change}/>);
    expect(a.checked).toBe(true); expect(b.checked).toBe(false);
    expect(a.closest('.studio-option')).toHaveClass('selected');
  });
});

describe('Option cards: radios of another group inside a card', () => {
  it('are left as they are', () => {
    render(<StudioOptionCards label="Pick" name="pick" value="a" onChange={() => {}} options={[{value: 'a', title: 'A', extra: <div role="radiogroup" aria-label="Inner"><label><input type="radio" name="inner" value="x" defaultChecked/>X</label></div>}, {value: 'b', title: 'B'}]}/>);
    expect((screen.getByRole('radio', {name: 'X'}) as HTMLInputElement).checked).toBe(true);
  });
});
