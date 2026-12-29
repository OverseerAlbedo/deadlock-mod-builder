/** Words of Motion → A game animation, made only from the engine's answers (the report of
 * `taken_clip_report`, the lists of `taken_clip_heroes` / `taken_clip_sources`). No clip or
 * retarget logic: numbers are only put into sentences. The sentences come in the interface
 * language and are only drawn; hero, clip and bone names and the engine's kinds stay as they come. */
// i18n-area: motion
import type { AnimationEntry } from '../components/AssetCatalog';
import { mc, t, tp } from '../i18n';
import { shownHero } from '../i18n/gameNames';
import { nameList } from '../build/words';
import { showMotionReason } from './reasonTexts';
import { HELD_FEET_NOTE_INCHES, ifChosen, keptKindWord, liftLine, someBones, type MakesLine } from './madeRows';
import type { ClipSet, SourceClip, TakenReport, TakenWay } from './takenTypes';

const secs = (value: number) => t('{value} s', { value: value.toFixed(2) });
/** Faster or slower and by how much ("1.5"), or null at its own speed, from the report's stretch. */
function speed(stretch: number): { faster: boolean; factor: string } | null {
  if (!(stretch > 0) || Math.abs(stretch - 1) < 0.005) return null;
  return stretch > 1 ? { faster: true, factor: stretch.toFixed(1) } : { faster: false, factor: (1 / stretch).toFixed(1) };
}
/** "1.5 times faster" / "1.4 times slower" / null at its own speed, from the report's stretch. */
export function speedFactor(stretch: number): string | null {
  const change = speed(stretch);
  if (!change) return null;
  return change.faster ? t('{factor} times faster', { factor: change.factor }) : t('{factor} times slower', { factor: change.factor });
}

/** A clip of one frame (0 s): a held pose, which has no timing. */
export const isOneFrame = (frames: number) => frames <= 1;
/** "Haze’s own Melee hit": the source when it is the hero's own animation (`own`, its name). */
export const ownSource = (hero: string, own: string) => t('{hero}’s own {animation}', { hero, animation: own });

/** The plain line for a one-frame menu pose taken from another hero (`own`: the name of the hero's
 * own animation it is taken from instead). */
export const heldPoseWords = (other: string, hero: string, own?: string) => own !== undefined
  ? t('{hero}’s menu pose is a single frame: the game holds it, so it shows the last pose of {source}. There is no timing to choose.', { hero, source: ownSource(hero, own) })
  : t('{hero}’s menu pose is a single frame: the game holds it, so it shows the last pose of {other}’s animation. There is no timing to choose.', { other, hero });

/** The line under Arms and hands. */
export const armsWords = (other: string, hero: string) =>
  t('{other}’s arms and hands pose as if holding their own weapon; keep {hero}’s own for their grip.', { other, hero });

/** "What you get", only from the report. A taken clip always keeps this hero's length, events and
 * travel, so there is no pass or fail here. `own`: the source is the hero's own animation of that
 * name, named wherever another hero would be. `menu`: the animation is one of its hero's menu screens
 * (`SourceClip.menu_screen`; not said while the list of animations is not read). */
