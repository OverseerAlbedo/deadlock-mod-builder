// i18n-area: extras
import { useT } from "../i18n";
import { FILE_GONE, GONE_CHANGE_FILE } from "./goneFiles";
import { ExtraIcon } from "./Icons";
import type { ExtraKind } from "./models";

/** In the place of a replacement's preview while the user's own file is not on the disk (`isFileGone`): the row's
 * word and what to do. `change`: the file's box is there, with its button Change file. */
export function GoneFile({ kind, change = true }: { kind: ExtraKind; change?: boolean }) {
  const t = useT();
  return (
    <div className={`extra-media extra-media-${kind}`}>
      <div className="extra-preview-placeholder extra-error" role="status">
        <ExtraIcon name="warning" size={26} />
        <strong>{t(FILE_GONE)}</strong>
        {change && <p>{t(GONE_CHANGE_FILE)}</p>}
      </div>
    </div>
  );
}
