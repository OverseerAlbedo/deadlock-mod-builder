import { useState } from 'react';
import { cleanup,fireEvent,render,screen } from '@testing-library/react';
import { describe,expect,it,vi } from 'vitest';
import { PhysicsBoneChoices } from './PhysicsBoneChoices';
import { chestPairBones,heldBreastRoots,movingBreasts,stillBreastBones,physicsGroups,keptPhysicsBones,automaticPhysicsOptions,breastBones,breastMotionOptions,buttBones,buttMotionOptions,namedBreast,namedButt,charmNamed,gunChoiceOptions,hangsFromGun,ownBreastsSuggestion,ownChestBreasts,sidedChest,switchToOwnBreasts,usesGeneratedBreasts,PHYSICS_BINDING_POLICY,CHEST_ANCHOR,WIDER_DETECTION,DRAPE_FANS,drapeFans,digitNamed,everydayDigitNamed } from './secondary-bones';
import type { Bone,PreparationOptions } from './models';
import { keepDetectedGroups,motionForKept,undetectedRoots } from './savedChoices';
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
    expect(screen.getByText(/2 breast bones were found; they do not bounce/)).toBeVisible();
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
    cleanup();
    // A pair found that no rule moves: the hint counts only the bones that move, and says when none does.
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:2,moving:0,toggle,result:{status:'present',reason:'this rig already has breast bones (Breast_L, Breast_R).'}}}/>);
    expect(screen.getByText('The chest pair that was found is not a part that can move, so Breast motion changes nothing for this model.')).toBeVisible();
    expect(screen.queryByText(/Kept:/)).toBeNull();
    expect(screen.getByText('Chest pair found')).toHaveClass('found');
    cleanup();
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:3,moving:2,toggle}}/>);
    expect(screen.getByText(/Kept: 2 breast bones\./)).toBeVisible();
  });
  it('holds a chest pair with the rig’s own physics still while Breast motion is off or unset, and keeps it with it on',()=>{
    const own=(hanging.bones as Bone[]).map(b=>hanging.breast_bones.includes(b.name)?{...b,physics:physical}:b);
    const fresh:PreparationOptions={source_roles:roles,target_roles:roles};
    // No choice saved (a project from before the choice): the pair follows the chest too.
    expect((automaticPhysicsOptions(own,hanging.weighted,fresh).physics_roots??[]).filter(root=>hanging.breast_bones.includes(root))).toEqual([]);
    // On: kept as moving parts.
    expect(physicsGroups(own,hanging.weighted,{...fresh,breast_motion:true}).map(g=>g.root)).toEqual(expect.arrayContaining(hanging.breast_bones));
    // Off, as a new model starts with Breast motion for new models off: the pair follows the chest.
    const off=automaticPhysicsOptions(own,hanging.weighted,{...fresh,breast_motion:false});
    expect((off.physics_roots??[]).filter(root=>hanging.breast_bones.includes(root))).toEqual([]);
    expect(off.breast_motion).toBe(false);
  });
  it('says next to the switch whether the check found a chest pair, in green or red',()=>{
    const toggle=vi.fn();
    render(<PhysicsBoneChoices groups={[]} options={base} change={vi.fn()} busy={false} breasts={{count:2,toggle}}/>);
    expect(screen.getByText('Chest pair found')).toHaveClass('chest-pair-notice','found');
    expect(screen.queryByText(/No chest pair found/)).toBeNull();
    cleanup();
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:2,toggle,added:true}}/>);
    expect(screen.getByText('Chest pair found')).toHaveClass('found');
    cleanup();
    for(const chosen of [base,{...base,breast_motion:true}]){
      render(<PhysicsBoneChoices groups={[]} options={chosen} change={vi.fn()} busy={false} breasts={{count:0,toggle,reinspect:vi.fn()}}/>);
      expect(screen.getByText('No chest pair found')).toHaveClass('chest-pair-notice','none');
      cleanup();
    }
    // On, and the check could add none: the switch does nothing for this model.
    render(<PhysicsBoneChoices groups={[]} options={{...base,breast_motion:true}} change={vi.fn()} busy={false} breasts={{count:0,toggle,result:{status:'flat',reason:'The chest is too flat for breast motion.'}}}/>);
    expect(screen.getByText('No chest pair found: this does nothing for this model')).toHaveClass('none');
  });
  it('returns added breast bones to the chest when breast motion is turned off',()=>{
    const bones=[...hanging.bones as Bone[],{name:'DMB_Breast_L',parent:'Bip001_Spine1',position:[0.05,-0.03,1.23]},{name:'DMB_Breast_R',parent:'Bip001_Spine1',position:[-0.05,-0.03,1.23]}] as Bone[];
    const off=breastMotionOptions(bones,[...hanging.weighted,'DMB_Breast_L','DMB_Breast_R'],{...base,target_roles:{chest:'spine_3'}},false);
    expect(off.mapping).toMatchObject({DMB_Breast_L:'spine_3',DMB_Breast_R:'spine_3'});
  });
});

