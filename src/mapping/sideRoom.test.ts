import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { comfortableLanes, fitSide, followLanes, keepSideFitted, LANE_COMFORT, levelLanes, requestFit, shareRoom, shareWhole, squareRoom, revealCard } from './sideRoom';

describe('the right column of Mesh mapping shares its room by need', () => {
  it('leaves both boxes alone while they fit', () => {
    expect(shareRoom({room: 800, lanes: 300, drawer: 400, lanesFloor: 150, drawerFloor: 120})).toEqual({lanes: null, drawer: null});
  });

  it('keeps the opened part whole up to half the room and gives the lanes the rest, in whole pixels', () => {
    expect(shareRoom({room: 700.6, lanes: 600, drawer: 300, lanesFloor: 150, drawerFloor: 120})).toEqual({lanes: 400, drawer: null});
    expect(shareRoom({room: 700, lanes: 600, drawer: 600, lanesFloor: 150, drawerFloor: 120})).toEqual({lanes: 350, drawer: 350});
    // Lanes that lack only a few px of their half keep their height, the opened part gives them.
    expect(shareRoom({room: 700, lanes: 370, drawer: 600, lanesFloor: 150, drawerFloor: 120})).toEqual({lanes: null, drawer: 330});
    // Short lanes keep their height; the opened part takes the rest.
    expect(shareRoom({room: 700, lanes: 200, drawer: 900, lanesFloor: 150, drawerFloor: 120})).toEqual({lanes: null, drawer: 500});
  });

  it('never cuts the lanes under two lanes, unless the opened part\'s first rows would leave the screen', () => {
    expect(shareRoom({room: 700, lanes: 900, drawer: 600, lanesFloor: 420, drawerFloor: 150})).toEqual({lanes: 420, drawer: 280});
    expect(shareRoom({room: 400, lanes: 900, drawer: 600, lanesFloor: 420, drawerFloor: 150})).toEqual({lanes: 250, drawer: 150});
    // Not even the floors fit: both give half of what is over, down to about one row of cards each.
    expect(shareRoom({room: 250, lanes: 900, drawer: 600, lanesFloor: 420, drawerFloor: 150})).toEqual({lanes: 130, drawer: 120});
    expect(shareRoom({room: 100, lanes: 900, drawer: 600, lanesFloor: 420, drawerFloor: 150})).toEqual({lanes: 96, drawer: 96});
    // An opened part with many meshes gives before two whole lanes are cut.
    expect(shareRoom({room: 316, lanes: 306, drawer: 503, lanesFloor: 116, drawerFloor: 209})).toEqual({lanes: 116, drawer: 200});
  });
});

describe('the meshes no part shows fold to two lines for the opened part', () => {
  // Five meshes of a line each under two lanes of 40 px, an opened part of 300 px with its Action down to 100 px, in a page with too little room.
  const lane = (all: boolean, top: number) => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-board"><div class="mapping-lanes"><div class="mapping-lane"></div><div class="mapping-lane"></div></div>
      <div class="mapping-lane missing"${all ? ' data-all="true"' : ''}><div class="mapping-lane-cards"><div class="mapping-missing-chips">${'<button class="mapping-chip"></button>'.repeat(5)}</div><button class="mapping-more"></button></div></div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    // (Opened and scrolling: the box's lines and the buttons' line under it.)
    const cards = () => { const cap = find('.mapping-missing-chips').style.maxHeight; return cap ? parseFloat(cap) + 20 : document.querySelectorAll('.mapping-chip:not([data-over])').length * 20; };
    const size = (element: HTMLElement, value: () => number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: value});
    const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
    size(find('.mapping-lanes'), () => 80); size(find('.mapping-drawer'), () => 300); size(find('.mapping-lane-cards'), cards); size(find('.mapping-side'), () => 380 + cards());
    Object.defineProperty(find('.mapping-missing-chips'), 'scrollHeight', {configurable: true, get: () => 100});
    document.querySelectorAll<HTMLElement>('.mapping-chip').forEach(chip => size(chip, () => 20));
    document.querySelectorAll('.mapping-lanes > .mapping-lane').forEach((item, at) => box(item, at * 40, at * 40 + 40));
    box(find('.mapping-side'), top, top); box(find('.mapping-drawer'), 0, 300); box(find('.mapping-drawer-head'), 0, 30); box(find('.mapping-drawer-row'), 38, 92);
    fitSide(find('.mapping-side'));
    return {shown: document.querySelectorAll('.mapping-chip:not([data-over])').length, more: find('.mapping-more').textContent, folded: find('.missing').classList.contains('folded'), part: find('.mapping-drawer').style.maxHeight, box: find('.mapping-missing-chips').style.maxHeight};
  };
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

  it('only where its Action row would not fit, and scroll above the buttons once the user opened them all', () => {
    // The lower the column starts, the less room it has.
    expect(lane(false, 765)).toEqual({shown: 2, more: '+3', folded: true, part: '100px', box: ''});
    expect(lane(true, 765)).toMatchObject({shown: 5, folded: false, part: '100px', box: '60px'});
    expect(lane(false, 600)).toMatchObject({shown: 5, folded: false, part: '205px', box: ''});
  });
});

