import { afterEach, describe, expect, it, vi } from 'vitest';
import { bringClear } from './bringClear';

afterEach(()=>{document.body.innerHTML='';vi.restoreAllMocks();});
/** A page 1000 px tall with a bar of 100 px and a card of `height`. */
function page(height:number,position:string){
  document.body.innerHTML=`<main><section id="card"></section><footer class="studio-action-bar at-foot" style="position:${position}"></footer></main>`;
  const card=document.getElementById('card')!,main=document.querySelector('main')!,bar=document.querySelector('footer')!;
  Object.defineProperty(main,'clientHeight',{value:1000});
  vi.spyOn(card,'getBoundingClientRect').mockReturnValue({height} as DOMRect);vi.spyOn(bar,'getBoundingClientRect').mockReturnValue({height:99.4} as DOMRect);
  card.scrollIntoView=vi.fn();bringClear(card);return card;
}
describe('bringing a card into sight',()=>{
  it('keeps the room of a bar that stays at the foot under it',()=>{
    const card=page(200,'sticky');
    expect(card.style.scrollMarginBottom).toBe('114px');expect(card.scrollIntoView).toHaveBeenCalledWith({block:'nearest'});
  });
  it('puts its top at the top where it does not fit over the bar',()=>{
    expect(page(880,'sticky').scrollIntoView).toHaveBeenCalledWith({block:'start'});
    expect(page(880,'static').scrollIntoView).toHaveBeenCalledWith({block:'nearest'});
  });
  it('takes the bar of its own page where a page not shown stands before it',()=>{
    const place=document.createElement('div');document.body.append(place);
    place.innerHTML='<main><div hidden><footer class="studio-action-bar at-foot" style="position:sticky"></footer></div><div><section></section><footer class="studio-action-bar at-foot" style="position:sticky"></footer></div></main>';
    const card=place.querySelector('section')!,[hidden,shown]=place.querySelectorAll('footer');
    vi.spyOn(hidden,'getBoundingClientRect').mockReturnValue({height:0} as DOMRect);vi.spyOn(shown,'getBoundingClientRect').mockReturnValue({height:86} as DOMRect);
    card.scrollIntoView=vi.fn();bringClear(card);expect(card.style.scrollMarginBottom).toBe('100px');
  });
  it('keeps no room for a bar that ends the page',()=>{expect(page(200,'static').style.scrollMarginBottom).toBe('14px');});
});
