import { describe, expect, it } from 'vitest';
import type { MadeReport } from './makeTypes';
import { TAKEN_ARM_BONES, type TakenReport } from './takenTypes';
import { readFileSync } from 'node:fs';
import { setLanguage } from '../i18n';
import { MOTION_REASON_TEXTS } from './reasonTexts';
import { chosenWords, heldPoseWords, takenLayout, takenLines } from './takenWords';

const MADE = {
  action: 'Run', mode: 'as_it_looks', switches: null, clip_frames: 30, clip_seconds: 1, action_seconds: 1, plays_from: 0, plays_to: 1, stretch: 1,
  follow: [], carried: [], between: [], kept_count: 70, kept_kinds: { fingers: 30, cloth: 20, other: 20 }, kept_examples: {}, not_in_clip: [],
  still_made_moving: [], still_new_fixed_value: [], still_held: [], still_kept_game_value: [], ranges_refitted: [], ranges_clamped: [], words_per_frame: [70, 70],
  loop_gap_degrees: 0, loop_gap_inches: 0, loop_blend_seconds: null, drift_removed_inches: null, feet_lowest_inches: null, feet_highest_inches: null,
} as unknown as MadeReport;
const report = (own: string[], made: Partial<MadeReport> = {}): TakenReport =>
  ({ made: { ...MADE, ...made }, source_name: 'Other', driven: ['pelvis', 'head'], own, not_matched: [], speed_percent: 0, size: 1 });
const text = (lines: ReturnType<typeof takenLines>, id: string) => lines.find(l => l.id === id)?.text;

describe('What you get: the arm bones are counted once', () => {
  it('counts the kept bones as before when the whole body follows the other hero', () => {
    const lines = takenLines(report([]), 'Haze', true);
    expect(text(lines, 'arms')).toBeUndefined();
    expect(text(lines, 'kept')).toBe('70 bones keep Haze’s own motion (fingers, cloth, other)');
  });

  it('leaves the arms line’s bones out of the general line when the arms keep the hero’s own motion', () => {
    // The engine's kept count holds the eight arm bones too (as "other").
    const lines = takenLines(report([...TAKEN_ARM_BONES], { kept_count: 78, kept_kinds: { fingers: 30, cloth: 20, other: 28 } }), 'Haze', true);
    expect(text(lines, 'arms')).toMatch(/^Arms and hands keep Haze’s own motion: 8 bones/);
    expect(text(lines, 'kept')).toBe('70 bones keep Haze’s own motion (fingers, cloth, other)');
  });

  it('drops "other" from the kinds when only the arm bones were of that kind', () => {
    const lines = takenLines(report([...TAKEN_ARM_BONES], { kept_count: 38, kept_kinds: { fingers: 30, other: 8 } }), 'Haze', true);
    expect(text(lines, 'kept')).toBe('30 bones keep Haze’s own motion (fingers)');
  });

  it('says the general line includes the arms when the numbers do not let them be taken out', () => {
    const lines = takenLines(report([...TAKEN_ARM_BONES], { kept_count: 34, kept_kinds: { fingers: 30, other: 4 } }), 'Haze', true);
    expect(text(lines, 'kept')).toBe('34 bones keep Haze’s own motion (fingers, other), the arms and hands included');
  });
});