describe('a page with too little room over the bar', () => {
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

  it('ends its columns lower by what is missing, so the opened part keeps its Action row', () => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    // One lane of 80 px, the suggestion's text of 120 px, an opened part of 300 px with its Action down to 100 px.
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-apply"><details class="disclosure" open><div class="disclosure-content"></div></details></section><section class="mapping-board"><div class="mapping-lanes"><div class="mapping-lane"></div></div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    const size = (element: HTMLElement, height: number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: () => height});
    const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
    size(find('.disclosure-content'), 120); size(find('.mapping-lanes'), 80); size(find('.mapping-drawer'), 300); size(find('.mapping-side'), 500);
    box(find('.mapping-lane'), 0, 80); box(find('.mapping-drawer'), 0, 300); box(find('.mapping-drawer-head'), 0, 30); box(find('.mapping-drawer-row'), 38, 92);
    const fit = (top: number) => { box(find('.mapping-side'), top, top); fitSide(find('.mapping-side')); return [find('.mapping-lanes'), find('.disclosure-content'), find('.mapping-drawer')].map(item => item.style.maxHeight); };
    expect(fit(500)).toEqual(['', '', '285px']);
    // 85 px of room, then none: the same least heights, the page scrolls.
    expect(fit(900)).toEqual(['', '60px', '100px']);
    expect(fit(985)).toEqual(['', '60px', '100px']);
    // Fitted again as it stands, and with its room back.
    expect(fit(985)).toEqual(['', '60px', '100px']);
    expect(fit(500)).toEqual(['', '', '285px']);
  });

  it('is fitted again when something comes to stand over it', async () => {
    const frames = vi.fn(() => 1);
    vi.stubGlobal('requestAnimationFrame', frames); vi.stubGlobal('cancelAnimationFrame', vi.fn());
    document.body.innerHTML = '<main><div><div class="mapping-side"></div></div></main>';
    const undo = keepSideFitted(document.querySelector<HTMLElement>('.mapping-side')!);
    document.querySelector('main')!.prepend(document.createElement('div'));
    await Promise.resolve();
    expect(frames).toHaveBeenCalledTimes(1);
    undo();
  });
});

