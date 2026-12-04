import { describe, expect, it } from 'vitest';
import { keyMatches, keyRows, readableName, WORDS } from './shapeKeyNames';

type Morph={name:string;mesh:string;shape:string;own?:boolean;panel?:'brows'|'eyes'|'mouth'|'other'};
const one=(shape:string,panel?:Morph['panel']):Morph=>({name:`Face/${shape}`,mesh:'Face',shape,own:true,...(panel?{panel}:{})});

describe('readable names of shape keys',()=>{
  it('folds half-width katakana and full-width digits before the lookup',()=>{
    expect(readableName('ｳｨﾝｸ２右','eyes','en')?.text).toBe('Wink (right) 2');
    expect(readableName('ｳｨﾝｸ２右','eyes','zh')?.text).toBe('闭右眼 2');
    expect(readableName('怒り目２','eyes','en')?.text).toBe('Angry eyes 2');
  });
  it('takes a side, then a number off the end; a whole-name entry keeps its side word',()=>{
    expect(readableName('怒り左','brows','en')?.text).toBe('Angry, left');
    expect(readableName('怒り右','brows','zh')?.text).toBe('生气（右）');
    expect(readableName('あ2','mouth','en')?.text).toBe('Mouth A 2');
    // 口左 is a whole name: the mouth moves to the left, it is not "Mouth, left".
    expect(readableName('口左','mouth','en')?.text).toBe('Mouth to the left');
    expect(readableName('口右','mouth','zh')?.text).toBe('嘴巴右移');
  });
  it('reads a bare 上 / 下 / 前 as the brows only in the brows panel',()=>{
    expect(readableName('上','brows','en')?.text).toBe('Brows up');
    expect(readableName('下右','brows','en')?.text).toBe('Brows down, right');
    expect(readableName('前左','brows','zh')?.text).toBe('眉毛前移（左）');
    expect(readableName('上',undefined,'en')?.text).toBe('Up');
    expect(readableName('前',undefined,'en')).toBeNull();
  });
  it('marks a number and an unsure word as unsure, and has no word for an unknown name',()=>{
    expect(readableName('怒り目２','eyes','en')?.unsure).toBe(true);
    expect(readableName('怒り','brows','en')?.unsure).toBe(false);
    expect(readableName('ウィンク','eyes','en')?.unsure).toBe(true);
    expect(readableName('表情01',undefined,'en')).toBeNull();
    expect(readableName('morph_017',undefined,'en')).toBeNull();
  });
  it('says what the name says, as a held pose: the teeth by their own side, the wink by its eye, the blink closed',()=>{
    // 歯上 / 歯下 leave the named row of teeth showing (the measured key moves the other row away).
    expect(readableName('歯上','mouth','en')).toMatchObject({text:'Upper teeth only',unsure:true});
    expect(readableName('歯上','mouth','zh')).toMatchObject({text:'只露上排牙齿',unsure:true});
    expect(readableName('歯下','mouth','en')).toMatchObject({text:'Lower teeth only',unsure:true});
    expect(readableName('歯下','mouth','zh')).toMatchObject({text:'只露下排牙齿',unsure:true});
    expect(readableName('ウィンク','eyes','en')?.text).toBe('Wink (left)');
    expect(readableName('ウィンク右','eyes','en')?.text).toBe('Wink (right)');
    expect(readableName('ウィンク','eyes','zh')?.text).toBe('闭左眼');
    expect(readableName('ウィンク右','eyes','zh')?.text).toBe('闭右眼');
    expect(readableName('ウィンク２','eyes','zh')?.text).toBe('闭左眼 2');
    expect(readableName('ウィンク左','eyes','en')?.text).toBe('Wink (left)');
    expect(readableName('ｳｨﾝｸ２左','eyes','zh')?.text).toBe('闭左眼 2');
    expect(readableName('まばたき','eyes','en')?.text).toBe('Eyes closed');
    expect(readableName('まばたき','eyes','zh')?.text).toBe('闭眼');
    expect(readableName('悲しむ左','eyes','zh')?.text).toBe('悲伤眼（左）');
  });
  // The shape keys of one MMD model, with the panel each sits in: every one gets a readable name in both languages.
  const MODEL_KEYS:[string,'brows'|'eyes'|'mouth'][]=[
    ...['怒り左','下左','前左','にこり左','悲し左','上左','怒り右','下右','前右','にこり右','悲し右','上右','怒り','下','前','にこり','悲し','上'].map(k=>[k,'brows'] as [string,'brows']),
    ...['怒り目','まばたき','じと目','びっくり左','ウィンク','下眼上','怒り目２','眼角下','びっくり右','ウィンク右','悲しむ','ｳｨﾝｸ２右','ウィンク２','笑い','怒り目右','怒り目左',
      'じと目右','じと目左','下眼上右','下眼上左','怒り目２右','怒り目２左','眼角下右','眼角下左','悲しむ右','悲しむ左','びっくり'].map(k=>[k,'eyes'] as [string,'eyes']),
    ...['あ2','あ','口下','え','い','口角下げ左','口横狭め左','口横広げ左','口角上げ左','ワ','口左','口角下げ右','口横狭め右','口横広げ右','口角上げ右','口右','口上','う','お','歯下','歯上',
      '口角下げ','口横狭め','口横広げ','口角上げ'].map(k=>[k,'mouth'] as [string,'mouth']),
  ];
  it('names all 70 keys of a model in both languages, each name once per panel',()=>{
    expect(MODEL_KEYS).toHaveLength(70);
    for(const language of ['en','zh'] as const){
      const names=MODEL_KEYS.map(([key,panel])=>readableName(key,panel,language)?.text);
      expect(names.filter(name=>!name),language).toEqual([]);
      expect(new Set(names).size,language).toBe(70);
    }
  });
  it('ships every word in both languages with a known group',()=>{
    for(const word of WORDS){
      expect(word.en.trim(),word.key).not.toBe('');
      expect(word.zh.trim(),word.key).not.toBe('');
      expect(['brows','eyes','mouth','other'],word.key).toContain(word.group);
      expect(word.key.normalize('NFKC'),word.key).toBe(word.key);
    }
  });
});

