// i18n-area: motion
import { useT } from '../i18n';
import { T } from '../i18n/T';
import type { Project } from '../models';
import type { ComponentCatalog } from '../components/AssetCatalog';
import { changeCustomization } from '../components/customization';
import { sentences } from '../build/words';
import { CardSwitch } from './ClipCard';
import { modelEnabled } from '../build/readiness';
import type { ClipItem } from './motionCatalog';

/** Whether the saved replacement of `item` plays more than one pose, so the body moves. By its way on a
 * menu screen: any but one held moment. Without a way by the game's clip, whose length the replacement
 * keeps (a made or taken clip fills it, and a clip file must have its frames to build). The build reads
 * the same rule from its rows (Rust `motion::replacement_moves`), so the note shows exactly for the
 * builds that carry the hero's model. */
export function replacementMoves(item: ClipItem): boolean {
  const row = item.row;
  if (!row) return false;
  const way = row.taken?.way ?? row.made?.way;
  return way ? way !== 'hold' : item.entry.frames > 1;
}

/** Whether the hero's cloth is at stake under this clip's replacement: the game holds this hero's cloth
 * still on its menu screens (`catalog.menu_cloth`), the project keeps the hero's own model (a model of
 * the project's own has the setting already), and an included replacement of a menu animation moves
 * the body. */
export function clothStaysBehind(project: Project, catalog: ComponentCatalog | null, item: ClipItem | null): boolean {
  return Boolean(item?.row && item.row.enabled !== false && item.entry.menu_screen && catalog?.menu_cloth && !modelEnabled(project) && replacementMoves(item));
}

/** The note on such a clip's card. With `carry` (the app's switch for it is on, and the hero's model
 * takes the setting) the build keeps the cloth moving by itself, by carrying the hero's own model: the
 * note says what that means, and the project can switch it off (`menu_cloth_model: false`; absent is
 * on). Switched off, and with `refused` (the app cannot change this hero's model now), it says that
 * the cloth can stay behind. */
export function ClothNote({project, update, hero, carry, refused, disabled}: {
  project: Project; update: (project: Project) => void; hero: string; carry: boolean; refused: boolean; disabled: boolean;
}) {
  const t = useT();
  const on = project.customization.menu_cloth_model !== false;
  const carried = carry && on;
  const cost = t('For this, the mod also holds a copy of {hero}’s own model from the game with one setting changed, which makes it a few megabytes bigger. Build it again after a game update that changes {hero}, and do not use it together with another mod that replaces {hero}’s model.', {hero});
  return <div className={`clip-cloth-note ${carried ? 'quiet' : 'attention'}`} role="note">
    {!carried && <p><T text="<strong>{hero}’s cloth can stay behind on the menu screens.</strong> The game holds a hero’s cloth still there, so loose parts such as straps, hair or coat tails can stay where they were while this animation moves the body. In a match the cloth moves as usual." values={{hero}}/></p>}
    {carry && <CardSwitch label={t('Keep {hero}’s cloth moving on the menu screens', {hero})} value={on} disabled={disabled}
      onChange={value => update(changeCustomization(project, {menu_cloth_model: value ? undefined : false}, true))}/>}
    {carry && <p className="hint">{carried ? sentences(t('The game holds a hero’s cloth still there, which would leave loose parts such as straps, hair or coat tails behind while this animation moves the body.'), cost) : cost}</p>}
    {!carry && refused && <p className="hint clip-cloth-refused">{t('The app cannot change this for {hero} as the game stores the model now, so the mod leaves {hero}’s model as it is.', {hero})}</p>}
  </div>;
}