export function takenLines(report: TakenReport, hero: string, stretched: boolean, own?: string, way?: { way: TakenWay; at?: number }, menu = false): MakesLine[] {
  const made = report.made, source = own !== undefined ? ownSource(hero, own) : null, other = source ?? shownHero(report.source_name);
  const kept = t('kept by the app'), timing = t('timing'), unchanged = t('unchanged');
  // The way it plays on a menu screen: a held moment, or the whole animation at its own length.
  const at = way?.way === 'hold' ? secs(way.at ?? 0) : null;
  const whole = way?.way === 'once' || way?.way === 'loop';
  const out: MakesLine[] = [
    { id: 'body', mark: 'yours', text: report.driven.length
      ? tp(report.driven.length, { one: 'The body’s motion comes from {other}: {count} bone ({bones})', other: 'The body’s motion comes from {other}: {count} bones ({bones})' }, { other, bones: someBones(report.driven) })
      : tp(0, { one: 'The body’s motion comes from {other}: {count} bone', other: 'The body’s motion comes from {other}: {count} bones' }, { other }), side: t('from {other}', { other }) },
    { id: 'travel', mark: 'kept', text: t('How far and how fast the move goes stays {hero}’s', { hero }), side: kept },
    isOneFrame(made.clip_frames)
      ? { id: 'timing-kept', mark: 'kept', text: at !== null
        ? source ? t('A held pose of one frame, as {hero}’s own: the pose of {source} at {at} is held', { hero, source, at }) : t('A held pose of one frame, as {hero}’s own: {other}’s pose at {at} is held', { hero, other, at })
        : source ? t('A held pose of one frame, as {hero}’s own: the last pose of {source} is held', { hero, source }) : t('A held pose of one frame, as {hero}’s own: {other}’s last pose is held', { hero, other }), side: kept }
      : whole
        ? { id: 'timing-kept', mark: 'kept', text: t('It plays whole at its own speed ({clip}); {hero}’s sounds and effects keep their place in it', { hero, clip: secs(made.clip_seconds) }), side: kept }
        : { id: 'timing-kept', mark: 'kept', text: t('Its timing, sounds and effects stay {hero}’s ({clip}, events at the same times)', { hero, clip: secs(made.clip_seconds) }), side: kept },
  ];
  // A held pose of one frame has no speed.
  const change = isOneFrame(made.clip_frames) ? null : speed(made.stretch);
  const values = { other, hero, action: secs(made.action_seconds), clip: secs(made.clip_seconds) };
  if (source) {
    const own = { ...values, source };
    if (!stretched && !isOneFrame(made.clip_frames)) out.push({ id: 'speed', mark: 'note', text: t('Plays at its own speed: {from} to {to} of {source} ({action})', { ...own, from: secs(made.plays_from), to: secs(made.plays_to) }), side: timing });
    else if (change) out.push({ id: 'speed', mark: 'note', text: change.faster
      ? t('Played {factor} times faster to fit: {source} ({action}) in {hero}’s {clip}', { ...own, factor: change.factor })
      : t('Played {factor} times slower to fit: {source} ({action}) in {hero}’s {clip}', { ...own, factor: change.factor }), side: timing });
  } else if (!stretched && !isOneFrame(made.clip_frames)) out.push({ id: 'speed', mark: 'note', text: t('Plays at its own speed: {from} to {to} of {other}’s {action}', { ...values, from: secs(made.plays_from), to: secs(made.plays_to) }), side: timing });
  else if (change) out.push({ id: 'speed', mark: 'note', text: change.faster
    ? t('Played {factor} times faster to fit: {other}’s {action} in {hero}’s {clip}', { ...values, factor: change.factor })
    : t('Played {factor} times slower to fit: {other}’s {action} in {hero}’s {clip}', { ...values, factor: change.factor }), side: timing });
  if (report.own.length) out.push({ id: 'arms', mark: 'note', text: tp(report.own.length, { one: 'Arms and hands keep {hero}’s own motion: {count} bone ({bones})', other: 'Arms and hands keep {hero}’s own motion: {count} bones ({bones})' }, { hero, bones: someBones(report.own) }), side: unchanged });
  // The engine counts the arm bones of the line above among its kept bones, all of the kind
  // 'other' (none of them has a finger, gun, cloth, face or IK word), so they are taken out here
  // and counted once. When the numbers do not allow that, the line says it includes them.
  const arms = report.own.length;
  const apart = arms > 0 && (made.kept_kinds.other ?? 0) >= arms && made.kept_count >= arms;
  const keptCount = apart ? made.kept_count - arms : made.kept_count;
  const keptKinds = apart ? { ...made.kept_kinds, other: (made.kept_kinds.other ?? 0) - arms } : made.kept_kinds;
  const kinds = Object.entries(keptKinds).filter(([kind, n]) => n > 0 && kind !== 'other').sort((a, b) => b[1] - a[1]).map(([kind]) => kind);
  if ((keptKinds.other ?? 0) > 0 && kinds.length) kinds.push('other');
  const withArms = arms > 0 && !apart;
  const keptValues = { hero, kinds: nameList(kinds.map(keptKindWord)) };
  if (keptCount > 0) out.push({ id: 'kept', mark: 'note', text: kinds.length
    ? withArms
      ? tp(keptCount, { one: '{count} bone keep {hero}’s own motion ({kinds}), the arms and hands included', other: '{count} bones keep {hero}’s own motion ({kinds}), the arms and hands included' }, keptValues)
      : tp(keptCount, { one: '{count} bone keep {hero}’s own motion ({kinds})', other: '{count} bones keep {hero}’s own motion ({kinds})' }, keptValues)
    : withArms
      ? tp(keptCount, { one: '{count} bone keep {hero}’s own motion, the arms and hands included', other: '{count} bones keep {hero}’s own motion, the arms and hands included' }, keptValues)
      : tp(keptCount, { one: '{count} bone keep {hero}’s own motion', other: '{count} bones keep {hero}’s own motion' }, keptValues), side: unchanged });
  if (report.not_matched.length) out.push({ id: 'unmatched', mark: 'note', text: tp(report.not_matched.length, { one: '{count} bone of {hero}’s have no bone of that name in {other} and keep their own motion ({bones})', other: '{count} bones of {hero}’s have no bone of that name in {other} and keep their own motion ({bones})' }, { hero, other, bones: someBones(report.not_matched, 3) }), side: unchanged });
  const lift = liftLine(report);
  if (lift) out.push({ id: 'lift', mark: 'note', text: lift });
  out.push(...heldLines(report, hero, menu && source === null));
  return out;
}

