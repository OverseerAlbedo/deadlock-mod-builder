import { useState } from 'react';
import { cleanup,fireEvent,render,screen } from '@testing-library/react';
import { describe,expect,it,vi } from 'vitest';
import { PhysicsBoneChoices } from './PhysicsBoneChoices';
import { physicsGroups,keptPhysicsBones,automaticPhysicsOptions,breastBones,breastMotionOptions,buttBones,buttMotionOptions,namedBreast,namedButt,charmNamed,gunChoiceOptions,hangsFromGun,ownBreastsSuggestion,ownChestBreasts,sidedChest,switchToOwnBreasts,usesGeneratedBreasts,PHYSICS_BINDING_POLICY,CHEST_ANCHOR } from './secondary-bones';
import type { Bone,PreparationOptions } from './models';
import type { Project } from '../models';
import hanging from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/hanging-chains.json';
const physical={policy:PHYSICS_BINDING_POLICY,dynamic_bodies:['saved rigid'],kinematic_bodies:[]};
const bone=(name:string,parent:string|null,physics?:Bone['physics']):Bone=>({name,parent,position:[0,0,0],physics});
const bones=[bone('pelvis',null),bone('head','pelvis'),bone('arm','pelvis',{...physical,dynamic_bodies:[],kinematic_bodies:['fixed collider']}),bone('branchA','pelvis',physical),bone('helperA','branchA'),bone('tipA','helperA',physical),bone('branchB','head',physical),bone('tail_named_without_physics','pelvis')];
const options:PreparationOptions={source_roles:{pelvis:'pelvis',head:'head',upperarm_L:'arm'},target_roles:{pelvis:'hero pelvis',head:'hero head',upperarm_L:'hero arm'},mapping:{branchA:'hero pelvis'},mapping_anchors:{branchA:'pelvis'},reviewed:true};
const weighted=['branchA','tipA','branchB','arm','tail_named_without_physics'];
describe('existing physics rig choices',()=>{
  it('automatically keeps usable named chains without rigid bodies and respects an explicit opt out',()=>{
    const source=[bone('pelvis',null),bone('head','pelvis'),{...bone('hair_root','head'),position:[0,0,4] as [number,number,number]},{...bone('hair_tip','hair_root'),position:[0,0,2] as [number,number,number]},bone('rear_support','pelvis')];
    const weights=['hair_root','hair_tip','rear_support'];
    expect(physicsGroups(source,weights,options).map(g=>g.root)).toEqual(['hair_root']);
    const automatic=automaticPhysicsOptions(source,weights,options);
    expect(automatic).toMatchObject({preserve_physics_bones:true,physics_roots:['hair_root'],automatic_secondary_motion:true});
    expect(automaticPhysicsOptions(source,weights,{...options,preserve_physics_bones:false}).preserve_physics_bones).toBe(false);
    expect(physicsGroups(source.map(b=>({...b,position:[0,0,0]})),weights,options)).toEqual([]);
  });
  it('uses dynamic bindings and ancestry, keeps helpers, and excludes names alone or body-role branches',()=>{
    const groups=physicsGroups(bones,weighted,options);
    expect(groups.map(g=>[g.root,g.target_anchor,g.source_bones])).toEqual([['branchA','hero pelvis',['branchA','helperA','tipA']],['branchB','hero head',['branchB']]]);
    expect(keptPhysicsBones(groups,options).size).toBe(0);
    expect([...keptPhysicsBones(groups,{...options,preserve_physics_bones:true,physics_roots:['branchA']})]).toEqual(['branchA','helperA','tipA']);
    const bodyDynamic=bones.map(b=>b.name==='arm'?{...b,physics:physical}:b);
    expect(physicsGroups(bodyDynamic,weighted,options)).toEqual(groups);
    expect(physicsGroups([...bones,bones[0]],weighted,options)).toEqual([]);
  });
  it('selects all groups on first enable, supports individual review, and retains earlier mapping choices',()=>{
    const changed=vi.fn(),groups=physicsGroups(bones,weighted,options);
    function Harness(){const [value,setValue]=useState(options);return <PhysicsBoneChoices groups={groups} options={value} busy={false} change={change=>{const next={...value,...change};changed(next);setValue(next);}}/>;}
    render(<Harness/>);
    fireEvent.click(screen.getByLabelText('Keep existing physics bones (rig only)'));
    expect(screen.getByText('2 groups selected · 4 bones · 3 weighted bones')).toBeVisible();
    expect(screen.getByText(/Build picks the motion for each part/)).toBeVisible();
    expect(changed.mock.lastCall![0]).toMatchObject({reviewed:false,mapping:options.mapping,mapping_anchors:options.mapping_anchors,physics_roots:['branchA','branchB']});
    fireEvent.click(screen.getByLabelText('branchB · 1 bones → hero head'));
    expect(changed.mock.lastCall![0].physics_roots).toEqual(['branchA']);
    fireEvent.click(screen.getByLabelText('Keep existing physics bones (rig only)'));
    expect(changed.mock.lastCall![0]).toMatchObject({preserve_physics_bones:false,mapping:options.mapping,mapping_anchors:options.mapping_anchors});
    fireEvent.click(screen.getByLabelText('Keep existing physics bones (rig only)'));
    fireEvent.click(screen.getByText('Keep all detected groups'));
    expect(changed.mock.lastCall![0].physics_roots).toEqual(['branchA','branchB']);
    fireEvent.click(screen.getByText('Clear group selection'));
    expect(changed.mock.lastCall![0].physics_roots).toEqual([]);
  });
  it('asks older inspections to refresh without inventing physics from bone names',()=>{
    render(<PhysicsBoneChoices groups={[]} options={{}} change={vi.fn()} busy={false}/>);
    expect(screen.getByLabelText('Keep existing physics bones (rig only)')).toBeDisabled();
    expect(screen.getByText(/press Load and check only again/)).toBeVisible();
  });
});

