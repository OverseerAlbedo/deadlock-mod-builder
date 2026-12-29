import { useLayoutEffect, useRef } from 'react';

/** Between the message and the bar under it (px). */
const GAP = 12;
/** The passing message at the lower right. While it shows it stands clear above the bar at the foot of the open page: the bar's own
 * place is read before every painted frame, so another page, a scrolled one and a window of another height are followed as they come. */
export function PassingMessage({text}: {text: string}) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const message = box.current;
    if (!message) return;
    // Where the style sheet puts it, before anything is set here.
    const own = parseFloat(getComputedStyle(message).bottom) || 0;
    let frame = 0;
    const place = () => {
      const bar = [...document.querySelectorAll<HTMLElement>('.workspace .studio-action-bar.at-foot')].find(one => one.getClientRects().length)?.getBoundingClientRect();
      const foot = window.innerHeight - own, covers = bar && bar.top < foot + GAP && bar.bottom > foot - message.getBoundingClientRect().height;
      const bottom = covers ? `${Math.round(window.innerHeight - bar.top + GAP)}px` : '';
      if (message.style.bottom !== bottom) message.style.bottom = bottom;
      frame = requestAnimationFrame(place);
    };
    place();
    return () => cancelAnimationFrame(frame);
  }, []);
  return <div ref={box} className="toast" role="status">{text}</div>;
}
