// @vitest-environment jsdom
import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { ALSO_USED_BY_MODELS, ALSO_USED_ELSEWHERE, BADGE_SENTENCES, ReachBadge } from './ReachBadge';

afterEach(cleanup);

const title = (container: HTMLElement) => container.querySelector('[data-reach]')?.getAttribute('title');

describe('ReachBadge', () => {
  it('speaks of heroes by default and of models where the other users are game models', () => {
    expect(title(render(<ReachBadge kind="also-used" />).container)).toBe(BADGE_SENTENCES['also-used']);
    cleanup();
    expect(title(render(<ReachBadge kind="also-used" models />).container)).toBe(ALSO_USED_BY_MODELS);
  });

  it('speaks of other places where the other users of an effect are not heroes', () => {
    expect(title(render(<ReachBadge kind="also-used" elsewhere users="Also used by: a trail (effect)" />).container))
      .toBe(`${ALSO_USED_ELSEWHERE} Also used by: a trail (effect)`);
    expect(ALSO_USED_ELSEWHERE).not.toMatch(/hero/);
  });

  it('adds the users after either sentence', () => {
    expect(title(render(<ReachBadge kind="also-used" models users="Also used by: a crate." />).container))
      .toBe(`${ALSO_USED_BY_MODELS} Also used by: a crate.`);
  });

  it('keeps the other badges on their own sentence', () => {
    expect(title(render(<ReachBadge kind="every-hero" models />).container)).toBe(BADGE_SENTENCES['every-hero']);
    cleanup();
    expect(title(render(<ReachBadge kind="every-hero" elsewhere />).container)).toBe(BADGE_SENTENCES['every-hero']);
  });
});
