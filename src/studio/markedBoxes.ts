// i18n-area: extras
import { nameList } from '../build/words';
import { t } from '../i18n';

/** A foot bar's line about the page's amber boxes: which ones, each with its word (both as they are shown). '' without one. */
export const markedBoxes = (boxes: readonly { label: string; word: string }[]): string => boxes.length
  ? t('Look at what is marked in {boxes}.', { boxes: nameList(boxes.map(({ label, word }) => t('{box} ({word})', { box: label, word }))) }) : '';
