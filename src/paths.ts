/** Windows paths compared as the native side resolves them (no \\?\ prefix, any case or slash). */
export const pathKey=(path:string)=>path.trim().replace(/^\\\\\?\\UNC\\/i,'\\\\').replace(/^\\\\\?\\/,'').replace(/\//g,'\\').toLowerCase();
export const samePath=(a:string,b:string)=>pathKey(a)===pathKey(b);
