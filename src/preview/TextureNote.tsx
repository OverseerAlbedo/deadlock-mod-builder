// i18n-area: preview
import { sentences } from '../build/words';
import { useT } from '../i18n';
import { failureDetail, shownTextureNote, type TextureFailure } from './textures';

/** The note under a 3D view when its pictures did not all load: a short line per picture (or the state's own
 * sentence), after `lead` when given; the loaders' own lines only behind Details. */
export function TextureNote({message, failures, lead = ''}: {message: string; failures: TextureFailure[]; lead?: string}) {
  const t = useT();
  return <>
    <p className="hint">{sentences(lead, shownTextureNote(message, failures))}</p>
    {failures.length > 0 && <details className="technical texture-failure-details">
      <summary>{t('Details')}</summary>
      {failures.map(failure => <p key={failure.material} className="hint mono path">{failureDetail(failure)}</p>)}
    </details>}
  </>;
}
