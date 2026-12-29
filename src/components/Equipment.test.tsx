import { useState } from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Equipment } from './Equipment';
import { setLanguage } from '../i18n';
import { askRow } from '../askedRow';
import type { ModelSummary, Project } from '../models';
import { reviewedProject } from '../build/testFixtures';

vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:{validateAssetPath:vi.fn(async(path:string)=>path)}}));
const summary={meshes:[{name:'coat'},{name:'belt'}],bones:['pelvis','hand_R','dmb_own_hand_R','DMB_Breast_L','dmb_secondary_tail_01']} as unknown as ModelSummary;
const from=(equipment:object)=>({...reviewedProject,customization:{...reviewedProject.customization,equipment:{enabled:true,...equipment}}}) as unknown as Project;
let shown:Project;const writes=vi.fn();
function Page({start}:{start:Project}){const [project,setProject]=useState(start);shown=project;return <Equipment project={project} update={next=>{writes(next);setProject(next);}} disabled={false} fail={vi.fn()} summary={summary}/>;}
const sources=()=>shown.customization.equipment!.meshes![0].sources;

describe('Prepared mesh names',()=>{
  const open=(names:string[]=[])=>{writes.mockClear();render(<Page start={from({meshes:[{target:'gun',action:'replace',sources:names}]})}/>);return screen.getByLabelText('Prepared mesh names 1') as HTMLInputElement;};
  it('takes a second name typed after a comma, letter by letter',()=>{
    const box=open(),text='coat, my belt';
    for(let end=1;end<=text.length;end++){fireEvent.change(box,{target:{value:text.slice(0,end)}});expect(box).toHaveValue(text.slice(0,end));}
    expect(sources()).toEqual(['coat','my belt']);
    // The comma and the spaces alone change nothing in the project.
    expect(writes).toHaveBeenCalledTimes('coatmybelt'.length);
  });
  it('shows the saved names again when it is left, and when they change elsewhere',async()=>{
    const box=open(['coat']);
    fireEvent.change(box,{target:{value:'coat ,'}});expect(box).toHaveValue('coat ,');fireEvent.blur(box);expect(box).toHaveValue('coat');
    fireEvent.change(box,{target:{value:'coat,'}});fireEvent.change(screen.getByLabelText('Add prepared mesh 1'),{target:{value:'belt'}});
    expect(box).toHaveValue('coat, belt');expect(sources()).toEqual(['coat','belt']);
  });
});

describe('A message about an attached prop',()=>{
  const prop=(source:string)=>({enabled:true,source,bone:'pelvis'});
  const drawn=()=>act(async()=>{await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(done))));});
  it('brings the prop with that number above the bar at the foot, wherever the page stood',async()=>{
    const box=vi.spyOn(Element.prototype,'getBoundingClientRect').mockImplementation(function(this:Element){const n=Number((this as HTMLElement).dataset?.prop??0);return {top:n?n*300-(document.querySelector('main')?.scrollTop??0):0,height:n?200:0} as DOMRect;});
    try{
      const {container}=render(<main><Page start={from({props:[prop('C:\\a.glb'),{...prop('C:\\b.glb'),enabled:false},prop('C:\\c.glb')]})}/></main>),main=container.querySelector('main')!;
      Object.defineProperty(main,'clientHeight',{value:600});main.style.setProperty('--studio-foot-h','80px');
      await act(async()=>askRow('Attached prop 1 must be rigid geometry without its own skeleton or shape keys.'));await drawn();expect(main.scrollTop).toBe(0);
      await act(async()=>askRow('Choose an existing target bone for attached prop 3.'));await drawn();expect(main.scrollTop).toBe(900-160);
      // The number counts every row, also one that is switched off. A number that is not there, and a message about another thing, move nothing.
      await act(async()=>askRow('Choose an existing target bone for attached prop 9.'));await drawn();await act(async()=>askRow('The garment file is the same as the model file.'));await drawn();expect(main.scrollTop).toBe(740);
    }finally{box.mockRestore();askRow(null);}
  });
});
describe('The bone of an attached prop',()=>{
  const open=(bone:string)=>render(<Page start={from({props:[{enabled:true,source:'C:\\hat.glb',bone}]})}/>);
  const offered=()=>[...(screen.getByLabelText('Attach prop 1 to bone') as HTMLSelectElement).options].map(option=>option.value);
  it('is one of the hero’s: the bones that Prepare model adds are not offered, as a prop on one is refused',()=>{
    open('');expect(offered()).toEqual(['','pelvis','hand_R']);expect(screen.queryByText(/a prop cannot be attached to it/)).toBeNull();
  });
  it('is said to be refused where the project holds an added one, until another is chosen',()=>{
    open('dmb_own_hand_R');expect(offered()).toEqual(['','pelvis','hand_R','dmb_own_hand_R']);
    expect(screen.getByText('Prepare model added the bone dmb_own_hand_R itself, so a prop cannot be attached to it. Choose one of the hero’s own bones.')).toBeVisible();
    fireEvent.change(screen.getByLabelText('Attach prop 1 to bone'),{target:{value:'hand_R'}});
    expect(screen.queryByText(/a prop cannot be attached to it/)).toBeNull();
  });
  it('says it in Chinese',async()=>{
    await act(()=>setLanguage('zh-CN'));
    try{open('dmb_own_hand_R');expect(screen.getByText('骨骼 dmb_own_hand_R 是“准备模型”自行添加的，道具无法附加到它。请选择英雄自带的骨骼。')).toBeVisible();}finally{await act(()=>setLanguage('en'));}
  });
});
