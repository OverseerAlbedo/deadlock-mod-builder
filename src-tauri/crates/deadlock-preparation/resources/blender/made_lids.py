"""Face in the game (Beta): a blink for a model without eyelid bones, from its blink shape key.

The game moves no shape key during a match, but it turns the hero's own upper
eyelid bones when the app adds a blink (blink.rs). So the points the chosen
shape key moves get a share of the hero's upper eyelid bone on their side,
the share that makes the closed lid (turned by the blink's angle about the
line through both lids, as blink.rs turns it) come nearest to the shape key's
move (least squares along the turn). The rest of each point's weight keeps its
bones, scaled down. Only the upper lid: a point the turn cannot bring nearer to
its shape-key place keeps its weights. Off unless chosen (`face_blink_shape`
with the face following the hero and the blink on); nothing here runs then.
"""
import numpy as np
from refusals import Refused

POLICY='blink-from-shape-key-v1'
# The hero's upper eyelid bones per side, the first the hero has (face.rs HERO_BONES).
LIDS=(('lid_upper_mid_pivot_L','lid_upper_mid_L','lid_upper_L'),('lid_upper_mid_pivot_R','lid_upper_mid_R','lid_upper_R'))
CANNOT='Face in the game: the blink cannot be made from the shape key '
WAY_OUT=(' On Prepare model, open Fit & review → Face in the game and choose another shape key under Blink,'
         ' or switch the blink off, then click Prepare model again.')
# A point moves with the key when it moves more than this share of the key's largest move.
MOVING=0.02
# A share below this is left out.
SMALLEST=0.01
# How far the lids close when no angle is saved (made_clip.rs SHAPE_BLINK_DEGREES, faceInGame.ts).
SHAPE_BLINK_DEGREES=60


def chosen(options):
    """The chosen shape key ('mesh/key'), or None while the blink from a shape key is off."""
    name=options.get('face_blink_shape')
    if options.get('face_follows_hero') is not True or not isinstance(options.get('face_blink'),dict):return None
    if not isinstance(name,str) or not name:return None
    bones=options.get('face_bones') or {}
    if bones.get('lid_L')=='' or bones.get('lid_R')=='':return None
    return name


def capture(meshes,name,cannot=CANNOT,way_out=WAY_OUT):
    """How far the key moves each point of its mesh (object space), read before the expression is baked."""
    for obj in meshes:
        keys=obj.data.shape_keys
        if not keys:continue
        for key in list(keys.key_blocks)[1:]:
            if obj.name+'/'+key.name!=name:continue
            count=len(key.data)
            moved=np.empty(count*3);base=np.empty(count*3)
            key.data.foreach_get('co',moved);key.relative_key.data.foreach_get('co',base)
            return {'shape':name,'mesh':obj.name,'moves':(moved-base).reshape(-1,3)}
    raise Refused(cannot+name+': your model has no such shape key.'+way_out)


def turn(axis,degrees):
    """The turn of `degrees` about the unit `axis` (right hand, as blink.rs)."""
    x,y,z=axis;a=np.radians(degrees);c,s=np.cos(a),np.sin(a);t=1-c
    return np.array([[t*x*x+c,t*x*y-s*z,t*x*z+s*y],[t*x*y+s*z,t*y*y+c,t*y*z-s*x],[t*x*z-s*y,t*y*z+s*x,t*z*z+c]])


def shares(points,moves,pivots,degrees):
    """Each point's share of its side's lid (0 where the turn does not help) and the side.
    `points` and `moves` in the hero's space; `pivots` the hero's lids (left, right)."""
    left,right=(np.asarray(p,dtype=float) for p in pivots)
    line=left-right;length=max(np.linalg.norm(line),1e-12)
    rotation=turn(line/length,degrees)
    side=(np.linalg.norm(points-right,axis=1)<np.linalg.norm(points-left,axis=1)).astype(int)
    pivot=np.where(side[:,None]==0,left,right)
    r=points-pivot;arc=r@rotation.T-r
    size=np.linalg.norm(moves,axis=1);largest=size.max(initial=0.)
    moving=size>largest*MOVING if largest>0 else np.zeros(len(points),dtype=bool)
    reach=(arc*arc).sum(axis=1)
    w=np.where(reach>1e-12,(moves*arc).sum(axis=1)/np.maximum(reach,1e-12),0.)
    w=np.clip(w,0.,1.);w[~moving]=0.;w[w<SMALLEST]=0.
    return w,side,arc,moving


