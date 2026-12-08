import type { HealthSnapshot } from "../types";
import type { EChartsOption } from "../charts";

export function historyChartOptions(history: HealthSnapshot[]): EChartsOption {
  const dates = history.map(h => new Date(h.timestamp * 1000).toLocaleDateString());
  const scores = history.map(h => h.health_score);
  const temps = history.map(h => h.temperature ?? null);

  return {
    backgroundColor: "transparent",
    grid: { left: 40, right: 20, top: 20, bottom: 30 },
    tooltip: { trigger: "axis" },
    xAxis: { type: "category", data: dates, axisLabel: { fontSize: 10 } },
    yAxis: [
      { type: "value", name: "Score", min: 0, max: 100, axisLabel: { fontSize: 10 } },
      { type: "value", name: "°C", axisLabel: { fontSize: 10 } },
    ],
    series: [
      {
        name: "Health Score",
        type: "line",
        data: scores,
        smooth: true,
        lineStyle: { color: "#22c55e", width: 2 },
        areaStyle: { color: "rgba(34,197,94,0.1)" },
        symbol: "none",
      },
      {
        name: "Temperature",
        type: "line",
        yAxisIndex: 1,
        data: temps,
        smooth: true,
        lineStyle: { color: "#f59e0b", width: 2 },
        symbol: "none",
      },
    ],
  };
}
