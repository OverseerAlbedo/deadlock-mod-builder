import { Box3, Vector3, type Object3D } from 'three';

/** What the page asks the source preview to show while Prepare model → Shape keys is open. */
export interface ShapeKeyView {
  /** Every key's weight by `<mesh>/<key>` (the mesh is the glTF node's own name, as Blender named the
   * object); a key not listed is at 0. null: every key as saved in the file. */
  weights:Record<string,number>|null;
  /** Face frames the head (from the head body role), Whole model the body. */
  frame:'face'|'whole';
  /** The source bone of the head role (its glTF node name), when known. */
  head?:string;
}
/** One mesh with shape keys: its morph group (`dmbMorphGroup`), the glTF node's own name and the
 * key names of its morph targets by index. */
export interface MorphGroup {id:string;node:string;dictionary:Record<string,number>}

/** The morph influences the view sets, by morph group and target index: every key from the
 * weights (0 when not listed); nothing for "as saved", so the file's own weights stay. */
export function shapeOverrides(groups:MorphGroup[],weights:Record<string,number>|null):Record<string,Record<number,number>>{
  if(!weights)return {};
  return Object.fromEntries(groups.map(group=>[group.id,Object.fromEntries(Object.entries(group.dictionary).map(([key,index])=>[index,weights[`${group.node}/${key}`]??0]))]));
}

/** The box the camera frames for Face: centred on the face just above the head bone (where the
 * bone sits near the jaw, the eyes are about 3.5 % of the model's height above it, the chin 2 %
 * below), sized by the model's height so eyes to chin fill the middle of the view and the hair may
 * be cut at the top; without a head bone, near the top of the model.
 *
 * `headJoints`: the positions of the head bone's child joints (eyes, the head's tip, hair roots).
 * A head bone can also sit lower, at the neck: the box then reaches up to the highest of them that
 * is still part of the head (up to 15 % of the model's height above the bone), so the eyes stay in
 * the view; it keeps its bottom and stays a cube. */
export function faceBox(bounds:Box3,head:Vector3|null,headJoints:readonly Vector3[]=[]):Box3{
  const size=bounds.getSize(new Vector3()),height=size.y>0?size.y:size.length();
  const center=head?new Vector3(head.x,head.y+.01*height,head.z):new Vector3((bounds.min.x+bounds.max.x)/2,bounds.max.y-.12*height,(bounds.min.z+bounds.max.z)/2);
  const half=.05*height;
  const reach=head?Math.max(-Infinity,...headJoints.map(joint=>joint.y-head.y).filter(above=>above>0&&above<=.15*height)):-Infinity;
  // The highest joint with a margin above it (2 % of the height), when that is above the usual box.
  const top=head?head.y+reach+.02*height:-Infinity;
  if(!head||!Number.isFinite(reach)||top<=center.y+half)return new Box3(center.clone().subScalar(half),center.clone().addScalar(half));
  const bottom=center.y-half,grown=(top-bottom)/2,middle=new Vector3(center.x,bottom+grown,center.z);
  return new Box3(middle.clone().subScalar(grown),middle.clone().addScalar(grown));
}

/** The 3D view's vertical field of view (degrees). */
export const VIEW_FOV=40;
/** The camera from the front for a framed box: its distance (1.2 times the box's diagonal) and the
 * heights at the view's top and bottom edges through the box's centre. */
export function frontView(box:Box3):{distance:number;top:number;bottom:number}{
  const center=box.getCenter(new Vector3()),distance=box.getSize(new Vector3()).length()*1.2;
  const half=distance*Math.tan(VIEW_FOV/2*Math.PI/180);
  return {distance,top:center.y+half,bottom:center.y-half};
}

/** The places of everything the head bone carries (its child joints: eyes, the head's tip; anything
 * hung on it), in world space, for `faceBox`. */
export function headJoints(head:Object3D):Vector3[]{
  head.updateWorldMatrix(true,true);
  const found:Vector3[]=[];
  head.traverse(node=>{if(node!==head)found.push(node.getWorldPosition(new Vector3()));});
  return found;
}
