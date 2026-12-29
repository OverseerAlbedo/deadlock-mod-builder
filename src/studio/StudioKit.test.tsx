import { useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { footFrames, footMargins, footQuiet, footSettle, footTrailing, placeFootBar, StudioActionBar, StudioPageHead } from './Studio';
import { StudioAction, StudioExplanation, StudioNote, StudioStep, StudioValue, StudioWarning } from './StudioGrammar';
import { DockCard, DockTiles, Scrubber, scrubFill, StudioViewer, ViewerDock, ViewerShow } from './StudioViewer';
import { Explain, StudioModeProvider } from './Explanations';
import { StudioOptionCards } from './StudioChoices';
import { StudioPlaces } from './StudioPlaces';

describe('The page head', () => {
  it('has the step line, the title with the hero chip, the sentence and the side slots; a page without them gets none', () => {
    const {container, rerender} = render(<StudioPageHead step="Step 3 of 6" title="Physics & preview" hero="Hero" text="How the parts move." card={<strong>my_character</strong>} explanations={<div>Box</div>}/>);
    expect(screen.getByRole('heading', {level: 1, name: 'Physics & preview'})).toBeInTheDocument();
    expect(container.querySelector('.studio-head-title .studio-hero-chip')).toHaveTextContent('Hero');
    expect(container.querySelector('header')).toHaveClass('page-title');
    expect(container.querySelector('.studio-head-step')).toHaveTextContent('Step 3 of 6');
    expect(container.querySelector('.studio-head-card')).toHaveTextContent('my_character');
    expect(screen.getByText('Box')).toBeInTheDocument();
    rerender(<StudioPageHead title="Extras"/>);
    expect(container.querySelector('.studio-head-side, .studio-head-step, .studio-hero-chip, p')).toBeNull();
  });
});

describe('The bottom bar', () => {
  it('sits at the foot of the page only when asked, and adds no mark to the main button', () => {
    const {container, rerender} = render(<StudioActionBar tone="ok" title="Ready"><button className="primary">Open Build & install</button></StudioActionBar>);
    expect(container.querySelector('footer')).not.toHaveClass('at-foot');
    rerender(<StudioActionBar tone="ok" title="Ready" atFoot lead={<span>Last run</span>}><button className="primary">Open Build & install</button></StudioActionBar>);
    expect(container.querySelector('footer')).toHaveClass('studio-action-bar', 'ok', 'at-foot');
    expect(screen.getByRole('button')).toHaveTextContent(/^Open Build & install$/);
    expect(container.querySelector('.studio-action-lead')).toHaveTextContent('Last run');
  });
});

describe('The reading grammar', () => {
  it('an action is a boxed button, a value a chip that is no control, a note and a warning always show', () => {
    localStorage.removeItem('dmb.explanations');
    const click = vi.fn();
    render(<StudioModeProvider expert><StudioAction onClick={click}>Reset</StudioAction><StudioValue tone="ok">Loop</StudioValue><StudioNote>Placed at the hero’s height.</StudioNote><StudioWarning alert>The feet end above the floor.</StudioWarning><Explain><StudioExplanation>Plays again and again.</StudioExplanation></Explain></StudioModeProvider>);
    fireEvent.click(screen.getByRole('button', {name: 'Reset'}));
    expect(click).toHaveBeenCalled();
    expect(screen.getByRole('button', {name: 'Reset'})).toHaveClass('studio-action-box');
    expect(screen.getByText('Loop')).toHaveClass('studio-value', 'ok');
    expect(screen.getAllByRole('button')).toHaveLength(2);
    expect(screen.getByText('Placed at the hero’s height.')).toBeVisible();
    expect(screen.getByRole('alert')).toHaveTextContent('The feet end above the floor.');
    expect(screen.queryByText('Plays again and again.')).toBeNull();
  });

  it('a step header has its number, a heading and the value at the right; without a number none is drawn', () => {
    const {container, rerender} = render(<StudioStep number={2} title="How it plays" value="Loop"/>);
    expect(screen.getByRole('heading', {level: 4, name: 'How it plays'})).toBeInTheDocument();
    expect(container.querySelector('.studio-step-number')).toHaveTextContent('2');
    expect(container.querySelector('.studio-step-value .studio-value')).toHaveTextContent('Loop');
    rerender(<StudioStep title="Turn" level={3}/>);
    expect(container.querySelector('.studio-step-number, .studio-step-value')).toBeNull();
    expect(screen.getByRole('heading', {level: 3, name: 'Turn'})).toBeInTheDocument();
  });
});

describe('The viewer frame', () => {
  function Dock({onPick}: {onPick?: (id: string) => void}) {
    const [move, setMove] = useState<'rest' | 'head' | 'arm'>('rest');
    const [angle, setAngle] = useState(30);
    return <StudioViewer show={<ViewerShow label="Show" legend={[{colour: '#fff', text: 'White: selected'}]} hint={['Drag to orbit', 'Scroll to zoom']}><button>Reset view</button></ViewerShow>}
      dock={<ViewerDock title="Try a movement" status="Head: Y 35°" aside={<DockCard title="Checks"><button>Run again</button></DockCard>}>
        <DockTiles label="Movement" value={move} onChange={id => { setMove(id); onPick?.(id); }} tiles={[{id: 'rest', label: 'Rest pose'}, {id: 'head', label: 'Turn head'}, {id: 'arm', label: 'Left arm', disabled: true}]}/>
        <Scrubber label="Angle" min={-80} max={80} value={angle} onChange={setAngle} shown={`${angle}°`} ends={['−80°', '0°', '80°']}/>
      </ViewerDock>}><div data-testid="stage"/></StudioViewer>;
  }
  it('holds the stage, the Show column and the dock', () => {
    const {container} = render(<Dock/>);
    expect(container.querySelector('.studio-viewer-stage')).toContainElement(screen.getByTestId('stage'));
    expect(container.querySelector('.studio-viewer-mid')).toHaveClass('with-show');
    expect(container.querySelector('.studio-dock-status')).toHaveAttribute('role', 'status');
    expect(container.querySelector('.studio-dock-status')).toHaveTextContent('Head: Y 35°');
    expect(screen.getByText('Drag to orbit')).toBeInTheDocument();
    expect(screen.getByRole('button', {name: 'Run again'})).toBeInTheDocument();
  });
  it('the tiles are one radio group: a click or the arrow keys choose, a disabled tile is skipped', () => {
    const pick = vi.fn();
    render(<Dock onPick={pick}/>);
    const group = screen.getByRole('radiogroup', {name: 'Movement'});
    expect(group).toBeInTheDocument();
    expect(screen.getByRole('radio', {name: 'Rest pose'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('radio', {name: 'Rest pose'})).toHaveAttribute('tabindex', '0');
    expect(screen.getByRole('radio', {name: 'Turn head'})).toHaveAttribute('tabindex', '-1');
    fireEvent.click(screen.getByRole('radio', {name: 'Turn head'}));
    expect(screen.getByRole('radio', {name: 'Turn head'})).toHaveAttribute('aria-checked', 'true');
    fireEvent.keyDown(screen.getByRole('radio', {name: 'Turn head'}), {key: 'ArrowRight'});
    expect(screen.getByRole('radio', {name: 'Rest pose'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('radio', {name: 'Rest pose'})).toHaveFocus();
    fireEvent.keyDown(screen.getByRole('radio', {name: 'Rest pose'}), {key: 'End'});
    expect(pick).toHaveBeenLastCalledWith('head');
    expect(screen.getByRole('radio', {name: 'Left arm'})).toBeDisabled();
  });
  it('the scrubber is a named slider showing its value, filled from 0', () => {
    const {container} = render(<Dock/>);
    const slider = screen.getByRole('slider', {name: 'Angle'});
    fireEvent.change(slider, {target: {value: '-40'}});
    expect(container.querySelector('.studio-scrub-top output')).toHaveTextContent('-40°');
    const bar = container.querySelector<HTMLElement>('.studio-scrub-bar')!;
    expect(bar.style.getPropertyValue('--from')).toBe('25%');
    expect(bar.style.getPropertyValue('--fill')).toBe('25%');
    expect(container.querySelector('.studio-scrub')).toHaveClass('centred');
  });
});

describe('Options a page asks for (none of them changes a page that does not)', () => {
  it('head: a wide card and the side kept together; action bar: no mark and a name; small value; foot shown', () => {
    const {container} = render(<>
      <StudioPageHead title="T" card={<strong>c</strong>} cardWide sideTogether/>
      <StudioActionBar title="Ready" mark={false} label="Build"/>
      <StudioValue size="small">3</StudioValue>
    </>);
    expect(container.querySelector('header')).toHaveClass('side-together');
    expect(container.querySelector('.studio-head-card')).toHaveClass('wide');
    expect(screen.getByRole('region', {name: 'Build'})).toHaveTextContent('Ready');
    expect(container.querySelector('.studio-action-mark')).toBeNull();
    expect(container.querySelector('.studio-value')).toHaveClass('small');
  });

  it('small option cards in a row, a dock tile second line and tooltip, a place box third line and word wrapping', () => {
    const {container} = render(<>
      <StudioOptionCards name="o" label="Pick" layout="row" size="small" value="a" onChange={() => {}} options={[{value: 'a', title: 'A', help: 'a'}, {value: 'b' as 'a', title: 'B', help: 'b'}]}/>
      <DockTiles label="Tiles" value="x" onChange={() => {}} tiles={[{id: 'x', label: 'Walk', detail: '1.2 s', title: 'walk_forward'}]}/>
      <StudioPlaces label="Places" base="p" active="one" onSelect={() => {}} wrapWords narrow={{minWidth: 200}} groups={[{id: 'g', places: [{id: 'one', label: 'Body', value: 'Ready', tone: 'ok', detail: 'The left view'}]}]}/>
    </>);
    expect(container.querySelector('.studio-options')).toHaveClass('row', 'small');
    expect(screen.getByRole('radio', {name: /Walk/})).toHaveAttribute('title', 'walk_forward');
    expect(container.querySelector('.studio-dock-tile-detail')).toHaveTextContent('1.2 s');
    expect(screen.getByRole('tab', {name: /Body/})).toHaveTextContent('The left view');
    expect(container.querySelector('.studio-places-box')).toHaveClass('words', 'fit');
    expect((container.querySelector('.studio-places') as HTMLElement).style.getPropertyValue('--studio-places-min')).toBe('200px');
  });
});

describe('The scrubber fill', () => {
  it('runs from 0 to the thumb on the thumb\'s travel, from the start when 0 is not inside the range', () => {
    expect(scrubFill(0, -80, 80)).toEqual({start: .5, width: 0, zero: .5});
    expect(scrubFill(-40, -80, 80)).toEqual({start: .25, width: .25, zero: .5});
    expect(scrubFill(120, -80, 80)).toEqual({start: .5, width: .5, zero: .5});
    expect(scrubFill(25, 0, 100)).toEqual({start: 0, width: .25, zero: 0});
    const {container} = render(<Scrubber label="Angle" value={40} min={-80} max={80} onChange={() => {}}/>);
    const bar = container.querySelector('.studio-scrub-bar') as HTMLElement;
    expect(bar.style.getPropertyValue('--fill-start')).toBe('0.5');
    expect(bar.style.getPropertyValue('--fill-width')).toBe('0.25');
    expect(bar.querySelector('.studio-scrub-fill')).not.toBeNull();
    expect(bar.querySelector('.studio-scrub-zero')).not.toBeNull();
  });
});

describe('The bar at the foot in the stylesheet', () => {
  it('scrolls with the page in a low window and stays at the bottom edge, opaque, in a tall one', async () => {
    const {readFileSync} = await import('node:fs');
    const css = readFileSync(`${process.cwd()}/src/studio/studio.css`, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    expect(css).toMatch(/(^|\n)\.studio-action-bar\.at-foot\.at-foot \{ position: static; box-shadow: none; \}/);
    const tall = /@media \(min-height: 1000px\) \{\s*\.studio-action-bar\.at-foot\.at-foot \{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(tall).toContain('position: sticky');
    expect(tall).toContain('bottom: calc(-1 * var(--workspace-pad-bottom, 0px))');
    expect(tall).toMatch(/z-index: 3/);
    expect(tall).toMatch(/background: linear-gradient\(var\(--surface-secondary\), var\(--surface-secondary\)\), var\(--surface\)/);
  });
});

describe('The room the bar at the foot takes', () => {
  it('is set on the page\'s scroll area as --studio-foot-h while the bar sticks, and removed when it does not or is gone', () => {
    const real = window.getComputedStyle;
    // jsdom lays nothing out: a shown bar has a box.
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(function (this: HTMLElement) { return (this.matches('.studio-action-bar') ? [{}] : []) as unknown as DOMRectList; });
    const spy = vi.spyOn(window, 'getComputedStyle').mockImplementation(element => element instanceof HTMLElement && element.matches('.studio-action-bar') ? ({position: 'sticky'} as CSSStyleDeclaration) : real(element));
    const {container, unmount} = render(<main><StudioActionBar atFoot title="Ready"/></main>);
    const main = container.querySelector('main') as HTMLElement;
    expect(main.style.getPropertyValue('--studio-foot-h')).toMatch(/^\d+px$/);
    unmount();
    expect(main.style.getPropertyValue('--studio-foot-h')).toBe('');
    spy.mockRestore();
    const low = render(<main><StudioActionBar atFoot title="Ready"/></main>);
    expect((low.container.querySelector('main') as HTMLElement).style.getPropertyValue('--studio-foot-h')).toBe('');
    const plain = render(<main><StudioActionBar title="Ready"/></main>);
    expect((plain.container.querySelector('main') as HTMLElement).style.getPropertyValue('--studio-foot-h')).toBe('');
    rects.mockRestore();
  });
});

describe('The bar at the foot: its margins from its place in the flow', () => {
  const block = (paddingBottom = 0, borderBottom = 0, marginBottom = 0) => ({paddingBottom, borderBottom, marginBottom, block: true});
  it('takes up only what follows the bar: paddings, borders, collapsing margins and the area\'s bottom padding', () => {
    // The bar straight in a page root with no padding, in an area with 48 px bottom padding.
    expect(footTrailing([block()], 0, 48)).toBe(48);
    // Inside a frame card: 16 px padding and a 1 px border, the card in a wrapper, the area's 48 px.
    expect(footTrailing([block(16, 1), block(), block()], 0, 48)).toBe(65);
    // A bottom margin that collapses out through two plain wrappers counts once, the largest.
    expect(footTrailing([block(0, 0, 12), block(0, 0, 20)], 8, 48)).toBe(68);
    // A flex or grid parent keeps the bar's margin inside it.
    expect(footTrailing([{paddingBottom: 0, borderBottom: 0, marginBottom: 30, block: false}], 8, 48)).toBe(8 + 30 + 48);
  });

  it('a page that fits rests the bar at the foot; one over by no more than the bar\'s top margin does not scroll; a long page is not moved', () => {
    expect(footMargins({flowBottom: 700, clientHeight: 1286, trailing: 48, marginTop: 14, marginBottom: 0})).toMatchObject({top: 14 + 586, bottom: -48});
    // The content and bar end 3 px past the area (974 in 971): the 3 px come from the bar's own top margin.
    expect(footMargins({flowBottom: 974, clientHeight: 971, trailing: 71, marginTop: 14, marginBottom: 0})).toMatchObject({top: 11, bottom: -71});
    expect(footMargins({flowBottom: 4000, clientHeight: 1286, trailing: 48, marginTop: 14, marginBottom: 0})).toMatchObject({top: 14, bottom: -48});
    // The margin taken up never depends on how long the page is.
    expect(footMargins({flowBottom: 30000, clientHeight: 1286, trailing: 65, marginTop: 18, marginBottom: 0}).bottom).toBe(-65);
  });

  it('a bar with content after it is left with the page\'s own margins', () => {
    const style = vi.spyOn(window, 'getComputedStyle').mockImplementation(element => (element instanceof HTMLElement && element.matches('.studio-action-bar') ? {position: 'sticky', marginTop: '14px', marginBottom: '0px'} : {paddingBottom: '0px', borderBottomWidth: '0px', marginBottom: '0px', display: 'block', overflowY: 'visible'}) as unknown as CSSStyleDeclaration);
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(function (this: HTMLElement) { return [{}] as unknown as DOMRectList; });
    const main = document.createElement('main'); document.body.appendChild(main);
    render(<div><StudioActionBar atFoot title="Ready"/><section>More</section></div>, {container: main});
    const bar = main.querySelector('.studio-action-bar') as HTMLElement;
    expect(bar.style.marginTop).toBe(''); expect(bar.style.marginBottom).toBe('');
    style.mockRestore(); rects.mockRestore();
  });
});

describe('Placing the bar at the foot: once per frame, and no write when nothing changed', () => {
  it('runs one placement per animation frame however many size changes come before it', () => {
    const frames: FrameRequestCallback[] = [];
    const request = vi.spyOn(window, 'requestAnimationFrame').mockImplementation(callback => { frames.push(callback); return frames.length; });
    const run = vi.fn();
    const frame = footFrames(run);
    frame.ask(); frame.ask(); frame.ask();
    expect(request).toHaveBeenCalledTimes(1);
    expect(run).not.toHaveBeenCalled();
    frames[0](0);
    expect(run).toHaveBeenCalledTimes(1);
    frame.ask();
    expect(request).toHaveBeenCalledTimes(2);
    request.mockRestore();
  });

  it('a size change only asks for a frame: nothing is placed inside the observer\'s delivery', () => {
    const watchers: ResizeObserverCallback[] = [];
    const Observer = globalThis.ResizeObserver;
    globalThis.ResizeObserver = class { constructor(callback: ResizeObserverCallback) { watchers.push(callback); } observe() {} unobserve() {} disconnect() {} } as unknown as typeof ResizeObserver;
    const frames: FrameRequestCallback[] = [];
    const request = vi.spyOn(window, 'requestAnimationFrame').mockImplementation(callback => { frames.push(callback); return frames.length; });
    const style = vi.spyOn(window, 'getComputedStyle');
    const main = document.createElement('main'); document.body.appendChild(main);
    const view = render(<StudioActionBar atFoot title="Ready"/>, {container: main});
    const reads = style.mock.calls.length;
    watchers.forEach(watch => { watch([], {} as ResizeObserver); watch([], {} as ResizeObserver); });
    expect(style.mock.calls.length).toBe(reads);
    expect(frames).toHaveLength(1);
    view.unmount(); main.remove();
    style.mockRestore(); request.mockRestore(); globalThis.ResizeObserver = Observer;
  });

  it('placing again with nothing changed writes nothing, and the read in the flow leaves the bar as it was', () => {
    const style = vi.spyOn(window, 'getComputedStyle').mockImplementation(element => (element instanceof HTMLElement && element.matches('.studio-action-bar')
      ? {position: element.style.position || 'sticky', marginTop: element.style.marginTop || '14px', marginBottom: element.style.marginBottom || '0px'}
      : {paddingBottom: element instanceof HTMLElement && element.matches('main') ? '48px' : '0px', borderBottomWidth: '0px', marginBottom: '0px', display: 'block', overflowY: 'visible'}) as unknown as CSSStyleDeclaration);
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(function (this: HTMLElement) { return [{}] as unknown as DOMRectList; });
    const box = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('main')) return {top: 0, bottom: 1334, height: 1334} as DOMRect;
      const top = 600 + (parseFloat(this.style.marginTop) || 14) - 14;
      return {top, bottom: top + 66, height: 66} as DOMRect;
    });
    const main = document.createElement('main'); document.body.appendChild(main);
    Object.defineProperty(main, 'clientHeight', {value: 1334, configurable: true});
    Object.defineProperty(main, 'scrollHeight', {value: 1334, configurable: true});
    const page = document.createElement('div'); main.appendChild(page);
    const bar = document.createElement('footer'); bar.className = 'studio-action-bar at-foot'; page.appendChild(bar);
    placeFootBar(bar, main, true);
    expect(bar.style.marginTop).toBe('682px');
    expect(bar.style.marginBottom).toBe('-48px');
    expect(bar.dataset.footTop).toBe('668');
    expect(bar.dataset.footBottom).toBe('48');
    const writes: string[] = [];
    const watch = new MutationObserver(records => records.forEach(record => writes.push(record.attributeName ?? '')));
    watch.observe(bar, {attributes: true});
    const before = bar.getAttribute('style');
    placeFootBar(bar, main, true);
    watch.takeRecords().forEach(record => writes.push(record.attributeName ?? ''));
    watch.disconnect();
    expect(writes.filter(name => name.startsWith('data-'))).toEqual([]);
    expect(bar.getAttribute('style')).toBe(before);
    expect(bar.style.position).toBe('');
    style.mockRestore(); rects.mockRestore(); box.mockRestore(); main.remove();
  });
});

describe('The bar at the foot read as the page stands', () => {
  it('reads the bar with the margins it already has: a page that re-wraps when a scroll bar appears is not read with one', () => {
    // Placed before at 18.67 over a page margin of 18; the bar now ends at 952.99 in a 971 px area.
    const placed = footMargins({flowBottom: 952.99, clientHeight: 971, trailing: 48, marginTop: 18, marginBottom: 0, currentTop: 18.667});
    expect(placed.top).toBeCloseTo(36.677, 2);
    // Its end then is 952.99 + (36.677 - 18.667) = 971.
    expect(952.99 + placed.top - 18.667).toBeCloseTo(971, 2);
    // Placed already: the same read gives the same margin (nothing to write).
    expect(footMargins({flowBottom: 971, clientHeight: 971, trailing: 48, marginTop: 18, marginBottom: 0, currentTop: placed.top}).top).toBeCloseTo(placed.top, 5);
  });

  it('checks a placement that wrote once more, and stops after two such passes in a row', () => {
    const again = vi.fn();
    let writes = true;
    const place = vi.fn(() => writes);
    const run = footSettle(place, again);
    run(); run(); run();
    expect(place).toHaveBeenCalledTimes(2);
    expect(again).toHaveBeenCalledTimes(2);
    run();
    expect(place).toHaveBeenCalledTimes(3);
    writes = false;
    run(); run();
    expect(again).toHaveBeenCalledTimes(3);
    expect(place).toHaveBeenCalledTimes(5);
  });
});

describe('The bar at the foot after a block whose bottom margin collapses with its top margin', () => {
  it('adds the room to the gap between them (the larger margin), so the bar ends on the area\'s bottom', () => {
    // A 20 px bottom margin before a bar with 14 px of its own; the bar was placed at 63.583 and ends at 1347.99 of 1354.
    const placed = footMargins({flowBottom: 1347.99, clientHeight: 1354, trailing: 48, marginTop: 14, marginBottom: 0, currentTop: 63.583, previousMargin: 20});
    expect(placed.top).toBeCloseTo(69.593, 2);
    // The gap grows from 63.583 to the new margin: the end moves by the same.
    expect(1347.99 + placed.top - 63.583).toBeCloseTo(1354, 2);
    // From the page's own margins (the bar unplaced, ending at 1304.41): the same margin.
    expect(footMargins({flowBottom: 1304.41, clientHeight: 1354, trailing: 48, marginTop: 14, marginBottom: 0, previousMargin: 20}).top).toBeCloseTo(69.59, 2);
  });

  it('takes from the gap only down to the larger margin when the page is over', () => {
    // Over by 4 with a 20 px margin before a 14 px one: the gap is the block's 20 px, which the bar's margin cannot make
    // smaller, so the bar keeps its own margin.
    expect(footMargins({flowBottom: 1358, clientHeight: 1354, trailing: 48, marginTop: 14, marginBottom: 0, previousMargin: 20}).top).toBe(14);
    // No collapse: the bar's own 14 gives the 4.
    expect(footMargins({flowBottom: 1358, clientHeight: 1354, trailing: 48, marginTop: 14, marginBottom: 0}).top).toBe(10);
  });
});

describe('The quiet check after the placements', () => {
  it('a pass skipped by the rule is followed by a placement two frames later and again about 150 ms later', () => {
    vi.useFakeTimers({toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame', 'Date']});
    let writes = [true, true, false];
    const place = vi.fn(() => writes.shift() ?? false);
    const quiet = footQuiet(place);
    const again = vi.fn();
    const run = footSettle(place, again, 2, quiet.arm);
    run(); run(); // two writing passes in a row
    run();        // skipped by the rule
    expect(place).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(40); // two frames
    expect(place).toHaveBeenCalledTimes(3);
    vi.advanceTimersByTime(200);
    expect(place).toHaveBeenCalledTimes(4);
    vi.advanceTimersByTime(2000);
    expect(place).toHaveBeenCalledTimes(4);
    vi.useRealTimers();
  });

  it('a check that writes arms the next ones, at most three in a row, so layouts that alternate stop', () => {
    vi.useFakeTimers({toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame', 'Date']});
    const place = vi.fn(() => true);
    const quiet = footQuiet(place);
    quiet.arm();
    vi.advanceTimersByTime(5000);
    expect(place).toHaveBeenCalledTimes(3);
    quiet.cancel();
    vi.useRealTimers();
  });

  it('is cancelled with the bar', () => {
    vi.useFakeTimers({toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame', 'Date']});
    const place = vi.fn(() => false);
    const quiet = footQuiet(place);
    quiet.arm(); quiet.cancel();
    vi.advanceTimersByTime(1000);
    expect(place).not.toHaveBeenCalled();
    vi.useRealTimers();
  });
});

describe('The bar at the foot never passes the area\'s end', () => {
  it('rounds the margin down to the layout step and reads the area\'s height as laid out', () => {
    const style = vi.spyOn(window, 'getComputedStyle').mockImplementation(element => (element instanceof HTMLElement && element.matches('.studio-action-bar')
      ? {position: element.style.position || 'sticky', marginTop: element.style.marginTop || '14px', marginBottom: element.style.marginBottom || '0px'}
      : {paddingBottom: element instanceof HTMLElement && element.matches('main') ? '48px' : '0px', borderBottomWidth: '0px', marginBottom: '0px', display: 'block', overflowY: 'visible'}) as unknown as CSSStyleDeclaration);
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(function (this: HTMLElement) { return [{}] as unknown as DOMRectList; });
    // The area is laid out 1030.67 px high (clientHeight rounds it to 1031); the bar ends at 700.3 with its own margin.
    const box = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('main')) return {top: 0, bottom: 1030.67, height: 1030.67} as DOMRect;
      const top = 634.3 + (parseFloat(this.style.marginTop) || 14) - 14;
      return {top, bottom: top + 66, height: 66} as DOMRect;
    });
    const main = document.createElement('main'); document.body.appendChild(main);
    Object.defineProperty(main, 'clientHeight', {value: 1031, configurable: true});
    Object.defineProperty(main, 'offsetHeight', {value: 1031, configurable: true});
    Object.defineProperty(main, 'scrollHeight', {value: 1031, configurable: true});
    const page = document.createElement('div'); main.appendChild(page);
    const bar = document.createElement('footer'); bar.className = 'studio-action-bar at-foot'; page.appendChild(bar);
    placeFootBar(bar, main, true);
    const top = parseFloat(bar.style.marginTop);
    expect(top * 64).toBe(Math.floor(top * 64));
    // The bar's end: 700.3 + (top - 14) is at or above 1030.67, and within one step of it.
    const end = 700.3 + top - 14;
    expect(end).toBeLessThanOrEqual(1030.67);
    expect(1030.67 - end).toBeLessThan(1 / 64);
    expect(Number(bar.dataset.footTop)).toBeCloseTo(top - 14, 5);
    style.mockRestore(); rects.mockRestore(); box.mockRestore(); main.remove();
  });
});

describe('The bar at the foot with a pop-up hanging out of the flow', () => {
  it('decides the fit by the flow: a scroll height that counts a pop-up below the window does not move the bar', () => {
    const style = vi.spyOn(window, 'getComputedStyle').mockImplementation(element => (element instanceof HTMLElement && element.matches('.studio-action-bar')
      ? {position: element.style.position || 'sticky', marginTop: element.style.marginTop || '14px', marginBottom: element.style.marginBottom || '0px'}
      : {paddingBottom: element instanceof HTMLElement && element.matches('main') ? '48px' : '0px', borderBottomWidth: '0px', marginBottom: '0px', display: 'block', overflowY: 'visible'}) as unknown as CSSStyleDeclaration);
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(function (this: HTMLElement) { return [{}] as unknown as DOMRectList; });
    const box = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('main')) return {top: 0, bottom: 914, height: 914} as DOMRect;
      const top = 600 + (parseFloat(this.style.marginTop) || 14) - 14;
      return {top, bottom: top + 66, height: 66} as DOMRect;
    });
    const main = document.createElement('main'); document.body.appendChild(main);
    Object.defineProperty(main, 'clientHeight', {value: 914, configurable: true});
    Object.defineProperty(main, 'offsetHeight', {value: 914, configurable: true});
    const scroll = {value: 914};
    Object.defineProperty(main, 'scrollHeight', {get: () => scroll.value, configurable: true});
    const page = document.createElement('div'); main.appendChild(page);
    const bar = document.createElement('footer'); bar.className = 'studio-action-bar at-foot'; page.appendChild(bar);
    placeFootBar(bar, main, true);
    // The flow ends at 666 with the bar's own margin: 248 px of room, the bar's end on 914.
    expect(bar.style.marginTop).toBe('262px');
    expect(bar.dataset.footTop).toBe('248');
    // A list opens under a button and hangs 232 px below the window: the scroll height counts it, the flow does not.
    scroll.value = 1146;
    expect(placeFootBar(bar, main, true)).toBe(false);
    expect(bar.style.marginTop).toBe('262px');
    expect(bar.dataset.footTop).toBe('248');
    expect(bar.style.marginBottom).toBe('-48px');
    style.mockRestore(); rects.mockRestore(); box.mockRestore(); main.remove();
  });
});