describe('unnamed and robe moving parts',()=>{
  it('matches the native rule: robes and long hanging chains on the torso, never fingers or short chains',()=>{
    const roles=hanging.roles as PreparationOptions['source_roles'];
    const groups=physicsGroups(hanging.bones as Bone[],hanging.weighted,{source_roles:roles,target_roles:roles});
    expect(groups.map(g=>g.root)).toEqual(hanging.expected_roots);
    expect(groups.find(g=>g.root==='Strap_00')?.source_anchor).toBe('Bip001_Pelvis');
    expect(physicsGroups(hanging.bones as Bone[],hanging.weighted,{source_roles:roles,target_roles:roles,breast_motion:true}).map(g=>g.root)).toEqual(hanging.expected_roots_with_breast_motion);
    expect(breastBones(hanging.bones as Bone[],hanging.weighted,roles!)).toEqual(hanging.breast_bones);
    const renamed=hanging.renamed_breast_bones as Record<string,string>,rename=(n:string)=>renamed[n]??n;
    expect(breastBones((hanging.bones as Bone[]).map(b=>({...b,name:rename(b.name)})),hanging.weighted.map(rename),roles!)).toEqual(hanging.breast_bones.map(rename));
    // Ribbons on the chest are a mirrored pair in front of the chest too, but their names make them ribbons; renamed without a part word they count as breasts.
    const ribbons=hanging.chest_ribbons as Record<string,string>,deco=(n:string)=>ribbons[n]??n;
    expect(Object.keys(ribbons).some(r=>hanging.breast_bones.includes(r))).toBe(false);
    expect(breastBones((hanging.bones as Bone[]).map(b=>({...b,name:deco(b.name)})),hanging.weighted.map(deco),roles!)).toEqual([...hanging.breast_bones,...Object.values(ribbons)].sort());
    // Butts: by name and as a low mirrored pair behind the hips, never breasts, moving only with butt motion on.
    expect(buttBones(hanging.bones as Bone[],hanging.weighted,roles!)).toEqual(hanging.butt_bones);
    expect(physicsGroups(hanging.bones as Bone[],hanging.weighted,{source_roles:roles,target_roles:roles,butt_motion:true}).map(g=>g.root)).toEqual(hanging.expected_roots_with_butt_motion);
    expect(physicsGroups(hanging.bones as Bone[],hanging.weighted,{source_roles:roles,target_roles:roles,butt_motion:false}).map(g=>g.root)).toEqual(hanging.expected_roots);
    // A new model starts with butt motion off.
    expect(automaticPhysicsOptions(hanging.bones as Bone[],hanging.weighted,{source_roles:roles,target_roles:roles}).butt_motion).toBe(false);
    for(const name of hanging.butt_names.butt){expect(namedButt(name)).toBe(true);expect(namedBreast(name)).toBe(false);}
    for(const name of hanging.butt_names.not_butt)expect(namedButt(name)).toBe(false);
  });
  it('turns butt motion on and off on its own, with the butt part type',()=>{
    const roles=hanging.roles as PreparationOptions['source_roles'];
    const base:PreparationOptions={source_roles:roles,target_roles:roles,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Strap_00']};
    const on=buttMotionOptions(hanging.bones as Bone[],hanging.weighted,base,true);
    expect(on).toMatchObject({butt_motion:true,physics_roots:['Strap_00',...hanging.butt_bones],physics_kinds:Object.fromEntries(hanging.butt_bones.map(n=>[n,'butt']))});
    expect(on.breast_motion).toBeUndefined();
    const off=buttMotionOptions(hanging.bones as Bone[],hanging.weighted,on,false);
    expect(off).toMatchObject({butt_motion:false,physics_roots:['Strap_00'],physics_kinds:{}});
  });
  it('adds groups detected for the first time to an automatic project but never re-adds one you left off',()=>{
    const roles=hanging.roles as PreparationOptions['source_roles'];
    const saved:PreparationOptions={source_roles:roles,target_roles:roles,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Strap_00']};
    expect(automaticPhysicsOptions(hanging.bones as Bone[],hanging.weighted,saved).physics_roots).toEqual(['Strap_00',...hanging.expected_roots.filter(r=>r!=='Strap_00')]);
    const declined={...saved,physics_offered:hanging.expected_roots};
    expect(automaticPhysicsOptions(hanging.bones as Bone[],hanging.weighted,declined).physics_roots).toEqual(['Strap_00']);
    expect(automaticPhysicsOptions(hanging.bones as Bone[],hanging.weighted,{...saved,automatic_secondary_motion:false}).physics_roots).toEqual(['Strap_00']);
  });
});

describe('gun charms',()=>{
  const roles=hanging.roles as PreparationOptions['source_roles'],bones=hanging.bones as Bone[],gun=hanging.gun;
  const fresh:PreparationOptions={source_roles:roles,target_roles:roles};
  it('matches the native rule: chains hanging from the gun move, gun parts and parts on the hand do not',()=>{
    const groups=physicsGroups(bones,hanging.weighted,fresh);
    expect(groups.filter(g=>hangsFromGun(g.root,bones,roles!,gun)).map(g=>g.root)).toEqual(hanging.gun_charm_roots);
    expect(groups.find(g=>g.root==='Pistol_Link_00')?.source_bones).toEqual(['Pistol_Link_00','Pistol_Link_01','Pistol_Link_02']);
    expect(groups.flatMap(g=>g.source_bones).some(b=>/^(Pistol_Slide|Pistol_Mag|Pistol_Fin|Glove_Tag)/.test(b))).toBe(false);
    // Without the inspection's gun marks only named charms move.
    const unmarked=bones.map(b=>{const copy={...b};delete copy.weapon;return copy;});
    expect(physicsGroups(unmarked,hanging.weighted,fresh).map(g=>g.root)).toEqual(hanging.expected_roots.filter(r=>!hanging.gun_charm_roots.includes(r)));
    expect(charmNamed('Key_Chain_00')&&charmNamed('キーホルダー')&&!charmNamed('Keystone')).toBe(true);
  });
  it('gives gun charms the charm part type on a new model and keeps other part types',()=>{
    const next=automaticPhysicsOptions(bones,hanging.weighted,fresh);
    expect(next.physics_roots).toEqual(hanging.expected_roots);
    expect(next.physics_kinds).toEqual({Pistol_Link_00:'charm',Pistol_Strap_00:'charm'});
    expect(automaticPhysicsOptions(bones,hanging.weighted,{...fresh,physics_kinds:{Pistol_Strap_00:'cloth'}}).physics_kinds).toEqual({Pistol_Link_00:'charm',Pistol_Strap_00:'cloth'});
  });
  it('leaves gun charms out with the gun and offers them again when the gun comes back',()=>{
    const kept={...automaticPhysicsOptions(bones,hanging.weighted,fresh),weapon:{enabled:true,action:'replace' as const,objects:[gun]}};
    const out=gunChoiceOptions(bones,hanging.weighted,kept,{weapon:{...kept.weapon,action:'remove'}});
    expect(out.physics_roots).toEqual(hanging.expected_roots.filter(r=>!hanging.gun_charm_roots.includes(r)));
    const removed={...kept,...out};
    expect(physicsGroups(bones,hanging.weighted,removed).map(g=>g.root)).toEqual(out.physics_roots);
    expect(gunChoiceOptions(bones,hanging.weighted,removed,{weapon:{...kept.weapon,action:'keep'}}).physics_roots).toEqual([...out.physics_roots!,...hanging.gun_charm_roots]);
    // Changing the fit only does not touch the moving parts.
    expect(gunChoiceOptions(bones,hanging.weighted,kept,{weapon:{...kept.weapon,roll:15}})).toEqual({weapon:{...kept.weapon,roll:15}});
  });
  it('shows charms on a replaced gun hanging from the fitted gun',()=>{
    const options={...automaticPhysicsOptions(bones,hanging.weighted,fresh),weapon:{enabled:true,action:'replace' as const,objects:[gun]}};
    const groups=physicsGroups(bones,hanging.weighted,options);
    render(<PhysicsBoneChoices groups={groups} gunParts={hanging.gun_charm_roots} options={options} change={vi.fn()} busy={false}/>);
    expect(screen.getByLabelText('Pistol_Link_00 · 3 bones → the fitted gun')).toBeChecked();
    expect(screen.getByLabelText('Key_Chain_00 · 2 bones → Bip001_L_Hand')).toBeChecked();
    expect(screen.getByText(/Gun charms: Pistol_Link_00, Pistol_Strap_00 hang from the gun. They keep their own bones on the fitted gun/)).toBeVisible();
  });
});

describe('optional breast motion',()=>{
  const roles=hanging.roles as PreparationOptions['source_roles'];
  const base:PreparationOptions={source_roles:roles,target_roles:roles,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Strap_00']};
  it('is off by default and adds or removes only the breast groups with the breast part type',()=>{
    expect(automaticPhysicsOptions(hanging.bones as Bone[],hanging.weighted,{source_roles:roles,target_roles:roles}).physics_roots).not.toContain('Bone_Breast_L_00');
    const on=breastMotionOptions(hanging.bones as Bone[],hanging.weighted,base,true);
    expect(on).toMatchObject({breast_motion:true,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Strap_00','Bone_Breast_L_00','Bone_Breast_R_00','lPectoral','rPectoral'],physics_kinds:{Bone_Breast_L_00:'breast',Bone_Breast_R_00:'breast',lPectoral:'breast',rPectoral:'breast'}});
    const off=breastMotionOptions(hanging.bones as Bone[],hanging.weighted,on,false);
    expect(off).toMatchObject({breast_motion:false,physics_roots:['Strap_00'],physics_kinds:{}});
    expect(physicsGroups(hanging.bones as Bone[],hanging.weighted,off).map(g=>g.root)).toEqual(hanging.expected_roots);
  });
  it('offers breast motion with or without breast bones and explains each state',()=>{
    const toggle=vi.fn();
    render(<PhysicsBoneChoices groups={[]} options={base} change={vi.fn()} busy={false} breasts={{count:2,toggle}}/>);
    fireEvent.click(screen.getByLabelText('Keep or add breast bones (for breast motion)'));
    expect(toggle).toHaveBeenCalledWith(true);
    expect(screen.getByText(/2 breast bones were found; they follow the chest/)).toBeVisible();
    cleanup();
    render(<PhysicsBoneChoices groups={[]} options={base} change={vi.fn()} busy={false} breasts={{count:0,toggle}}/>);
    expect(screen.getByText(/turning this on adds them where the chest has breasts/)).toBeVisible();
    cleanup();
    const reinspect=vi.fn();
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:0,toggle,reinspect}}/>);
    fireEvent.click(screen.getByRole('button',{name:'Inspect again to add breast bones'}));
    expect(reinspect).toHaveBeenCalled();
    cleanup();
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:0,toggle,result:{status:'flat',reason:'The chest is too flat for breast motion.'}}}/>);
    expect(screen.getByText(/No breast bones were added: The chest is too flat/)).toBeVisible();
    expect(screen.queryByRole('button',{name:'Inspect again to add breast bones'})).toBeNull();
    cleanup();
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:2,toggle,added:true}}/>);
    expect(screen.getByText(/Breast bones were added where the chest has breasts. Turn the bounce on or off/)).toBeVisible();
  });
  it('returns added breast bones to the chest when breast motion is turned off',()=>{
    const bones=[...hanging.bones as Bone[],{name:'DMB_Breast_L',parent:'Bip001_Spine1',position:[0.05,-0.03,1.23]},{name:'DMB_Breast_R',parent:'Bip001_Spine1',position:[-0.05,-0.03,1.23]}] as Bone[];
    const off=breastMotionOptions(bones,[...hanging.weighted,'DMB_Breast_L','DMB_Breast_R'],{...base,target_roles:{chest:'spine_3'}},false);
    expect(off.mapping).toMatchObject({DMB_Breast_L:'spine_3',DMB_Breast_R:'spine_3'});
  });
});

