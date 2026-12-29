import { createContext, type ReactNode } from 'react';

/** What a page puts at the end of the gun panel's settings, under its columns (Appearance & weapons: the
 * heroes whose gun is its own model). The panel calls `placed(true)` while it shows it, so the page can
 * show it itself when the panel is not there. */
export interface GunPanelEnd{content:ReactNode;placed:(shown:boolean)=>void}
export const GunPanelEndContext=createContext<GunPanelEnd|null>(null);
