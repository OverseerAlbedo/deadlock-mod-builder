// i18n-area: settings
/** The 3D views' backdrop for the whole app: the provider (in App) knows the theme and the saved
 * choice, every 3D view reads its colours with `useViewColors` and styles the element around its
 * canvas with `useViewStage`, and `ViewLookButton` (in each view's bar) turns every view dark or
 * light at once. The choice is kept as an Appearance preference (`view_backdrop`). */
import { createContext, useContext, useMemo, type CSSProperties, type ReactNode } from 'react';
import { useT } from '../i18n';
import './viewBackdrop.css';
import { THEMES, type Theme } from './themes';
import { viewColors, viewLook, viewStageStyle, type ViewBackdrop, type ViewColors, type ViewLook } from './viewLook';

interface ViewLookState { colors: ViewColors; choose?: (look: ViewLook) => void }
const DEFAULT_STATE: ViewLookState = {colors: viewColors(THEMES[0], 'dark')};
const ViewLookContext = createContext<ViewLookState>(DEFAULT_STATE);

export function ViewLookProvider({theme, choice, choose, children}: {theme: Theme; choice: ViewBackdrop; choose?: (look: ViewLook) => void; children: ReactNode}) {
  const look = viewLook(theme, choice);
  const value = useMemo(() => ({colors: viewColors(theme, look), choose}), [theme, look, choose]);
  return <ViewLookContext.Provider value={value}>{children}</ViewLookContext.Provider>;
}

/** The colours of the backdrop the 3D views are drawn on (grid, ground light, `ink` for lines). */
export const useViewColors = () => useContext(ViewLookContext).colors;

/** Props for the element that holds a 3D view's canvas: its backdrop, rim and text colour. */
export function useViewStage(): {'data-look': ViewLook; style: CSSProperties} {
  const colors = useViewColors();
  return useMemo(() => ({'data-look': colors.look, style: viewStageStyle(colors)}), [colors]);
}

/** One small button in a 3D view's bar: pressed means every 3D view shows the light backdrop. */
export function ViewLookButton() {
  const t = useT();
  const {colors, choose} = useContext(ViewLookContext);
  if (!choose) return null;
  const light = colors.look === 'light';
  return <button type="button" className="view-look-button" aria-pressed={light} aria-label={t('Light backdrop')} onClick={() => choose(light ? 'dark' : 'light')}
    title={t('Show the 3D views on a light backdrop instead of a dark one. The choice is kept for every 3D view; Settings → Appearance can make them follow the theme again.')}>
    <span aria-hidden="true" className="view-look-mark"/><span className="view-look-name">{t('Light backdrop')}</span>
  </button>;
}
