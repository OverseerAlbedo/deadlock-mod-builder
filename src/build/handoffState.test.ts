import { useLayoutEffect, useRef } from 'react';
import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { reviewedProject } from './testFixtures';
const native = vi.hoisted(() => ({ preparationHandoffCheck: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
import { askHandoff, HANDOFF_DELAY_MS, HANDOFF_WAIT_MS, handoffRefusal, useHandoffAnswer, useHandoffCheck, wasRead, type HandoffCheck, type UnreadCheck } from './handoffState';

const help = { cause: 'A choice changed.', steps: ['Prepare again.'], action: { label: 'Open Prepare model', page: 'prepare' } };
const translations = { 'zh-CN': { help: { ...help, cause: '选项已更改。' } } };
const refused = (message: string): HandoffCheck => ({ state: 'refused', error: { kind: 'validation', message, details: `Integrity check failed: ${message}`, help, translations } });
const passes: HandoffCheck = { state: 'passes' };
const project = { ...reviewedProject, id: 'p1', preparation_report: 'C:\\work\\report.json', preparation_options: { fit_mode: 'match_target' } } as unknown as Project;
const edited = (patch: Partial<Project>) => ({ ...project, ...patch }) as Project;
/** A call that answers when told to. */
function pending() { let answer!: (check: HandoffCheck) => void; const promise = new Promise<HandoffCheck>(resolve => { answer = resolve; }); return { promise, answer }; }
const pass = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
const open = (first: Project | null) => renderHook(({ value }) => useHandoffCheck(value), { initialProps: { value: first } });

describe('What the row needs of the answer', () => {
  it('is the message, the help with its page and the translations of a refusal', () => {
    expect(handoffRefusal(refused('Changed.'))).toEqual({ message: 'Changed.', help, translations, page: 'prepare' });
  });
  it('names no page when the help names none', () => {
    expect(handoffRefusal({ state: 'refused', error: { kind: 'validation', message: 'Changed.', details: '' } })).toEqual({ message: 'Changed.', help: null, page: null });
  });
  it('is nothing for every other answer', () => {
    for (const check of [passes, { state: 'nothing' } as HandoffCheck, null, undefined]) expect(handoffRefusal(check)).toBeNull();
  });
});

describe('Asking the check', () => {
  beforeEach(() => { vi.useFakeTimers(); native.preparationHandoffCheck.mockReset(); });
  afterEach(() => { cleanup(); vi.useRealTimers(); });
  it('asks at once when opened and has no answer until it comes', async () => {
    native.preparationHandoffCheck.mockResolvedValue(refused('Changed.'));
    const { result } = open(project);
    expect(result.current).toBeNull();
    await pass(0);
    expect(native.preparationHandoffCheck.mock.calls).toEqual([[project]]);
    expect(result.current).toEqual(refused('Changed.'));
  });
  it('asks once after several edits, for the last project, and keeps the last answer meanwhile', async () => {
    native.preparationHandoffCheck.mockResolvedValue(refused('Changed.'));
    const { result, rerender } = open(project);
    await pass(0);
    native.preparationHandoffCheck.mockResolvedValue(passes);
    rerender({ value: edited({ vpk_number: 5 }) });
    await pass(HANDOFF_DELAY_MS - 1);
    const last = edited({ vpk_number: 6 });
    rerender({ value: last });
    await pass(HANDOFF_DELAY_MS - 1);
    expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
    expect(result.current).toEqual(refused('Changed.'));
    await pass(1);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
    expect(native.preparationHandoffCheck).toHaveBeenLastCalledWith(last);
    expect(result.current).toEqual(passes);
  });
  it('asks again when the user comes back to the app, once each time, after a refusal and after a pass', async () => {
    native.preparationHandoffCheck.mockResolvedValue(refused('Changed.'));
    const { result } = open(project);
    await pass(0);
    native.preparationHandoffCheck.mockResolvedValue(passes);
    act(() => { window.dispatchEvent(new Event('focus')); });
    expect(result.current).toEqual(refused('Changed.'));
    await pass(HANDOFF_DELAY_MS);
    expect(result.current).toEqual(passes);
    act(() => { window.dispatchEvent(new Event('focus')); });
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(3);
    const changed = { state: 'passes', own_model_file_changed: 'D:/models/first.blend' };
    native.preparationHandoffCheck.mockResolvedValue(changed);
    act(() => { for (let i = 0; i < 3; i++) window.dispatchEvent(new Event('focus')); });
    await pass(HANDOFF_DELAY_MS);
    expect(result.current).toEqual(changed);
    await pass(60_000);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(4);
  });
  it('asks again when the user comes back in the moment the answer is drawn', async () => {
    native.preparationHandoffCheck.mockResolvedValueOnce(refused('Changed.')).mockResolvedValue(passes);
    const { result } = renderHook(() => {
      const check = useHandoffCheck(project), back = useRef(false);
      // Before the effects of the drawing that brings the answer.
      useLayoutEffect(() => { if (check && !back.current) { back.current = true; window.dispatchEvent(new Event('focus')); } });
      return check;
    });
    await pass(0);
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
    expect(result.current).toEqual(passes);
  });
  it('asks once more when the user came back while the answer was being made', async () => {
    const first = pending();
    native.preparationHandoffCheck.mockReturnValueOnce(first.promise).mockResolvedValue(refused('Changed.'));
    const { result } = open(project);
    await pass(0);
    act(() => { for (let i = 0; i < 2; i++) window.dispatchEvent(new Event('focus')); });
    first.answer(passes);
    await pass(0);
    expect(result.current).toEqual(passes);
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
    expect(result.current).toEqual(refused('Changed.'));
    await pass(HANDOFF_DELAY_MS * 2);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
  });
  it('does not ask while an operation runs, and once after it when the user came back meanwhile', async () => {
    native.preparationHandoffCheck.mockResolvedValue(passes);
    const { result, rerender } = renderHook(({ value, paused }) => useHandoffAnswer(value, paused), { initialProps: { value: project, paused: false } });
    await pass(0);
    rerender({ value: project, paused: true });
    act(() => { for (let i = 0; i < 2; i++) window.dispatchEvent(new Event('focus')); });
    await pass(60_000);
    expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
    expect(result.current.check).toEqual(passes);
    rerender({ value: project, paused: false });
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
    // One that no return fell into asks nothing, and a project it changed is asked about once.
    rerender({ value: project, paused: true });
    rerender({ value: project, paused: false });
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
    rerender({ value: project, paused: true });
    act(() => { window.dispatchEvent(new Event('focus')); });
    rerender({ value: edited({ vpk_number: 7 }), paused: false });
    await pass(60_000);
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(3);
  });
  it('does not ask again on coming back without an answer to renew', async () => {
    native.preparationHandoffCheck.mockResolvedValue({ state: 'nothing' });
    open(project);
    await pass(0);
    act(() => { window.dispatchEvent(new Event('focus')); });
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
  });
  it('waits until the project as it is now is checked, and never takes an answer for an earlier one', async () => {
    const [first, second] = [pending(), pending()];
    native.preparationHandoffCheck.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { result, rerender } = renderHook(({ value }) => useHandoffAnswer(value), { initialProps: { value: project } });
    await pass(0);
    expect(result.current).toEqual({ check: null, waiting: true, unknown: true });
    rerender({ value: edited({ vpk_number: 5 }) });
    await pass(HANDOFF_DELAY_MS);
    first.answer(passes); await pass(0);
    expect(result.current).toEqual({ check: null, waiting: true, unknown: true });
    second.answer(refused('Changed.')); await pass(0);
    expect(result.current).toEqual({ check: refused('Changed.'), waiting: false, unknown: false });
    rerender({ value: edited({ vpk_number: 6 }) });
    expect(result.current).toEqual({ check: refused('Changed.'), waiting: true, unknown: false });
  });
  it('stops waiting when the check fails or gives no answer in time', async () => {
    native.preparationHandoffCheck.mockRejectedValueOnce(new Error('no'));
    const failed = renderHook(() => useHandoffAnswer(project));
    await pass(0);
    expect(failed.result.current).toEqual({ check: null, waiting: false, unknown: false });
    native.preparationHandoffCheck.mockReturnValueOnce(new Promise(() => {}));
    const silent = renderHook(() => useHandoffAnswer(project));
    await pass(HANDOFF_WAIT_MS - 1);
    expect(silent.result.current.waiting).toBe(true);
    await pass(1);
    expect(silent.result.current).toEqual({ check: null, waiting: false, unknown: false });
  });
  it('has nothing to wait for without a replacement model or its file', () => {
    native.preparationHandoffCheck.mockReturnValue(new Promise(() => {}));
    for (const patch of [{ dmx: '' }, { customization: { enabled: true, model_enabled: false } }] as unknown as Partial<Project>[]) expect(renderHook(() => useHandoffAnswer(edited(patch))).result.current.waiting).toBe(false);
  });
  it('does not ask again when drawn again with the same project', async () => {
    native.preparationHandoffCheck.mockResolvedValue(passes);
    const { rerender } = open(project);
    await pass(0);
    rerender({ value: project });
    await pass(HANDOFF_DELAY_MS * 2);
    expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
  });
  it('drops an answer for an earlier project, whichever comes last', async () => {
    const first = pending(), second = pending();
    native.preparationHandoffCheck.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { result, rerender } = open(project);
    await pass(0);
    rerender({ value: edited({ vpk_number: 5 }) });
    await pass(HANDOFF_DELAY_MS);
    second.answer(passes);
    await pass(0);
    first.answer(refused('Changed.'));
    await pass(0);
    expect(result.current).toEqual(passes);
  });
  it('has no answer at once for another project, another prepared model, or the model switched off', async () => {
    const others = [{ id: 'p2' }, { dmx: 'C:\\Models\\Other.dmx' }, { preparation_report: 'C:\\work\\other.json' }, { customization: { enabled: true, model_enabled: false } }] as Partial<Project>[];
    for (const patch of others) {
      native.preparationHandoffCheck.mockReset().mockResolvedValue(refused('Changed.'));
      const { result, rerender, unmount } = open(project);
      await pass(0);
      expect(result.current).not.toBeNull();
      rerender({ value: edited(patch) });
      expect(result.current).toBeNull();
      await pass(0);
      expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
      unmount();
    }
  });
  it('has no answer when a call fails or answers nothing, also after a refusal', async () => {
    for (const fail of [() => Promise.reject(new Error('gone')), () => undefined, () => { throw new Error('not there'); }]) {
      native.preparationHandoffCheck.mockReset().mockResolvedValueOnce(refused('Changed.')).mockImplementation(fail);
      const { result, rerender, unmount } = open(project);
      await pass(0);
      expect(result.current).not.toBeNull();
      rerender({ value: edited({ vpk_number: 5 }) });
      await pass(HANDOFF_DELAY_MS);
      expect(result.current).toBeNull();
      unmount();
    }
  });
  it('asks nothing without a project', async () => {
    const { result } = open(null);
    await pass(HANDOFF_DELAY_MS);
    expect(native.preparationHandoffCheck).not.toHaveBeenCalled();
    expect(result.current).toBeNull();
  });
});

describe('An answer with files left unread', () => {
  const unread = (files: string[], count = files.length): HandoffCheck => ({ state: 'unread', files, count });
  const back = () => act(async () => { window.dispatchEvent(new Event('focus')); });
  const settle = () => act(async () => { for (let i = 0; i < 6; i++) await Promise.resolve(); });
  it('is no refusal', () => { expect(handoffRefusal(unread(['D:/models/gun.fbx']))).toBeNull(); });
  it('is asked about again on every return until another one comes', async () => {
    vi.useRealTimers(); const answered = vi.fn(); native.preparationHandoffCheck.mockReset(); native.preparationHandoffCheck.mockResolvedValue(unread(['D:/models/gun.fbx']));
    const end = askHandoff(project, answered); await settle(); expect(answered).toHaveBeenCalledTimes(1);
    await back(); await settle(); expect(answered).toHaveBeenCalledTimes(2);
    native.preparationHandoffCheck.mockResolvedValue(passes); await back(); await settle(); expect(answered).toHaveBeenLastCalledWith(passes);
    await back(); await settle(); expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(3); end();
  });
  it('is asked about again by the page as a pass is', async () => {
    vi.useRealTimers(); native.preparationHandoffCheck.mockReset(); native.preparationHandoffCheck.mockResolvedValue(unread(['D:/models/gun.fbx']));
    const own = edited({ id: 'p2' });
    const { result } = renderHook(() => useHandoffAnswer(own)); await vi.waitFor(() => expect(result.current.check?.state).toBe('unread')); expect(result.current.waiting).toBe(false);
    native.preparationHandoffCheck.mockResolvedValue(passes); await back(); await vi.waitFor(() => expect(result.current.check).toEqual(passes));
  });
  it('tells whether it read a file', () => {
    const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase(), check = unread(['D:/a.fbx']) as UnreadCheck;
    expect([wasRead(check, 'd:/A.fbx', same), wasRead(check, 'D:/b.fbx', same), wasRead({ ...check, count: 30 }, 'D:/b.fbx', same)]).toEqual([false, true, false]);
  });
});
