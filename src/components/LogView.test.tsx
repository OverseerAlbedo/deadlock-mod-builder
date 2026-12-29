import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { LogView, visibleRange } from './LogView';
import type { LogEntry } from '../models';

describe('Complete log virtual view', () => {
  const entries: LogEntry[] = Array.from({length:10000},(_,sequence) => ({sequence,timestamp_utc:'2026-10-06T00:00:00Z',level:sequence === 9876 ? 'error' : 'info',message:sequence === 9876 ? 'A specific Unicode error: 模型' : `Compiler output ${sequence}`}));
  it('renders a bounded window of a long log and can find an offscreen error', () => {
    render(<LogView entries={entries} copy={() => {}} save={() => {}} busy={false} />);
    expect(screen.getAllByTestId('log-line').length).toBeLessThan(60);
    expect(screen.getByText('Compiler output 9999')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Search logs'), {target:{value:'模型'}});
    expect(screen.getAllByTestId('log-line')).toHaveLength(1);
    expect(screen.getByText('A specific Unicode error: 模型')).toBeInTheDocument();
    expect(screen.getByText(/10,000 recent records retained/)).toBeInTheDocument();
  });
  it('clear view does not remove retained data or change full-log actions', () => {
    const copy = vi.fn(), save = vi.fn();
    const {rerender} = render(<LogView entries={entries} copy={copy} save={save} busy={false} />);
    fireEvent.click(screen.getByText('Clear view'));
    expect(screen.queryAllByTestId('log-line')).toHaveLength(0);
    fireEvent.click(screen.getByText('Copy session log')); fireEvent.click(screen.getByText('Save complete log…'));
    expect(copy).toHaveBeenCalledOnce(); expect(save).toHaveBeenCalledOnce();
    rerender(<LogView entries={[...entries,{sequence:10000,timestamp_utc:'',level:'warning',message:'New output'}]} copy={copy} save={save} busy={false} />);
    expect(screen.getByText('New output')).toBeInTheDocument();
    expect(screen.getByText(/10,001 recent records retained/)).toBeInTheDocument();
  });
  it('draws no row for an empty line of tool output', () => {
    const output: LogEntry[] = [
      {sequence:0,timestamp_utc:'2026-10-06T00:00:00Z',level:'info',message:'[a stdout] --- Wrote 2 files\r\n\r\n'},
      {sequence:1,timestamp_utc:'2026-10-06T00:00:01Z',level:'info',message:'   '},
      {sequence:2,timestamp_utc:'2026-10-06T00:00:02Z',level:'info',message:'Step one\n\nStep two'},
    ];
    render(<LogView entries={output} copy={() => {}} save={() => {}} busy={false} />);
    expect(screen.getAllByTestId('log-line').map(line => line.textContent)).toEqual([
      expect.stringContaining('[a stdout] --- Wrote 2 files'), expect.stringContaining('Step one'), expect.stringContaining('Step two'),
    ]);
  });
  it('bounds the overscan range', () => {
    expect(visibleRange(10000,0,230)).toEqual({start:0,end:30});
    expect(visibleRange(10,0,230)).toEqual({start:0,end:10});
  });
  it('puts more of the page above the bar, so the bar ends the page', () => {
    render(<LogView entries={[]} copy={() => {}} save={() => {}} busy={false}><section id="more-output">More</section></LogView>);
    const page = document.querySelector('.logs-studio')!;
    expect(page.lastElementChild).toHaveClass('studio-action-bar');
    expect(page.lastElementChild!.previousElementSibling).toHaveAttribute('id', 'more-output');
  });
});