describe('the suggestion\'s opened text', () => {
  afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); document.body.innerHTML = ''; });

  it('ends under a whole line, and what that leaves goes to the opened part or stays under the text', () => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    // Seven lines of 18 px, 7 px apart, in a text shown at 176 px; one lane of 80 px, an opened part of 300 px with its Action down to 100 px.
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-apply"><details class="disclosure" open><div class="disclosure-content">${Array.from({length: 7}, (_, at) => `<p>${at}</p>`).join('')}</div></details></section><section class="mapping-board"><div class="mapping-lanes"><div class="mapping-lane"></div></div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    const text = find('.disclosure-content'), textH = () => parseFloat(text.style.maxHeight) || 176;
    const size = (element: HTMLElement, height: () => number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: height});
    const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
    Object.defineProperty(text, 'scrollHeight', {configurable: true, get: () => 189}); Object.defineProperty(text, 'clientHeight', {configurable: true, get: textH});
    size(text, textH); size(find('.mapping-lanes'), () => 80); size(find('.mapping-drawer'), () => 300); size(find('.mapping-side'), () => 380 + textH());
    box(find('.mapping-lane'), 0, 80); box(find('.mapping-drawer'), 0, 300); box(find('.mapping-drawer-head'), 0, 30); box(find('.mapping-drawer-row'), 38, 92);
    const range = document.createRange(); let at = 0;
    range.selectNodeContents = (node: Node) => { at = Number(node.textContent); };
    range.getClientRects = () => [{top: 4 + at * 25, bottom: 22 + at * 25, width: 50}] as unknown as DOMRectList;
    vi.spyOn(document, 'createRange').mockReturnValue(range);
    const fit = (top: number) => { box(find('.mapping-side'), top, top); fitSide(find('.mapping-side')); return [text.style.maxHeight, text.style.marginBottom, find('.mapping-drawer').style.maxHeight]; };
    // All seven lines at its most, three at its least (72 px); between them the lines there is room for.
    expect(fit(400)).toEqual(['172px', '', '']);
    expect(text.style.overflowY).toBe('hidden');
    expect(fit(733)).toEqual(['72px', '', '100px']);
    expect(text.style.overflowY).toBe('');
    expect(fit(700)).toEqual(['97px', '8px', '100px']);
  });
});

describe('a lane of many rows keeps its frame', () => {
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

  it('ends under a whole row of its cards, which pass in it on the lanes\' one scroll bar, and has its own height again with more room', () => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    // Four rows of 60 px, 8 px apart, in a frame that ends 6 px under the last; an opened part with its Action down to 100 px.
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-board"><div class="mapping-lanes"><div class="mapping-lane"><div class="mapping-lane-cards">${'<div class="mapping-lane-card"></div>'.repeat(4)}</div></div></div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    const size = (element: HTMLElement, height: number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: () => height});
    const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
    size(find('.mapping-lanes'), 270); size(find('.mapping-lane-cards'), 258); size(find('.mapping-drawer'), 300); size(find('.mapping-side'), 570);
    box(find('.mapping-lanes'), 0, 270); box(find('.mapping-lane'), 0, 270);
    document.querySelectorAll('.mapping-lane-card').forEach((card, at) => box(card, 4 + at * 68, 60 + at * 68));
    box(find('.mapping-drawer'), 0, 300); box(find('.mapping-drawer-head'), 0, 30); box(find('.mapping-drawer-row'), 38, 92);
    const fit = (top: number) => { box(find('.mapping-side'), top, top); fitSide(find('.mapping-side')); return [find('.mapping-lanes'), find('.mapping-lane-cards'), find('.mapping-drawer')].map(item => item.style.maxHeight); };
    // Two rows: the frame ends at 134 px, 6 px under the second, and its cards have 122 px and the open card's ring.
    expect(fit(725)).toEqual(['134px', '128px', '126px']);
    expect(find('.mapping-lane-cards')).not.toHaveClass('mapping-scrolls');
    expect(find('.mapping-lane')).toHaveClass('mapping-held');
    expect(find('.mapping-lanes').style.getPropertyValue('--held-lanes')).toBe('270px');
    // The bar takes the cards along over the 136 px of the two other rows, then the lanes alone; a card scrolled to takes the bar.
    const [lanes, cards] = [find('.mapping-lanes'), find('.mapping-lane-cards')];
    lanes.scrollTop = 50; followLanes(lanes); expect(cards.scrollTop).toBe(50);
    lanes.scrollTop = 180; followLanes(lanes); expect(cards.scrollTop).toBe(136);
    cards.scrollTop = 68; followLanes(lanes); expect(lanes.scrollTop).toBe(68);
    lanes.scrollTop = 0; followLanes(lanes); expect(cards.scrollTop).toBe(0);
    expect(fit(600)).toEqual(['', '', '115px']);
    expect(find('.mapping-lane')).not.toHaveClass('mapping-held');
  });
});

