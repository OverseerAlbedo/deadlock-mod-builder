// i18n-area: motion
import { useEffect, useMemo, useRef, useState } from 'react';
import { m, mc, tc, tp, useT } from '../i18n';
import { shownHero } from '../i18n/gameNames';
import { T } from '../i18n/T';
import { sentences } from '../build/words';
import type { Project, ResourceReplacement } from '../models';
import type { ClipGroup } from '../components/AssetCatalog';
import type { PreviewScene } from '../preview/packet';
import { AssetRows } from '../components/CustomizationPages';
import { changeCustomization } from '../components/customization';
import { StudioActionBar, StudioFrame, StudioPageHead } from '../studio/Studio';
import { Explanations } from '../studio/Explanations';
import { StudioBarMenuButton, StudioBarMenuPanel, useStudioBarMenus } from '../studio/StudioBarMenu';
import { StudioOptionCards } from '../studio/StudioChoices';
import { useConfirmBox } from '../extras/confirmBox';
import { ClipList, type ListFilter } from './ClipList';
import type { Operate } from './MakeClip';
import { takenOf, withoutTaken } from './takenRows';
import { isAnimationFile, withoutMade } from './madeRows';
import { isCalled, useAskedRow } from '../askedRow';
import { OpenSettings } from '../components/OpenSettings';
import { useGoneFiles } from '../extras/goneFiles';
import { clipState, leftOffMenu, motionList } from './motionCatalog';
import { stopLine } from './stopLine';
import { useClipEditor, useMotionCatalog } from './useClipEditor';
import './motion.css';

export interface MotionPageProps {
  project: Project; update: (project: Project) => void; disabled: boolean; fail: (title: string, error: unknown) => void;
  /** `disabled` only because the hero's assets are being read (see `useClipEditor`). */reading?: boolean;
  /** A game archive is set in Settings (the list can be read). */canDiscover?: boolean;
  /** The prepared character's preview, and how to load it (Show my character). */
  preview?: PreviewScene | null; load?: () => void; autoLoad?: () => Promise<boolean>; previewCurrent?: boolean;
  /** Continue to Build & install. */next?: () => void;
  expert?: boolean;
  /** The app's operation runner (Blender work of Make it from my animation); a local stand-in without it. */
  operate?: Operate;
  /** Open Prepare model (a model prepared before clips could be made from an animation). */
  openPreparation?: () => void;
  /** Open the Select screen page (where the menu-screen clips are). */
  openSelectScreen?: () => void;
}

// The options' words stay English here and are translated where they are drawn (`shownOptions`).
const POLICIES = [
  {value: 'preserve', title: m('Preserve original animations'), badge: mc('option badge', 'default'), badgeTone: 'ok' as const, help: m('The hero’s animation references stay as the game has them.')},
  {value: 'disable_legacy', title: m('Disable legacy animation references'), help: m('For models whose build stops on old-style animation references.')},
];
const GRAPH_MODES = [
  {value: 'auto', title: mc('graph mode', 'Automatic'), badge: mc('option badge', 'default'), badgeTone: 'ok' as const, help: m('The app picks how the animation graph is compiled.')},
  {value: 'preserve', title: mc('graph mode', 'Preserve'), help: m('Keep the game’s compiled graph.')},
  {value: 'cswin', title: mc('graph mode', 'Legacy compiler'), help: m('Compile the graph with the older model toolset.')},
  {value: 'adapter', title: mc('graph mode', 'Configured adapter'), help: m('Use the adapter set up in Settings.')},
];

/** The Motion page: the hero's animations as a list beside the selected clip played on the prepared
 * character and the clip's card (replace it, its fit checks, what it is). The saved format is
 * `customization.animations` rows as before; opening the page or selecting a clip writes nothing.
 * Only the list's own read (`api.motionCatalog`: lease-free, kept per game archive and hero) starts
 * when the page opens, once per project and hero, also while another operation runs; a fit check runs for the selected clip's saved file, a clip packet only once the
 * character is shown. The player card always stays in the same place, so it never remounts. */