/** The lines of "What you get" as the card lays them out: the three things that always hold as
 * short ticked chips (the whole sentence stays as each chip's tooltip), the bone counts behind one
 * folded line, and the rest as notes. A held pose of one frame has no timing chip: its sentence is
 * a note. The feet line is the one a look at the result should check. */
export function takenLayout(lines: MakesLine[], report: TakenReport, hero: string, own?: string, way?: TakenWay): {
  chips: { id: string; text: string; full: string }[]; notes: (MakesLine & { warn: boolean })[]; bones: MakesLine[]; bonesLead: string;
} {
  const other = own !== undefined ? ownSource(hero, own) : shownHero(report.source_name);
  const whole = way === 'once' || way === 'loop';
  const short: Record<string, string | null> = {
    body: t('Body from {other}', { other }),
    travel: t('Travel stays {hero}’s', { hero }),
    'timing-kept': isOneFrame(report.made.clip_frames) ? null : whole ? t('Sounds and effects stay {hero}’s', { hero }) : t('Timing, sounds and effects stay {hero}’s', { hero }),
  };
  const folded = new Set(['arms', 'kept']);
  const chips = lines.flatMap(line => { const text = short[line.id]; return text ? [{ id: line.id, text, full: line.text }] : []; });
  const notes = lines.filter(line => !short[line.id] && !folded.has(line.id)).map(line => ({ ...line, warn: line.id === 'held-feet' }));
  const bones = lines.filter(line => line.id === 'body' || folded.has(line.id));
  const taken = tp(report.driven.length, { one: '{count} takes the motion', other: '{count} take the motion' });
  const kept = report.made.kept_count;
  const keeps = report.own.length
    ? tp(kept, { one: '{count} keeps {hero}’s own (the arms and hands included)', other: '{count} keep {hero}’s own (the arms and hands included)' }, { hero })
    : tp(kept, { one: '{count} keeps {hero}’s own', other: '{count} keep {hero}’s own' }, { hero });
  return { chips, notes, bones, bonesLead: kept > 0 ? t('{taken}, {kept}', { taken, kept: keeps }) : taken };
}

/** The one sentence under the chosen way of "How it plays" (from the report; none before it is read).
 * Without a way: how the animation fills the game's length, or which part of it plays. The report is
 * of the choice that is made; for one that is not (`planned`: the game's length and where a part
 * would start), the line is worked out from the lengths: what choosing it would do. */
export function chosenWords(report: TakenReport | null, hero: string, stretched: boolean, way?: TakenWay, planned?: { clip: number; start: number } | null): string | null {
  if (way === 'once') return t('The whole animation, then the last pose stays.');
  if (way === 'loop') return t('The whole animation, again and again.');
  if (way === 'hold') return t('One moment of the animation is held still.');
  if (!report || isOneFrame(report.made.clip_frames)) return null;
  const made = planned ? ifChosen(report.made, stretched, planned) : report.made;
  if (!made) return null;
  const values = { hero, action: secs(made.action_seconds), clip: secs(made.clip_seconds) };
  if (!stretched) return t('{from} to {to} of its {action}, at its own speed.', { ...values, from: secs(made.plays_from), to: secs(made.plays_to) });
  const change = speed(made.stretch);
  if (!change) return t('All {action} in {hero}’s {clip}, at its own speed.', values);
  return change.faster ? t('All {action} in {hero}’s {clip}: {factor} times faster.', { ...values, factor: change.factor })
    : t('All {action} in {hero}’s {clip}: {factor} times slower.', { ...values, factor: change.factor });
}

export { HELD_FEET_NOTE_INCHES } from './madeRows';
/** The lines of a held menu pose (`made.held_pose` / `held_pose_skipped`), only from the report.
 * `scene`: the source is an animation of another hero's menu screens, so high feet can come from that
 * hero's own menu scene. */
