// i18n-area: selectscreen
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { api } from '../api';
import { shownClipName } from '../motion/clipNameTexts';
import { m, tc, tp, useT } from '../i18n';
import { shownHero, useGameNames } from '../i18n/gameNames';
import type { ResourceReplacement } from '../models';
import type { ComponentCatalog } from '../components/AssetCatalog';
import { changeCustomization } from '../components/customization';
import { StudioActionBar, StudioFrame, StudioPageHead, StudioTabPanel, type StudioTone } from '../studio/Studio';
import { StudioPlaces } from '../studio/StudioPlaces';
import { Explain, Explanations, useExplanations } from '../studio/Explanations';
import { useClipEditor, useMotionCatalog, type ClipEditorProps } from '../motion/useClipEditor';
import { stopLine } from '../motion/stopLine';
import { markedBoxes } from '../studio/markedBoxes';
import { sentences } from '../build/words';
import { clipReason } from '../motion/clipRefusal';
import { clipState, motionList, seconds, STATE_WORDS, STOPS, UNSHOWN_MENU_LINE, unshownMenuClip, type ClipItem } from '../motion/motionCatalog';
import { madeOf } from '../motion/madeRows';
import { takenOf } from '../motion/takenRows';
import { ReplacementEditor } from '../extras/ExtrasPage';
import { AssetPreview, AssetThumbnail } from '../extras/AssetPreview';
import { GameChangedList } from '../extras/GameChanged';
import { isCalled, useAskedRow } from '../askedRow';
import { OpenSettings } from '../components/OpenSettings';
import { FILE_GONE, isFileGone, useGoneFiles } from '../extras/goneFiles';
import { NOT_A_PICTURE_STATUS, usePictureChecks } from '../extras/pictureChecks';
import { abilityPictures, type AssetItem, assetItems, namePictures, shownAssetLabel, newReplacementRow, GAME_CHANGED, attentionOf, changedByGame, gameFileChanged, keepReplacements, replacementStatus, rosterEntry, sameTarget } from '../extras/models';
import { savedHeroTags } from '../extras/heroTags';
import { StaleAssetsContext, useStaleAssetsReload, useUnreadReload } from '../extras/staleAssets';
import { tagColorCount } from './heroTagColors';
import { HeroTagsEditor } from './HeroTagsEditor';
import { NamePictureEditor, NamePictureRules } from './NamePictureEditor';
import { NameAreaControl } from './NameArea';
import { nameAreaSet } from './heroNameArea';
import { savedNamePictures, withNamePictureRows } from '../extras/namePicture';
import { ScreenMap, type ScreenPart } from './ScreenMap';
import '../motion/motion.css';
import '../extras/extras.css';
import './selectScreen.css';

export interface SelectScreenPageProps extends ClipEditorProps {
  /** A game archive is set in Settings (the lists can be read). */canDiscover?: boolean;
  /** The hero's assets (Extras' catalog): the roster and name pictures come from its icons. */
  catalog?: ComponentCatalog | null; discover?: () => void | Promise<void>; discovering?: boolean;
  expert?: boolean;
}

/** The legend's part names and what each is (English; drawn with `t`). */
const PARTS: readonly {id: ScreenPart; mark: string; title: string; what: string}[] = [
  {id: 'pose', mark: '1', title: m('Menu animations'), what: m('the hero in the scene')},
  {id: 'roster', mark: '2', title: m('Roster picture'), what: m('the card in the hero grid')},
  {id: 'name', mark: '3', title: m('Name picture'), what: m('the lettering of the name')},
  {id: 'tags', mark: '4', title: m('Hero tags'), what: m('the three words under it')},
  {id: 'abilities', mark: '5', title: m('Ability pictures'), what: m('the circles under the tags')},
];

/** What a menu clip holds now (English; drawn with `t`). */
function nowWords(item: ClipItem): string {
  if (!item.row) return item.entry.menu_screen === 'held' ? m('The game’s own pose') : m('The game’s own animation');
  if (takenOf(item.row)) return m('A game animation');
  if (madeOf(item.row)) return m('Made from your animation');
  return m('Your clip file');
}

