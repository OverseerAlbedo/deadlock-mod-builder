/** Which limit holds a part type back, for the one line on Fine-tune. Decided from what the last
 * Analyze recorded: each moving bone's values before Fine-tune (`preview_nodes`, with the caps that
 * hold after it as `max_travel`) and, where the body shortened a bone's travel (a long skirt's
 * fabric-to-body gap, a dense strand's clearance), the travel it had before. The tuning is applied
 * with the movement preview's own `tune` and `capTravel`, so the note follows the sliders exactly as
 * the build does. It only reads values; nothing here changes motion. */
import { capTravel, tune, type PreviewNode, type Tuning } from '../preview/motion';

/** A bone counts as held by its body cap while its travel after Fine-tune is below this share of
 * the travel it had before the body shortened it. */
export const BODY_HELD_SHARE = 0.5;
/** Rust `secondary_auto::HELD_ROOT_TRAVEL` (inches): a held root's limit. */
const HELD_ROOT_TRAVEL = 0.03;

/** `body`: the cap from the body holds most of them, and Swing range widens it.
 * `fixed`: a cap that no slider widens holds most of them (a held root, a held hair strand's upper
 * joints, a breast kept short of the other breast, once Swing range has reached it). */
export type LimitHold = {limit: 'body' | 'fixed'; held: number; of: number};

/** How one moving bone is held after Fine-tune: by a fixed cap, by the body's cap, or by its pull. */
export function boneLimit(node: PreviewNode, tuning: Tuning | undefined, beforeBody: number | undefined): 'body' | 'fixed' | null {
  // A held root keeps exactly its limit in the build whatever Swing range says (Rust `TravelCap::Held`).
  if (node.max_travel !== undefined && node.max_travel <= HELD_ROOT_TRAVEL && node.travel > 0) return 'fixed';
  const swung = tune(node, tuning).travel;
  if (swung <= 0) return null;
  if (node.max_travel !== undefined && swung >= node.max_travel) return 'fixed';
  const travel = capTravel(swung, node.max_travel);
  return beforeBody !== undefined && travel < beforeBody * BODY_HELD_SHARE ? 'body' : null;
}

/** The limit that holds most of one part type's moving bones, or null when their pull does. */
export function limitHold(nodes: PreviewNode[], kind: string, tuning: Tuning | undefined, beforeBody: Record<string, number> | undefined): LimitHold | null {
  const own = nodes.filter(node => node.kind === kind);
  if (!own.length) return null;
  let body = 0, fixed = 0;
  for (const node of own) {
    const limit = boneLimit(node, tuning, beforeBody?.[node.bone]);
    if (limit === 'body') body++;
    else if (limit === 'fixed') fixed++;
  }
  if ((body + fixed) * 2 <= own.length) return null;
  return {limit: body >= fixed ? 'body' : 'fixed', held: body + fixed, of: own.length};
}
