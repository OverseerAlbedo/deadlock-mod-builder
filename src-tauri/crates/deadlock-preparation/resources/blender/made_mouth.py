"""Face in the game (Beta): an opening mouth for a model whose lips do not follow its jaw bone,
from its open-mouth shape key.

The game moves no shape key during a match, but it turns the hero's jaw bone
when the app opens the mouth in the hero's own animations (face_track.rs: about
the line through both eyes, its front down, by the saved amount). So the points
the chosen shape key moves get the share of the hero's jaw that makes the jaw,
turned by that amount, come nearest to the shape key's move (least squares
along the turn); the rest of each point's weight keeps its bones, scaled down.
The model's own jaw weight on a point the key does not move goes to the head, so
the chin stays where the key keeps it. Made for one amount: the mouth opens as
the key does at that amount only. A model whose lips already follow its jaw
(`LIPS_FOLLOW`) keeps its weights. Off unless chosen (`face_mouth_shape` with
the jaw following the hero and the app moving the mouth); nothing here runs then.
"""
import numpy as np

import made_lids
from refusals import Refused

POLICY='mouth-from-shape-key-v1'
# The preparation choice (faceInGame.ts MOUTH_SHAPE_CHOICE, hero_copy.rs).
CHOICE='face_mouth_shape'
# The hero's jaw and eye bones, the first the hero has (face.rs HERO_BONES).
JAW=('jaw_0','jaw')
EYES=(('eye_L','eye_0_L'),('eye_R','eye_0_R'))
HEAD='head'
CANNOT='Face in the game: the mouth cannot be made from the shape key '
WAY_OUT=(' On Prepare model, open Fit & review → Face in the game and choose another shape key under Mouth,'
         ' or choose None there, then click Prepare model again.')
# The lips follow the jaw when the jaw carries at least this share of what the key moves down
# (each point counted by how far it moves; faceInGame.ts LIPS_FOLLOW).
LIPS_FOLLOW=0.3


def chosen(options):
    """The chosen shape key ('mesh/key'), or None while the mouth from a shape key is off."""
    name=options.get(CHOICE)
    if options.get('face_follows_hero') is not True or not isinstance(name,str) or not name:return None
    if (options.get('face_bones') or {}).get('jaw')=='':return None
    motion=options.get('face_motion')
    if not isinstance(motion,dict) or not isinstance(motion.get('jaw_degrees'),(int,float)):return None
    return name


def amount(options):
    """The jaw amount the weights are made for: the one the app plays (face_motion.jaw_degrees)."""
    return float(options['face_motion']['jaw_degrees'])


def capture(meshes,name):
    """How far the key moves each point of its mesh (object space), read before the expression is baked."""
    return made_lids.capture(meshes,name,CANNOT,WAY_OUT)


def down_shares(moves,rows,up=(0.,0.,1.)):
    """Per bone, the share of what the key moves down that the bone carries: each point moving down
    counted by how far it moves (bones carrying at least 0.01). `moves` per point; `rows` per point
    [(bone, weight)]."""
    moves=np.asarray(moves,dtype=float)
    size=np.linalg.norm(moves,axis=1) if len(moves) else np.zeros(0)
    largest=size.max(initial=0.)
    if largest<=0:return {}
    down=(size>largest*made_lids.MOVING)&(moves@np.asarray(up,dtype=float)<0)
    total=size[down].sum()
    if total<=0:return {}
    carried={}
    for v in np.flatnonzero(down):
        for name,x in rows[v]:carried[name]=carried.get(name,0.)+x*size[v]
    return {name:round(float(x/total),3) for name,x in sorted(carried.items()) if x/total>=0.01}


def measure(meshes,own,bones):
    """At inspection, per shape key of the model's own meshes ('mesh/key'): `down_shares` with the
    model's own bones (`bones`: other vertex groups are left out; world up), for the page to tell
    whether the lips follow the jaw bone."""
    out={}
    for obj in meshes:
        keys=obj.data.shape_keys
        if obj.name not in own or not keys or len(keys.key_blocks)<2 or not obj.vertex_groups:continue
        names={g.index:g.name for g in obj.vertex_groups if g.name in bones}
        rows=[[(names[g.group],g.weight) for g in v.groups if g.weight>0 and g.group in names] for v in obj.data.vertices]
        to_world=np.asarray(obj.matrix_world.to_3x3(),dtype=float)
        for key in list(keys.key_blocks)[1:]:
            count=len(key.data)
            if count!=len(rows):continue
            moved=np.empty(count*3);base=np.empty(count*3)
            key.data.foreach_get('co',moved);key.relative_key.data.foreach_get('co',base)
            out[obj.name+'/'+key.name]=down_shares((moved-base).reshape(-1,3)@to_world.T,rows)
    return out


