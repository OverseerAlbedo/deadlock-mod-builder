import { afterEach, describe, expect, it } from 'vitest';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { applyCatalog } from './index';
import { backendTexts } from './backendText';
import { missingInRust } from './backendTextRust';

const TEMPLATES = [
  'Folder found.',
  'The part reaches {size} above the base.',
  'Copy {source} to {target} first.',
  'Item {name} is missing.',
  'Item {name} is missing from the list.',
  'Choose the folder [the one with data.json?] at {path}.',
];
const ZH = {
  'Folder found.': '已找到文件夹。',
  'The part reaches {size} above the base.': '部件高出底座 {size}。',
  'Copy {source} to {target} first.': '请先把 {source} 复制到 {target}。',
  'Item {name} is missing.': '缺少项目 {name}。',
  'Item {name} is missing from the list.': '列表中缺少项目 {name}。',
  'Choose the folder [the one with data.json?] at {path}.': '请在 {path} 选择文件夹（含 data.json 的那个）。',
};

afterEach(() => applyCatalog('en', {}));

describe('backendTexts', () => {
  const show = backendTexts(TEMPLATES);

  it('translates a line equal to a template', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Folder found.')).toBe('已找到文件夹。');
  });

  it('puts one captured value into the translation', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('The part reaches 4.5 in above the base.')).toBe('部件高出底座 4.5 in。');
  });

  it('puts several captured values into the translation', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Copy alpha.txt to C:\\Work\\beta first.')).toBe('请先把 alpha.txt 复制到 C:\\Work\\beta。');
  });

  it('takes the template with the most fixed characters when several match', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Item sample is missing from the list.')).toBe('列表中缺少项目 sample。');
    expect(show('Item sample is missing.')).toBe('缺少项目 sample。');
  });

  it('captures a value that holds a line break', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Item first\nsecond is missing.')).toBe('缺少项目 first\nsecond。');
  });

  it('reads brackets, dots, question marks and backslashes in a template literally', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Choose the folder [the one with data.json?] at D:\\Games\\(x86)\\sample.'))
      .toBe('请在 D:\\Games\\(x86)\\sample 选择文件夹（含 data.json 的那个）。');
    expect(show('Choose the folder [the one with dataXjson?] at D:\\x.')).toBe('Choose the folder [the one with dataXjson?] at D:\\x.');
    expect(show('Folder foundX')).toBe('Folder foundX');
  });

  it('is anchored at both ends', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Note: Folder found.')).toBe('Note: Folder found.');
    expect(show('Folder found. More.')).toBe('Folder found. More.');
  });

  it('returns a line that matches nothing as it came', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Something else entirely.')).toBe('Something else entirely.');
    expect(show('')).toBe('');
  });

  it('returns the line as it came when the template has no translation', () => {
    applyCatalog('zh-CN', {});
    expect(show('Item  sample  is missing.')).toBe('Item  sample  is missing.');
  });

  it('returns the line unchanged in English, byte for byte', () => {
    applyCatalog('en', ZH);
    const odd = 'Copy  alpha.txt   to\tbeta first.';
    expect(show(odd)).toBe(odd);
    expect(show('Folder found.')).toBe('Folder found.');
  });

  it('lets a page translate a captured value itself', () => {
    applyCatalog('zh-CN', ZH);
    const own = backendTexts(TEMPLATES, { values: { name: v => (v === 'sample' ? '样本' : v) } });
    expect(own('Item sample is missing.')).toBe('缺少项目样本。');
    expect(own('Item other is missing.')).toBe('缺少项目 other。');
  });

  it('never throws, also when a value hook does', () => {
    applyCatalog('zh-CN', ZH);
    const broken = backendTexts(TEMPLATES, { values: { name: () => { throw new Error('x'); } } });
    expect(broken('Item sample is missing.')).toBe('Item sample is missing.');
  });

  it('drops the space between Chinese text and a Chinese value as fill does', () => {
    applyCatalog('zh-CN', ZH);
    expect(show('Item 样本 is missing.')).toBe('缺少项目样本。');
    expect(show('Item Sample is missing.')).toBe('缺少项目 Sample。');
  });
});

describe('missingInRust', () => {
  let folder: string | undefined;
  afterEach(() => { if (folder) rmSync(folder, { recursive: true, force: true }); folder = undefined; });

  function rustFile(text: string) {
    folder = mkdtempSync(join(tmpdir(), 'backend-text-'));
    const path = join(folder, 'sample.rs');
    writeFileSync(path, text);
    return path;
  }

  it('finds fixed parts across line continuations, escapes and format holes', () => {
    const path = rustFile([
      'fn sample() -> String {',
      '    let a = "Folder found.";',
      '    let b = format!("The part reaches {:.1} in above the \\',
      '        base. Say \\"yes\\" in C:\\\\Data.");',
      '    let c = format!("Copy {source} to {target:?} first.");',
      '    format!("{a}{b}{c}")',
      '}',
    ].join('\n'));
    expect(missingInRust([
      'Folder found.',
      'The part reaches {size} above the base. Say "yes" in C:\\Data.',
      'Copy {source} to {target} first.',
    ], [path])).toEqual([]);
  });

  it('returns the templates whose fixed parts are not in the files', () => {
    const path = rustFile('const A: &str = "Folder found.";\nconst B: &str = "Item {} is missing.";\n');
    expect(missingInRust([
      'Folder found.',
      'Item {name} is missing.',
      'Folder was found.',
      'Item {name} is gone now.',
      'Ab {x} cd.',
    ], [path])).toEqual(['Folder was found.', 'Item {name} is gone now.']);
  });

  it('reads a path given from the repository root', () => {
    expect(missingInRust(['Folder found.', 'No such sentence here.'], ['src/i18n/backendText.ts'])).toEqual(['No such sentence here.']);
  });

  it('accepts a part found in any one of several files', () => {
    const first = rustFile('"Folder found."');
    const second = join(folder!, 'other.rs');
    writeFileSync(second, '"Item {} is missing."');
    expect(missingInRust(['Folder found.', 'Item {name} is missing.'], [first, second])).toEqual([]);
  });
});
