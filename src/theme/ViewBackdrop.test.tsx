import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { themeById } from './themes';
import { ViewLookButton, ViewLookProvider, useViewStage } from './ViewBackdrop';

function Stage() {
  const stage = useViewStage();
  return <div data-testid="stage" {...stage}/>;
}

describe('The light backdrop button in a 3D view\'s bar', () => {
  it('shows a dark theme\'s views dark, and turns every view light when pressed', () => {
    const choose = vi.fn();
    render(<ViewLookProvider theme={themeById('original')} choice="" choose={choose}><Stage/><ViewLookButton/></ViewLookProvider>);
    expect(screen.getByTestId('stage')).toHaveAttribute('data-look', 'dark');
    const button = screen.getByRole('button', {name: 'Light backdrop'});
    expect(button).toHaveAttribute('aria-pressed', 'false');
    expect(button.getAttribute('title')).toMatch(/every 3D view/);
    fireEvent.click(button);
    expect(choose).toHaveBeenCalledWith('light');
  });
  it('shows a light theme\'s views light, and turns them dark when pressed again', () => {
    const choose = vi.fn();
    render(<ViewLookProvider theme={themeById('snow-country')} choice="" choose={choose}><Stage/><ViewLookButton/></ViewLookProvider>);
    expect(screen.getByTestId('stage')).toHaveAttribute('data-look', 'light');
    const button = screen.getByRole('button', {name: 'Light backdrop'});
    expect(button).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(button);
    expect(choose).toHaveBeenCalledWith('dark');
  });
  it('keeps the user\'s choice over the theme', () => {
    render(<ViewLookProvider theme={themeById('original')} choice="light" choose={vi.fn()}><Stage/></ViewLookProvider>);
    expect(screen.getByTestId('stage')).toHaveAttribute('data-look', 'light');
    expect(screen.getByTestId('stage').style.background).toContain('radial-gradient');
  });
  it('draws a dark view and no button where nothing can save the choice', () => {
    render(<><Stage/><ViewLookButton/></>);
    expect(screen.getByTestId('stage')).toHaveAttribute('data-look', 'dark');
    expect(screen.queryByRole('button')).toBeNull();
  });
});

describe('The light backdrop button in a narrow window', () => {
  it('keeps its name as its accessible name when only its mark shows, and its name sits in its own span', () => {
    render(<ViewLookProvider theme={themeById('original')} choice="" choose={vi.fn()}><ViewLookButton/></ViewLookProvider>);
    const button = screen.getByRole('button', {name: 'Light backdrop'});
    expect(button).toHaveAttribute('aria-label', 'Light backdrop');
    expect(button.querySelector('.view-look-name')).toHaveTextContent('Light backdrop');
  });
  it('shows only the mark in every view bar below 1440 px, and keeps each group of a view bar together', async () => {
    const { readFileSync } = await import('node:fs');
    const css = readFileSync(`${process.cwd()}/src/theme/viewBackdrop.css`, 'utf8');
    expect(css).toMatch(/@media \(max-width: 1439px\) \{\s*\.view-look-name \{ display: none; \}\s*\.studio-view-bar \.viewport-toolbar > \.row, \.studio-view-bar-end \{ flex-wrap: nowrap; \}/);
  });
});
