import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { Explain, EXPLANATIONS_KEY, Explanations, StudioModeProvider, useExplanations } from './Explanations';
import { StudioOptionCards } from './StudioChoices';
import { StudioBarMenuPanel } from './StudioBarMenu';
import { setLanguage } from '../i18n';

function Level() { const [level] = useExplanations(); return <output>{level}</output>; }
const page = (expert: boolean) => <StudioModeProvider expert={expert}>
  <Explanations/>
  <section><p>Intro</p><Explain label="About the fit"><p className="hint">The fit keeps the proportions.</p></Explain></section>
  <Level/>
</StudioModeProvider>;

beforeEach(() => localStorage.removeItem(EXPLANATIONS_KEY));
afterEach(() => localStorage.removeItem(EXPLANATIONS_KEY));

describe('Explanations Full / Short', () => {
  it('until the user chooses: Full in Simple mode, Short in Expert mode', () => {
    const {rerender} = render(page(false));
    expect(screen.getByRole('radio', {name: 'Full'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByText('The fit keeps the proportions.')).toBeInTheDocument();
    rerender(page(true));
    expect(screen.getByRole('radio', {name: 'Short'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.queryByText('The fit keeps the proportions.')).toBeNull();
    expect(localStorage.getItem(EXPLANATIONS_KEY)).toBeNull();
  });

  it('a choice sticks in both modes and every Explain on the page follows it at once', () => {
    const {rerender} = render(page(false));
    fireEvent.click(screen.getByRole('radio', {name: 'Short'}));
    expect(localStorage.getItem(EXPLANATIONS_KEY)).toBe('short');
    expect(screen.getByRole('button', {name: 'About the fit'})).toBeInTheDocument();
    expect(screen.getByText('short')).toBeInTheDocument();
    rerender(page(true));
    fireEvent.click(screen.getByRole('radio', {name: 'Full'}));
    expect(screen.getByText('The fit keeps the proportions.')).toBeInTheDocument();
    rerender(page(true));
    expect(screen.getByRole('radio', {name: 'Full'})).toHaveAttribute('aria-checked', 'true');
  });

  it('one box at a time: with one pinned, pointing at another shows only the second', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    render(<StudioModeProvider expert={false}><Explain label="First"><p>One.</p></Explain><Explain label="Second"><p>Two.</p></Explain></StudioModeProvider>);
    const first = screen.getByRole('button', {name: 'First'}), second = screen.getByRole('button', {name: 'Second'});
    fireEvent.mouseEnter(first.parentElement as HTMLElement); fireEvent.click(first); fireEvent.mouseLeave(first.parentElement as HTMLElement);
    expect(screen.getByRole('note')).toHaveTextContent('One.');
    fireEvent.mouseEnter(second.parentElement as HTMLElement);
    expect(screen.getAllByRole('note')).toHaveLength(1);
    expect(screen.getByRole('note')).toHaveTextContent('Two.');
    expect(first).toHaveAttribute('aria-expanded', 'false');
  });

  it('with a mouse: pointing opens, a click pins it (it stays when the pointer leaves), a second click closes it', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    render(page(false));
    const button = screen.getByRole('button', {name: 'About the fit'});
    const holder = button.parentElement as HTMLElement;
    // A real pointer: it enters, presses (focusing the button), releases and clicks.
    fireEvent.mouseEnter(holder);
    expect(screen.getByRole('note')).toHaveTextContent('The fit keeps the proportions.');
    fireEvent.mouseDown(button); act(() => button.focus()); fireEvent.mouseUp(button); fireEvent.click(button);
    expect(screen.getByRole('note')).toBeInTheDocument();
    fireEvent.mouseLeave(holder);
    expect(screen.getByRole('note')).toBeInTheDocument();
    expect(button).toHaveAttribute('aria-expanded', 'true');
    fireEvent.mouseEnter(holder);
    fireEvent.click(button);
    expect(screen.queryByRole('note')).toBeNull();
    fireEvent.mouseLeave(holder);
    fireEvent.mouseEnter(holder);
    expect(screen.getByRole('note')).toBeInTheDocument();
    fireEvent.mouseLeave(holder);
    expect(screen.queryByRole('note')).toBeNull();
  });

  it('pointing alone opens and leaving closes; a pinned box closes when the focus leaves (a click elsewhere)', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    render(page(false));
    const button = screen.getByRole('button', {name: 'About the fit'});
    const holder = button.parentElement as HTMLElement;
    fireEvent.mouseEnter(holder);
    expect(screen.getByRole('note')).toBeInTheDocument();
    fireEvent.mouseLeave(holder);
    expect(screen.queryByRole('note')).toBeNull();
    fireEvent.mouseEnter(holder); fireEvent.click(button); fireEvent.mouseLeave(holder);
    expect(screen.getByRole('note')).toBeInTheDocument();
    fireEvent.blur(button);
    expect(screen.queryByRole('note')).toBeNull();
  });

  it('Full renders the children exactly as they are, with no element around them', () => {
    const {container} = render(page(false));
    expect(container.querySelector('section')!.innerHTML).toBe('<p>Intro</p><p class="hint">The fit keeps the proportions.</p>');
  });

  it('without the mode around it a part counts as Simple', () => {
    render(<Explain><p>Shown</p></Explain>);
    expect(screen.getByText('Shown')).toBeInTheDocument();
  });

  it('Short shows the same content on hover, focus and click, and Escape closes it without closing a menu around it', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    let closed = 0;
    render(<StudioModeProvider expert={false}><StudioBarMenuPanel base="m" id="x" title="Menu" onClose={() => closed++}><Explain label="About the fit"><p>The fit keeps the proportions.</p></Explain></StudioBarMenuPanel></StudioModeProvider>);
    const button = screen.getByRole('button', {name: 'About the fit'});
    expect(button).toHaveTextContent('?');
    expect(button).toHaveAttribute('aria-expanded', 'false');
    fireEvent.mouseEnter(button.parentElement!);
    expect(screen.getByRole('note')).toHaveTextContent('The fit keeps the proportions.');
    fireEvent.mouseLeave(button.parentElement!);
    expect(screen.queryByRole('note')).toBeNull();
    act(() => button.focus());
    expect(button).toHaveAttribute('aria-expanded', 'true');
    expect(button).toHaveAttribute('aria-controls', screen.getByRole('note').id);
    fireEvent.keyDown(button, {key: 'Escape'});
    expect(screen.queryByRole('note')).toBeNull();
    expect(closed).toBe(0);
    // A click opens it and a second click closes it, also while the button keeps the focus.
    fireEvent.click(button);
    expect(screen.getByRole('note')).toBeInTheDocument();
    fireEvent.click(button);
    expect(screen.queryByRole('note')).toBeNull();
    act(() => button.blur());
    fireEvent.click(button);
    expect(screen.getByRole('note')).toBeInTheDocument();
    fireEvent.blur(button);
    expect(screen.queryByRole('note')).toBeNull();
  });

  it('Short draws its box outside a parent that clips, and Escape inside the box closes it and leaves the focus on the "?"', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    let closed = 0;
    render(<StudioModeProvider expert={false}><StudioBarMenuPanel base="m" id="y" title="Menu" onClose={() => closed++}><div data-testid="clip" style={{overflow: 'hidden'}}><Explain label="Why"><p>Because.</p></Explain></div></StudioBarMenuPanel></StudioModeProvider>);
    const button = screen.getByRole('button', {name: 'Why'});
    fireEvent.click(button);
    const note = screen.getByRole('note');
    expect(screen.getByTestId('clip')).not.toContainElement(note);
    expect(note.parentElement).toBe(document.body);
    fireEvent.keyDown(note, {key: 'Escape'});
    expect(screen.queryByRole('note')).toBeNull();
    expect(button).toHaveFocus();
    expect(closed).toBe(0);
  });

  it('option cards with explain fold their help beside the label in Short, keeping the radio name and the reason', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    render(<StudioModeProvider expert><StudioOptionCards explain label="Fit" name="fit" value="a" onChange={() => {}} options={[{value: 'a', title: 'Keep', help: 'Keeps the shape.'}, {value: 'b', title: 'Match', help: 'Matches the hero.', disabled: true, reason: 'Needs a skeleton.'}]}/></StudioModeProvider>);
    expect(screen.getByRole('radio', {name: 'Keep'})).toBeChecked();
    expect(screen.queryByText('Keeps the shape.')).toBeNull();
    expect(screen.getByText('Needs a skeleton.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'Keep'}));
    expect(screen.getByRole('note')).toHaveTextContent('Keeps the shape.');
  });

  it('option cards without explain keep their help in Short', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    render(<StudioModeProvider expert><StudioOptionCards label="Fit" name="fit" value="a" onChange={() => {}} options={[{value: 'a', title: 'Keep', help: 'Keeps the shape.'}]}/></StudioModeProvider>);
    expect(screen.getByText('Keeps the shape.').closest('label')).toContainElement(screen.getByRole('radio'));
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('speaks Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    try {
      render(page(false));
      expect(screen.getByRole('radiogroup', {name: '说明'})).toBeInTheDocument();
      expect(screen.getByRole('radio', {name: '完整'})).toHaveAttribute('aria-checked', 'true');
      fireEvent.click(screen.getByRole('radio', {name: '简短'}));
      render(<StudioModeProvider expert={false}><Explain><p>x</p></Explain></StudioModeProvider>);
      expect(screen.getByRole('button', {name: '说明'})).toHaveTextContent('?');
    } finally { await act(() => setLanguage('en')); }
  });
});
