import { useState } from 'react';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn(),discoverWeaponModels:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
// The real Joint check view around an empty scene: no canvas, no weights.
vi.mock('@react-three/fiber',async original=>({...await original<typeof import('@react-three/fiber')>(),Canvas:()=><div/>}));
vi.mock('../preview/skinning',async original=>{const {Group}=await import('three');return {...await original<typeof import('../preview/skinning')>(),exactGltfLoader:()=>({loader:{parseAsync:async()=>({scene:new Group(),animations:[]})},dispose:()=>undefined})};});
vi.mock('./mapping-motion',()=>({MappingMotion:class{bones=new Map();gltf={scene:null};pose(){return {message:'posed'};}bendPreserved(){return {message:'bent'};}point(){return null;}preserved(){return [];}dispose(){}}}));
vi.mock('./mapping-checks',()=>({checkMapping:async()=>({cases:[{label:'Right knee',role:'shin_R',axis:'X',degrees:-45,moved:3,finite:true,severeEdges:0}],sampledVertices:1,sampledEdges:1})}));
vi.mock('./boneHighlight',async original=>({...await original<typeof import('./boneHighlight')>(),BoneHighlight:class{show(){return {found:true,moved:3};}dispose(){}}}));
vi.mock('../preview/gltf-packet',async original=>({...await original<typeof import('../preview/gltf-packet')>(),decodeGltfPreview:()=>({glb:new ArrayBuffer(0),metadata:{source_sha256:'a'.repeat(64),warnings:[]}})}));

const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);native.previewSource.mockResolvedValue(new ArrayBuffer(0));native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.discoverWeaponModels.mockResolvedValue([]);});

describe('A bone selected in Joint matches',()=>{
  it('stays selected, with its label, through every movement',async()=>{
    const bone=sourceFixture.inspection.weighted_bones[0];
    render(<Harness/>);
    fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('button',{name:'Load model for mapping review'}));
    fireEvent.click(screen.getByRole('tab',{name:/Joint matches/}));
    fireEvent.click(screen.getByRole('button',{name:/^All \d+$/}));fireEvent.click(screen.getByRole('button',{name:`Show bone ${bone}`}));
    const moves=await screen.findByRole('group',{name:'Mapping movement tests'});
    // The automatic checks run first (they start a moment after the view); their table then shows.
    const table=await waitFor(()=>{const found=document.querySelector<HTMLElement>('.mapping-checks-table');expect(found).not.toBeNull();expect(moves).toBeEnabled();return found!;});
    const selected=()=>{expect(within(screen.getByRole('group',{name:'Selected bone on the model'})).getByText(bone)).toBeInTheDocument();expect(document.querySelector('.mapping-bone')).toHaveTextContent(`Selected weighted bone: ${bone}`);};
    selected();
    for(const name of ['Turn head','Left arm','Right arm','Left knee','Right knee','Rest pose']){
      const button=within(moves).getByRole('button',{name});
      fireEvent.click(button);expect(button).toHaveAttribute('aria-pressed','true');selected();
    }
    // A movement chosen from the table of the automatic checks keeps it too.
    fireEvent.click(within(table).getByText('Right knee'));selected();
  });
});