describe('What you get: a held menu pose', () => {
  const held = (feet: number) => ({ held_pose: { moved_inches: [9.1, -12.4, 10.3] as [number, number, number], head_bone: 'head', feet_inches: feet } });

  it('says the pose stands at the hero’s own height, with no floor line', () => {
    const lines = takenLines(report([], held(1.2)), 'Haze', true);
    expect(text(lines, 'held')).toBe('Placed at Haze’s own height for this menu pose');
    expect(text(lines, 'held-feet')).toBeUndefined();
    expect(text(lines, 'lift')).toBeUndefined();
  });

  it('notes feet that end well above or below the hero’s own', () => {
    expect(text(takenLines(report([], held(37.31)), 'Haze', true, undefined, undefined, true), 'held-feet')).toBe('The feet end 37 in above where Haze’s own pose has them: the pose may look seated or floating, because Other’s own menu scene has something to sit or stand on');
    // An animation of the other hero that plays on no menu screen has no menu scene to blame; nor has the hero's own.
    const plain = 'The feet end 37 in above where Haze’s own pose has them: the pose may look seated or floating';
    expect(text(takenLines(report([], held(37.31)), 'Haze', true), 'held-feet')).toBe(plain);
    expect(text(takenLines(report([], held(37.31)), 'Haze', true, 'Dash', undefined, true), 'held-feet')).toBe(plain);
    expect(text(takenLines(report([], held(-14.2)), 'Haze', true), 'held-feet')).toBe('The feet end 14 in below where Haze’s own pose has them: the pose may look too low');
  });

  it('says how far a pose was turned to face the camera, or why it was not, and nothing for a pose that was not turned', () => {
    const turned = (extra: Record<string, unknown>) => takenLines(report([], { held_pose: { ...held(1.2).held_pose, ...extra } }), 'Haze', true);
    expect(text(turned({}), 'held-turn')).toBeUndefined();
    expect(text(turned({ turned_degrees: 0.2 }), 'held-turn')).toBeUndefined();
    expect(text(turned({ turned_degrees: 97.4 }), 'held-turn')).toBe('Turned 97° to the left to face the camera of the hero selection screen');
    expect(text(turned({ turned_degrees: -136.6 }), 'held-turn')).toBe('Turned 137° to the right to face the camera of the hero selection screen');
    // The hero leans on that screen: one sentence for both, whichever way and however little it was turned.
    const stood = (turned_degrees: number) => text(turned({ turned_degrees, stood_degrees: 32.5 }), 'held-turn');
    expect(stood(51.2)).toBe('Stood upright, because Haze is placed leaning on the hero selection screen, and turned 51° to the left to face its camera');
    expect(stood(-40)).toBe('Stood upright, because Haze is placed leaning on the hero selection screen, and turned 40° to the right to face its camera');
    expect(stood(0.2)).toBe('Stood upright: Haze is placed leaning on the hero selection screen');
    expect(text(turned({ turn_skipped: 'No two shoulder bones (arm_upper_L and arm_upper_R)' }), 'held-turn')).toBe('Not turned to face the camera of the hero selection screen: No two shoulder bones (arm_upper_L and arm_upper_R)');
  });

  it('says why a pose was put on the floor instead', () => {
    const lines = takenLines({ ...report([], { held_pose_skipped: 'No pelvis bone', floor_lift_inches: -2 }), floor_lift_inches: -2 }, 'Haze', true);
    expect(text(lines, 'held')).toBe('Put on the floor, not at Haze’s own height for this menu pose: No pelvis bone');
    expect(text(lines, 'lift')).toBe('Lowered by 2.0 in so the feet stand on the floor');
  });

  it('gives every reason of the engine in the interface language', async () => {
    const engine = readFileSync('src-tauri/crates/deadlock-preparation/src/clip_author.rs', 'utf8');
    const reasons = [...engine.matchAll(/^pub const HELD_\w+: &str = "(.*)";$/gm)].map(found => found[1]);
    expect(reasons).toHaveLength(6);
    expect(MOTION_REASON_TEXTS.heldPose).toEqual(reasons);
    await setLanguage('zh-CN');
    try {
      for (const reason of reasons) for (const made of [{ held_pose_skipped: reason }, { held_pose: { ...held(0).held_pose, turn_skipped: reason } }]) {
        const line = takenLines(report([], made), 'Haze', true).find(l => l.id === ('held_pose_skipped' in made ? 'held' : 'held-turn'))!.text;
        // Only the hero's name and names of bones keep their letters.
        expect(line.replace(/Haze|arm_upper_[LR]|_head|head/g, '')).not.toMatch(/[A-Za-z]/);
      }
    } finally { await setLanguage('en'); }
  });

  it('adds nothing for other clips', () => {
    expect(text(takenLines(report([]), 'Haze', true), 'held')).toBeUndefined();
  });
});

describe('What you get: the way it plays on a menu screen', () => {
  const kept = (made: Partial<MadeReport>, way?: Parameters<typeof takenLines>[4], own?: string) => text(takenLines({ ...report([], made), ...(own ? { source_name: 'Haze' } : {}) }, 'Abrams', true, own, way), 'timing-kept');
  it('names the held moment of a one-frame pose instead of the last pose', () => {
    expect(kept({ clip_frames: 1 }, { way: 'hold', at: 2.5 })).toBe('A held pose of one frame, as Abrams’s own: Other’s pose at 2.50 s is held');
    expect(kept({ clip_frames: 1 }, { way: 'hold', at: 3.95 }, 'Melee hit')).toBe('A held pose of one frame, as Abrams’s own: the pose of Abrams’s own Melee hit at 3.95 s is held');
    // As the game plays it: the last pose, as before.
    expect(kept({ clip_frames: 1 })).toBe('A held pose of one frame, as Abrams’s own: Other’s last pose is held');
  });
  it('says a clip played whole keeps the animation’s own length, and a held moment the hero’s', () => {
    expect(kept({ clip_seconds: 2.46 }, { way: 'once' })).toBe('It plays whole at its own speed (2.46 s); Abrams’s sounds and effects keep their place in it');
    expect(kept({ clip_seconds: 2.46 }, { way: 'loop' })).toBe('It plays whole at its own speed (2.46 s); Abrams’s sounds and effects keep their place in it');
    expect(kept({}, { way: 'hold', at: 0.5 })).toBe('Its timing, sounds and effects stay Abrams’s (1.00 s, events at the same times)');
    expect(kept({})).toBe('Its timing, sounds and effects stay Abrams’s (1.00 s, events at the same times)');
  });
});