def add(weights,points,blend,captured,to_world,unit_scale,target_matrices,degrees,limit):
    """The skin rows with the lid shares added, and the receipt."""
    moves=captured['moves']
    if len(moves)!=len(points):
        raise Refused(CANNOT+captured['shape']+': the mesh has a different number of points than the shape key'
                         ' (a modifier changes it).'+WAY_OUT)
    lids=[next((n for n in names if n in target_matrices),None) for names in LIDS]
    if None in lids:raise Refused(CANNOT+captured['shape']+': the hero has no upper eyelid bones of its own.'+WAY_OUT)
    world=(moves@np.asarray(to_world,dtype=float).T)*unit_scale
    hero=np.einsum('vij,vj->vi',np.asarray(blend)[:,:3,:3],world)
    pivots=[np.asarray(target_matrices[n].translation,dtype=float) for n in lids]
    if np.linalg.norm(pivots[0]-pivots[1])<1e-6:
        raise Refused(CANNOT+captured['shape']+': the hero\'s eyelid bones are in one place.'+WAY_OUT)
    w,side,arc,moving=shares(np.asarray(points,dtype=float),hero,pivots,degrees)
    if not (w>0).any():
        raise Refused(CANNOT+captured['shape']+': it does not close the eyes (no point it moves comes nearer'
                         ' when the eyelids turn down).'+WAY_OUT)
    out=list(weights)
    for v in np.flatnonzero(w>0):
        share=float(w[v]);merged={}
        for name,x in out[v]:merged[name]=merged.get(name,0.)+x*(1-share)
        merged[lids[side[v]]]=merged.get(lids[side[v]],0.)+share
        kept=sorted(((n,x) for n,x in merged.items() if x>0),key=lambda p:(-p[1],p[0]))[:limit]
        total=sum(x for _,x in kept)
        out[v]=[(n,x/total) for n,x in kept]
    # How much of the key's move the turned lid leaves out (0: all of it is made, 1: none).
    wanted=(hero[moving]**2).sum()
    left_out=((w[moving,None]*arc[moving]-hero[moving])**2).sum()
    return out,{'policy':POLICY,'shape':captured['shape'],'mesh':captured['mesh'],'lids':lids,'closed_degrees':degrees,
                'points':int((w>0).sum()),'moving_points':int(moving.sum()),
                'left_out':round(float(np.sqrt(left_out/wanted)) if wanted>0 else 1.,3)}


# Face in the game: the eyes and the blink turn about the hero's own eye and eyelid bones, so they
# look right only where the model's eyes sit near them. How far the points the hero's eye bones hold
# (more than half) sit from those bones after the fit, per side, in model units (inches); the page and
# the build compare it with face_track::EYES_REACH_INCHES.
REACH_POLICY='face-reach-v1'
EYES=('eye_L','eye_R')
HELD=0.5


def eye_sums(sums,weights,points):
    """Adds each point the hero's eye bone holds (more than HELD) to its side's sum and count."""
    for v,row in enumerate(weights):
        for name,x in row:
            if name in EYES and x>HELD:
                s=sums.setdefault(name,[np.zeros(3),0]);s[0]+=np.asarray(points[v],dtype=float);s[1]+=1
    return sums


def reach(sums,target_matrices,sized=None):
    """The farther side: its distance and height (up +) from the hero's eye bone, or None without eye points.
    `sized` (worker.sized_record, only with a Character size that is not the automatic one): the record then
    also says how far the farther side would sit at the automatic size (None: not measured)."""
    sides=[];automatic=[]
    for name in EYES:
        if name not in sums or sums[name][1]==0 or name not in target_matrices:continue
        offset=sums[name][0]/sums[name][1]-np.asarray(target_matrices[name].translation,dtype=float)
        sides.append((float(np.linalg.norm(offset)),float(offset[2]),name,sums[name][1]))
        if sized and sized.get('offset_inches') is not None:
            at=sums[name][0]/sums[name][1]/(sized['percent']/100.)+np.asarray(sized['offset_inches'],dtype=float)
            automatic.append(float(np.linalg.norm(at-np.asarray(target_matrices[name].translation,dtype=float))))
    if not sides:return None
    far=max(sides)
    return {'policy':REACH_POLICY,'eyes_inches':round(far[0],2),'up_inches':round(far[1],2),'side':far[2],'points':int(sum(s[3] for s in sides)),
            **({'character_size':sized['percent'],'eyes_inches_at_100':round(max(automatic),2) if automatic else None} if sized else {})}
