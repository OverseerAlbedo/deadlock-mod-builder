import { act, cleanup, fireEvent, render, screen, waitForElementToBeRemoved, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { setLanguage } from '../i18n';
import { reviewedProject } from '../build/testFixtures';
import { PreparedOutput } from './panels/PreparedOutput';
import { DONE_PREPARED_NOTES, PREPARED_NOTES, QUIET_PREPARED_SENTENCES, preparedNoteRows } from './preparedNotes';
import type { PreparationResult } from './models';

const NORMALS = 'Surface normals were recomputed.';
const MISSING = 'Missing texture file C:\\tex\\skin.png for skin.png. Its material keeps a flat colour; choose an image in Appearance & weapons or restore the file and import again.';
const DDS = (material: string) => `${material}: unsupported texture format dds`;
const UNKNOWN = 'A note the app does not know.';
const NOTES = [NORMALS, MISSING, DDS('Body'), DDS('Hair'), 'Eyes: unsupported texture format tga', UNKNOWN, NORMALS, DDS('Hair')];
const result = (warnings: string[]): PreparationResult => ({dmx:'C:\\work\\model.dmx',blend:'C:\\work\\model.blend',report:'C:\\work\\report.json',textures:'C:\\work\\textures',target_model:'models/hero.vmdl',warnings});
const draw = (warnings: string[]) => render(<PreparedOutput result={result(warnings)} busy={false} setView={vi.fn()} jump={vi.fn()} preparedPreview={null} previewPrepared={vi.fn()} project={structuredClone(reviewedProject)} operate={vi.fn()} analysis={null} convert={vi.fn()} usedResult/>);

afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('Prepared output notes in groups', () => {
  it('marks as done only notes the preparation writes', () => {
    for (const note of [...DONE_PREPARED_NOTES, ...QUIET_PREPARED_SENTENCES]) expect(PREPARED_NOTES).toContain(note);
  });

  it('keeps every note: each once, the same words for several materials in one row, unknown notes worth a look', () => {
    const rows = preparedNoteRows(NOTES);
    expect(rows.filter(row => row.group === 'look').map(row => [row.note, row.materials])).toEqual([
      [MISSING, []],
      ['unsupported texture format dds', ['Body', 'Hair']],
      ['unsupported texture format tga', ['Eyes']],
      [UNKNOWN, []],
    ]);
    expect(rows.filter(row => row.group === 'done').map(row => row.note)).toEqual([NORMALS]);
  });

  it('reads a note sentence by sentence: done sentences with what was kept are done', () => {
    const kept = 'Kept 12 existing physics bones in 2 groups with their skin weights. This preserves independent rigging only; Source 2 simulation, gravity, spring motion and collisions are not generated.';
    const gun = "The right-hand gun (Barrel, Grip) was fitted to the hero's right-hand gun and skinned to the original weapon bones. Check grip, aim and muzzle position in game.";
    expect(preparedNoteRows([kept, gun, `${kept} ${UNKNOWN}`]).map(row => row.group)).toEqual(['done', 'look', 'look']);
  });

  it('keeps a note worth a look when a done note carries advice after it', () => {
    const recovered = 'recovered image references where available.';
    const shader = `${recovered} Complex Blender shader mixing/toon effects are not baked; review the material appearance.`;
    expect(preparedNoteRows([`Face: ${recovered}`, `Hair: ${shader}`, `Skirt: ${shader}`]).map(row => [row.group, row.materials])).toEqual([
      ['done', ['Face']],
      ['look', ['Hair', 'Skirt']],
    ]);
  });

  it('shows the notes worth a look open with a mark each, a note alike for several materials in its own box, and folds what was done', () => {
    draw(NOTES);
    const look = within(screen.getByRole('region', {name: 'Worth a look'}));
    expect(look.getByText('Worth a look').closest('summary')).toHaveTextContent(/^Worth a look3$/);
    expect(look.getAllByRole('listitem').map(item => item.textContent)).toEqual([`!${MISSING}`, '!Eyes: unsupported texture format tga', `!${UNKNOWN}`]);
    const materials = within(screen.getByRole('region', {name: 'Materials'}));
    expect(materials.getByText('Materials').closest('summary')).toHaveTextContent(/^Materials2$/);
    expect(materials.getByText('2 materials:').closest('p')).toHaveTextContent('2 materials: unsupported texture format dds');
    expect(materials.getByText('The 2 materials').closest('summary')).toHaveTextContent('The 2 materialsBody, Hair');
    expect(materials.getByText('The 2 materials').closest('details')).not.toHaveAttribute('open');
    const summary = screen.getByText('What was done').closest('summary')!;
    expect(summary).toHaveTextContent('What was done12 notes came twice and are shown once');
    expect(screen.getByText(NORMALS)).not.toBeVisible();
    fireEvent.click(summary);
    expect(screen.getByText(NORMALS)).toBeVisible();
  });

  it('shows no Materials box and no remark where no note is alike for several materials and none came twice', () => {
    draw([MISSING, UNKNOWN, NORMALS, DDS('Body')]);
    expect(screen.queryByRole('region', {name: 'Materials'})).toBeNull();
    expect(within(screen.getByRole('region', {name: 'Worth a look'})).getAllByRole('listitem')).toHaveLength(3);
    expect(screen.getByText('What was done').closest('summary')).toHaveTextContent(/^What was done1$/);
  });

  it('opens the prepared files as a row of the card, all three, and closes them again', async () => {
    draw(NOTES);
    const summary = screen.getByText('Prepared files').closest('summary')!;
    expect(screen.queryByText('model.dmx')).toBeNull();
    fireEvent.click(summary);
    const file = await screen.findByText('model.dmx');
    const list = file.closest('dl')!;
    expect(list.parentElement).toBe(document.getElementById('prep-output'));
    expect([...list.querySelectorAll('dt')].map(name => name.textContent)).toEqual(['Model', 'Editable Blender file', 'Preparation report']);
    expect(within(list).getByText('report.json')).toBeVisible();
    fireEvent.click(summary);
    await waitForElementToBeRemoved(() => screen.queryByText('model.dmx'));
  });

  it('counts every note under the boxes, those that came twice too, and leaves the sum out for one plain box', () => {
    const {container, unmount} = draw(NOTES);
    const sum = () => container.querySelector('.prep-output-sum')?.textContent;
    expect(sum()).toBe('3 worth a look+3 about materials, as 1 row+2 what was done, as 1 row=8 notes');
    unmount();
    const once = draw([MISSING, DDS('Body'), DDS('Hair'), NORMALS]);
    expect(once.container.querySelector('.prep-output-sum')).toHaveTextContent('1 worth a look+2 materials in one row+1 what was done=4 notes');
    once.unmount();
    expect(draw([MISSING, UNKNOWN]).container.querySelector('.prep-output-sum')).toBeNull();
  });

  it('names the materials and the groups in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    draw(NOTES);
    expect(screen.getByRole('region', {name: '值得一看'})).toBeVisible();
    expect(screen.getByText('已完成的处理')).toBeVisible();
    expect(screen.getByRole('region', {name: '材质'})).toBeVisible();
    expect(screen.getByText('2 个材质：').closest('p')!.textContent).not.toMatch(/Body|Hair/);
    expect(screen.getByText('这 2 个材质').closest('summary')).toHaveTextContent('Body、Hair');
  });
});
it('says of a model in use that it is in use, and of one not used yet that it can be',()=>{
  const page=(used:boolean)=><PreparedOutput result={result([])} busy={false} setView={vi.fn()} jump={vi.fn()} preparedPreview={null} previewPrepared={vi.fn()} project={structuredClone(reviewedProject)} operate={vi.fn()} analysis={null} convert={vi.fn()} usedResult={used}/>;
  const {container,rerender}=render(page(true)),line=()=>container.querySelector('.prep-output-ready')!.textContent;
  expect(line()).toBe('This model is in use in your projectShow it in the 3D view, or continue to Appearance & weapons.');
  rerender(page(false));expect(line()).toBe('Your converted model is ready to previewInspect the result, then use it in your project.');
});