describe('long pieces hanging from the shoulder (the chest anchor)',()=>{
  const rig=hanging.chest_anchor,source=rig.bones as Bone[],roles=rig.roles as PreparationOptions['source_roles'],targets=rig.target_roles as PreparationOptions['target_roles'];
  const anchors=(groups:ReturnType<typeof physicsGroups>)=>Object.fromEntries(groups.map(g=>[g.root,g.source_anchor]));
  it('matches the native rule: carried by the chest only when switched on and the model has a chest role',()=>{
    expect(CHEST_ANCHOR).toBe(true);
    const options={source_roles:roles,target_roles:targets};
    expect(anchors(physicsGroups(source,rig.weighted,options,false))).toEqual(rig.source_anchors_off);
    const on=physicsGroups(source,rig.weighted,options,true);
    expect(anchors(on)).toEqual(rig.source_anchors_on);
    expect(anchors(physicsGroups(source,rig.weighted,options))).toEqual(rig.source_anchors_on);
    for(const g of on){const role=Object.keys(roles!).find(k=>roles![k as keyof typeof roles]===g.source_anchor) as keyof typeof targets;expect(g.target_anchor).toBe(targets![role]);}
    const noChest={...roles};delete noChest.chest;
    expect(anchors(physicsGroups(source,rig.weighted,{source_roles:noChest,target_roles:targets},true))).toEqual(rig.source_anchors_off);
  });
});

