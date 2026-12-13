import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

// The Chinese Handbook glossary lists its words in Hanyu Pinyin order under the letter of each word's first
// syllable; a word that starts with a Latin letter stands under that letter, ahead of the Chinese words there.
const root = join(__dirname, '..', '..');
const glossary = readFileSync(join(root, 'docs', 'zh-CN', 'handbook', 'glossary.md'), 'utf8').replace(/\r\n/g, '\n');
const readingsFile = join(root, 'src-tauri', 'crates', 'deadlock-preparation', 'resources', 'blender', 'cjk_readings.txt');

// First (most common) reading of each character, without tones.
const readings = new Map<string, string>();
for (const line of readFileSync(readingsFile, 'utf8').split('\n')) {
  if (!line || line.startsWith('#')) continue;
  const [reading, chars] = line.split('\t');
  for (const char of chars ?? '') if (!readings.has(char)) readings.set(char, reading);
}

// Words whose first character is read here with another sound than its most common one: the letter they stand
// under, and a character of that sound to sort them by.
const OTHER_SOUND: Record<string, { letter: string; sortAs: string }> = {
  重新: { letter: 'c', sortAs: '崇新' }, // chóngxīn, not zhòng
};

const collator = new Intl.Collator('zh-CN');
const latin = (term: string) => /^[A-Za-z]/.test(term);

function letterOf(term: string): string {
  const other = Object.entries(OTHER_SOUND).find(([word]) => term.startsWith(word));
  if (other) return other[1].letter;
  if (latin(term)) return term[0].toLowerCase();
  const reading = readings.get(term[0]);
  if (!reading) throw new Error(`no reading for ${term}`);
  return reading[0];
}

function sortForm(term: string): string {
  const other = Object.entries(OTHER_SOUND).find(([word]) => term.startsWith(word));
  return other ? other[1].sortAs + term.slice(other[0].length) : term;
}

function sections(): { letter: string; terms: string[] }[] {
  const out: { letter: string; terms: string[] }[] = [];
  for (const line of glossary.split('\n')) {
    const heading = /^## (.+)$/.exec(line);
    if (heading) out.push({ letter: heading[1], terms: [] });
    const entry = /^\*\*([^*]+)\*\*/.exec(line);
    if (entry) {
      expect(out.length, `"${entry[1]}" stands before the first letter`).toBeGreaterThan(0);
      out[out.length - 1].terms.push(entry[1].replace(/`/g, ''));
    }
  }
  return out;
}

describe('the Chinese Handbook glossary', () => {
  it('says it is in pinyin order', () => {
    expect(glossary).toContain('按汉语拼音顺序排列');
    expect(glossary).not.toContain('按英文从 A 到 Z 排列');
  });

  it('has one letter heading per letter, from A to Z, none empty', () => {
    const letters = sections().map((s) => s.letter);
    for (const letter of letters) expect(letter).toMatch(/^[A-Z]$/);
    expect([...letters].sort()).toEqual(letters);
    expect(new Set(letters).size).toBe(letters.length);
    for (const s of sections()) expect(s.terms.length, `letter ${s.letter}`).toBeGreaterThan(0);
  });

  it('keeps all its words', () => {
    const terms = sections().flatMap((s) => s.terms);
    const english = readFileSync(join(root, 'docs', 'handbook', 'glossary.md'), 'utf8').split('\n').filter((l) => l.startsWith('**'));
    expect(terms.length).toBe(english.length);
  });

  it('names the same words as the English page: the English name in brackets, or the word itself when it is Latin only', () => {
    const named = glossary.split('\n').filter((l) => l.startsWith('**')).map((line) => {
      const [, term, bracket] = /^\*\*([^*]+)\*\*(?:（([^）]+)）)?/.exec(line)!;
      const word = term.replace(/`/g, '');
      // A word of Latin letters only (Blender, DMX, VPK …) is its own English name.
      if (!/[㐀-鿿]/.test(word)) return word;
      expect(bracket, `${word} has its English name in brackets`).toBeTruthy();
      // What follows a Chinese comma says which kind of word it is (标记, 共享, LOD …), not its name.
      return bracket.split('，')[0];
    });
    const english = readFileSync(join(root, 'docs', 'handbook', 'glossary.md'), 'utf8').replace(/\r\n/g, '\n').split('\n')
      .filter((l) => l.startsWith('**')).map((l) => /^\*\*([^*]+)\*\*/.exec(l)![1].replace(/`/g, ''));
    const sorted = (words: string[]) => words.map((w) => w.toLowerCase()).sort();
    expect(sorted(named)).toEqual(sorted(english));
  });

  it('puts each word under the letter of its first syllable, in pinyin order there', () => {
    for (const { letter, terms } of sections()) {
      for (const term of terms) expect(letterOf(term), term).toBe(letter.toLowerCase());
      for (let i = 1; i < terms.length; i += 1) {
        const [a, b] = [terms[i - 1], terms[i]];
        if (latin(b)) {
          expect(latin(a), `${a} before ${b}`).toBe(true);
          expect(a.toLowerCase() <= b.toLowerCase(), `${a} before ${b}`).toBe(true);
        } else if (!latin(a)) {
          expect(collator.compare(sortForm(a), sortForm(b)), `${a} before ${b}`).toBeLessThanOrEqual(0);
        }
      }
    }
  });
});