describe('a lane that stands still among slim ones', () => {
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });
  const size = (element: HTMLElement, height: number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: () => height});
  const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
  /** Slim lanes of 38 px over and under one with `rows` rows of 80 px, 6 px between the lanes, and an opened part whose Action ends at 92 px. */
  const page = (over: number, rows: number, under: number, part = 300) => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    const slim = '<div class="mapping-lane slim"></div>';
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-board"><div class="mapping-lanes">${slim.repeat(over)}<div class="mapping-lane" id="lane"><div class="mapping-lane-cards">${'<div class="mapping-lane-card"><button></button></div>'.repeat(rows)}</div></div>${slim.repeat(under)}</div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!, lanes = find('.mapping-lanes');
    let y = 0;
    for (const lane of document.querySelectorAll<HTMLElement>('.mapping-lane')) {
      const height = lane.id ? rows * 80 + 20 : 38; box(lane, y, y + height);
      lane.querySelectorAll('.mapping-lane-card').forEach((card, at) => box(card, y + 10 + at * 80, y + 90 + at * 80));
      y += height + 6;
    }
    box(lanes, 0, y - 6); size(lanes, y - 6); size(find('.mapping-lane-cards'), rows * 80);
    size(find('.mapping-drawer'), part); box(find('.mapping-drawer'), 0, part); box(find('.mapping-drawer-head'), 0, 30);
    const [action, next] = document.querySelectorAll('.mapping-drawer-row'); box(action, 38, 92); box(next, 102, part);
    size(find('.mapping-side'), y - 6 + part);
    return {find, lanes, fit: (room: number) => { box(find('.mapping-side'), 985 - room, 985 - room); fitSide(find('.mapping-side')); }};
  };

  it('leaves the lanes under it their height and goes with the end of its row, not of the list', () => {
    const {find, lanes, fit} = page(0, 5, 3);
    fit(300);
    expect(find('#lane')).toHaveClass('mapping-held');
    expect(lanes.style.getPropertyValue('--held-lanes')).toBe('420px 38px 38px 38px');
    expect(find('#lane').style.getPropertyValue('--held-below')).toBe('132px');
    // Scrolled past the lane that stood still, the lanes stay there when they are fitted again.
    lanes.scrollTop = 500; followLanes(lanes);
    expect(find('.mapping-lane-cards').scrollTop).toBeGreaterThan(0);
    // (The lanes' boxes stand still here, so the box they scroll in moves by what it is scrolled.)
    lanes.getBoundingClientRect = () => ({top: lanes.scrollTop, bottom: lanes.scrollTop + 552, height: 552}) as DOMRect;
    fit(300);
    expect(find('#lane')).toHaveClass('mapping-held');
    expect(lanes.scrollTop).toBe(500);
  });

  it('takes the slim lanes over it along', () => {
    const {find, lanes, fit} = page(2, 5, 1);
    fit(400);
    const [one, two] = document.querySelectorAll<HTMLElement>('.mapping-lane.slim'), over = 508 - parseFloat(lanes.style.maxHeight);
    expect(lanes.style.getPropertyValue('--held-lanes')).toBe('508px 38px');
    expect([one, two, find('#lane')].map(lane => lane.style.getPropertyValue('--held-at'))).toEqual(['0px', '44px', '88px']);
    // Each may move down by the px its cards pass, and no further: 552 px in all.
    expect(over).toBeGreaterThan(0);
    expect([one, two, find('#lane')].map(lane => lane.style.getPropertyValue('--held-below'))).toEqual([`${552 - 38 - over}px`, `${552 - 82 - over}px`, '44px']);
  });

  it('shows the whole card of the control that got the focus', () => {
    const {find, lanes, fit} = page(0, 5, 3);
    fit(300);
    const cards = find('.mapping-lane-cards'), shown = parseFloat(cards.style.maxHeight), last = cards.lastElementChild!;
    cards.getBoundingClientRect = () => ({top: 7, bottom: 7 + shown}) as DOMRect;
    box(lanes, 0, parseFloat(lanes.style.maxHeight));
    last.getBoundingClientRect = () => ({top: 330 - cards.scrollTop, bottom: 410 - cards.scrollTop}) as DOMRect;
    const over = 420 - parseFloat(lanes.style.maxHeight);
    // The browser stopped 9 px early, where the button itself shows.
    cards.scrollTop = over - 9; followLanes(lanes);
    expect(lanes.scrollTop).toBe(over - 9);
    revealCard(lanes, last.querySelector('button')!);
    expect(lanes.scrollTop).toBe(over); expect(cards.scrollTop).toBe(over);
  });

  it('measures at the width the page ends up with: no scroll bar where the foot bar gives the missing px', () => {
    const {find} = page(0, 1, 0), main = find('main'), side = find('.mapping-side');
    main.style.overflowY = 'auto';
    Object.defineProperty(main, 'clientHeight', {configurable: true, get: () => 1000});
    // Beside a scroll bar a sentence of the column takes one line of 20 px more.
    Object.defineProperty(side, 'offsetHeight', {configurable: true, get: () => 400 + (main.style.overflowY === 'scroll' ? 20 : 0)});
    const part = (over: number, apart: number) => {
      Object.defineProperty(main, 'scrollHeight', {configurable: true, get: () => 1000 + over});
      side.append(`${over} ${apart} `); box(side, 835, 835 + apart); fitSide(side);
      expect(main.style.overflowY).toBe('auto');
      return parseFloat(find('.mapping-drawer').style.maxHeight);
    };
    const scrolling = part(30, 20);
    expect(part(0, 20)).toBe(scrolling + 20);
    // Columns that end together there stay as they are.
    expect(part(0, 0)).toBe(scrolling);
  });

  it('keeps the edge of the opened part’s next row out of sight', () => {
    const {find, fit} = page(0, 1, 0);
    const drawer = find('.mapping-drawer'), [action, meshes] = document.querySelectorAll('.mapping-drawer-row');
    // Three lines of meshes, 37 px apart, then a frame round a head and two lines.
    action.innerHTML = '<label></label>'; box(action.firstElementChild!, 38, 92);
    meshes.innerHTML = '<label></label>'.repeat(6); [...meshes.children].forEach((chip, at) => box(chip, 102 + Math.floor(at / 2) * 37, 132 + Math.floor(at / 2) * 37));
    box(meshes, 102, 206);
    drawer.insertAdjacentHTML('beforeend', '<div class="mapping-drawer-own"><strong></strong><p></p><p></p></div>');
    const frame = drawer.lastElementChild!; box(frame, 216, 300);
    [...frame.children].forEach((row, at) => box(row, 224 + at * 24, 244 + at * 24));
    for (const name of ['clientHeight', 'scrollHeight']) Object.defineProperty(drawer, name, {configurable: true, get: () => parseFloat(drawer.style.maxHeight) || 300});
    const at = (room: number) => {
      fit(100 + room);
      return [drawer.style.maxHeight, drawer.style.getPropertyValue('--part-rest'), meshes.classList.contains('mapping-row-cut')];
    };
    // Under the Action, inside the first line, inside the second, and in the gap after it.
    expect(at(114)).toEqual(['114px', '12px', false]);
    expect(at(150)).toEqual(['150px', '11px', true]);
    expect(at(172)).toEqual(['172px', '', true]);
    // The frame shows with its head or not at all; further down it ends under one of its lines.
    expect(at(230)).toEqual(['230px', '14px', false]);
    expect(at(260)).toEqual(['260px', '12px', false]);
    expect(at(300)).toEqual(['', '', false]);
    // A switched-off part has a line of text there.
    meshes.innerHTML = '<span class="mapping-drawer-none"></span>'; box(meshes.firstElementChild!, 102, 120); box(meshes, 102, 120);
    expect(at(112)).toEqual(['112px', '10px', false]);
  });
});