describe('breasts named in pinyin with a branch of surface bones',()=>{
  const rig=hanging.branched_breasts,roles=rig.roles as PreparationOptions['source_roles'],source=rig.bones as Bone[];
  it('matches the native rule: pinyin names, eight-bone breast groups, never a carrier of other parts',()=>{
    for(const name of hanging.breast_names.breast){expect(namedBreast(name)).toBe(true);expect(namedButt(name)).toBe(false);}
    for(const name of hanging.breast_names.not_breast)expect(namedBreast(name)).toBe(false);
    expect(breastBones(source,rig.weighted,roles!)).toEqual(rig.breast_bones);
    expect(physicsGroups(source,rig.weighted,{source_roles:roles,target_roles:roles}).map(g=>g.root)).toEqual(rig.expected_roots);
    expect(physicsGroups(source,rig.weighted,{source_roles:roles,target_roles:roles,breast_motion:false}).map(g=>g.root)).toEqual(rig.expected_roots);
    const moving=physicsGroups(source,rig.weighted,{source_roles:roles,target_roles:roles,breast_motion:true});
    expect(moving.map(g=>g.root)).toEqual(rig.expected_roots_with_breast_motion);
    expect(moving.every(g=>g.source_anchor==='chest'&&g.source_bones.length===rig.branch_bones&&g.weighted_bones.length===rig.branch_bones)).toBe(true);
    const renamed=(map:Record<string,string>)=>{const r=(n:string)=>map[n]??n;return breastBones(source.map(b=>({...b,name:r(b.name),parent:b.parent===null?null:r(b.parent)})),rig.weighted.map(r),roles!);};
    expect(renamed(rig.decorated)).toEqual(rig.decorated_breast_bones);
    expect(renamed(rig.foreign)).toEqual(rig.foreign_breast_bones);
    expect(renamed(rig.unnamed)).toEqual(rig.unnamed_breast_bones);
  });
  it('keeps them with the breast part type when breast motion is turned on, and adds them to a project that already had it on',()=>{
    const on=breastMotionOptions(source,rig.weighted,{source_roles:roles,target_roles:roles},true);
    expect(on).toMatchObject({breast_motion:true,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:rig.breast_bones,physics_kinds:{"Xiongbu.L":'breast',"Xiongbu.R":'breast'}});
    // A project saved before the names were recognised: breast motion on, the earlier groups offered and kept.
    const saved:PreparationOptions={source_roles:roles,target_roles:roles,breast_motion:true,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:[],physics_offered:[]};
    expect(automaticPhysicsOptions(source,rig.weighted,saved).physics_roots).toEqual(rig.breast_bones);
  });
});

