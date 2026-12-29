import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { FIELD_NAMES, INTAKE_REASONS, shownField, shownFieldTitle, shownIntakeReason } from './fieldTitles';
import { eventItems, type AppEvent } from './Notifications';
import { ErrorNotice } from './Primitives';

afterEach(async () => { cleanup(); await setLanguage('en'); });
const FILE = 'C:\\art\\picture.png';
describe('A file that a field does not take', () => {
  it('names the field and what the file cannot be used for in Chinese, in the notification and in the opened message', async () => {
    const reason = `${FILE} is not supported for Weapon`, title = 'Could not select gun from another file (optional)';
    const event: AppEvent = { id: '1', at: 0, kind: 'error', title, error: { title: 'Unsupported file or folder', details: '', help: null, reason } };
    const row = () => eventItems([event], { go: vi.fn(), dismiss: vi.fn(), showDetails: vi.fn() })[0];
    expect(row().title).toBe(title);
    await setLanguage('zh-CN');
    expect(row().title).toBe('无法选择“另一文件中的枪械（可选）”');
    render(<>{row().body}<ErrorNotice title="Unsupported file or folder" details="" reason={reason}/></>);
    expect(screen.getAllByText(`${FILE}：此文件不能用作枪械`)).toHaveLength(2);
    expect(event.title).toBe(title);
  });
  it('knows every field that takes a file, with its number or name, and every kind of file', async () => {
    expect(missingInRust(INTAKE_REASONS, ['src-tauri/src/intake.rs'])).toEqual([]);
    const kinds = /enum AssetKind \{([^}]*)\}/.exec(readFileSync(join(__dirname, '../../src-tauri/src/intake.rs'), 'utf8'))![1].replace(/\/\/.*/g, '').match(/[A-Z]\w+/g)!;
    const used = readdirSync(join(__dirname, '..'), { recursive: true, encoding: 'utf8' }).filter(file => /\.tsx$/.test(file) && !/\.test\./.test(file))
      .flatMap(file => [...readFileSync(join(__dirname, '..', file), 'utf8').matchAll(/<FilePathInput [^>]*?name=(?:"([^"]+)"|\{`([^`]+)`\})/g)].map(match => (match[1] ?? match[2]).replace(/\$\{index\+1\}/, '2').replace(/\$\{.*\}/, 'gun.vmdl')));
    expect(used.length).toBeGreaterThan(6);
    await setLanguage('zh-CN');
    for (const name of [...used, ...FIELD_NAMES.map(name => name.replace(/\{\w+\}/, '3'))]) expect(shownField(name.toLowerCase()), name).toMatch(/[\u4e00-\u9fff]/);
    expect(shownField('prop model 2')).toBe('道具模型 2');
    for (const kind of kinds) expect(shownIntakeReason(`${FILE} is not supported for ${kind}`), kind).toMatch(/不能用作[\u4e00-\u9fff]+$/);
    expect(shownFieldTitle("Could not find Nobody's gun model")).toBe('无法找到 Nobody 的枪械模型');
    expect(shownFieldTitle('Something else')).toBe('Something else');
    expect(shownIntakeReason('Access is denied. (os error 5)')).toBe('Access is denied. (os error 5)');
  });
});