describe('every lane higher than the lanes\' box keeps its frame', () => {
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

  it('stands still in it at the top of the box while its cards pass, and the box has room for a row of each lane', () => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    // A lane of one row (60 px), one of three rows of 80 px and one of a single row of 100 px; an opened part with its Action down to 100 px.
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-board"><div class="mapping-lanes">${[1, 3, 1].map(cards => `<div class="mapping-lane"><div class="mapping-lane-cards">${'<div class="mapping-lane-card"></div>'.repeat(cards)}</div></div>`).join('')}</div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    const size = (element: HTMLElement, height: number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: () => height});
    const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
    const [one, three, high] = document.querySelectorAll<HTMLElement>('.mapping-lane'), lanes = find('.mapping-lanes');
    box(lanes, 0, 432); box(one, 0, 60); box(three, 66, 326); box(high, 332, 432);
    box(one.querySelector('.mapping-lane-card')!, 6, 54); box(high.querySelector('.mapping-lane-card')!, 338, 426);
    three.querySelectorAll('.mapping-lane-card').forEach((card, at) => box(card, 76 + at * 80, 156 + at * 80));
    three.querySelectorAll<HTMLElement>('.mapping-lane-cards').forEach(cards => size(cards, 240));
    size(lanes, 432); size(find('.mapping-drawer'), 300); size(find('.mapping-side'), 732);
    box(find('.mapping-drawer'), 0, 300); box(find('.mapping-drawer-head'), 0, 30); box(find('.mapping-drawer-row'), 38, 92);
    box(find('.mapping-side'), 900, 900); fitSide(find('.mapping-side'));
    // The box ends under the second lane: the first alone (60 px) has no room for the third's row.
    expect(lanes.style.maxHeight).toBe('326px');
    expect(three).not.toHaveClass('mapping-held');

    // The third no higher than the first: one lane is enough, and the second passes its two other rows in 100 px.
    box(one, 0, 100); box(three, 106, 366); box(high, 372, 432); box(high.querySelector('.mapping-lane-card')!, 378, 426); box(one.querySelector('.mapping-lane-card')!, 6, 94);
    three.querySelectorAll('.mapping-lane-card').forEach((card, at) => box(card, 116 + at * 80, 196 + at * 80));
    fitSide(find('.mapping-side'));
    expect(lanes.style.maxHeight).toBe('100px');
    expect(three).toHaveClass('mapping-held');
    // Every lane keeps a row as high as it is in full, the ones under a lane that stands still too.
    expect(lanes.style.getPropertyValue('--held-lanes')).toBe('100px 260px 60px');
    // It moves on with the end of its own row (366 px of 432), not with the end of the list.
    expect(three.style.getPropertyValue('--held-below')).toBe('66px');
    const cards = three.querySelector<HTMLElement>('.mapping-lane-cards')!;
    expect(cards.style.maxHeight).toBe('86px');
    for (const [bar, passed] of [[50, 0], [106, 0], [146, 40], [400, 160]]) { lanes.scrollTop = bar; followLanes(lanes); expect(cards.scrollTop).toBe(passed); }
    cards.scrollTop = 80; followLanes(lanes); expect(lanes.scrollTop).toBe(186);
  });
});

