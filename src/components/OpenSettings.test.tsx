import { act, fireEvent, render, renderHook, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { askRow, useAskedRow } from '../askedRow';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { ARCHIVE, archiveUnread } from './archiveUnread';
import { OpenSettings, SettingsDoor } from './OpenSettings';

const button = () => screen.queryByRole('button', { name: 'Open Settings' });

it('is there only where the help of the failure leads to Settings, or the page knows it', () => {
  const at = (error: unknown, known = false) => { const view = render(<OpenSettings error={error} known={known} open={vi.fn()}/>); const there = Boolean(button()); view.unmount(); return there; };
  expect(at(archiveUnread())).toBe(true);
  expect(at(archiveUnread('motion'))).toBe(false);
  expect(at(archiveUnread(null))).toBe(false);
  for (const error of [{ message: ARCHIVE }, new Error(ARCHIVE), ARCHIVE, null, undefined]) expect(at(error)).toBe(false);
  expect(at(ARCHIVE, true)).toBe(true);
});
it('opens Settings by the door around it, or by the page’s own way, and by none is not there', () => {
  const door = vi.fn(), own = vi.fn();
  const { rerender } = render(<OpenSettings error={archiveUnread()}/>);
  expect(button()).toBeNull();
  rerender(<SettingsDoor value={door}><OpenSettings error={archiveUnread()}/></SettingsDoor>);
  fireEvent.click(button()!); expect(door).toHaveBeenCalledTimes(1);
  rerender(<SettingsDoor value={door}><OpenSettings error={archiveUnread()} open={own}/></SettingsDoor>);
  fireEvent.click(button()!); expect(own).toHaveBeenCalledTimes(1); expect(door).toHaveBeenCalledTimes(1);
});
it('asks for the field the message names once Settings is open', () => {
  askRow(null); // what an earlier test asked for
  const done: string[] = [], take = vi.fn(() => { done.push('field'); return true; });
  renderHook(() => useAskedRow('Setting', '.none', take));
  render(<OpenSettings error={{ ...archiveUnread(), message: 'The program chosen as Blender in Settings is not Blender' }} open={() => done.push('open')}/>);
  fireEvent.click(button()!);
  expect(done).toEqual(['open', 'field']);
});
it('is in the interface language', async () => {
  render(<OpenSettings error={archiveUnread()} open={vi.fn()}/>);
  await act(() => setLanguage('zh-CN'));
  try { expect(screen.getByRole('button')).toHaveTextContent('打开“设置”'); }
  finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
});