describe('What you get: the hero’s own animation as the source', () => {
  const own = (made: Partial<MadeReport> = {}) => ({ ...report([], made), source_name: 'Haze' });

  it('names the hero’s own animation wherever another hero would be named', () => {
    const lines = takenLines(own({ action_seconds: 0.7, stretch: 0.7 }), 'Haze', true, 'Melee hit');
    expect(text(lines, 'body')).toBe('The body’s motion comes from Haze’s own Melee hit: 2 bones (pelvis, head)');
    expect(lines.find(l => l.id === 'body')?.side).toBe('from Haze’s own Melee hit');
    expect(text(lines, 'speed')).toBe('Played 1.4 times slower to fit: Haze’s own Melee hit (0.70 s) in Haze’s 1.00 s');
    expect(text(takenLines(own({ action_seconds: 0.5, stretch: 2 }), 'Haze', true, 'Melee hit'), 'speed')).toBe('Played 2.0 times faster to fit: Haze’s own Melee hit (0.50 s) in Haze’s 1.00 s');
    expect(text(takenLines(own({ action_seconds: 2, plays_from: 0.5, plays_to: 1.5 }), 'Haze', false, 'Melee hit'), 'speed')).toBe('Plays at its own speed: 0.50 s to 1.50 s of Haze’s own Melee hit (2.00 s)');
    expect(text(takenLines(own({ clip_frames: 1 }), 'Haze', true, 'Melee hit'), 'timing-kept')).toBe('A held pose of one frame, as Haze’s own: the last pose of Haze’s own Melee hit is held');
  });

  it('says in one sentence how the chosen way plays, from the report', () => {
    expect(chosenWords(own({ action_seconds: 0.7, stretch: 0.7 }), 'Haze', true)).toBe('All 0.70 s in Haze’s 1.00 s: 1.4 times slower.');
    expect(chosenWords(own({ action_seconds: 0.5, stretch: 2 }), 'Haze', true)).toBe('All 0.50 s in Haze’s 1.00 s: 2.0 times faster.');
    expect(chosenWords(own(), 'Haze', true)).toBe('All 1.00 s in Haze’s 1.00 s, at its own speed.');
    expect(chosenWords(own({ action_seconds: 2, plays_from: 0.5, plays_to: 1.5 }), 'Haze', false)).toBe('0.50 s to 1.50 s of its 2.00 s, at its own speed.');
    // Nothing before the report is read, and nothing for a held pose of one frame (it has no timing).
    expect(chosenWords(null, 'Haze', true)).toBeNull();
    expect(chosenWords(own({ clip_frames: 1 }), 'Haze', true)).toBeNull();
    expect([chosenWords(null, 'Haze', true, 'once'), chosenWords(null, 'Haze', true, 'loop'), chosenWords(null, 'Haze', true, 'hold')])
      .toEqual(['The whole animation, then the last pose stays.', 'The whole animation, again and again.', 'One moment of the animation is held still.']);
    expect(heldPoseWords('Haze', 'Haze', 'Melee hit')).toBe('Haze’s menu pose is a single frame: the game holds it, so it shows the last pose of Haze’s own Melee hit. There is no timing to choose.');
  });

  it('says of a way that is not chosen what choosing it would do, whichever way the report is of', () => {
    const planned = { clip: 0.5, start: 0 };
    // The report of a held moment, of a part, and of the whole animation (its clip is as long as the animation).
    for (const made of [{ clip_seconds: 0.5, plays_from: 1, plays_to: 1 }, { clip_seconds: 0.5, plays_from: 0.2, plays_to: 0.7 }, { clip_seconds: 2, plays_from: 0, plays_to: 2 }]) {
      const read = own({ action_seconds: 2, stretch: 1, ...made });
      expect(chosenWords(read, 'Haze', true, undefined, planned)).toBe('All 2.00 s in Haze’s 0.50 s: 4.0 times faster.');
      expect(chosenWords(read, 'Haze', false, undefined, planned)).toBe('0.00 s to 0.50 s of its 2.00 s, at its own speed.');
      expect(chosenWords(read, 'Haze', false, undefined, { clip: 0.5, start: 1.8 })).toBe('1.50 s to 2.00 s of its 2.00 s, at its own speed.');
    }
    expect(chosenWords(own({ action_seconds: 0.5 }), 'Haze', true, undefined, planned)).toBe('All 0.50 s in Haze’s 0.50 s, at its own speed.');
    // An animation shorter than the game's clip has no part of that length.
    expect(chosenWords(own({ action_seconds: 0.3 }), 'Haze', false, undefined, planned)).toBeNull();
  });

  it('lays "What you get" out as chips, notes and the bone counts behind one line', () => {
    const held = { held_pose: { moved_inches: [0, 0, 0] as [number, number, number], head_bone: 'head', feet_inches: 20 } };
    const taken = own({ action_seconds: 0.5, stretch: 2, ...held });
    const layout = takenLayout(takenLines(taken, 'Haze', true, 'Melee hit'), taken, 'Haze', 'Melee hit');
    expect(layout.chips.map(chip => chip.text)).toEqual(['Body from Haze’s own Melee hit', 'Travel stays Haze’s', 'Timing, sounds and effects stay Haze’s']);
    // Each chip keeps its whole sentence.
    expect(layout.chips[0].full).toBe('The body’s motion comes from Haze’s own Melee hit: 2 bones (pelvis, head)');
    expect(layout.notes.map(note => [note.id, note.warn])).toEqual([['speed', false], ['held', false], ['held-feet', true]]);
    expect(layout.bones.map(line => line.id)).toEqual(['body', 'kept']);
    expect(layout.bonesLead).toBe('2 take the motion, 70 keep Haze’s own');
    // Played whole on a menu screen, the timing is the animation's own: the chip says only what stays.
    const whole = takenLayout(takenLines(taken, 'Haze', true, 'Melee hit', { way: 'loop' }), taken, 'Haze', 'Melee hit', 'loop');
    expect(whole.chips.map(chip => chip.text)).toEqual(['Body from Haze’s own Melee hit', 'Travel stays Haze’s', 'Sounds and effects stay Haze’s']);
    // A held pose of one frame has no timing chip: its sentence is a ticked note.
    const pose = own({ clip_frames: 1 });
    const still = takenLayout(takenLines(pose, 'Haze', true, 'Melee hit'), pose, 'Haze', 'Melee hit');
    expect(still.chips.map(chip => chip.id)).toEqual(['body', 'travel']);
    expect(still.notes[0]).toMatchObject({ id: 'timing-kept', mark: 'kept', warn: false });
    // Another hero, the arms kept: the arm bones are named in the count, and the line of bones without a match stays a note.
    const arms = { ...report([...TAKEN_ARM_BONES], { kept_count: 78, kept_kinds: { fingers: 30, cloth: 20, other: 28 } }), not_matched: ['rope_0'] };
    const other = takenLayout(takenLines(arms, 'Haze', true), arms, 'Haze');
    expect(other.chips[0].text).toBe('Body from Other');
    expect(other.bones.map(line => line.id)).toEqual(['body', 'arms', 'kept']);
    expect(other.bonesLead).toBe('2 take the motion, 78 keep Haze’s own (the arms and hands included)');
    expect(other.notes.map(note => note.id)).toContain('unmatched');
  });

  it('does not blame another hero’s menu scene for feet that end high', () => {
    const held = { held_pose: { moved_inches: [0, 0, 0] as [number, number, number], head_bone: 'head', feet_inches: 20 } };
    expect(text(takenLines(own(held), 'Haze', true, 'Melee hit'), 'held-feet')).toBe('The feet end 20 in above where Haze’s own pose has them: the pose may look seated or floating');
  });

  it('keeps every sentence of another hero as it was', () => {
    expect(text(takenLines(report([], { action_seconds: 0.7, stretch: 0.7 }), 'Haze', true), 'body')).toBe('The body’s motion comes from Other: 2 bones (pelvis, head)');
    expect(text(takenLines(report([], { action_seconds: 0.7, stretch: 0.7 }), 'Haze', true), 'speed')).toBe('Played 1.4 times slower to fit: Other’s 0.70 s in Haze’s 1.00 s');
  });
});
