import type { Volume } from "../types";

export function guessDevice(vol: Volume): string {
  if (vol.device_name) return vol.device_name;
  if (vol.mount_point === "/") return "/dev/disk0";
  return vol.mount_point;
}

export function temperatureDescription(celsius: number): string {
  if (celsius < 55) return "Optimal operating range";
  if (celsius < 70) return "Warm under active load";
  return "Thermal throttling risk";
}
