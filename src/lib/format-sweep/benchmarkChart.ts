import { graphic, type EChartsOption } from "../charts";
import type { ClusterSweepResult } from "../types";

export function benchmarkChartOptions(results: ClusterSweepResult[]): EChartsOption {
  const categories = results.map(r => r.cluster_size_kb >= 1024 ? `${r.cluster_size_kb / 1024} MB` : `${r.cluster_size_kb} KB`);
  const writeSpeeds = results.map(r => parseFloat(r.seq_write_mb_s.toFixed(1)));
  const readSpeeds = results.map(r => parseFloat(r.seq_read_mb_s.toFixed(1)));
  const iops = results.map(r => r.random_write_iops);

  return {
    backgroundColor: "transparent",
    tooltip: {
      trigger: "axis",
      axisPointer: { type: "shadow" },
      backgroundColor: "rgba(15, 23, 42, 0.95)",
      borderColor: "rgba(255, 255, 255, 0.12)",
      textStyle: { color: "#f8fafc", fontSize: 12 },
      formatter: (params: any) => {
        let str = `<div style="font-weight:700;margin-bottom:4px;">Cluster Size: ${params[0].axisValue}</div>`;
        params.forEach((p: any) => {
          str += `<div style="display:flex;align-items:center;justify-content:space-between;gap:12px;">
            <span>${p.marker} ${p.seriesName}:</span>
            <strong>${p.value} ${p.seriesName.includes('IOPS') ? 'IOPS' : 'MB/s'}</strong>
          </div>`;
        });
        return str;
      },
    },
    legend: {
      data: ["Seq Write (MB/s)", "Seq Read (MB/s)", "4K Random IOPS"],
      textStyle: { color: "#94a3b8", fontSize: 11 },
      top: 0,
    },
    grid: {
      left: 55,
      right: 55,
      top: 40,
      bottom: 30,
    },
    xAxis: {
      type: "category",
      data: categories,
      axisLine: { lineStyle: { color: "rgba(255, 255, 255, 0.15)" } },
      axisLabel: { color: "#cbd5e1", fontSize: 11, fontWeight: "bold" },
    },
    yAxis: [
      {
        type: "value",
        name: "MB/s",
        nameTextStyle: { color: "#64748b", fontSize: 10 },
        axisLabel: { color: "#94a3b8", fontSize: 10 },
        splitLine: { lineStyle: { color: "rgba(255, 255, 255, 0.05)" } },
      },
      {
        type: "value",
        name: "IOPS",
        nameTextStyle: { color: "#64748b", fontSize: 10 },
        axisLabel: { color: "#94a3b8", fontSize: 10 },
        splitLine: { show: false },
      },
    ],
    series: [
      {
        name: "Seq Write (MB/s)",
        type: "bar",
        data: writeSpeeds,
        itemStyle: {
          color: new graphic.LinearGradient(0, 0, 0, 1, [
            { offset: 0, color: "#10b981" },
            { offset: 1, color: "#047857" },
          ]),
          borderRadius: [4, 4, 0, 0],
        },
      },
      {
        name: "Seq Read (MB/s)",
        type: "bar",
        data: readSpeeds,
        itemStyle: {
          color: new graphic.LinearGradient(0, 0, 0, 1, [
            { offset: 0, color: "#38bdf8" },
            { offset: 1, color: "#0284c7" },
          ]),
          borderRadius: [4, 4, 0, 0],
        },
      },
      {
        name: "4K Random IOPS",
        type: "line",
        yAxisIndex: 1,
        data: iops,
        symbol: "circle",
        symbolSize: 7,
        itemStyle: { color: "#f59e0b" },
        lineStyle: { width: 2, color: "#f59e0b" },
      },
    ],
  };
}
