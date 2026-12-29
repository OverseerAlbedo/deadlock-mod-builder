/** What an effect returns, React calls when its component goes: anything but a function or nothing fails there and empties the window.
 * The types do not tell (scrollIntoView is typed to return nothing, and returns a Promise in some WebView2 versions), so every effect that
 * returns more than a function written there, or the result of a state setter, is named here once it was read what it returns. */
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import ts from 'typescript';
import { expect, it } from 'vitest';

const EFFECT = /^(React\.)?use(Layout|Insertion)?Effect$/;
/** The effects of a file that may return something else, as the text of what they return. */
function doubtful(text: string, name = 'a.tsx'): string[] {
  const file = ts.createSourceFile(name, text, ts.ScriptTarget.Latest, true, name.endsWith('x') ? ts.ScriptKind.TSX : ts.ScriptKind.TS), found: string[] = [];
  const setter = (called: string) => /^set[A-Z]\w*$/.test(called) && new RegExp(`,\\s*${called}\\s*\\]\\s*=\\s*useState\\b`).test(text);
  const safe = (value: ts.Expression): boolean => ts.isParenthesizedExpression(value) ? safe(value.expression)
    : ts.isConditionalExpression(value) ? safe(value.whenTrue) && safe(value.whenFalse)
    : ts.isArrowFunction(value) || ts.isFunctionExpression(value) || ts.isVoidExpression(value) || value.getText(file) === 'undefined'
    || (ts.isCallExpression(value) && setter(value.expression.getText(file)));
  const look = (value: ts.Expression) => { if (!safe(value)) found.push(value.getText(file).replace(/\s+/g, ' ')); };
  const returns = (node: ts.Node): void => { if (ts.isFunctionLike(node)) return; if (ts.isReturnStatement(node) && node.expression) look(node.expression); ts.forEachChild(node, returns); };
  const visit = (node: ts.Node): void => {
    if (ts.isCallExpression(node) && EFFECT.test(node.expression.getText(file))) {
      const effect = node.arguments[0];
      if (!ts.isArrowFunction(effect) && !ts.isFunctionExpression(effect)) found.push(effect.getText(file));
      else if (ts.isBlock(effect.body)) ts.forEachChild(effect.body, returns);
      else look(effect.body);
    }
    ts.forEachChild(node, visit);
  };
  visit(file); return found;
}
/** Read: each of these returns nothing or a function that stops what it began. */
const READ: [string, string][] = [
  ['App.tsx', 'onTextureFailures('], ['extras/EffectPlayer.tsx', 'bridge.listen('], ['extras/HeroColors.tsx', 'placeLabel'],
  ['mapping/MappingPage.tsx', 'fitNow('], ['mapping/MappingPage.tsx', 'side.current ? keepSideFitted(side.current) : undefined'],
  ['preparation/PreparationPage.tsx', 'hold?.('], ['preparation/WeaponsSection.tsx', 'askHandoff('], ['studio/Studio.tsx', 'followFootBar('],
];
const src = resolve(__dirname, '..');
const files = readdirSync(src, { recursive: true, encoding: 'utf8' }).filter(name => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name));

it('no effect returns something that is not known to be a function or nothing', () => {
  const rows = files.flatMap(name => { const path = relative(src, join(src, name)).replaceAll('\\', '/'); return doubtful(readFileSync(join(src, name), 'utf8'), path).map(text => [path, text] as const); });
  expect(rows.filter(([path, text]) => !READ.some(([file, start]) => file === path && text.startsWith(start)))).toEqual([]);
  expect(READ.filter(([file, start]) => !rows.some(([path, text]) => file === path && text.startsWith(start)))).toEqual([]);
});
it.each([
  ['a call in place of a body', 'useEffect(()=>box.current?.scrollIntoView?.({block:"center"}),[gone]);'], ['a returned call', 'useLayoutEffect(() => { if (open) return box.current.play(); }, [open]);'],
  ['a function by name', 'React.useEffect(start, []);'], ['a setter that is no state setter', 'useEffect(() => setVolume(1), []);'], ['one side of a choice', 'useEffect(() => on ? () => stop() : box.focus(), [on]);'],
  ['async', 'useEffect(() => load(), []);'],
])('finds %s', (_, text) => { expect(doubtful(text)).toHaveLength(1); });
it.each([
  ['braces', 'useEffect(()=>{box.current?.scrollIntoView?.({block:"center"});},[gone]);'], ['a clean-up', 'useEffect(() => { const timer = setTimeout(go); return () => clearTimeout(timer); }, []);'],
  ['a clean-up alone', 'useEffect(() => () => stop(), []);'], ['a state setter', 'const [page, setPage] = useState(0); useEffect(() => setPage(0), [list]);'], ['a return of an inner function', 'useEffect(() => { list.forEach(row => { return row.play(); }); }, []);'],
])('lets %s be', (_, text) => { expect(doubtful(text)).toEqual([]); });