export function heldLines(report: TakenReport, hero: string, scene = false): MakesLine[] {
  const made = report.made, other = shownHero(report.source_name);
  if (made.held_pose_skipped) return [{ id: 'held', mark: 'note', text: t('Put on the floor, not at {hero}’s own height for this menu pose: {reason}', { hero, reason: showMotionReason(made.held_pose_skipped) }) }];
  const held = made.held_pose;
  if (!held) return [];
  const out: MakesLine[] = [{ id: 'held', mark: 'note', text: t('Placed at {hero}’s own height for this menu pose', { hero }) }];
  const turned = held.turned_degrees ?? 0;
  const facing = Number.isFinite(turned) && Math.abs(turned) >= 0.5, amount = Math.abs(turned).toFixed(0);
  if ((held.stood_degrees ?? 0) > 0) {
    // The hero leans on that screen: the turn also stands the pose upright there.
    out.push({ id: 'held-turn', mark: 'note', text: !facing ? t('Stood upright: {hero} is placed leaning on the hero selection screen', { hero })
      : turned > 0
        ? t('Stood upright, because {hero} is placed leaning on the hero selection screen, and turned {amount}° to the left to face its camera', { hero, amount })
        : t('Stood upright, because {hero} is placed leaning on the hero selection screen, and turned {amount}° to the right to face its camera', { hero, amount }) });
  } else if (facing) {
    out.push({ id: 'held-turn', mark: 'note', text: turned > 0
      ? t('Turned {amount}° to the left to face the camera of the hero selection screen', { amount })
      : t('Turned {amount}° to the right to face the camera of the hero selection screen', { amount }) });
  }
  if (held.turn_skipped) out.push({ id: 'held-turn', mark: 'note', text: t('Not turned to face the camera of the hero selection screen: {reason}', { reason: showMotionReason(held.turn_skipped) }) });
  const feet = held.feet_inches;
  if (Number.isFinite(feet) && Math.abs(feet) >= HELD_FEET_NOTE_INCHES) {
    const amount = Math.abs(feet).toFixed(0);
    out.push({ id: 'held-feet', mark: 'note', text: feet > 0
      ? scene ? t('The feet end {amount} in above where {hero}’s own pose has them: the pose may look seated or floating, because {other}’s own menu scene has something to sit or stand on', { amount, hero, other }) : t('The feet end {amount} in above where {hero}’s own pose has them: the pose may look seated or floating', { amount, hero })
      : t('The feet end {amount} in below where {hero}’s own pose has them: the pose may look too low', { amount, hero }) });
  }
  return out;
}

/** The other hero's clips in the sections of the animation list: the same move, the same kind of
 * move, the same group, the rest, then those that cannot be used (the engine's ranks and flags). */
export function clipSections(clips: SourceClip[], query: string): { title: string; clips: SourceClip[] }[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = clips.filter(c => words.every(w => `${c.name} ${c.label}`.toLowerCase().includes(w)));
  const usable = shown.filter(c => c.usable);
  // The titles stay English (they are keys); they are shown with `tc('taken section', title)`.
  const sections = [
    { title: mc('taken section', 'Same move'), clips: usable.filter(c => c.rank === 0) },
    { title: mc('taken section', 'Similar · the same kind of move'), clips: usable.filter(c => c.rank === 1) },
    { title: mc('taken section', 'The same group'), clips: usable.filter(c => c.rank === 2) },
    { title: mc('taken section', 'Other animations'), clips: usable.filter(c => c.rank === 3) },
    { title: mc('taken section', 'Cannot be used'), clips: shown.filter(c => !c.usable) },
  ];
  return sections.filter(s => s.clips.length);
}

/** "Dash is 5 animations (Dash ground, Dash air forward, …)": the set's members by this hero's own
 * clip names (from the catalog), else the clip name. */
export function setWords(set: ClipSet, entries: AnimationEntry[]): { lead: string; members: string } {
  const named = set.members.map(member => entries.find(e => member.target && e.target.toLowerCase() === member.target.toLowerCase())?.name ?? member.label);
  const name = set.name.charAt(0).toUpperCase() + set.name.slice(1);
  return { lead: tp(set.members.length, { one: '{name} is {count} animation', other: '{name} is {count} animations' }, { name }), members: nameList(named) };
}

/** A hero's initials for the round mark beside its name ("The Rat King" → "RK"). */
export const initials = (name: string) => name.replace(/^The /, '').split(/[\s&]+/).filter(Boolean).slice(0, 2).map(w => w[0]).join('').toUpperCase();
