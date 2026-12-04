import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Settings } from '../models';
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
vi.mock('@tauri-apps/plugin-opener', () => ({openUrl: vi.fn()}));
import { ReachNotice } from './ReachNotice';
import { acceptedNotices, acceptNotice, forgetReachNotices, NOTICES_ACCEPTED } from './reachNotices';
import { SettingsPage } from './SettingsPage';

// The notice before changes that reach beyond the hero: one component, the caller's sentences.
const NOTICE = {kind: 'all-mods' as const, title: 'Sample title', sentences: ['First sample sentence.', 'Second sample sentence.'], accept: 'Turn it on'};
const section = (held: string | null = null) => <ReachNotice {...NOTICE} held={held}><label>Sample field<input/></label></ReachNotice>;

beforeEach(() => { localStorage.removeItem(NOTICES_ACCEPTED); forgetReachNotices(); });

describe('ReachNotice', () => {
  it('greys its section until the one accept, then stays accepted on this PC', () => {
    const {unmount} = render(section());
    const notice = screen.getByRole('region', {name: 'Sample title'});
    expect(notice).toHaveTextContent('First sample sentence.');
    expect(notice).toHaveTextContent('Second sample sentence.');
    expect(notice).toHaveTextContent('Asked once on this PC. Settings can show it again.');
    expect(screen.queryByRole('textbox', {name: 'Sample field'})).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'Turn it on'}));
    expect(screen.getByRole('textbox', {name: 'Sample field'})).toBeInTheDocument();
    expect(screen.getByText('Accepted on this PC.')).toBeInTheDocument();
    unmount();
    render(section());
    expect(screen.queryByRole('region', {name: 'Sample title'})).not.toBeInTheDocument();
    expect(acceptedNotices()).toEqual(['all-mods']);
  });

  it('shows the held sentence instead of the notice for a project that already holds such changes', () => {
    render(section('Sample held sentence.'));
    expect(screen.getByRole('note')).toHaveTextContent('Sample held sentence.');
    expect(screen.getByRole('textbox', {name: 'Sample field'})).toBeInTheDocument();
    expect(screen.queryByRole('button', {name: 'Turn it on'})).not.toBeInTheDocument();
    expect(acceptedNotices()).toEqual([]);
  });

  it('still opens the section for the session when the storage cannot be written', () => {
    const setItem = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('quota'); });
    const getItem = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('blocked'); });
    render(section());
    fireEvent.click(screen.getByRole('button', {name: 'Turn it on'}));
    expect(screen.getByRole('textbox', {name: 'Sample field'})).toBeInTheDocument();
    setItem.mockRestore(); getItem.mockRestore();
  });
});

describe('Settings → Show these notices again', () => {
  const saved: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
  const props = {update: vi.fn(), persist: vi.fn(), busy: false, dirty: false, fail: vi.fn(), detect: vi.fn(), status: null, check: vi.fn(), fields: [], chooseTheme: vi.fn(), sectioned: true, savePreference: vi.fn(), settings: saved};

  it('shows only once a notice was accepted, and shows the notices again', () => {
    render(<SettingsPage {...props}/>);
    expect(screen.queryByRole('button', {name: 'Show these notices again'})).not.toBeInTheDocument();
    act(() => acceptNotice('all-mods'));
    expect(screen.getByText('The notices before changes for all your mods were accepted on this PC.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'Show these notices again'}));
    expect(acceptedNotices()).toEqual([]);
    expect(localStorage.getItem(NOTICES_ACCEPTED)).toBeNull();
    expect(screen.queryByRole('button', {name: 'Show these notices again'})).not.toBeInTheDocument();
  });
});
