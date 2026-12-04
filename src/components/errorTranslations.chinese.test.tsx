import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { errorHelp, errorText, errorTranslations, withoutTranslations } from '../api';
import { setLanguage } from '../i18n';
import { ErrorNotice } from './Primitives';
import { eventItems, shownBackendMessage, shownHelp, shownTitle, type AppEvent, type ErrorRecord } from './Notifications';

// An error of the backend carries its title and help in Chinese beside the English
// (troubleshooting.rs `translations`). The Chinese interface draws them; English draws the
// English; Copy for support and Technical details stay English in both.
const english = {cause:'The project file could not be read.', steps:['Close programs that hold it.', 'Try again.'], action:{label:'Open Settings', page:'settings'}};
const chinese = {cause:'无法读取项目文件。', steps:['关闭占用它的程序。', '重试。'], action:{label:'打开设置', page:'settings'}};
const error = {kind:'io', message:'The project file could not be read', details:'C:\\p.dmb.json\nlocked', help:english, translations:{'zh-CN':{message:'无法读取项目文件', help:chinese}}};
const plain = {kind:'io', message:'The project file could not be read', details:'C:\\p.dmb.json\nlocked', help:english};
const record: ErrorRecord = {title:error.message, details:errorText(error), help:errorHelp(error), translations:errorTranslations(error)};

function notice() {
  return render(<ErrorNotice {...record} shownTitle={shownTitle(record)} shownHelp={shownHelp(record.help, record.translations)} go={vi.fn()}/>);
}
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('error help in the interface language', () => {
  it('leaves the translations out of what is shown and copied as Technical details', () => {
    expect(errorText(error)).toBe(errorText(plain));
    expect(errorText(error)).not.toContain('translations');
    expect(withoutTranslations('text')).toBe('text');
    expect(withoutTranslations(plain)).toBe(plain);
  });
  it('draws the English in English', () => {
    notice();
    expect(screen.getByText('The project file could not be read')).toBeTruthy();
    expect(screen.getByText(english.cause)).toBeTruthy();
    expect(screen.getByText('Close programs that hold it.')).toBeTruthy();
    expect(screen.getByRole('button', {name:'Open Settings'})).toBeTruthy();
  });
  it('draws the title, cause, steps and button in Chinese, and copies the English', async () => {
    await act(() => setLanguage('zh-CN'));
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, 'clipboard', {value:{writeText}, configurable:true});
    notice();
    expect(screen.getByText('无法读取项目文件')).toBeTruthy();
    expect(screen.getByText(chinese.cause)).toBeTruthy();
    expect(screen.getByText('关闭占用它的程序。')).toBeTruthy();
    expect(screen.queryByText(english.cause)).toBeNull();
    const go = screen.getByRole('button', {name:'打开设置'});
    expect(go).toBeTruthy();
    fireEvent.click(screen.getByRole('button', {name:'复制支持信息'}));
    expect(writeText).toHaveBeenCalledWith([error.message, english.cause, errorText(plain)].join('\n\n'));
  });
  it('falls back to the English piece by piece', async () => {
    await act(() => setLanguage('zh-CN'));
    expect(shownHelp(english, undefined)).toBe(english);
    expect(shownHelp(null, error.translations)).toBeNull();
    expect(shownBackendMessage('Tool zz.exe failed', {'zh-CN':{help:chinese}})).toBe('Tool zz.exe failed');
    // The app's own title still wins over the backend's.
    expect(shownTitle({...record, own:{title:{text:'Test my setup'}}})).not.toBe('无法读取项目文件');
  });
  it('names the help button of an error notification in the interface language', async () => {
    await act(() => setLanguage('zh-CN'));
    const event: AppEvent = {id:'1', at:0, kind:'error', title:'Build failed', error:record};
    const [item] = eventItems([event], {go:vi.fn(), dismiss:vi.fn(), showDetails:vi.fn()});
    render(<>{item.body}</>);
    expect(screen.getByRole('button', {name:'打开设置'})).toBeTruthy();
    expect(screen.getByText('无法读取项目文件')).toBeTruthy();
  });
});