/** A row edited in Other saved rows whose file is no longer an animation file (Blender, FBX, glTF) is no longer made from
 * an animation (the saved format refuses `made` with another source), and a row taken from another hero that was given a
 * file is no longer taken (the saved format refuses `taken` beside a file). */
function withMadeSources(project: Project): Project {
  const rows = project.customization.animations;
  const filed = (row: ResourceReplacement) => Boolean(row.taken && (row.source ?? '').trim());
  const stale = (row: ResourceReplacement) => Boolean(row.made && !isAnimationFile(row.source)) || filed(row);
  if (!rows?.some(stale)) return project;
  return {...project, customization: {...project.customization, animations: rows.map(row => !stale(row) ? row : filed(row) ? withoutTaken(row) : withoutMade(row))}};
}

export function MotionPage(props: MotionPageProps) {
  const t = useT();
  /** The options with their words in the interface language (`graph`: the graph modes, whose titles have their own context). */
  const shownOptions = <O extends {title: string; help: string; badge?: string}>(options: O[], graph = false): O[] =>
    options.map(option => ({...option, title: graph ? tc('graph mode', option.title) : t(option.title), help: t(option.help), badge: option.badge && tc('option badge', option.badge)}));
  const {project, update, disabled, fail, canDiscover = true, openSelectScreen} = props;
  const rows = useMemo(() => project.customization.animations ?? [], [project.customization.animations]);
  // The list's own read: once per project and hero when the page is opened. It takes no operation
  // lease, so it also runs while a build, Analyze or asset load is going on.
  // With no hero chosen there is no list to read: the page says to choose one, as Select screen does.
  const noHero = !project.original_model;
  const {catalog, error: listError, cause: listCause, discovering, discover, listKey} = useMotionCatalog(project, canDiscover && !noHero);
  const list = useMemo(() => motionList(catalog, rows), [catalog, rows]);
  /** Clips of the hero's menu screens: listed on the Select screen page, not here. */
  const menuClips = catalog?.animations.filter(entry => entry.menu_screen && !leftOffMenu(entry, rows)).length ?? 0;
  const [group, setGroup] = useState<ClipGroup>('movement');
  const [filter, setFilter] = useState<ListFilter>('all');
  const [query, setQuery] = useState('');
  const [chosen, setChosen] = useState('');
  // Opening on the page's own choice (the first replaced clip): show its group.
  const opened = useRef('');
  const item = list.items.find(i => i.entry.target === chosen) ?? list.folded.find(i => i.entry.target === chosen)
    ?? list.items.find(i => i.row) ?? list.items.find(i => i.entry.group === group) ?? list.items[0] ?? null;
  useEffect(() => {
    if (!catalog || chosen || !item || opened.current === listKey) return;
    opened.current = listKey;
    setGroup(item.entry.group);
  }, [catalog, chosen, item, listKey]);
  // A group or clip the user picks is the page's opening too: the effect above, when its run comes
  // only after that click (its render's effects still pending), must not put the old group back.
  const pickGroup = (next: ClipGroup) => { opened.current = listKey; setGroup(next); };
  const pickClip = (target: string) => { opened.current = listKey; setChosen(target); };
  // A failure's help leads to the animation its message names.
  useAskedRow(catalog ? 'Animation' : null, '.clip-row.selected', name => {
    const found = [...list.items, ...list.folded].find(i => isCalled(i.row, -1, name));
    if (!found) return false;
    setQuery(''); setFilter('all'); pickGroup(found.entry.group); pickClip(found.entry.target);
    return true;
  });
  const menus = useStudioBarMenus<'graph'>('motion');
  const confirm = useConfirmBox();
  const change = (next: ResourceReplacement[], activate = true) => update(changeCustomization(project, {animations: next}, activate));
  // This page's rows: the menu-screen clips' rows belong to the Select screen page, so the badge,
  // Switch all off and Remove all leave them alone (with the list not loaded, every row is this page's).
  const menuTargets = new Set(catalog?.animations.filter(entry => entry.menu_screen).map(entry => entry.target.toLowerCase()) ?? []);
  const ours = (row: ResourceReplacement) => !menuTargets.has((row.target ?? '').toLowerCase());
  const ownRows = rows.filter(ours);
  // "Switch all replacements off": the old "Preserve original animations" choice, exactly.
  const switchOff = () => update({...changeCustomization(project, {animations: rows.map(row => ours(row) ? {...row, enabled: false} : row)}, false), animation_policy: 'preserve'});
  const removeAll = () => { confirm.setOpen(false); change(rows.filter(row => !ours(row)), false); };
  const active = ownRows.filter(row => row.enabled !== false && (row.source || takenOf(row)) && row.target);
  const replacedCount = project.customization.enabled ? active.length : 0;
  // The hero's name as the game has it; only shown (also inside the other hero panel's sentences).
  const hero = shownHero(project.hero_name) || project.original_model.split('/').pop()?.replace(/\.vmdl(_c)?$/, '') || t('The hero');
  // The selected clip, edited the shared way (fit, player, card and the three ways).
  useGoneFiles(rows.map(row => row.source));
  const editor = useClipEditor({...props, item, catalog, heroName: hero, nothingReplaced: !replacedCount});
  const {fits} = editor;
  const notFitting = list.items.filter(i => clipState(project, i, fits) === 'does_not_fit').length;
  const stops = stopLine(project, list.items, fits);
  const clipCount = catalog ? tp(list.items.filter(i => i.entry.graph_named).length, {one: '{count} animation clips from your game', other: '{count} animation clips from your game'}) : null;
  const status = [noHero ? null : hero, catalog ? tp(list.items.filter(i => i.entry.graph_named).length, {one: '{count} animation clips from your game', other: '{count} animation clips from your game'}) : discovering ? t('loading the animation list…') : null, notFitting ? tp(notFitting, {one: '{count} does not fit', other: '{count} does not fit'}) : null].filter(Boolean).join(' · ');
  const policyNote = project.animation_policy !== 'preserve' ? <p className="clip-policy-note" role="note">{t('Advanced policy active: legacy animation references are disabled.')}</p> : null;
  const panel = menus.open === 'graph'
    ? <StudioBarMenuPanel base="motion" id="graph" title={t('Animation graph handling')} onClose={() => menus.close('graph')} className="motion-graph-panel">
      <p className="studio-card-sub">{t('Leave these on their defaults unless a build tells you otherwise.')}</p>
      <div className="motion-graph-options">
        <div><h4>{t('Animation policy')}</h4><StudioOptionCards label={t('Animation policy')} name="motion-animation-policy" options={shownOptions(POLICIES)} value={project.animation_policy} onChange={animation_policy => update({...project, animation_policy})} disabled={disabled}/></div>
        <div><h4>{t('Animation graph mode')}</h4><StudioOptionCards label={t('Animation graph mode')} name="motion-graph-mode" options={shownOptions(GRAPH_MODES, true)} value={project.ag2_mode} onChange={ag2_mode => update({...project, ag2_mode})} disabled={disabled}/></div>
      </div>
      {policyNote}
    </StudioBarMenuPanel>
    : confirm.open ? <div className="motion-confirm" role="alertdialog" tabIndex={-1} aria-label={t('Remove all replacements')} onKeyDown={confirm.onKeyDown}>
      <p>{ownRows.length === 1
        ? <T text="<strong>Remove your saved clip replacement?</strong> The hero plays the game’s own clip again; your files stay where they are."/>
        : <T text="<strong>Remove all {count} saved clip replacements?</strong> The hero plays the game’s own clips again; your files stay where they are." values={{count: ownRows.length}}/>}</p>
      <button type="button" className="studio-action-box motion-danger" disabled={disabled} onClick={removeAll}>{t('Remove all')}</button>
      <button type="button" className="studio-action-box" autoFocus onClick={confirm.cancel}>{t('Cancel')}</button>
    </div> : null;
  const listStatus = noHero ? <p className="hint">{t('Choose the hero your mod replaces in Character & model first.')}</p>
    : catalog ? null
    : discovering ? <p className="hint" role="status">{t('Loading the hero’s animations…')}</p>
      : <div className="clip-list-empty" role="status"><p className="hint">{!canDiscover ? t('Choose the game’s pak01_dir.vpk in Settings to see the hero’s animations.') : listError ? t('The hero’s animation list could not be read: {reason}', {reason: listError}) : t('The hero’s animation list is not loaded.')}</p>{canDiscover && <span className="again-or-settings"><button type="button" onClick={discover}>{listError ? t('Try again') : t('Load the animation list')}</button><OpenSettings error={listCause}/></span>}</div>;
  const badge = replacedCount ? tp(replacedCount, {one: '{count} clip replaced', other: '{count} clips replaced'}) : t('Original movement');
  return <StudioFrame label={t('Motion')} className="motion-page motion-studio">
    <StudioPageHead cardWide sideTogether title={t('Motion')} hero={noHero ? undefined : hero}
      text={<><span className={`studio-badge ${replacedCount ? '' : 'ok'}`}>{badge}</span> <span className="motion-head-status">{status}</span></>}
      card={<div className="motion-head-tools">
        <StudioBarMenuButton base="motion" id="graph" open={menus.open === 'graph'} onToggle={() => { confirm.setOpen(false); menus.toggle('graph'); }} label={t('Animation graph handling')} tone={project.animation_policy !== 'preserve' ? 'attention' : undefined}/>
        {active.length > 0 && <button type="button" className="studio-action-box" disabled={disabled} onClick={switchOff}>{t('Switch all replacements off')}</button>}
        <button type="button" ref={confirm.opener} className="studio-action-box" disabled={disabled || !ownRows.length} onClick={() => { menus.setOpen(null); confirm.setOpen(true); }}>{t('Remove all replacements…')}</button>
      </div>}
      explanations={<Explanations/>}/>
    {panel && <div className="motion-head-below">{panel}</div>}
    {menus.open !== 'graph' && policyNote}
    {!project.customization.enabled && rows.length > 0 && <p className="hint motion-inactive">{t('Saved replacements are inactive while project customization is off. Enable it in Extras to include them.')}</p>}
    {/* The menu screens' note: a strip across the page under its head. */}
    {menuClips > 0 ? <p className="motion-elsewhere" role="note">{tp(menuClips, {one: 'The {count} animation of the hero’s menu screens is on the Select screen page.', other: 'The {count} animations of the hero’s menu screens (the hero selection screen and the shop) are on the Select screen page.'})}{openSelectScreen && <> <button type="button" className="studio-action-box compact" onClick={openSelectScreen}>{t('Open Select screen')}</button></>}</p> : null}
    <div className="motion-grid">
      <ClipList project={project} items={list.items} folded={list.folded} fits={fits} selected={item?.entry.target ?? ''} select={pickClip} group={group} setGroup={pickGroup} filter={filter} setFilter={setFilter} query={query} setQuery={setQuery} status={listStatus}/>
      <div className="motion-view-slot">{editor.player}</div>
      {editor.card}
    </div>
    {list.others.length > 0 && <div id="motion-other-rows" className="motion-other-rows">
      <AssetRows kind="animations" only={list.others} title={t('Other saved rows')} project={project} update={next => update(withMadeSources(next))} disabled={disabled} fail={fail} catalog={catalog} discover={discover}/>
      <p className="hint">{sentences(t('Saved rows the list cannot show: a draft without a file or clip, a clip this hero does not have, or a second row for the same clip.'), !catalog ? t('The list is not loaded, so every saved row is here.') : '')}</p>
    </div>}
    <StudioActionBar atFoot tone={stops ? 'attention' : replacedCount ? 'changed' : 'ok'} title={[badge, clipCount].filter(Boolean).join(' · ')} text={stops}>
      {props.next && <button type="button" className="primary" onClick={props.next}>{t('Open Build & install')}</button>}
    </StudioActionBar>
  </StudioFrame>;
}