describe('the lanes end under a whole lane', () => {
  // Four lanes ending at 38, 116, 194 and 272 px; an opened part of 500 px, its first rows at 210, its Action at 112, its head at 44.
  const base = {ends: [38, 116, 194, 272], least: 116, drawer: 500, lanesFloor: 116, drawerFloor: 210, drawerLow: 112, drawerHead: 44};

  it('changes nothing while both boxes fit', () => {
    expect(shareWhole({...base, room: 800, text: 90})).toEqual({lanes: null, drawer: null, text: 0, left: 28});
  });

  it('shows the lane it would cut whole: from the opened text first, then from the opened part', () => {
    expect(shareWhole({...base, room: 460, text: 90})).toEqual({lanes: null, drawer: 230, text: 42, left: 0});
    expect(shareWhole({...base, room: 500, text: 0})).toEqual({lanes: null, drawer: 228, text: 0, left: 0});
    // Neither can give it: one lane fewer, and the opened part has the room.
    expect(shareWhole({...base, room: 400, text: 0})).toEqual({lanes: 116, drawer: 284, text: 0, left: 0});
  });

  it('gives the opened text up to its least height before the opened part goes under its first rows', () => {
    expect(shareWhole({...base, room: 280, text: 90})).toEqual({lanes: 116, drawer: 210, text: 46, left: 0});
    expect(shareWhole({...base, room: 180, text: 90})).toEqual({lanes: 116, drawer: 154, text: 90, left: 0});
    // The edge of the next row alone is not shown.
    expect(shareWhole({...base, room: 150, text: 90})).toEqual({lanes: 116, drawer: 112, text: 78, left: 0});
  });

  it('shows the opened part\'s head alone where its Action row does not fit, and gives the text the rest back', () => {
    expect(shareWhole({...base, room: 130, text: 90})).toEqual({lanes: 116, drawer: 44, text: 30, left: 0});
  });

  it('ends a lane that is too high beside the Action row under a whole row of its cards', () => {
    const high = {...base, ends: [276, 314], rows: [66, 134, 202], least: 66, lanesFloor: 314};
    expect(shareWhole({...high, room: 330, text: 0})).toEqual({lanes: 202, drawer: 128, text: 0, left: 0});
    expect(shareWhole({...high, room: 190, text: 0})).toEqual({lanes: 66, drawer: 124, text: 0, left: 0});
  });

  it('leaves the px a short opened part cannot take', () => {
    expect(shareWhole({...base, drawer: 210, room: 460, text: 0})).toEqual({lanes: 194, drawer: null, text: 0, left: 56});
  });
});

