/** The bar at the foot of the page that `element` stands in: pages left open stay in the document unseen, each with its
 * own bar, so the nearest one around the element is taken, never the first of them all. */
function footBar(element:HTMLElement):HTMLElement|null{
  for(let around=element.parentElement;around;around=around.parentElement){
    const bar=around.querySelector<HTMLElement>('.studio-action-bar.at-foot');
    if(bar||around.tagName==='MAIN')return bar;
  }
  return null;
}
/** Scrolls the page so that `element` is seen whole: clear of the bar that stays at the window's foot (`gap` over it), or
 * with its top at the top of the window where it does not fit between them. An element already clear stays where it is. */
export function bringClear(element:HTMLElement,gap=14):void{
  const area=element.closest('main'),bar=footBar(element);
  const foot=bar&&getComputedStyle(bar).position==='sticky'?bar.getBoundingClientRect().height:0;
  element.style.scrollMarginTop=`${gap}px`;element.style.scrollMarginBottom=`${Math.ceil(foot)+gap}px`;
  const fits=!area?.clientHeight||element.getBoundingClientRect().height+foot+2*gap<=area.clientHeight;
  element.scrollIntoView?.({block:fits?'nearest':'start'});
}
