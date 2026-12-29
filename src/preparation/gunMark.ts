// i18n-area: prepare
import { t, tc } from '../i18n';
import { gunUnusable } from '../gunFile';
import { PREPARE_AGAIN } from './pageNames';

/** The word under the gun file's name where it cannot be used; empty otherwise. */
export const gunMark = (gun: unknown, model: string | null | undefined): string => { const why = gunUnusable(gun, model); return why === 'own' ? t(PREPARE_AGAIN.ownGunMark) : why ? tc('gun file', 'Cannot be used') : ''; };