describe('the view takes the widest square its column has room for', () => {
  // Rows beside the view: 200 px in a column of 600 px or more, 260 px from 500, 320 px under that.
  const rest = (width: number) => width >= 600 ? 200 : width >= 500 ? 260 : 320;

  it('goes down only as far as it must, and leaves the view the height that is left', () => {
    expect(squareRoom({room: 1100, widest: 800, rest})).toEqual({width: 800, view: 900});
    expect(squareRoom({room: 900, widest: 800, rest})).toEqual({width: 700, view: 700});
    expect(squareRoom({room: 780, widest: 800, rest})).toEqual({width: 520, view: 520});
  });

  it('never goes under its narrowest column: there the view gives up height', () => {
    expect(squareRoom({room: 700, widest: 800, rest})).toEqual({width: 440, view: 380});
    expect(squareRoom({room: 700, widest: 400, rest})).toEqual({width: 400, view: 380});
  });
});

describe('room left over raises the lanes', () => {
  it('raises the lowest first, up to one height, and leaves a higher one alone', () => {
    expect(levelLanes([38, 72, 38, 72], 40)).toBe(58);
    expect(levelLanes([38, 72, 38, 72], 108)).toBe(82);
    expect(levelLanes([38, 208, 38], 60)).toBe(68);
    expect(levelLanes([100], 50)).toBe(150);
    expect(levelLanes([], 50)).toBe(0);
  });

  it('raises lanes with cards no further than a comfortable row, however much is left', () => {
    expect(comfortableLanes([77, 77], 20)).toBe(87);
    expect(comfortableLanes([77, 77], 400)).toBe(LANE_COMFORT);
    expect(comfortableLanes([77, 223], 400)).toBe(LANE_COMFORT);
  });

  it('keeps an empty lane out of the lanes that grow', () => {
    const css = readFileSync('src/mapping/mappingLanes.css', 'utf8');
    expect(css).toMatch(/\.mapping-lane\.slim \{ min-height: var\(--slim-lane-height, 0px\); \}/);
    expect(readFileSync('src/mapping/sideRoom.ts', 'utf8')).toContain("all.filter(lane => !lane.classList.contains('slim'))");
  });
});

