// i18n-area: extras
import { useEffect, useRef, useState } from "react";
import { openFor, PURPOSE_OF_KIND } from "../dialogs";
import { api, basename } from "../api";
import { m, useT } from "../i18n";
import type { ExtraKind } from "./models";
import { specs } from "./models";
import { ExtraIcon } from "./Icons";
import { FILE_GONE, fileIsThere, isFileGone } from "./goneFiles";
import { previewError } from "./media";
import { NOT_A_PICTURE_STATUS, isUnreadablePicture, usePictureChecks } from "./pictureChecks";

/** The page's own refusal (kept English in state, drawn translated); other errors come from the backend. */
const DROP_ONE = m("Drop one replacement file onto the selected asset.");
/** Whole sentences per kind of asset. */
const DROP_HERE: Record<ExtraKind, string> = { icons: m("Drop your icon here"), audio: m("Drop your sound here"), effects: m("Drop your effect here") };
const DIALOG_TITLE: Record<ExtraKind, string> = { icons: m("Choose replacement icon"), audio: m("Choose replacement sound"), effects: m("Choose replacement effect") };
/** The hero's name picture (Select screen): one SVG file, or a PNG the backend traces into one. */
const VECTOR = { sourceKind: "vector_picture", formats: "SVG · PNG", extensions: ["svg", "png"], dropHere: m("Drop your SVG or PNG here"), title: m("Choose the name picture") } as const;
/** Said under the name picture's drop zone when a large PNG was traced at a smaller size. */
const TRACED_SMALLER = m("The PNG is {from} pixels: it was traced at {to} pixels.");

export function ExtraDropzone({
  kind,
  source,
  disabled,
  change,
  vector = false,
}: {
  /** The hero's name picture: an SVG file instead of the kind's own formats. */
  vector?: boolean;
  kind: ExtraKind;
  source: string;
  disabled: boolean;
  change: (path: string) => void;
}) {
  const t = useT();
  const ref = useRef<HTMLDivElement>(null),
    mounted = useRef(true),
    busy = useRef(false);
  const [checking, setChecking] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState<{ from: string; to: string } | null>(null);
  const latest = useRef({ disabled, change });
  latest.current = { disabled, change };
  const spec = vector ? VECTOR : specs[kind];
  // A chosen picture its preview could not read shows that here too, never a tick.
  usePictureChecks();
  const unreadable = kind === "icons" && !vector && Boolean(source) && isUnreadablePicture(source);
  // Nor does a file that is not there now (the page asks: `useGoneFiles`).
  const gone = isFileGone(source);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  async function commit(paths: string[]) {
    if (latest.current.disabled || busy.current) return;
    if (paths.length !== 1) {
      setError(DROP_ONE);
      return;
    }
    busy.current = true;
    setChecking(true);
    setError("");
    setNotice(null);
    try {
      let path = await api.validateAssetPath(paths[0], spec.sourceKind);
      // A PNG name picture is traced once into an SVG the backend keeps; an SVG is taken as it is.
      if (vector && /\.png$/i.test(path)) {
        const traced = await api.namePictureSource(path);
        path = traced.source;
        if (mounted.current && traced.shrunk_from && traced.size)
          setNotice({ from: traced.shrunk_from.join(" × "), to: traced.size.join(" × ") });
      }
      fileIsThere(path);
      if (mounted.current && !latest.current.disabled)
        latest.current.change(path);
    } catch (e) {
      if (mounted.current) setError(previewError(e));
    } finally {
      busy.current = false;
      if (mounted.current) setChecking(false);
    }
  }
  const commitRef = useRef(commit);
  commitRef.current = commit;
  useEffect(() => {
    const node = ref.current;
    const listener = (event: Event) =>
      void commitRef.current((event as CustomEvent<string[]>).detail);
    node?.addEventListener("dmb-file-drop", listener);
    return () => node?.removeEventListener("dmb-file-drop", listener);
  }, []);
  async function browse() {
    try {
      const path = await openFor(PURPOSE_OF_KIND[spec.sourceKind], {
        title: t(vector ? VECTOR.title : DIALOG_TITLE[kind]),
        multiple: false,
        filters: [{ name: spec.formats, extensions: [...spec.extensions] }],
      });
      if (typeof path === "string") await commit([path]);
    } catch (e) {
      if (mounted.current) setError(previewError(e));
    }
  }
  return (
    <div
      className={`extra-dropzone ${source ? "has-source" : ""} ${unreadable || gone ? "unreadable" : ""} ${disabled ? "disabled" : ""}`}
      ref={ref}
      data-native-drop={disabled ? undefined : spec.sourceKind}
    >
      <ExtraIcon name={unreadable || gone ? "warning" : source ? "check" : "upload"} size={26} />
      <strong>
        {checking
          ? t("Checking file…")
          : source
            ? basename(source)
            : t(vector ? VECTOR.dropHere : DROP_HERE[kind])}
      </strong>
      <span>{gone ? t(FILE_GONE) : unreadable ? t(NOT_A_PICTURE_STATUS) : source ? t("Drop another file to replace it") : spec.formats}</span>
      <button
        className="extra-secondary"
        disabled={disabled || checking}
        onClick={() => void browse()}
      >
        <ExtraIcon name="folder" size={16} />
        {source ? t("Change file") : t("Choose file")}
      </button>
      {notice && !error && <p className="hint extra-notice">{t(TRACED_SMALLER, notice)}</p>}
      {error && (
        <p className="extra-error" role="alert">
          {error === DROP_ONE ? t(DROP_ONE) : error}
        </p>
      )}
    </div>
  );
}
