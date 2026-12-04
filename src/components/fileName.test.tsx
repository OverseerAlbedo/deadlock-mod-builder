import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { FileName } from './Paths';

describe('A file name in a narrow column', () => {
  it('may break after its separators, never inside its last letters and extension', () => {
    const { container } = render(<p><FileName name="pak22_dirARCANE.vpk"/></p>);
    expect(container.textContent).toBe('pak22_dirARCANE.vpk');
    expect(container.querySelector('.file-name-end')).toHaveTextContent('ANE.vpk');
    expect(container.querySelectorAll('wbr')).toHaveLength(1);
  });
  it('keeps a path whole as text, with break points after each folder', () => {
    const { container } = render(<p><FileName name="models/heroes/materials/hair_ababed48.vmat"/></p>);
    expect(container.textContent).toBe('models/heroes/materials/hair_ababed48.vmat');
    expect(container.querySelector('.file-name-end')).toHaveTextContent('d48.vmat');
    expect(container.querySelectorAll('wbr')).toHaveLength(4);
  });
  it('keeps a short name or one without an extension as it is', () => {
    const { container } = render(<p><FileName name="README"/></p>);
    expect(container.textContent).toBe('README');
    expect(container.querySelector('.file-name-end')).toHaveTextContent('README');
  });
});