describe('room under a part with little in it', () => {
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

  it('goes in the part\'s frame up to a line, and above the detail levels beyond that', () => {
    vi.stubGlobal('innerWidth', 2560); vi.stubGlobal('innerHeight', 1400);
    document.body.innerHTML = `<main><div class="mapping-grid"><div class="mapping-view-slot"><div class="mapping-canvas"></div></div>
      <div class="mapping-side"><section class="mapping-board"><div class="mapping-lanes"></div></section><section class="mapping-drawer"></section><section class="mapping-levels"></section></div></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    const box = (element: HTMLElement, height: number) => {
      Object.defineProperty(element, 'offsetHeight', {configurable: true, get: () => height});
      element.getBoundingClientRect = () => ({top: 0, bottom: height, left: 0, right: 0, width: 0, height}) as DOMRect;
    };
    box(find('.mapping-lanes'), 200); box(find('.mapping-drawer'), 145); box(find('.mapping-side'), 500);
    const fit = (left: number) => { box(find('.mapping-canvas'), left); fitSide(find('.mapping-side')); return [find('.mapping-drawer').style.minHeight, find('.mapping-levels').style.marginTop]; };
    expect(fit(522)).toEqual(['167px', '']);
    expect(fit(950)).toEqual(['', '450px']);
    expect(fit(500)).toEqual(['', '']);
  });
});

describe('an opened part a few px short of its own height', () => {
  afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

  it('puts its rows closer where that shows it whole, and only there', () => {
    vi.stubGlobal('innerWidth', 1920); vi.stubGlobal('innerHeight', 1000);
    document.body.innerHTML = `<main><div class="mapping-side"><section class="mapping-board"><div class="mapping-lanes"><div class="mapping-lane"></div></div></section>
      <section class="mapping-drawer"><div class="mapping-drawer-head"></div><div class="mapping-drawer-row"></div></section></div></main>`;
    const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
    const side = find('.mapping-side'), part = () => side.classList.contains('snug-part') ? 284 : 300;
    const size = (element: HTMLElement, height: () => number) => Object.defineProperty(element, 'offsetHeight', {configurable: true, get: height});
    const box = (element: Element, top: number, bottom: number) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 0, width: 0, height: bottom - top}) as DOMRect; };
    size(find('.mapping-lanes'), () => 80); size(find('.mapping-drawer'), part); size(side, () => 80 + part());
    box(find('.mapping-lane'), 0, 80); box(find('.mapping-drawer'), 0, 300); box(find('.mapping-drawer-head'), 0, 30); box(find('.mapping-drawer-row'), 38, 92);
    // (380 px are all of it.)
    const fit = (room: number) => { box(side, 985 - room, 985 - room); fitSide(side); return [side.classList.contains('snug-part'), find('.mapping-drawer').style.maxHeight]; };
    expect(fit(380)).toEqual([false, '']);
    expect(fit(371)).toEqual([true, '']);
    expect(fit(350)).toEqual([false, '270px']);
    expect(fit(380)).toEqual([false, '']);
  });
});

describe('fitting happens once per frame', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('merges the calls made before the frame into one', () => {
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => { frames.push(callback); return frames.length; });
    const side = document.createElement('div');
    requestFit(side); requestFit(side); requestFit(side);
    expect(frames).toHaveLength(1);
    frames[0](0);
    requestFit(side);
    expect(frames).toHaveLength(2);
  });

  it('writes nothing in a window it does not fit (and nothing that is already so)', () => {
    const grid = document.createElement('div'); grid.className = 'mapping-grid';
    const side = document.createElement('div'); side.className = 'mapping-side';
    const lanes = document.createElement('div'); lanes.className = 'mapping-lanes';
    side.append(lanes); grid.append(side);
    const writes = vi.fn();
    new MutationObserver(writes).observe(grid, {attributes: true, subtree: true});
    fitSide(side);
    return Promise.resolve().then(() => expect(writes).not.toHaveBeenCalled());
  });
});