describe('the rows of the Shape keys list',()=>{
  it('takes the group from the file’s panel, else from the word, else Other',()=>{
    const rows=keyRows([one('照れ','mouth'),one('照れ'),one('まばたき'),one('Key 3'),one('表情01')],'en');
    const group=(shape:string)=>rows.filter(row=>row.shape===shape).map(row=>row.group);
    expect(group('照れ')).toEqual(['mouth','other']);
    expect(group('まばたき')).toEqual(['eyes']);
    expect(group('Key 3')).toEqual(['other']);
    expect(group('表情01')).toEqual(['other']);
  });
  it('shows a name in Latin letters as it is, without the no-word mark; another name without a word keeps its own name with the mark',()=>{
    const rows=keyRows([one('Blink_L'),one('Smile'),one('表情01')],'zh');
    const row=(shape:string)=>rows.find(item=>item.shape===shape)!;
    expect(row('Blink_L')).toMatchObject({text:null,noWord:false});
    expect(row('Smile')).toMatchObject({text:null,noWord:false});
    expect(row('表情01')).toMatchObject({text:null,noWord:true});
  });
  it('orders a group by the readable name (a key beside its sides and its 2), keys without a word last',()=>{
    const rows=keyRows(['怒り右','上','怒り','zz','怒り左','下左'].map(shape=>one(shape,'brows')),'zh');
    expect(rows.map(row=>row.shape)).toEqual(['怒り','怒り左','怒り右','下左','上','zz']);
    const eyes=keyRows(['ウィンク２','ウィンク右','ウィンク','ｳｨﾝｸ２右'].map(shape=>one(shape,'eyes')),'en');
    expect(eyes.map(row=>row.text)).toEqual(['Wink (left)','Wink (left) 2','Wink (right)','Wink (right) 2']);
  });
  it('labels the file’s name by the key on one mesh and by mesh/key on several',()=>{
    expect(keyRows([one('怒り')],'en')[0].label).toBe('怒り');
    expect(keyRows([one('怒り'),{name:'Teeth/あ',mesh:'Teeth',shape:'あ',own:true}],'en').map(row=>row.label)).toEqual(['Face/怒り','Teeth/あ']);
  });
  it('leaves out the keys of meshes joined later, as the sliders always did',()=>{
    expect(keyRows([one('怒り'),{name:'Cloth/Fold',mesh:'Cloth',shape:'Fold',own:false}],'en').map(row=>row.name)).toEqual(['Face/怒り']);
  });
});

describe('the search of the Shape keys list',()=>{
  const rows=keyRows([one('ウィンク','eyes'),one('怒り','brows'),one('Key 3')],'en');
  const found=(query:string)=>rows.filter(row=>keyMatches(row,query)).map(row=>row.shape);
  it('finds a key by its readable name or by the file’s name, folded and without case',()=>{
    expect(found('wink')).toEqual(['ウィンク']);
    expect(found('ｳｨﾝｸ')).toEqual(['ウィンク']);
    expect(found('怒')).toEqual(['怒り']);
    expect(found('KEY')).toEqual(['Key 3']);
    expect(found('  ')).toHaveLength(3);
    expect(found('nothing')).toEqual([]);
  });
});
