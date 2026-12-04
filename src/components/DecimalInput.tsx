import { useState } from 'react';

/** A number box that shows its value with a fixed number of decimals ("0.60"). While it has the
 * focus it keeps what is typed (so "0." or "0.5" can be typed); each valid number is sent at once. */
export function DecimalInput({value,change,label,disabled,min=0,max=1,step=.01,digits=2}:{value:number;change:(value:number)=>void;label:string;disabled:boolean;min?:number;max?:number;step?:number;digits?:number}){
  const [typed,setTyped]=useState<string|null>(null);
  return <input type="number" aria-label={label} min={min} max={max} step={step} disabled={disabled} value={typed??value.toFixed(digits)}
    onFocus={()=>setTyped(value.toFixed(digits))} onBlur={()=>setTyped(null)}
    onChange={event=>{setTyped(event.target.value);if(event.target.value!==''&&Number.isFinite(event.target.valueAsNumber))change(event.target.valueAsNumber);}}/>;
}
