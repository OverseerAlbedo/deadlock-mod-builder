import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { setExplanations } from '../../studio/Explanations';
import { EndMark, ExplainedLine } from './ExplainedLine';

afterEach(() => { cleanup(); setExplanations('full'); });

describe('where an explanation stands beside its line', () => {
  it('Full: the explanation follows the line as it is, and the end mark is nothing', () => {
    const {container} = render(<><ExplainedLine label="Field" explanation={<p>About the field.</p>}><label>Field</label></ExplainedLine><h4>Title<EndMark>note</EndMark></h4></>);
    expect(screen.getByText('About the field.').previousElementSibling).toBe(screen.getByText('Field'));
    expect(screen.getByText('Title').childElementCount).toBe(0);
    expect(container.querySelector('button')).toBeNull();
  });
  it('Short: the "?" ends the line, joined to the last word by a no-break space at the end of a text', () => {
    setExplanations('short');
    const {container} = render(<><ExplainedLine label="Field" explanation={<p>About the field.</p>}><label>Field</label></ExplainedLine><h4>Title<EndMark label="Title">note</EndMark></h4></>);
    expect(container.querySelector('.prep-line-mark')!.lastElementChild!.querySelector('button')).not.toBeNull();
    const mark = container.querySelector('h4 > .prep-end-mark')!;
    expect(mark.textContent!.startsWith('\u00a0')).toBe(true);
    expect(mark.querySelector('button')).not.toBeNull();
  });
});