def shares(points,moves,pivot,axis,degrees):
    """Each point's share of the jaw (0 where the turn does not help) and the turn's move per unit share."""
    r=np.asarray(points,dtype=float)-np.asarray(pivot,dtype=float)
    arc=r@made_lids.turn(axis,degrees).T-r
    size=np.linalg.norm(moves,axis=1);largest=size.max(initial=0.)
    moving=size>largest*made_lids.MOVING if largest>0 else np.zeros(len(r),dtype=bool)
    reach=(arc*arc).sum(axis=1)
    w=np.where(reach>1e-12,(moves*arc).sum(axis=1)/np.maximum(reach,1e-12),0.)
    w=np.clip(w,0.,1.);w[~moving]=0.;w[w<made_lids.SMALLEST]=0.
    return w,arc,moving


def add(weights,points,blend,captured,to_world,unit_scale,target_matrices,degrees,limit):
    """The skin rows with the jaw shares made from the key, and the receipt."""
    moves=captured['moves']
    if len(moves)!=len(points):
        raise Refused(CANNOT+captured['shape']+': the mesh has a different number of points than the shape key'
                         ' (a modifier changes it).'+WAY_OUT)
    jaw=next((n for n in JAW if n in target_matrices),None)
    if jaw is None or HEAD not in target_matrices:
        raise Refused(CANNOT+captured['shape']+': the hero has no jaw bone of its own.'+WAY_OUT)
    world=(moves@np.asarray(to_world,dtype=float).T)*unit_scale
    hero=np.einsum('vij,vj->vi',np.asarray(blend)[:,:3,:3],world)
    eyes=[next((n for n in names if n in target_matrices),None) for names in EYES]
    line=(np.asarray(target_matrices[eyes[0]].translation,dtype=float)-np.asarray(target_matrices[eyes[1]].translation,dtype=float)
          if None not in eyes else np.array([0.,1.,0.]))
    if np.linalg.norm(line)<1e-9:line=np.array([0.,1.,0.])
    axis=line/np.linalg.norm(line)
    receipt={'policy':POLICY,'shape':captured['shape'],'mesh':captured['mesh'],'jaw':jaw,'jaw_degrees':degrees}
    follow=down_shares(hero,weights).get(jaw,0.)
    receipt['lips_follow']=follow
    if follow>=LIPS_FOLLOW:
        # The lips already follow the jaw: the weights stay as they are.
        return list(weights),{**receipt,'kept':True,'points':0,'moving_points':0,'to_head':0,'left_out':None}
    pivot=np.asarray(target_matrices[jaw].translation,dtype=float)
    w,arc,moving=shares(np.asarray(points,dtype=float),hero,pivot,axis,degrees)
    if not (w>0).any():
        raise Refused(CANNOT+captured['shape']+': it does not open the mouth (no point it moves comes nearer'
                         ' when the jaw turns down).'+WAY_OUT)
    out=list(weights);to_head=0
    for v,row in enumerate(out):
        own=sum(x for name,x in row if name==jaw);share=float(w[v])
        if own<=0 and share<=0:continue
        merged={}
        for name,x in row:
            if name!=jaw:merged[name]=merged.get(name,0.)+x
        if own>0 and share<=0:
            merged[HEAD]=merged.get(HEAD,0.)+own;to_head+=1
        else:
            rest=sum(merged.values())
            merged={name:x*(1-share)/rest for name,x in merged.items()} if rest>0 else {HEAD:1-share}
            merged[jaw]=share
        kept=sorted(((n,x) for n,x in merged.items() if x>0),key=lambda p:(-p[1],p[0]))[:limit]
        total=sum(x for _,x in kept)
        out[v]=[(n,x/total) for n,x in kept]
    # How much of the key's move the turned jaw leaves out (0: all of it is made, 1: none).
    wanted=(hero[moving]**2).sum()
    left_out=((w[moving,None]*arc[moving]-hero[moving])**2).sum()
    return out,{**receipt,'kept':False,'points':int((w>0).sum()),'moving_points':int(moving.sum()),'to_head':to_head,
                'left_out':round(float(np.sqrt(left_out/wanted)) if wanted>0 else 1.,3)}
