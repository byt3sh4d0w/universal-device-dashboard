import { LineChart } from 'echarts/charts';
import type { LineSeriesOption } from 'echarts/charts';
import { GridComponent, TooltipComponent } from 'echarts/components';
import type { GridComponentOption, TooltipComponentOption } from 'echarts/components';
import { init, use } from 'echarts/core';
import type { ComposeOption, EChartsType } from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';
import { memo, useEffect, useRef } from 'react';
import { formatBytes, formatPercent, formatRate } from '../lib/format';
import type { HistoryPoint } from '../lib/telemetry';
import type { Preferences } from '../lib/settings';

use([LineChart, GridComponent, TooltipComponent, CanvasRenderer]);

type ChartOptions = ComposeOption<LineSeriesOption | GridComponentOption | TooltipComponentOption>;
type ChartKey = 'cpu' | 'memory' | 'gpu' | 'storage' | 'rx' | 'tx';

export type ChartSeries = { label: string } & (
  { key: ChartKey; read?: never } | { key: string; read: (point: HistoryPoint) => number | null }
);

const pointValue = (point: HistoryPoint, series: ChartSeries) => series.read ? series.read(point) : point[series.key];

export default memo(function HistoryChart({
  history, series, end, minutes, theme, kind, label, maximum, showScale = false, historical = false,
}: {
  history: HistoryPoint[];
  series: ChartSeries[];
  end: number;
  minutes: number;
  theme: Preferences['theme'];
  kind: 'percent' | 'rate' | 'bytes' | 'temperature';
  maximum?: number | null;
  showScale?: boolean;
  historical?: boolean;
  label: string;
}) {
  const root = useRef<HTMLDivElement>(null);
  const chart = useRef<EChartsType>(undefined);

  useEffect(() => {
    const host = root.current;
    if (!host) return;
    // ECharts 6.1.0 can leave cleared rectangles behind during axis hover with partial repaint (#21634).
    const instance = init(host, undefined, { renderer: 'canvas', useDirtyRect: false });
    chart.current = instance;
    let hovering = false;
    const trackHover = () => { hovering = true; };
    const clearHover = () => {
      if (!hovering) return;
      hovering = false;
      instance.dispatchAction({ type: 'updateAxisPointer', currTrigger: 'leave' });
    };
    // Scrolling can move the canvas under a stationary pointer without a canvas move event.
    host.addEventListener('pointermove', trackHover, { passive: true });
    host.addEventListener('pointerleave', clearHover);
    window.addEventListener('scroll', clearHover, { capture: true, passive: true });
    const observer = new ResizeObserver(() => {
      clearHover();
      instance.resize();
    });
    observer.observe(host);
    return () => {
      host.removeEventListener('pointermove', trackHover);
      host.removeEventListener('pointerleave', clearHover);
      window.removeEventListener('scroll', clearHover, true);
      observer.disconnect();
      instance.dispose();
      chart.current = undefined;
    };
  }, []);

  useEffect(() => {
    const gridColor = theme === 'dark' ? '#48405c' : '#d9cbe7';
    const colors = theme === 'dark' ? ['#cf94fa', '#7b9eea'] : ['#8c43c0', '#385bb3'];
    const format = kind === 'percent' ? formatPercent : kind === 'bytes' ? formatBytes : kind === 'temperature'
      ? (value: number | null) => value === null ? 'Unavailable' : `${value.toFixed(1)} °C` : formatRate;
    const showSeries = history.some((point) => series.some((item) => pointValue(point, item) !== null));
    const options: ChartOptions = {
      animation: false,
      grid: showScale
        ? { top: 9, left: kind === 'percent' ? 38 : 68, right: historical ? 18 : 6, bottom: historical ? 29 : 10, show: true, borderColor: gridColor }
        : { top: 1, left: 1, right: 1, bottom: 2, show: true, borderColor: gridColor },
      tooltip: {
        show: showSeries,
        trigger: 'axis',
        hideDelay: 0,
        confine: true,
        renderMode: 'richText',
        backgroundColor: theme === 'dark' ? '#28263a' : '#ffffff',
        borderColor: gridColor,
        textStyle: { color: theme === 'dark' ? '#f0edf6' : '#211a2b' },
        valueFormatter: (value) => format(typeof value === 'number' ? value : null),
      },
      xAxis: {
        type: 'time',
        min: end - minutes * 60_000,
        max: end,
        splitNumber: 6,
        axisLine: { show: false },
        axisTick: { show: false },
        axisLabel: { show: historical, hideOverlap: true, color: theme === 'dark' ? '#a8a1bc' : '#61566e' },
        splitLine: { show: true, lineStyle: { color: gridColor } },
      },
      yAxis: {
        type: 'value',
        min: kind === 'temperature' ? 'dataMin' : 0,
        max: kind === 'percent' ? 100 : maximum && maximum > 0 ? maximum : undefined,
        splitNumber: 4,
        interval: showScale && kind === 'percent' ? 25 : undefined,
        axisLabel: { show: showScale, color: theme === 'dark' ? '#a8a1bc' : '#61566e', fontSize: 10, formatter: (value: number) => format(value) },
        splitLine: { lineStyle: { color: gridColor } },
      },
      series: series.map((item, index) => {
        const points = history.map((point) => [point.time, pointValue(point, item)]);
        return {
          id: item.key,
          name: item.label,
          type: 'line',
          data: points,
          showSymbol: points.reduce((count, [, value]) => count + Number(value !== null), 0) === 1,
          symbolSize: 5,
          connectNulls: false,
          lineStyle: { width: 1.5, color: colors[index] },
          itemStyle: { color: colors[index] },
          areaStyle: { color: colors[index], opacity: index === 0 ? 0.29 : 0.17 },
        };
      }),
    };
    chart.current?.setOption(options, { replaceMerge: ['series'] });
  }, [history, series, end, minutes, theme, kind, maximum, showScale, historical]);

  return <div ref={root} className="history-chart" role="img" aria-label={label} />;
});
