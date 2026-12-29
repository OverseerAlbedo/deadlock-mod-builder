/** How the user's object is drawn in Extras → Objects: each material with its own image and colour, as the build makes it. */
import { useEffect, useState } from "react";
import type { Texture } from "three";
import { decodeTexture, refreshTextures, TextureStore, type DecodeTexture, type TextureRequest } from "../preview/textures";
import type { FitAnswer } from "./objectCatalog";

const NONE: Record<string, Texture> = {};
const store = new TextureStore();

/** The images of the drawn object by material; none while `own` is off (the game draws it in a material of its own). A
 * new answer looks at the files again: the same path can hold another image after the object was prepared again. */
export function useObjectTextures(answer: FitAnswer, own: boolean, decode: DecodeTexture = decodeTexture): Record<string, Texture> {
  const [textures, setTextures] = useState(NONE);
  useEffect(() => {
    const materials = own && answer.yours ? answer.view.yours_materials ?? {} : {};
    const requests = Object.entries(materials).flatMap(([material, { image }]): TextureRequest[] => (image ? [{ material, path: image, edit: null }] : []));
    if (!requests.length) return setTextures(NONE);
    let live = true;
    void refreshTextures(answer.view.target, requests, decode, () => !live, store, false).then((result) => { if (result && live) setTextures(result.textures); });
    return () => { live = false; };
  }, [answer, own, decode]);
  return textures;
}

/** What one mesh is drawn with, or null for the view's plain colour: where the game draws a material of its own, where the
 * material is not known, and where its image is not loaded or the mesh has no places on it. */
export function objectLook(answer: FitAnswer, material: string, own: boolean, textures: Record<string, Texture>, placed: boolean): { map: Texture | null; color: [number, number, number] } | null {
  const look = own ? answer.view.yours_materials?.[material] : undefined;
  if (!look) return null;
  if (!look.image) return { map: null, color: look.color };
  const map = placed ? textures[material] : undefined;
  return map ? { map, color: look.color } : null;
}
