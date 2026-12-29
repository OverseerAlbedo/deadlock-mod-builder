import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {describe,expect,it,vi} from 'vitest';
import type {HeroRecord} from '../models';
const mocks=vi.hoisted(()=>({heroes:vi.fn(),gameNames:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:{heroes:mocks.heroes,gameNames:mocks.gameNames}}));
import {alternateTarget,availabilityNote,heroLabel,heroTag,HeroPicker} from './HeroPicker';
import {MIRROR_KEY,setLanguage} from '../i18n';
import {forgetGameNames,loadGameNames} from '../i18n/gameNames';
const hero=(path:string)=>({path,name:'wraith'} as HeroRecord);
describe('Main and alternate character targets',()=>{
  it('tags the model each hero uses in game, alternates and heroes that cannot be played',()=>{
    expect(heroTag(hero('models/heroes_wip/abrams/abrams.vmdl_c'))).toEqual({text:'In game',tone:'game'});
    expect(heroTag(hero('models/heroes_staging/wraith/wraith.vmdl_c'))).toEqual({text:'Alternate',tone:'alternate'});
    expect(heroTag(hero('models/heroes_wip/familiar/familiar.vmdl_c'))).toEqual({text:'Alternate',tone:'alternate'});
    // Violet (October 16, 2026) and Nurse Harrow (October 20) are released: the roster no longer flags them, and the game data decides when it is there.
    expect(heroTag(hero('models/heroes_wip/nurse/nurse.vmdl_c'))).toEqual({text:'In game',tone:'game'});
    expect(heroTag(hero('models/heroes_wip/artist/artist.vmdl_c'))).toEqual({text:'In game',tone:'game'});
    expect(heroTag({...hero('models/heroes_wip/artist/artist.vmdl_c'),hero:'Violet',game:{state:'active',heroes:['hero_artist']}})?.text).toBe('In game');
    // The game's pre-release state wins over the roster, in both directions.
    expect(heroTag({...hero('models/heroes_wip/nurse/nurse.vmdl_c'),hero:'Nurse Harrow',game:{state:'pre_release',heroes:['hero_nurse']}})).toEqual({text:'Not playable yet',tone:'unplayable'});
    expect(heroTag({...hero('models/heroes_wip/nurse/nurse.vmdl_c'),hero:'Nurse Harrow',game:{state:'active',heroes:['hero_nurse']}})?.text).toBe('In game');
    expect(heroLabel({...hero('models/heroes_wip/nurse/nurse.vmdl_c'),hero:'Nurse Harrow',game:{state:'pre_release',heroes:['hero_nurse']}})).toBe('Nurse Harrow');
    expect(availabilityNote({...hero('models/heroes_wip/nurse/nurse.vmdl_c'),hero:'Nurse Harrow',game:{state:'pre_release',heroes:['hero_nurse']}})).toContain('cannot be picked in a match yet');
    expect(heroTag({...hero('models/heroes_staging/wrecker/wrecker.vmdl_c'),game:{state:'disabled',heroes:['hero_wrecker']}})?.text).toBe('In development');
    expect(availabilityNote(hero('models/heroes_wip/nurse/nurse.vmdl_c'))).toBeNull();
    expect(availabilityNote(hero('models/heroes_wip/abrams/abrams.vmdl_c'))).toBeNull();
  });
  it('distinguishes the supplied staging Wraith target from the main roster model',()=>{
    expect(heroLabel(hero('models/heroes_wip/wraith/wraith.vmdl_c'))).toBe('Wraith');
    expect(heroLabel(hero('models/heroes_staging/wraith/wraith.vmdl_c'))).toBe('Wraith · Alternate model');
    expect(alternateTarget('models/heroes_staging/wraith/wraith.vmdl_c')?.path).toBe('models/heroes_wip/wraith/wraith.vmdl');
    expect(alternateTarget('models/heroes_wip/wraith/wraith.vmdl_c')).toBeUndefined();
    expect(alternateTarget('')).toBeUndefined();
  });
  it('uses the model the game loads for Rem as her main target',()=>{
    expect(heroLabel(hero('models/heroes_wip/familiar/familiar_wip.vmdl_c'))).toBe('Rem');
    expect(heroLabel(hero('models/heroes_wip/familiar/familiar.vmdl_c'))).toBe('Rem · Unused model');
    expect(alternateTarget('models/heroes_wip/familiar/familiar.vmdl_c')?.path).toBe('models/heroes_wip/familiar/familiar_wip.vmdl');
  });
  it('in Chinese finds a hero by the game’s search words too, never shows them, and selects the same record',async()=>{
    // Made-up names and search words in the shape the game_names command answers with.
    mocks.gameNames.mockResolvedValue({language:'zh-CN',heroes:{Abrams:'样本甲'},items:{},hero_search:{Abrams:'样本甲 yangjia Jiajia',Haze:'Haze yangyi'},item_search:{},missing:[]});
    await act(()=>setLanguage('zh-CN'));
    await act(()=>loadGameNames('zh-CN'));
    try{
      const abrams={name:'Abrams',path:'models/heroes_wip/abrams/abrams.vmdl_c',likely_hero:true} as HeroRecord,haze={name:'Haze',path:'models/heroes_staging/haze/haze.vmdl_c',likely_hero:true} as HeroRecord;
      mocks.heroes.mockResolvedValue([abrams,haze]);
      const select=vi.fn();
      render(<HeroPicker current="" disabled={false} select={select} fail={vi.fn()}/>);
      fireEvent.click(screen.getByRole('button',{name:'选择英雄…'}));
      const list=await screen.findByRole('list',{name:'可用的英雄'});
      const shown=()=>within(list).queryAllByRole('button').map(button=>button.querySelector('.mono')?.textContent);
      const search=screen.getByRole('textbox',{name:'搜索英雄'});
      for(const [query,paths] of [['jiajia',[abrams.path]],['  YANGJIA ',[abrams.path]],['yangyi',[haze.path]],['样本甲',[abrams.path]],['haze',[haze.path]],['yang',[abrams.path,haze.path]],['zzz',[]]] as const){
        fireEvent.change(search,{target:{value:query}});
        expect(shown(),query).toEqual(paths);
      }
      fireEvent.change(search,{target:{value:'jiajia'}});
      expect(list).not.toHaveTextContent(/jiajia|yangjia/i);
      fireEvent.click(within(list).getByRole('button'));
      expect(select).toHaveBeenCalledWith(abrams);
    }finally{
      cleanup();
      forgetGameNames();
      await act(()=>setLanguage('en'));
      localStorage.removeItem(MIRROR_KEY);
    }
  });
  it('reads a list that is not complete again at the next opening, and a complete one once',async()=>{
    const abrams={name:'Abrams',path:'models/heroes_wip/abrams/abrams.vmdl_c',likely_hero:true} as HeroRecord,named={...abrams,hero:'Abrams',game:{state:'active',heroes:['hero_atlas']}} as HeroRecord;
    mocks.heroes.mockReset();
    mocks.heroes.mockResolvedValueOnce(Object.assign([abrams],{unread:2})).mockResolvedValue(Object.assign([named],{unread:0}));
    render(<HeroPicker current="" disabled={false} select={vi.fn()} fail={vi.fn()}/>);
    const open=()=>fireEvent.click(screen.getByRole('button',{name:'Choose character…'})),close=()=>fireEvent.click(screen.getByRole('button',{name:'Close selector'}));
    open();
    expect(within(await screen.findByRole('list',{name:'Available characters'})).getAllByRole('button')).toHaveLength(1);
    close();open();
    await waitFor(()=>expect(mocks.heroes).toHaveBeenCalledTimes(2));
    await screen.findByRole('list',{name:'Available characters'});
    close();open();
    expect(screen.getByRole('list',{name:'Available characters'})).toBeInTheDocument();
    expect(mocks.heroes).toHaveBeenCalledTimes(2);
    cleanup();
  });
  it('follows the installed game definitions and offers to switch a stale target',async()=>{
    const active={name:'Familiar Wip',path:'models/heroes_wip/familiar/familiar_wip.vmdl_c',likely_hero:true,hero:'Rem',game:{state:'active',heroes:['hero_familiar']}} as HeroRecord;
    const stale={name:'Familiar',path:'models/heroes_wip/familiar/familiar.vmdl_c',likely_hero:true,hero:'Rem',game:{state:'unused',model:'models/heroes_wip/familiar/familiar_wip.vmdl'}} as HeroRecord;
    expect(heroLabel(active)).toBe('Rem');
    expect(heroLabel(stale)).toBe('Rem · Not used in game');
    mocks.heroes.mockResolvedValue([stale,active]);
    const select=vi.fn();
    render(<HeroPicker current={stale.path} disabled={false} select={select} fail={vi.fn()}/>);
    fireEvent.click(screen.getByRole('button',{name:'Choose character…'}));
    expect(await screen.findByRole('alert')).toHaveTextContent('The installed game loads models/heroes_wip/familiar/familiar_wip.vmdl for Rem');
    fireEvent.click(screen.getByRole('button',{name:"Use the game's model"}));
    expect(select).toHaveBeenCalledWith(active);
  });
});
describe('Opening the hero list',()=>{
  it('brings the list into view when it opens (it can open below the fold)',async()=>{
    mocks.heroes.mockResolvedValue([hero('models/heroes/wraith/wraith.vmdl_c')]);
    const scrolled=vi.fn();
    const before=HTMLElement.prototype.scrollIntoView;
    HTMLElement.prototype.scrollIntoView=function(this:HTMLElement,options?:boolean|ScrollIntoViewOptions){scrolled(this.className,options);};
    try{
      render(<HeroPicker current="" disabled={false} select={vi.fn()} fail={vi.fn()}/>);
      fireEvent.click(screen.getByRole('button',{name:'Choose character…'}));
      await screen.findByRole('list',{name:'Available characters'});
      await waitFor(()=>expect(scrolled).toHaveBeenCalledWith('hero-selector',{block:'nearest'}));
    }finally{HTMLElement.prototype.scrollIntoView=before;}
  });
});
