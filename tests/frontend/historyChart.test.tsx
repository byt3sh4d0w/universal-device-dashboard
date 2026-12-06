import { fireEvent, render } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import HistoryChart, { type ChartSeries } from '../../src/components/HistoryChart';
import type { HistoryPoint } from '../../src/lib/telemetry';

const { init, setOption, resize, dispose, dispatchAction } = vi.hoisted(() => ({
  init: vi.fn(), setOption: vi.fn(), resize: vi.fn(), dispose: vi.fn(), dispatchAction: vi.fn(),
}));

vi.mock('echarts/core', () => ({ init, use: vi.fn() }));

it('keeps axis hover enabled with full canvas repaint across live samples', () => {
  const observe = vi.fn();
  const disconnect = vi.fn();
  let onResize: (() => void) | undefined;
  vi.stubGlobal('ResizeObserver', class {
    constructor(callback: () => void) { onResize = callback; }
    observe = observe;
    disconnect = disconnect;
  });
  init.mockReturnValue({ setOption, resize, dispose, dispatchAction });
  const series: ChartSeries[] = [{ key: 'memory', label: 'Memory' }];
  const point: HistoryPoint = { time: 1_000, memory: 90, cpu: null, gpu: null, storage: null, rx: null, tx: null };
  const chart = (history: HistoryPoint[]) => <HistoryChart history={history} series={series}
    end={history.at(-1)!.time} minutes={1} theme="dark" kind="percent" label="Memory history" />;
  const view = render(chart([point]));

  try {
    view.rerender(chart([point, { ...point, time: 2_000, memory: null }, { ...point, time: 3_000, memory: 92 }]));
    expect(init).toHaveBeenCalledOnce();
    expect(init).toHaveBeenCalledWith(view.getByRole('img'), undefined, { renderer: 'canvas', useDirtyRect: false });
    expect(setOption).toHaveBeenLastCalledWith(expect.objectContaining({
      tooltip: expect.objectContaining({ show: true, trigger: 'axis', hideDelay: 0 }),
      series: [expect.objectContaining({ id: 'memory', connectNulls: false, data: [[1_000, 90], [2_000, null], [3_000, 92]] })],
    }), { replaceMerge: ['series'] });
    expect(observe).toHaveBeenCalledOnce();

    const host = view.getByRole('img');
    fireEvent.pointerMove(host);
    fireEvent.scroll(host.parentElement!);
    expect(dispatchAction).toHaveBeenCalledExactlyOnceWith({ type: 'updateAxisPointer', currTrigger: 'leave' });
    fireEvent.scroll(host.parentElement!);
    expect(dispatchAction).toHaveBeenCalledOnce();

    fireEvent.pointerMove(host);
    fireEvent.pointerLeave(host);
    expect(dispatchAction).toHaveBeenCalledTimes(2);
    fireEvent.pointerMove(host);
    onResize?.();
    expect(resize).toHaveBeenCalledOnce();
    expect(dispatchAction).toHaveBeenCalledTimes(3);
    fireEvent.pointerMove(host);
  } finally {
    view.unmount();
    vi.unstubAllGlobals();
  }
  expect(disconnect).toHaveBeenCalledOnce();
  expect(dispose).toHaveBeenCalledOnce();
  fireEvent.scroll(document.body);
  expect(dispatchAction).toHaveBeenCalledTimes(3);
});
