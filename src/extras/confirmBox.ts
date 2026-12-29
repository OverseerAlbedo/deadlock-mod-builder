/** The small box that asks before everything of one kind is removed ("Reset all", "Remove all
 * replacements"). Cancel and Escape close it and give the focus back to the button that opened it. */
import { useRef, useState, type KeyboardEvent } from "react";

export function useConfirmBox() {
  const [open, setOpen] = useState(false);
  /** Set on the button that opens the box. */
  const opener = useRef<HTMLButtonElement>(null);
  const cancel = () => { setOpen(false); opener.current?.focus(); };
  /** Set on the box (or on what holds the box and its button). */
  const onKeyDown = (event: KeyboardEvent) => {
    if (!open || event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    cancel();
  };
  return { open, setOpen, opener, cancel, onKeyDown };
}