describe('breast bones named Chest_L and Chest_R',()=>{
  const sided=hanging.sided_chest,roles=hanging.roles as PreparationOptions['source_roles'];
  const renamed=sided.renamed as Record<string,string>,rename=(n:string)=>renamed[n]??n;
  /** The main rig with its breast bones renamed and moved to `y` beside the chest bone (as tests/secondary_bones.rs). */
  const rig=(y:number,physics?:Bone['physics'])=>(hanging.bones as Bone[]).map(b=>renamed[b.name]?{...b,name:rename(b.name),position:[b.position[0],y,b.position[2]] as Bone['position'],...(physics?{physics}:{})}:b);
  const weighted=hanging.weighted.map(rename);
  const base:PreparationOptions={source_roles:roles,target_roles:roles,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Strap_00']};
  it('matches the native rule: a sided chest pair on the chest wall is breasts, never one behind the chest bone or a name alone',()=>{
    for(const name of sided.names.chest){expect(sidedChest(name)).toBe(true);expect(namedBreast(name)).toBe(false);}
    for(const name of sided.names.not_chest)expect(sidedChest(name)).toBe(false);
    expect(breastBones(rig(sided.in_front_y),weighted,roles!)).toEqual(sided.breast_bones_in_front);
    expect(ownChestBreasts(rig(sided.in_front_y),weighted,roles!)).toEqual(sided.own_chest_breasts_in_front);
    expect(breastBones(rig(sided.behind_y),weighted,roles!)).toEqual(sided.breast_bones_behind);
    expect(ownChestBreasts(rig(sided.behind_y),weighted,roles!)).toEqual([]);
  });
  it('types a kept pair as breasts with breast motion on, however it was kept, and never over a chosen type',()=>{
    const bones=rig(sided.in_front_y);
    // The breast motion switch.
    const on=breastMotionOptions(bones,weighted,base,true);
    expect(on.physics_kinds).toMatchObject({Chest_L:'breast',Chest_R:'breast'});
    // A pair with rigid bodies is a group already; ticked on Moving parts and checked again.
    const offered=(bones:Bone[],o:PreparationOptions)=>physicsGroups(bones,weighted,o).map(g=>g.root);
    const tickedOptions:PreparationOptions={...base,breast_motion:true,physics_roots:['Strap_00','Chest_L','Chest_R']};
    const ticked=automaticPhysicsOptions(rig(sided.in_front_y,physical),weighted,{...tickedOptions,physics_offered:offered(rig(sided.in_front_y,physical),tickedOptions)});
    expect(ticked.physics_kinds).toEqual({Chest_L:'breast',Chest_R:'breast'});
    const chosen=automaticPhysicsOptions(bones,weighted,{...tickedOptions,physics_offered:offered(bones,tickedOptions),physics_kinds:{Chest_L:'cloth'}});
    expect(chosen.physics_kinds).toEqual({Chest_L:'cloth',Chest_R:'breast'});
    // Breast motion off: kept with source physics, not typed.
    const offOptions:PreparationOptions={...base,breast_motion:false};
    const off=automaticPhysicsOptions(rig(sided.in_front_y,physical),weighted,{...offOptions,physics_offered:offered(rig(sided.in_front_y,physical),offOptions)});
    expect(off.physics_kinds).toBeUndefined();
    // An unnamed pair keeps its earlier behaviour: no type of its own on a check.
    const unnamedOptions:PreparationOptions={...base,breast_motion:true,physics_roots:['Strap_00','Bone_Breast_L_00']};
    const unnamed=automaticPhysicsOptions(hanging.bones as Bone[],hanging.weighted,{...unnamedOptions,physics_offered:physicsGroups(hanging.bones as Bone[],hanging.weighted,unnamedOptions).map(g=>g.root)});
    expect(unnamed.physics_kinds).toBeUndefined();
  });
  it('leaves a project that uses the added breast bones as it is and suggests the own pair instead',()=>{
    const bones=[...rig(sided.in_front_y),{name:'DMB_Breast_L',parent:'Bip001_Spine1',position:[0.05,-0.03,1.2]},{name:'DMB_Breast_R',parent:'Bip001_Spine1',position:[-0.05,-0.03,1.2]}] as Bone[];
    const all=[...weighted,'DMB_Breast_L','DMB_Breast_R'];
    // Without rigid bodies the own pair was never offered: a check does not keep it by itself.
    const kept:PreparationOptions={...base,breast_motion:true,physics_roots:['Strap_00','DMB_Breast_L','DMB_Breast_R']};
    const saved:PreparationOptions={...kept,physics_offered:physicsGroups(bones,all,kept).map(g=>g.root).filter(root=>!root.startsWith('Chest_'))};
    expect(saved.physics_offered).toEqual(expect.arrayContaining(['DMB_Breast_L','DMB_Breast_R']));
    expect(usesGeneratedBreasts(saved)).toBe(true);
    expect(automaticPhysicsOptions(bones,all,saved)).toEqual(saved);
    expect(ownBreastsSuggestion(bones,all,saved)).toEqual(['Chest_L','Chest_R']);
    expect(ownBreastsSuggestion(bones,all,{...saved,physics_roots:['Strap_00','Chest_L','Chest_R']})).toEqual([]);
    expect(ownBreastsSuggestion(rig(sided.behind_y),weighted,saved)).toEqual([]);
    // Switched to the own pair, a check or role change with the inspection made before the switch (which still has the
    // added bones) never keeps the added bones again.
    const switched=switchToOwnBreasts({preparation_options:saved,customization:{}} as unknown as Project,['Chest_L','Chest_R']).preparation_options as PreparationOptions;
    expect(switched.physics_roots).toEqual(['Strap_00','Chest_L','Chest_R']);
    expect(automaticPhysicsOptions(bones,all,switched).physics_roots).toEqual(['Strap_00','Chest_L','Chest_R']);
    // A new model with such a pair keeps it like any detected breasts.
    const fresh=breastMotionOptions(rig(sided.in_front_y),weighted,{source_roles:roles,target_roles:roles},true);
    expect(fresh.physics_roots).toEqual(expect.arrayContaining(['Chest_L','Chest_R']));
  });
  it('switches to the own pair in one write, carrying the Physics page choices of the added bones',()=>{
    const project={preparation_options:{source_roles:roles,breast_motion:true,preserve_physics_bones:true,automatic_secondary_motion:true,reviewed:true,
      physics_roots:['Hair_0','DMB_Breast_L','DMB_Breast_R','Butt_L'],physics_offered:['Hair_0','Chest_L','Chest_R','DMB_Breast_L','DMB_Breast_R','Butt_L'],
      mapping:{Chest_L:'spine_3',DMB_Breast_L:'spine_3',DMB_Breast_R:'spine_3',Hair_2:'head'},mapping_anchors:{DMB_Breast_L:'Bip001_Spine1',Hair_2:'Bip001_Head'}},
      customization:{enabled:true,secondary_motion:{enabled:true,preset:'automatic',roots:['Hair_0','DMB_Breast_L','DMB_Breast_R'],profiles:{DMB_Breast_L:'soft',DMB_Breast_R:'soft',Butt_L:'soft'},part_kinds:{DMB_Breast_R:'breast'},tuning:{breast:{swing:1}}}}} as unknown as Project;
    const next=switchToOwnBreasts(project,['Chest_L','Chest_R']),o=next.preparation_options as PreparationOptions;
    expect(o.physics_roots).toEqual(['Hair_0','Chest_L','Chest_R','Butt_L']);
    expect(o.physics_offered).toEqual(['Hair_0','Chest_L','Chest_R','Butt_L']);
    expect(o.physics_kinds).toEqual({Chest_L:'breast',Chest_R:'breast'});
    expect(o.mapping).toEqual({Chest_L:'spine_3',Hair_2:'head'});
    expect(o.mapping_anchors).toEqual({Hair_2:'Bip001_Head'});
    expect(o.reviewed).toBe(false);
    expect(usesGeneratedBreasts(o)).toBe(false);
    expect(next.customization.secondary_motion).toEqual({enabled:true,preset:'automatic',roots:['Hair_0','Chest_L','Chest_R'],profiles:{Chest_L:'soft',Chest_R:'soft',Butt_L:'soft'},part_kinds:{Chest_R:'breast'},tuning:{breast:{swing:1}}});
    expect(project.preparation_options.physics_roots).toEqual(['Hair_0','DMB_Breast_L','DMB_Breast_R','Butt_L']);
  });
});

describe('kept bones count and the gun choice',()=>{
  const roles=hanging.roles as PreparationOptions['source_roles'],bones=hanging.bones as Bone[],gun=hanging.gun;
  const base:PreparationOptions={source_roles:roles,target_roles:roles};
  const kept={...automaticPhysicsOptions(bones,hanging.weighted,base),weapon:{enabled:true,action:'replace' as const,objects:[gun]}};
  const count=(options:PreparationOptions)=>keptPhysicsBones(physicsGroups(bones,hanging.weighted,options),options).size;
  it('counts the charms of a gun that is left out as no kept bones, and of a replaced gun as kept',()=>{
    const charmBones=physicsGroups(bones,hanging.weighted,kept).filter(g=>hanging.gun_charm_roots.includes(g.root)).flatMap(g=>g.source_bones).length;
    expect(charmBones).toBeGreaterThan(0);
    const removed={...kept,weapon:{...kept.weapon,action:'remove' as const}};
    expect(count(kept)-count(removed)).toBe(charmBones);
    // Saved roots that a left-out gun hides do not count either, whatever the stored list says.
    expect(removed.physics_roots).toEqual(kept.physics_roots);
  });
});
