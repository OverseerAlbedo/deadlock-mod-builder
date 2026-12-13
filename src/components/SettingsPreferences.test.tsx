import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Settings } from '../models';
import { defaultArms, defaultBreastMotion, defaultFit } from '../models';
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
vi.mock('@tauri-apps/plugin-opener', () => ({openUrl: vi.fn()}));
import { SettingsPage } from './SettingsPage';

// Settings → General: Default fit for new models and Load 3D previews automatically.
const saved: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const props = {update: vi.fn(), persist: vi.fn(), busy: false, dirty: false, fail: vi.fn(), detect: vi.fn(), status: null, check: vi.fn(), fields: [], chooseTheme: vi.fn(), sectioned: true};

describe('Appearance preferences in Settings', () => {
  it('shows Preserve source proportions and automatic previews off for settings without the fields', () => {
    render(<SettingsPage {...props} settings={saved} savePreference={vi.fn()}/>);
    expect(screen.getByLabelText('Default fit for new models')).toHaveValue('preserve_proportions');
    expect(screen.getByLabelText('Load 3D previews automatically')).not.toBeChecked();
    expect(defaultFit(saved)).toBe('preserve_proportions');
    expect(defaultFit({default_fit_mode: 'something else'})).toBe('preserve_proportions');
    expect(defaultFit({default_fit_mode: 'match_target'})).toBe('match_target');
  });
  it('saves each choice at once, not as a tool-path change', () => {
    const savePreference = vi.fn(), update = vi.fn();
    render(<SettingsPage {...props} update={update} settings={{...saved, default_fit_mode: 'match_target', auto_previews: true}} savePreference={savePreference}/>);
    expect(screen.getByLabelText('Default fit for new models')).toHaveValue('match_target');
    expect(screen.getByLabelText('Load 3D previews automatically')).toBeChecked();
    fireEvent.change(screen.getByLabelText('Default fit for new models'), {target: {value: 'preserve_proportions'}});
    expect(savePreference).toHaveBeenLastCalledWith({default_fit_mode: 'preserve_proportions'});
    fireEvent.click(screen.getByLabelText('Load 3D previews automatically'));
    expect(savePreference).toHaveBeenLastCalledWith({auto_previews: false});
    expect(update).not.toHaveBeenCalled();
  });
  it('is disabled while the app is busy', () => {
    render(<SettingsPage {...props} busy settings={saved} savePreference={vi.fn()}/>);
    expect(screen.getByLabelText('Default fit for new models')).toBeDisabled();
    expect(screen.getByLabelText('Load 3D previews automatically')).toBeDisabled();
  });
  it('offers Arms for new models beside the default fit: your model’s own arms unless arms fitted to the hero is saved', () => {
    const savePreference = vi.fn();
    const {unmount} = render(<SettingsPage {...props} settings={saved} savePreference={savePreference}/>);
    const arms = screen.getByLabelText('Arms for new models');
    expect(arms).toHaveValue('own');
    expect(screen.getByRole('option', {name: 'Your model’s own arms'})).toBeInTheDocument();
    fireEvent.change(arms, {target: {value: 'fitted'}});
    expect(savePreference).toHaveBeenLastCalledWith({default_arms: 'fitted'});
    unmount();
    render(<SettingsPage {...props} busy settings={{...saved, default_arms: 'fitted'}} savePreference={savePreference}/>);
    expect(screen.getByLabelText('Arms for new models')).toHaveValue('fitted');
    expect(screen.getByLabelText('Arms for new models')).toBeDisabled();
    expect([defaultArms(saved), defaultArms({default_arms: 'fitted'}), defaultArms({default_arms: 'other'}), defaultArms(null)]).toEqual(['own', 'fitted', 'own', 'own']);
  });
  it('offers Breast motion for new models beside the arms: off unless on is saved, saved at once either way', () => {
    const savePreference = vi.fn(), update = vi.fn();
    const {unmount} = render(<SettingsPage {...props} update={update} settings={saved} savePreference={savePreference}/>);
    const breasts = screen.getByLabelText('Breast motion for new models');
    expect(breasts).toHaveValue('off');
    expect((Array.from((breasts as HTMLSelectElement).options)).map(option => option.textContent)).toEqual(['Off (default)', 'On']);
    expect(screen.getByText(/a new model starts with Breast motion on when Prepare model finds a chest pair/)).toBeVisible();
    fireEvent.change(breasts, {target: {value: 'on'}});
    expect(savePreference).toHaveBeenLastCalledWith({default_breast_motion: true});
    unmount();
    render(<SettingsPage {...props} update={update} settings={{...saved, default_breast_motion: true}} savePreference={savePreference}/>);
    expect(screen.getByLabelText('Breast motion for new models')).toHaveValue('on');
    fireEvent.change(screen.getByLabelText('Breast motion for new models'), {target: {value: 'off'}});
    expect(savePreference).toHaveBeenLastCalledWith({default_breast_motion: false});
    expect(update).not.toHaveBeenCalled();
    expect([defaultBreastMotion(saved), defaultBreastMotion({default_breast_motion: true}), defaultBreastMotion({default_breast_motion: false}), defaultBreastMotion(null)]).toEqual([false, true, false, false]);
  });
});