/** The Select screen page: everything a mod can change on the game's hero select screen, under a
 * small numbered drawing of that screen whose box lights up for the selected part. The menu
 * animations (the clips Rust marks `menu_screen`) are edited with the Motion page's own player and
 * card; the roster picture with Extras' replacement editor (an ordinary `icons` row); the three tags
 * on the hero tags engine; the name picture with `NamePictureEditor` when Rust offers it (else
 * shown as the game's). Opening the page or selecting anything writes
 * nothing; the player never remounts. */
export function SelectScreenPage(props: SelectScreenPageProps) {
  const t = useT();
  const short = useExplanations()[0] === 'short';
  useGameNames();
  const {project, update, disabled, canDiscover = true, catalog: assets = null, discover: discoverAssets, discovering: assetsLoading = false} = props;
  const rows = useMemo(() => project.customization.animations ?? [], [project.customization.animations]);
  const hero = shownHero(project.hero_name) || project.original_model.split('/').pop()?.replace(/\.vmdl(_c)?$/, '') || t('The hero');
  const noHero = !project.original_model;
  // The menu clips: the Motion list's own read, only the clips of the menu screens.
  const {catalog, error: listError, cause: listCause, discovering, discover} = useMotionCatalog(project, canDiscover && !noHero);
  const list = useMemo(() => motionList(catalog, rows, 'menu'), [catalog, rows]);
  const clips = useMemo(() => [...list.items].sort((a, b) => Number(a.entry.menu_screen !== 'held') - Number(b.entry.menu_screen !== 'held')), [list.items]);
  const [part, setPart] = useState<ScreenPart>('pose');
  const [chosen, setChosen] = useState('');
  const item = clips.find(i => i.entry.target === chosen) ?? clips.find(i => i.row) ?? clips[0] ?? null;
  const active = Boolean(project.customization.enabled);
  // The files of the page's saved rows that are not on the disk now, asked once for all of them.
  usePictureChecks();
  useGoneFiles([...(project.customization.icons ?? []), ...savedNamePictures(project), ...rows].map(row => row.source), part);
  const menuChanged = clips.filter(i => i.row && i.row.enabled !== false && (i.row.source || takenOf(i.row))).length;
  // The card's "Original movement, ready to keep… nothing to do on this page" is the Motion page's
  // sentence; this page holds more than animations, so it is not said here.
  const editor = useClipEditor({...props, item, catalog, heroName: hero, nothingReplaced: false});
  // The hero's assets (Extras' read), once per project and hero when the page opens, as Extras does.
  const attempted = useRef('');
  const assetCatalog = assets?.hero_path === project.original_model ? assets : null;
  useEffect(() => {
    const key = `${project.id}:${project.original_model}`;
    if (!noHero && !assetCatalog && discoverAssets && canDiscover && !disabled && !assetsLoading && attempted.current !== key) {
      attempted.current = key;
      void discoverAssets();
    }
  }, [noHero, assetCatalog, discoverAssets, canDiscover, disabled, assetsLoading, project.id, project.original_model]);
  // A game update while the project is open makes the loaded assets stale: the first preview that
  // says so loads them again by itself, once, and the pictures ask again after it (their identity
  // has no revision here, so `useExtraMedia` follows the reload's own count). It waits for the menu
  // animation list too: both loads take the backend's one operation at a time.
  const staleAssets = useStaleAssetsReload({catalog: assetCatalog, discover: noHero ? undefined : discoverAssets, canDiscover, disabled, discovering: assetsLoading || discovering});
  // Pictures listed while the game's files could not be read are read again when the page opens and they can be.
  useUnreadReload({catalog: assetCatalog, place: 'select', ask: () => api.extrasReadable(project), reload: staleAssets.reload, free: !staleAssets.disabled});
  // The roster picture: the one icons row Rust marks, edited as Extras edits icons.
  const roster = rosterEntry(assetCatalog);
  const iconRows = project.customization.icons ?? [];
  const rosterItem = roster ? assetItems([roster], iconRows).find(i => !i.missing && sameTarget(i.entry.target, roster.target)) ?? null : null;
  const [sourceRevision, setSourceRevision] = useState(0);
  const projectRef = useRef(project); projectRef.current = project;
  const changeIcons = (next: ResourceReplacement[], activate = true) => update(changeCustomization(projectRef.current, {icons: next}, activate));
  // The roster and ability pictures are edited alike: an ordinary `icons` row for the picture's item.
  function addPicture(picture: AssetItem | null, source: string) {
    if (!picture) return;
    const saved = projectRef.current.customization.icons ?? [];
    if (picture.index >= 0) changeIcons(saved.map((row, i) => i === picture.index ? {...row, source} : row));
    else if (saved.length < 128) changeIcons([...saved, newReplacementRow('icons', picture.entry, source)]);
    setSourceRevision(v => v + 1);
  }
  const editPicture = (picture: AssetItem | null, changes: Partial<ResourceReplacement>) => {
    if (!picture || picture.index < 0) return;
    changeIcons((projectRef.current.customization.icons ?? []).map((row, i) => i === picture.index ? {...row, ...changes} : row));
  };
  const removePicture = (picture: AssetItem | null) => { if (picture && picture.index >= 0) changeIcons(iconRows.filter((_, i) => i !== picture.index), false); };
  // The ability pictures (`abilityPictures`: each ability's own picture, only those the hero's data labels).
  const abilityItems = assetItems(abilityPictures(assetCatalog), iconRows).filter(i => !i.missing);
  const [chosenAbility, setChosenAbility] = useState('');
  const abilityItem = abilityItems.find(i => sameTarget(i.entry.target, chosenAbility)) ?? abilityItems.find(i => i.row) ?? abilityItems[0] ?? null;
  const abilitiesReplaced = abilityItems.filter(i => ['Replaced', GAME_CHANGED, FILE_GONE, NOT_A_PICTURE_STATUS].includes(replacementStatus(i, active))).length;
  const abilitiesGameChanged = changedByGame(abilityItems, active), abilitiesAttention = attentionOf(abilityItems, active);
  // A failure's help leads to the menu animation or the ability picture its message names.
  useAskedRow('Animation', '.ss-row.selected', name => { const found = clips.find(i => isCalled(i.row, -1, name)); if (found) setChosen(found.entry.target); return Boolean(found); });
  useAskedRow('Ability picture', '.ss-ab.selected', name => { const found = abilityItems.find(i => isCalled(i.row, i.index, name)); if (found) setChosenAbility(found.entry.target); return Boolean(found); });
  const names = namePictures(assetCatalog);
  // The name picture can be replaced only when Rust offers it (the backend's switch).
  const nameOffered = names.find(entry => entry.supported) ?? null;
  const nameRows = savedNamePictures(project);
  const nameRow = nameRows[0] ?? null;
  // The tags' colours are changes of the hero tags too.
  const tagCount = savedHeroTags(project).length + tagColorCount(project);
  const rosterStatus = rosterItem ? replacementStatus(rosterItem, active) : null;
  const changes = menuChanged + (rosterItem?.row ? 1 : 0) + abilityItems.filter(i => i.row).length + tagCount + nameRows.length + (nameAreaSet(project) ? 1 : 0);
  // Selecting a part (a numbered box, a box of the drawing, or using a section) opens its panel and
  // lights its box in the drawing.
  const sections = useRef<HTMLElement>(null);
  // Where the name area's drawing goes in the Name picture panel (its left column).
  const [nameView, setNameView] = useState<HTMLDivElement | null>(null);
  const pick = (next: ScreenPart, scroll = true) => {
    setPart(next);
    if (scroll) sections.current?.parentElement?.querySelector<HTMLElement>(`[data-section="${next}"]`)?.scrollIntoView?.({block: 'nearest', behavior: 'smooth'});
  };
  // A picture whose game file a game update changed is still replaced; its box says that it needs a look.
  // So is one whose own file is gone or is no picture, and a menu animation whose file is gone or does not fit, or that has to be made again or is refused: a build stops there.
  // The word is the whole box's tooltip; the box of one thing has it as its line too, a box that counts keeps its count.
  const clipStates = clips.map(i => clipState(project, i, editor.fits)), stop = STOPS.find(state => clipStates.includes(state));
  const marked = (word: string) => ({text: t(word), changed: true, attention: t(word)});
  const legendState = (id: ScreenPart): {text: string; changed: boolean; attention?: string} => {
    switch (id) {
      case 'roster': return !assetCatalog ? {text: t('loads with the hero’s pictures'), changed: false} : !roster ? {text: t('not named by the game'), changed: false}
        // The status Extras shows for an icon (`replacementStatus`: Replaced, Paused, Needs attention…), translated where drawn.
        : rosterStatus === GAME_CHANGED || rosterStatus === FILE_GONE || rosterStatus === NOT_A_PICTURE_STATUS ? marked(rosterStatus) : rosterItem?.row && rosterStatus ? {text: t(rosterStatus), changed: rosterStatus === 'Replaced'} : {text: t('the game’s picture'), changed: false};
      case 'pose': return menuChanged ? {text: tp(menuChanged, {one: '{count} of {total} changed', other: '{count} of {total} changed'}, {total: clips.length}), changed: true, attention: stop && tc('clip state', STATE_WORDS[stop])} : {text: t('the game’s own'), changed: false};
      case 'name': return !assetCatalog ? {text: t('loads with the hero’s pictures'), changed: false} : !nameOffered ? {text: t('cannot be replaced yet'), changed: false}
        : nameRow ? (active && nameRow.enabled !== false && isFileGone(nameRow.source) ? marked(FILE_GONE) : active && nameRow.enabled !== false && gameFileChanged(nameRow, nameOffered) ? marked(GAME_CHANGED) : active && nameRow.enabled !== false ? {text: t('Replaced'), changed: true} : {text: t('Paused'), changed: false}) : {text: t('the game’s picture'), changed: false};
      case 'abilities': return !assetCatalog ? {text: t('loads with the hero’s pictures'), changed: false} : !abilityItems.length ? {text: t('not named by the game'), changed: false}
        : abilitiesReplaced ? {text: tp(abilitiesReplaced, {one: '{count} of {total} replaced', other: '{count} of {total} replaced'}, {total: abilityItems.length}), changed: true, attention: abilitiesAttention ? t(abilitiesAttention) : undefined} : {text: t('the game’s pictures'), changed: false};
      case 'tags': return tagCount ? {text: tp(tagCount, {one: '{count} changed', other: '{count} changed'}), changed: true} : {text: t('the game’s text'), changed: false};
    }
  };
  const listStatus: ReactNode = noHero ? <p className="hint">{t('Choose the hero your mod replaces in Character & model first.')}</p>
    : catalog ? (clips.length ? null : <p className="hint">{t('The game names no menu animation for this hero.')}</p>)
      : discovering ? <p className="hint" role="status">{t('Loading the hero’s menu animations…')}</p>
        : <div className="clip-list-empty" role="status"><p className="hint">{!canDiscover ? t('Choose the game’s pak01_dir.vpk in Settings to see the hero’s menu animations.') : listError ? t('The hero’s animation list could not be read: {reason}', {reason: listError}) : t('The hero’s animation list is not loaded.')}</p>{canDiscover && <span className="again-or-settings"><button type="button" onClick={discover}>{listError ? t('Try again') : t('Load the animation list')}</button><OpenSettings error={listCause}/></span>}</div>;
  const states = PARTS.map(p => ({...p, state: legendState(p.id)}));
  const countWords = changes ? tp(changes, {one: '{count} change', other: '{count} changes'}) : t('As the game has it');
  // The bar's line: the count, then each changed part with its value (one text, so the count is said once on the page).
  const barLine = [countWords, ...states.filter(p => p.state.changed).map(p => `${t(p.title)} ${p.state.text}`)].join(' · ');
  const barTone: StudioTone = changes ? (active && !states.some(p => p.state.attention) ? 'changed' : 'attention') : 'ok';
  // Why the bar is amber: the clips a build stops at, then the other marked boxes; while everything is off, the line over the boxes says it.
  const barReason = sentences(stopLine(project, clips, editor.fits), markedBoxes(states.flatMap(p => p.id !== 'pose' && p.state.attention ? {label: t(p.title), word: p.state.attention} : [])));
  const panelHead = (id: ScreenPart, extra?: ReactNode) => { const p = states.find(s => s.id === id)!;
    return <h3><span className="ss-mark" aria-hidden="true">{p.mark}</span>{t(p.title)}{extra}<span className="ss-what" aria-hidden="true">{t(p.what)}</span></h3>; };
  const menuIntro = <p className="hint ss-intro">{t('What {hero} does on each menu screen. Choose one, then replace it in its card: with a clip file, your own animation or a game animation.', {hero})}</p>;
  // A panel's explanation: in Full the line under its title; in Short its "?" ends the title's line (never a line of its own).
  const headWith = (id: ScreenPart, explanation: ReactNode) => { const p = states.find(s => s.id === id)!;
    return short ? <span className="ss-head-line">{panelHead(id)}<Explain label={t(p.title)}>{explanation}</Explain></span> : <>{panelHead(id)}{explanation}</>; };
  return <StaleAssetsContext.Provider value={staleAssets}><StudioFrame label={t('Select screen')} className="motion-page select-screen-page">
    <StudioPageHead cardWide sideTogether title={t('Select screen')} hero={noHero ? undefined : hero}
      text={<><span className={`studio-badge ss-head-badge${changes ? '' : ' ok'}`}>{countWords}</span>{' '}{t('{hero} · what the hero select screen and the menus show of the hero', {hero})}</>}
      card={<div className="ss-head-card">
        <ScreenMap lit={part} select={next => pick(next)} colors={{background: project.customization.hero_colors?.tag_background, words: project.customization.hero_colors?.tag_words, icons: project.customization.hero_colors?.ability_icons}}/>
        <Explain label={t('What changes on the hero select screen')}><span className="ss-head-note">{t('Stay in Extras → Icons: the background picture behind the hero and the stat icons. The menu animations show while the hero is hovered on the hero selection screen, at the moment the hero is picked there, and in the shop during a match.')}</span></Explain>
      </div>}
      explanations={<Explanations/>}/>
    {!active && changes > 0 && <p className="hint motion-inactive">{t('Saved changes are inactive while project customization is off. Enable it in Extras to include them.')}</p>}
    <section className="ss-places" ref={sections} aria-label={t('What changes on the hero select screen')}>
      <StudioPlaces wrapWords narrow={{minWidth: 180}} label={t('What changes on the hero select screen')} base="ss" active={part} onSelect={next => pick(next)} groups={[{id: 'parts', label: t('What changes on the hero select screen'), numbered: true,
        places: states.map(p => ({id: p.id, label: t(p.title), value: p.state.text, tone: p.state.attention ? 'attention' : p.state.changed ? 'changed' : 'quiet', title: p.state.attention, detail: t(p.what)}))}]}/>
    </section>
    <StudioTabPanel base="ss" id="pose" active={part === 'pose'}>
    <div className="ss-pose" data-section="pose" onFocusCapture={() => setPart('pose')} onPointerDownCapture={() => setPart('pose')}>
      <div className="motion-view-slot ss-pose-view">{editor.player}</div>
      <section className="studio-card ss-list" aria-label={t('Menu animations')}>
        <div className="clip-list-head">{short ? headWith('pose', menuIntro) : panelHead('pose')}{clips.length > 0 && <span className="muted ss-count">{tp(menuChanged, {one: '{count} of {total} changed', other: '{count} of {total} changed'}, {total: clips.length})}</span>}</div>
        {!short && menuIntro}
        {listStatus ?? <ul className="ss-rows">
          {clips.map(clip => { const state = clipState(project, clip, editor.fits); const selected = item?.entry.target === clip.entry.target;
            return <li key={clip.entry.target}><button type="button" className={`ss-row ${selected ? 'selected' : ''}`} aria-pressed={selected} title={clipReason(project, clip, state)} onClick={() => setChosen(clip.entry.target)}>
              <span className="ss-row-text">
                <span className="ss-row-title"><span className="ss-row-name" title={shownClipName(clip.entry.name)}>{shownClipName(clip.entry.name)}</span>{state !== 'original' && <span className={`clip-row-badge ${state}`}>{tc('clip state', STATE_WORDS[state])}</span>}</span>
                <span className="ss-row-now">{t(nowWords(clip))}</span>
                <span className="mono ss-row-clip">{clip.entry.label} · {clip.entry.frames <= 1 ? t('a held pose, 1 frame') : clip.entry.menu_screen === 'held' ? t('held after {length}', {length: seconds(clip.entry.duration)}) : seconds(clip.entry.duration)}</span>
                {unshownMenuClip(clip.entry) && <span className="ss-row-now ss-row-unshown">{t(UNSHOWN_MENU_LINE)}</span>}
              </span>
            </button></li>; })}
        </ul>}
      </section>
      {editor.card}
    </div>
    </StudioTabPanel>
    <StudioTabPanel base="ss" id="roster" active={part === 'roster'}>
      <section className="studio-card ss-section ss-picture" aria-label={t('Roster picture')} data-section="roster" onFocusCapture={() => setPart('roster')} onPointerDownCapture={() => setPart('roster')}>
        <div className="ss-section-head"><div>{headWith('roster', <p className="hint">{t('The picture of {hero} in the hero grid on the left of the select screen: the card you click to pick the hero. Moved here from Extras → Icons.', {hero})}</p>)}</div></div>
        {noHero ? null : !assetCatalog
          ? <div className="ss-wait" role="status"><p className="hint">{assetsLoading ? t('Loading {hero}’s pictures…', {hero}) : !canDiscover ? t('Choose the game’s pak01_dir.vpk in Settings to see the hero’s pictures.') : t('The hero’s pictures are not loaded.')}</p>
            {!assetsLoading && canDiscover && discoverAssets && <button type="button" disabled={disabled} onClick={() => void discoverAssets()}>{t('Load the hero’s pictures')}</button>}</div>
          : !rosterItem ? <p className="hint">{t('The game’s definition of this hero names no roster picture.')}</p>
            : <div className="extras-shell ss-editor"><aside className="extras-inspector" aria-label={t('Roster picture editor')}>
              <ReplacementEditor item={rosterItem} kind="icons" hero={project.original_model} revision={0} sourceRevision={sourceRevision} disabled={disabled} active={active} full={iconRows.length >= 128}
                edit={changes => editPicture(rosterItem, changes)} add={source => addPicture(rosterItem, source)} remove={() => removePicture(rosterItem)} chooseDestination={() => undefined} eyebrow={t('ROSTER PICTURE')} title={shownAssetLabel(rosterItem.entry)}/>
            </aside></div>}
      </section>
    </StudioTabPanel>
    <StudioTabPanel base="ss" id="name" active={part === 'name'}>
      <section className="studio-card ss-section ss-name" aria-label={t('Name picture')} data-section="name" onFocusCapture={() => setPart('name')} onPointerDownCapture={() => setPart('name')}>
        {/* The name area's drawing with its ready-made areas (NameAreaControl puts them here); empty, the column is not drawn. */}
        <div className="ss-name-view" ref={setNameView}/>
        <div className="ss-name-main">
        <div className="ss-section-head"><div>{headWith('name', <><p className="hint">{t('{hero}’s name on the select screen is a vector picture, with a second one for other languages.', {hero})}</p>{short && nameOffered && <NamePictureRules/>}</>)}</div>
          {names[0] && !nameOffered && <span className="studio-badge quiet">{t('Cannot be replaced yet')}</span>}</div>
        {nameOffered ? <NamePictureEditor project={project} update={update} disabled={disabled} entry={nameOffered} active={active} view={nameView}/>
        : <>{names[0] ? <div className="ss-name-art extras-shell"><AssetPreview request={{hero_path: project.original_model, target: names[0].target, kind: 'icons', max_dimension: 512}} identity={names[0].original_sha256 ?? ''} kind="icons" label="Original" disabled={disabled}/></div>
          : <p className="hint">{assetCatalog ? t('The game’s definition of this hero names no name picture.') : t('Shown once the hero’s pictures are loaded.')}</p>}
        {names[0] && <p className="hint">{t('The app does not write vector pictures yet, so this one stays the game’s. Shown so you know where the name comes from.')}</p>}
        {nameRow && <p className="hint ss-name-stray">{t('This project holds a replaced name picture that this version cannot build.')} <button type="button" className="extra-text-button" disabled={disabled} onClick={() => update(withNamePictureRows(project, [], false))}>{t('Remove it')}</button></p>}
        {!noHero && <NameAreaControl project={project} update={update} disabled={disabled} view={nameView}/>}
        </>}
        </div>
      </section>
    </StudioTabPanel>
    <StudioTabPanel base="ss" id="tags" active={part === 'tags'}>
      <HeroTagsEditor project={project} update={update} disabled={disabled} heroName={hero} onFocus={() => setPart('tags')} expert={props.expert}/>
    </StudioTabPanel>
    <StudioTabPanel base="ss" id="abilities" active={part === 'abilities'}>
      <section className="studio-card ss-section ss-abilities" aria-label={t('Ability pictures')} data-section="abilities" onFocusCapture={() => setPart('abilities')} onPointerDownCapture={() => setPart('abilities')}>
        <div className="ss-section-head"><div>{headWith('abilities', <p className="hint">{t('Each of {hero}’s abilities has its own picture. Choose one, then replace it in its editor. Moved here from Extras → Icons.', {hero})}</p>)}</div>
          {abilityItems.length > 0 && <span className="muted ss-count">{tp(abilitiesReplaced, {one: '{count} of {total} replaced', other: '{count} of {total} replaced'}, {total: abilityItems.length})}</span>}</div>
        {noHero ? null : !assetCatalog
          ? <p className="hint" role="status">{assetsLoading ? t('Loading {hero}’s pictures…', {hero}) : t('Shown once the hero’s pictures are loaded.')}</p>
          : !abilityItems.length ? <p className="hint">{t('The game’s data names no ability picture for this hero.')}</p>
            : <><GameChangedList count={abilitiesGameChanged.length} disabled={disabled} keep={() => changeIcons(keepReplacements(projectRef.current.customization.icons ?? [], abilitiesGameChanged), false)}/>
            <div className="ss-ab-body">
              <ol className="ss-ab-list" aria-label={t('Abilities')}>
                {abilityItems.map(it => { const status = replacementStatus(it, active); const selected = it === abilityItem;
                  return <li key={it.key}><button type="button" className={`ss-ab ${selected ? 'selected' : ''}`} aria-pressed={selected} onClick={() => setChosenAbility(it.entry.target)}>
                    <span className="ss-ab-pic"><AssetThumbnail hero={project.original_model} entry={it.entry} revision={0}/><span className="ss-ab-slot" aria-hidden="true">{it.entry.picture?.slot}</span></span>
                    <span className="ss-ab-text"><span className="ss-ab-name">{shownAssetLabel(it.entry)}</span>
                      <span className={`ss-ab-state ${status === GAME_CHANGED || status === FILE_GONE || status === NOT_A_PICTURE_STATUS ? 'attention' : status === 'Replaced' ? 'changed' : ''}`}>{it.row ? t(status) : !it.entry.supported ? t('View only') : it.entry.shared ? t('Shared') : t('the game’s picture')}</span></span>
                  </button></li>; })}
              </ol>
              {abilityItem && <div className="extras-shell ss-editor"><aside className="extras-inspector" aria-label={t('Ability picture editor')}>
                <ReplacementEditor key={abilityItem.key} item={abilityItem} kind="icons" hero={project.original_model} revision={0} sourceRevision={sourceRevision} disabled={disabled} active={active} full={iconRows.length >= 128}
                  edit={changes => editPicture(abilityItem, changes)} add={source => addPicture(abilityItem, source)} remove={() => removePicture(abilityItem)} chooseDestination={() => undefined}
                  eyebrow={t('ABILITY {slot}', {slot: abilityItem.entry.picture?.slot ?? ''})} title={shownAssetLabel(abilityItem.entry)}/>
              </aside></div>}
            </div></>}
      </section>
    </StudioTabPanel>
    <StudioActionBar atFoot tone={barTone} title={barLine} text={barReason}>
      {props.next && <button type="button" className="primary" onClick={props.next}>{t('Open Build & install')}</button>}
    </StudioActionBar>
  </StudioFrame></StaleAssetsContext.Provider>;
}
