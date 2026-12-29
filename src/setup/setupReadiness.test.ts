import { describe, expect, it } from 'vitest';
import type { Settings, SetupStatus } from '../models';
import { FIELD_LINES } from './setupLines';
import { setupReadiness } from './setupReadiness';

const settings = {workspace:'C:\\Workspace'} as Settings;
const found: SetupStatus = {files_found:{Deadlock:true,'Original VPK':true,CSDK:true,'Resource compiler':true,'Source 2 Viewer CLI':true},model_status:'model files found',model_files_found:true};
/** "Still needed" as it is drawn in English. */
const missing = (result: ReturnType<typeof setupReadiness>) => result.needed.map(({name, wrong}) => wrong ? `${name} (wrong path)` : name);
describe('App setup completion', () => {
  it('requires saved fields and every tool presence check, including a model game configuration', () => {
    expect(setupReadiness(settings,found,false).ready).toBe(true);
    for (const status of [null,{...found,model_files_found:undefined},{...found,model_files_found:false},{...found,files_found:{...found.files_found,CSDK:false}}]) {
      expect(setupReadiness(settings,status,false).ready).toBe(false);
    }
    expect(setupReadiness(settings,found,true).ready).toBe(false);
    expect(setupReadiness({workspace:' '} as Settings,found,false).ready).toBe(false);
  });
  it('names missing tools without claiming compilation or project compatibility', () => {
    const result=setupReadiness(settings,{...found,model_files_found:false,files_found:{...found.files_found,'Source 2 Viewer CLI':false}},false);
    expect(missing(result)).toEqual(['Source 2 Viewer CLI','Model compiler']);
    expect(result.title).toBe('Some tools still need attention');
    expect(result.description).toContain('finish for now');
    expect(setupReadiness(settings,found,false).description).toContain('Each project still runs its compiler and compatibility checks');
  });
});

describe('A missing Community SDK', () => {
  it('is listed once as Reduced CSDK 13, not also as its resource and model compilers', () => {
    const status: SetupStatus = {...found, model_files_found:false, files_found:{...found.files_found, CSDK:false, 'Resource compiler':false}, fields:[
      {field:'csdk',state:'problem',message:'Choose the extracted Reduced_CSDK_13 folder'},
      {field:'resourcecompiler',state:'problem',message:'Choose resourcecompiler.exe'},
      {field:'cswin',state:'problem',message:'The model compiler is not set up.'}]};
    expect(missing(setupReadiness(settings, status, false))).toEqual(['Reduced CSDK 13 (Community SDK)']);
    // With the SDK found, a missing compiler and model compiler are named on their own.
    const parts: SetupStatus = {...found, model_files_found:false, files_found:{...found.files_found, 'Resource compiler':false}, fields:[{field:'cswin',state:'problem',message:'The model compiler is not set up.'}]};
    expect(missing(setupReadiness(settings, parts, false))).toEqual(['Resource compiler','Model compiler']);
  });
  it('an empty Blender never blocks setup but is mentioned', () => {
    const result = setupReadiness({...settings, blender:''} as Settings, found, false);
    expect(result.ready).toBe(true);
    expect(result.description).toContain('Blender is not set yet');
    expect(setupReadiness({...settings, blender:String.raw`C:\Blender\blender.exe`} as Settings, found, false).description).not.toContain('Blender');
  });
});

describe('Wrong paths', () => {
  it.each([['This program could not be started.'],['This is not Blender.'],['This is not blender.exe.']])('a wrong Blender does not keep setup unfinished, and is mentioned (%s)', message => {
    const own = {...settings, blender:String.raw`C:\Tools\blender.exe`} as Settings, status: SetupStatus = {...found, fields:[{field:'blender',state:'problem',message}]};
    const result = setupReadiness(own, status, false);
    expect(result).toMatchObject({ready:true, needed:[], blenderNote:'The path under Blender executable needs fixing: Blender is needed to prepare Blender, FBX, glTF and MMD models.'});
    // Another path that is wrong still counts, on its own.
    expect(setupReadiness(own, {...status, fields:[...status.fields!, {field:'csdk',state:'problem',message:'x'}]}, false)).toMatchObject({ready:false, needed:[{name:'Community SDK', wrong:true}]});
  });
  it('a Blender of a version that is not supported is named as that, not as a wrong path', () => {
    const own = {...settings, blender:String.raw`C:\Tools\blender.exe`} as Settings;
    const line = FIELD_LINES.find(text => text.startsWith('This is Blender {version}'))!.replace('{version}', '4.1.2').replace('{supported}', 'Blender 5.2 LTS');
    expect(setupReadiness(own, {...found, fields:[{field:'blender',state:'problem',message:line}]}, false)).toMatchObject({ready:true, needed:[], blenderNote:'The app does not support the version of the chosen Blender: a supported one is needed to prepare Blender, FBX, glTF and MMD models.'});
  });
  it('a path that exists but is the wrong one keeps setup unfinished and names the field', () => {
    const status: SetupStatus = {...found, fields: [{field:'resourcecompiler',state:'problem',message:'This is the model compiler',fix:String.raw`C:\CSDK12\game\bin_cs2\win64\resourcecompiler.exe`},{field:'csdk',state:'ok',message:'ok'}]};
    const result = setupReadiness(settings, status, false);
    expect(result.ready).toBe(false);
    expect(missing(result)).toEqual(['Resource compiler (wrong path)']);
    expect(result.description).toContain('marked in red');
    expect(setupReadiness(settings, {...found, fields: [{field:'blender',state:'warning',message:'x'}]}, false).ready).toBe(true);
  });
  it('Reduced CSDK 13 without a model toolset is a finished setup', () => {
    // The checks report the empty model toolset as fine when the SDK compiles models.
    const status: SetupStatus = {...found, model_status:'Models are compiled with the Community SDK (Reduced CSDK 13); no separate model toolset is needed.', fields: [
      {field:'resourcecompiler',state:'ok',message:String.raw`Material compiler found (game\bin\win64, the tested copy).`},
      {field:'csdk',state:'ok',message:'Reduced CSDK 13 found. It compiles materials and hero models.'},
      {field:'cswin',state:'ok',message:'Models are compiled with Reduced CSDK 13; no separate model toolset is needed.'}]};
    expect(setupReadiness({...settings, cswin:''} as Settings, status, false)).toMatchObject({ready:true, needed:[]});
    // The bin_server copy is a warning with a fix, not a reason to stay unfinished.
    const copy: SetupStatus = {...status, fields: [{field:'resourcecompiler',state:'warning',message:'other copy',fix:String.raw`C:\CSDK13\game\bin\win64\resourcecompiler.exe`}]};
    expect(setupReadiness(settings, copy, false).ready).toBe(true);
  });
});