describe('Breast motion off or unset keeps every breast bone still (the same fixture case as tests/still_breasts.rs)',()=>{
  const sorted=(a:string[])=>[...a].sort();
  const with_=(rig:{bones:unknown[]},physics:string[])=>(rig.bones as Bone[]).map(b=>physics.includes(b.name)?{...b,physics:physical}:b);
  const groupsOf=(rig:{bones:unknown[];weighted:string[];roles:Record<string,string>},physics:string[],breasts:boolean|undefined,wider:boolean)=>
    physicsGroups(with_(rig,physics),rig.weighted,{source_roles:rig.roles,target_roles:rig.roles,...(breasts===undefined?{}:{breast_motion:breasts})},true,wider);
  const still=hanging.still_breasts;
  it('a breast pair with the rig’s own physics on a joint of its own moves only with Breast motion on',()=>{
    expect(stillBreastBones(with_(still,still.physics),still.weighted,still.roles)).toEqual(still.still_bones);
    expect(chestPairBones(still.bones as Bone[],still.weighted,still.roles)).toEqual(still.chest_pair_bones);
    for(const wider of [false,true]){
      for(const breasts of [undefined,false]){
        const found=groupsOf(still,still.physics,breasts,wider);
        expect(sorted(found.map(g=>g.root))).toEqual(still.roots_off);
        expect(found.some(g=>g.source_bones.some(b=>still.still_bones.includes(b)))).toBe(false);
      }
      expect(sorted(groupsOf(still,still.physics,true,wider).map(g=>g.root))).toEqual(still.roots_on);
    }
    // The joint without rigid bodies of its own: the pair itself moves with Breast motion on.
    const plain=still.physics.filter(n=>n!=='FrontJoint');
    expect(sorted(groupsOf(still,plain,undefined,true).map(g=>g.root))).toEqual(still.roots_off);
    expect(groupsOf(still,plain,true,true).map(g=>g.root)).toEqual(expect.arrayContaining(['左胸','右胸']));
  });
  it('pairs either setting of the wider detection takes stay still, also with rigid bodies',()=>{
    const wide=hanging.wider_detection,off=wide.breast_bones_off;
    expect(stillBreastBones(with_(wide,off),wide.weighted,wide.roles)).toEqual(expect.arrayContaining([...off,...wide.breast_bones_on]));
    for(const wider of [false,true])for(const breasts of [undefined,false]){
      expect(groupsOf(wide,off,breasts,wider).some(g=>g.source_bones.some(b=>off.includes(b)||wide.breast_bones_on.includes(b)))).toBe(false);
    }
    expect(groupsOf(wide,off,true,true).map(g=>g.root)).toEqual(expect.arrayContaining(off));
  });
  it('turning Breast motion on brings back a pair kept only by the rig’s own physics, and off drops it',()=>{
    const bones=with_(still,still.physics),base:PreparationOptions={source_roles:still.roles,target_roles:still.roles,preserve_physics_bones:true,physics_roots:['胸布.L']};
    const on=breastMotionOptions(bones,still.weighted,base,true);
    expect(sorted(on.physics_roots??[])).toEqual(still.roots_on);
    expect(on.physics_kinds).toEqual({FrontJoint:'breast'});
    const off=breastMotionOptions(bones,still.weighted,on,false);
    expect(off.physics_roots).toEqual(['胸布.L']);
    expect(off.breast_motion).toBe(false);
  });
  it('a new model whose only moving part is a chest pair keeps nothing with Breast motion off, as a model without moving parts',()=>{
    const pairOnly=(still.bones as Bone[]).filter(b=>!['胸布.L','胸布先.L','Sash.L','Sash.L_1','Sash.L_2'].includes(b.name));
    const bones=pairOnly.map(b=>still.physics.includes(b.name)?{...b,physics:physical}:b);
    const weighted=still.weighted.filter(n=>bones.some(b=>b.name===n));
    const fresh=automaticPhysicsOptions(bones,weighted,{source_roles:still.roles,target_roles:still.roles,breast_motion:false});
    expect(fresh.physics_roots).toBeUndefined();
    expect(fresh.preserve_physics_bones).toBeUndefined();
    expect(fresh.automatic_secondary_motion).toBeUndefined();
    // With Breast motion on the pair is a moving part (the bones that would move).
    expect(movingBreasts(bones,weighted,{source_roles:still.roles,target_roles:still.roles})).toEqual(['FrontJoint']);
  });
  it('does not report saved breast groups as no longer detected while Breast motion is off or unset',()=>{
    const bones=with_(still,still.physics);
    for(const breasts of [undefined,false]){
      const options:PreparationOptions={source_roles:still.roles,target_roles:still.roles,preserve_physics_bones:true,physics_roots:still.roots_on,...(breasts===undefined?{}:{breast_motion:breasts})};
      const groups=physicsGroups(bones,still.weighted,options);
      expect(heldBreastRoots(bones,still.weighted,options)).toEqual(['FrontJoint']);
      expect(undetectedRoots(groups,options,heldBreastRoots(bones,still.weighted,options))).toEqual([]);
      expect(undetectedRoots(groups,options)).toEqual(['FrontJoint']);
    }
    expect(heldBreastRoots(bones,still.weighted,{source_roles:still.roles,physics_roots:still.roots_on,breast_motion:true})).toEqual([]);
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

describe('the wider moving-part detection (switched on)',()=>{
  const rig=hanging.wider_detection,source=rig.bones as Bone[],roles=rig.roles as PreparationOptions['source_roles'];
  const options={source_roles:roles,target_roles:roles};
  const roots=(wider:boolean,bones=source)=>physicsGroups(bones,rig.weighted,options,CHEST_ANCHOR,wider).map(g=>g.root);
  it('matches the native rule: limb pieces, side pieces, shared joints, coat and sleeve, and the real breasts only when switched on',()=>{
    expect(WIDER_DETECTION).toBe(true);
    expect(physicsGroups(source,rig.weighted,options).map(g=>g.root)).toEqual(rig.roots_on);
    expect(roots(false)).toEqual(rig.roots_off);
    const on=physicsGroups(source,rig.weighted,options,CHEST_ANCHOR,true);
    expect(on.map(g=>g.root)).toEqual(rig.roots_on);
    const limbs=new Set(Object.entries(roles!).filter(([r])=>!['pelvis','spine','chest','neck','head'].includes(r)).map(([,n])=>n));
    expect(Object.fromEntries(on.filter(g=>limbs.has(g.source_anchor)).map(g=>[g.root,g.source_anchor]))).toEqual(rig.limb_anchors_on);
    expect(on.find(g=>g.root==='Drape_L_0')!.source_bones).toContain('Drape_L_1b');
    expect(on.find(g=>g.root==='Panel_0')!.source_bones).toEqual(expect.arrayContaining(['Panel_L_2','Panel_R_2']));
    expect(breastBones(source,rig.weighted,roles!,false)).toEqual(rig.breast_bones_off);
    expect(breastBones(source,rig.weighted,roles!,true)).toEqual(rig.breast_bones_on);
    expect(breastBones(source,rig.weighted,roles!)).toEqual(rig.breast_bones_on);
    expect(buttBones(source,rig.weighted,roles!,true)).toEqual(buttBones(source,rig.weighted,roles!,false));
  });
  it('gives a breast pair it finds for the first time the breast part type when breast motion is on',()=>{
    // A project saved before the wider detection, with breast motion on: the pairs found then are kept as breasts.
    const before:PreparationOptions={...options,breast_motion:true};
    const kept=physicsGroups(source,rig.weighted,before,CHEST_ANCHOR,false).map(g=>g.root);
    const saved:PreparationOptions={...before,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:kept,physics_offered:kept,
      physics_kinds:Object.fromEntries(rig.breast_bones_off.map(root=>[root,'breast']))};
    // Switched off: nothing new is found, nothing changes.
    expect(automaticPhysicsOptions(source,rig.weighted,saved,false)).toEqual(saved);
    // Switched on (the app): the new pair is added with the breast part type; the other new groups get none; the saved ones are as they were.
    const on=automaticPhysicsOptions(source,rig.weighted,saved,true);
    expect(automaticPhysicsOptions(source,rig.weighted,saved)).toEqual(on);
    expect(on.physics_roots).toEqual(expect.arrayContaining([...kept,...rig.breast_bones_on,...rig.roots_on]));
    expect(on.physics_kinds).toEqual({...saved.physics_kinds,...Object.fromEntries(rig.breast_bones_on.map(root=>[root,'breast']))});
    // A type already chosen for the new pair stays.
    const chosen=automaticPhysicsOptions(source,rig.weighted,{...saved,physics_kinds:{...saved.physics_kinds,[rig.breast_bones_on[0]]:'cloth'}},true);
    expect(chosen.physics_kinds![rig.breast_bones_on[0]]).toBe('cloth');
    expect(chosen.physics_kinds![rig.breast_bones_on[1]]).toBe('breast');
    // Breast motion off: the pair is not kept and gets no type.
    const off=automaticPhysicsOptions(source,rig.weighted,{...saved,breast_motion:false},true);
    expect((off.physics_roots??[]).filter(root=>rig.breast_bones_on.includes(root))).toEqual([]);
    expect(Object.keys(off.physics_kinds??{}).filter(root=>rig.breast_bones_on.includes(root))).toEqual([]);
  });
  it('never turns breast motion on by itself: a pair it finds follows the saved choice, on or off or none',()=>{
    for(const wider of [false,true])for(const breasts of [undefined,false,true]){
      const chosen:PreparationOptions=breasts===undefined?{...options}:{...options,breast_motion:breasts};
      // A new model (nothing kept yet) and a project with automatic motion already on.
      const kept=physicsGroups(source,rig.weighted,chosen,CHEST_ANCHOR,false).map(g=>g.root);
      for(const start of [chosen,{...chosen,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:kept,physics_offered:kept}]){
        const next=automaticPhysicsOptions(source,rig.weighted,start,wider);
        expect(next.breast_motion).toBe(breasts);
        if(breasts!==true){
          const found=breastBones(source,rig.weighted,roles!,wider);
          expect((next.physics_roots??[]).filter(root=>found.includes(root))).toEqual([]);
          expect(Object.values(next.physics_kinds??{})).not.toContain('breast');
        }
      }
    }
  });
  it('finds every earlier case of the fixture the same either way',()=>{
    for(const rigOf of [hanging,hanging.branched_breasts,hanging.chest_anchor] as {bones:unknown;weighted:string[];roles:unknown}[]){
      const r=rigOf.roles as PreparationOptions['source_roles'],b=rigOf.bones as Bone[];
      for(const extra of [{},{breast_motion:true},{butt_motion:true},{breast_motion:false,butt_motion:false}]){
        const o={source_roles:r,target_roles:r,...extra};
        expect(physicsGroups(b,rigOf.weighted,o,CHEST_ANCHOR,true)).toEqual(physicsGroups(b,rigOf.weighted,o,CHEST_ANCHOR,false));
      }
      expect(breastBones(b,rigOf.weighted,r!,true)).toEqual(breastBones(b,rigOf.weighted,r!,false));
    }
  });
  it('leaves out a gun piece on the hand and keeps each near miss at its own limit',()=>{
    const marked=source.map(b=>b.name.startsWith('Pennon_')?{...b,weapon:['gun_1']}:b);
    expect(roots(true,marked)).not.toContain('Pennon_L_0');
    const moved=(names:string[],by:[number,number,number])=>source.map(b=>names.includes(b.name)?{...b,position:b.position.map((v,k)=>v+by[k]) as [number,number,number]}:b);
    expect(roots(true)).not.toContain('KneeHelper_L');
    expect(roots(true,moved(['Band_L_A_0','Band_L_A_1','Band_L_B_0','Band_L_B_1'],[0,-0.3,0]))).toContain('KneeHelper_L');
    expect(roots(true)).not.toContain('ForearmTwist_R_0');
    expect(roots(true,moved(['ForearmTwist_R_1','ForearmTwist_R_2'],[0,0.08,0]))).toContain('ForearmTwist_R_0');
    const down=source.map(b=>/^Finger_L_[123]$/.test(b.name)?{...b,position:[0.53,0,1.03-0.06*Number(b.name.slice(9))] as [number,number,number]}:b);
    expect(roots(true)).not.toContain('Finger_L_0');
    // Pointing down, the finger still never moves (named as a finger); the same chain with another name does.
    expect(roots(true,down)).not.toContain('Finger_L_0');
    const strand=(n:string)=>n.replace('Finger_L_','Strand_L_');
    const renamed=down.map(b=>({...b,name:strand(b.name),parent:b.parent?strand(b.parent):b.parent}));
    expect(physicsGroups(renamed,rig.weighted.map(strand),options,CHEST_ANCHOR,true).map(g=>g.root)).toContain('Strand_L_0');
  });
});

describe('fingers and toes (the same fixture case as tests/wider_detection.rs)',()=>{
  const rig=hanging.digits,source=rig.bones as Bone[],options:PreparationOptions={source_roles:rig.roles,target_roles:rig.roles};
  it('never makes a chain on a hand or foot named as a finger or toe a moving part, whatever its shape',()=>{
    const found=(wider:boolean,bones=source,weighted=rig.weighted)=>physicsGroups(bones,weighted,options,CHEST_ANCHOR,wider).map(g=>g.root);
    expect(found(false)).toEqual(rig.roots_off);
    expect(found(true)).toEqual(rig.roots_on);
    expect(physicsGroups(source,rig.weighted,options).map(g=>g.root)).toEqual(rig.roots_on);
    // Renamed without a finger or toe word, each digit chain is found as it stands.
    const names=new Map<string,string>();
    rig.digit_roots.forEach((root,at)=>{let cursor:string|undefined=root,k=0;while(cursor){names.set(cursor,`Piece${at}_${k++}`);cursor=source.find(b=>b.parent===cursor)?.name;}});
    const neutral=(n:string)=>names.get(n)??n;
    const renamed=source.map(b=>({...b,name:neutral(b.name),parent:b.parent?neutral(b.parent):b.parent}));
    const moving=found(true,renamed,rig.weighted.map(neutral));
    rig.digit_roots.forEach((_,at)=>expect(moving).toContain(`Piece${at}_0`));
  });
  it('keeps a saved finger root out of the groups, so the page reports it as no longer detected',()=>{
    const saved:PreparationOptions={...options,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:[...rig.roots_on,'Thumb_L_0'],physics_offered:[...rig.roots_on,'Thumb_L_0']};
    const groups=physicsGroups(source,rig.weighted,saved);
    expect(undetectedRoots(groups,saved)).toEqual(['Thumb_L_0']);
    // Use the detected groups: the finger leaves the kept and offered groups, with the Physics page's own choices for it.
    const fixed={...saved,...keepDetectedGroups(groups,saved)};
    expect(fixed.physics_roots).toEqual(rig.roots_on);
    expect(fixed.physics_offered).toEqual(rig.roots_on);
    expect(undetectedRoots(physicsGroups(source,rig.weighted,fixed),fixed)).toEqual([]);
    const motion=motionForKept({secondary_motion:{enabled:true,roots:[...rig.roots_on,'Thumb_L_0'],profiles:{Thumb_L_0:'hair',Strand_L_0:'cloth'}}} as unknown as Project['customization'],fixed);
    expect(motion.secondary_motion).toEqual({enabled:true,roots:rig.roots_on,profiles:{Strand_L_0:'cloth'}});
    // A new check never adds it back.
    expect(automaticPhysicsOptions(source,rig.weighted,{...saved,physics_roots:rig.roots_on,physics_offered:rig.roots_on}).physics_roots).toEqual(rig.roots_on);
  });
});

describe('everyday words on a hand or foot (the same fixture case as tests/wider_detection.rs)',()=>{
  const rig=hanging.everyday_digits,options:PreparationOptions={source_roles:rig.roles,target_roles:rig.roles};
  type Scheme=keyof typeof rig.finger_names;
  /** The case with its five finger chains renamed after `scheme` (undefined: as they stand, without a finger word). */
  const withFingers=(scheme?:Scheme)=>{
    const templates:(string|null)[]|undefined=scheme&&rig.finger_names[scheme];
    const rename=(n:string):string|null|undefined=>{const m=/^Lace(\d)_(\d)$/.exec(n);if(!m||!templates)return undefined;const t=templates[Number(m[1])];return t===null?null:t.replace('#',m[2]);};
    const name=(n:string)=>rename(n)??n,keep=(n:string)=>rename(n)!==null;
    return {bones:(rig.bones as Bone[]).filter(b=>keep(b.name)).map(b=>({...b,name:name(b.name),parent:b.parent?name(b.parent):b.parent})),weighted:rig.weighted.filter(keep).map(name)};
  };
  const found=(wider:boolean,scheme?:Scheme)=>{const c=withFingers(scheme);return physicsGroups(c.bones,c.weighted,options,CHEST_ANCHOR,wider).map(g=>g.root).sort();};
  it('moves a piece named with an everyday finger word unless the hand\'s other bones are fingers named the same way',()=>{
    expect(found(false)).toEqual(rig.roots_off);
    expect(found(true)).toEqual(rig.roots_on);
    for(const scheme of Object.keys(rig.roots_with_fingers) as Scheme[]){
      expect([scheme,found(true,scheme)]).toEqual([scheme,rig.roots_with_fingers[scheme]]);
      expect(found(false,scheme)).toEqual([]);
    }
  });
  it('never moves a palm carrying fingers named by words: its other fingers inside the piece name it a finger',()=>{
    const {palm}=rig,cut=new Set<string>();
    for(let cursor:string|undefined=palm.left_out;cursor;cursor=(rig.bones as Bone[]).find(b=>b.parent===cursor)?.name)cut.add(cursor);
    for(const [variant,v] of Object.entries(palm.variants)){
      const bones=[palm.bone as Bone,...(rig.bones as Bone[]).filter(b=>!cut.has(b.name)).map(b=>b.name.startsWith('Lace')&&b.parent==='Hand_L'?{...b,parent:'Palm_L'}:b)];
      const weighted=[...rig.weighted.filter(n=>!cut.has(n)),'Palm_L'];
      const t=v.finger_names as (string|null)[]|null;
      const name=(n:string)=>{const m=/^Lace(\d)_(\d)$/.exec(n);return m&&t?t[Number(m[1])]!.replace('#',m[2]):n;};
      const renamed=bones.map(b=>({...b,name:name(b.name),parent:b.parent?name(b.parent):b.parent}));
      expect([variant,physicsGroups(renamed,weighted.map(name),options,CHEST_ANCHOR,true).map(g=>g.root).sort()]).toEqual([variant,v.roots]);
    }
  });
  it('reads single names as Rust and Python do',()=>{
    for(const name of rig.names.always)expect([name,digitNamed(name)]).toEqual([name,true]);
    for(const name of rig.names.everyday)expect([name,digitNamed(name),everydayDigitNamed(name)]).toEqual([name,false,true]);
    for(const name of rig.names.none)expect([name,digitNamed(name),everydayDigitNamed(name)]).toEqual([name,false,false]);
  });
});

describe('a twist joint on a limb (the same fixture case as tests/wider_detection.rs)',()=>{
  it('is never the root of a moving part: the named ribbon below it is, with the wider detection on or off',()=>{
    const rig=hanging.twist_root,options:PreparationOptions={source_roles:rig.roles,target_roles:rig.roles};
    const found=(wider:boolean)=>physicsGroups(rig.bones as Bone[],rig.weighted,options,true,wider);
    expect(found(true).map(g=>g.root)).toEqual(rig.roots);
    expect(found(true)).toEqual(found(false));
  });
});
describe('drape fans (switched on)',()=>{
  const rig=hanging.drape_fans,source=rig.bones as Bone[],roles=rig.roles as PreparationOptions['source_roles'];
  const options={source_roles:roles,target_roles:roles};
  const found=(wider:boolean,fans:boolean)=>Object.fromEntries(physicsGroups(source,rig.weighted,options,CHEST_ANCHOR,wider,fans).map(g=>[g.root,g.source_bones]));
  it('matches the native rule: the fan joints hang as one chain under the piece above them, the helper never moves',()=>{
    expect(DRAPE_FANS).toBe(true);
    expect(Object.fromEntries(drapeFans(source,rig.weighted,roles!))).toEqual(rig.fans);
    expect(found(false,false)).toEqual(rig.bones_off);
    expect(found(false,true)).toEqual(rig.bones_on);
    expect(found(true,true)).toEqual(rig.bones_wider_on);
    expect(Object.fromEntries(physicsGroups(source,rig.weighted,options,CHEST_ANCHOR,true,false).map(g=>[g.root,g.source_bones]))).toEqual(found(true,false));
    // The app: both on.
    expect(Object.fromEntries(physicsGroups(source,rig.weighted,options).map(g=>[g.root,g.source_bones]))).toEqual(found(true,true));
    for(const wider of [false,true])for(const g of physicsGroups(source,rig.weighted,options,CHEST_ANCHOR,wider,true)){
      expect(g.source_bones.some(b=>b.startsWith('ArmHelper')||b.startsWith('Shin'))).toBe(false);
    }
  });
  it('never makes a fan of single joints along a limb, and leaves every other case as it was',()=>{
    expect(drapeFans(source,rig.weighted,roles!).has('ShinTwist_L_1')).toBe(false);
    const off=source.map(b=>b.name.startsWith('ShinTwist_L_')?{...b,position:[b.position[0],b.position[1]+0.25,b.position[2]] as [number,number,number]}:b);
    expect(drapeFans(off,rig.weighted,roles!).get('ShinTwist_L_1')).toBe('ShinPad_L');
    for(const rigOf of [hanging,hanging.branched_breasts,hanging.chest_anchor,hanging.wider_detection] as {bones:unknown;weighted:string[];roles:unknown}[]){
      const r=rigOf.roles as PreparationOptions['source_roles'],b=rigOf.bones as Bone[];
      expect(drapeFans(b,rigOf.weighted,r!).size).toBe(0);
      for(const wider of [false,true])for(const extra of [{},{breast_motion:true},{butt_motion:true},{breast_motion:false,butt_motion:false}]){
        const o={source_roles:r,target_roles:r,...extra};
        expect(physicsGroups(b,rigOf.weighted,o,CHEST_ANCHOR,wider,true)).toEqual(physicsGroups(b,rigOf.weighted,o,CHEST_ANCHOR,wider,false));
      }
    }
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
