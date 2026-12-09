export function accelerationFactor(simTemp: number) {
  const tRefK = 273.15 + 25.0;
  const tUseK = 273.15 + simTemp;
  const ea = 1.1; // eV (standard tunnel oxide trap activation energy)
  const kb = 8.617333262145e-5; // eV/K
  const factor = Math.exp((ea / kb) * ((1.0 / tRefK) - (1.0 / tUseK)));
  return Math.max(0.1, factor);
}

export function retentionEstimate(simAgeYears: number, simCycles: number, arrheniusFactor: number) {
  const baseYears = Math.max(0.2, 5.0 - (simAgeYears * 0.35) - (simCycles * 0.001));
  return Math.max(0.1, baseYears / arrheniusFactor);
}

export function oxideLife(simAgeYears: number, simCycles: number) {
  const ageDegradation = simAgeYears * 3.5;
  const cycleDegradation = (simCycles / 3000.0) * 35.0;
  const remaining = 100.0 - ageDegradation - cycleDegradation;
  return Math.round(Math.max(10, Math.min(99, remaining)));
}

export const chargePositions = [255, 285, 315, 345, 375, 405, 435, 465, 495, 525, 555, 585, 615] as const;

export const papers = [
  {
    "venue": "USENIX FAST '12",
    "year": "2012",
    "badge": "Milestone Citation",
    "title": "Flash Correct-and-Refresh: Retention-Aware Error Management for NAND Flash Memory",
    "summary": "Showed that as flash memory cells wear down from Program/Erase cycling, trapped electrons in the dielectric oxide cause the Incremental Step Pulse Programming (ISPP) loop to require up to 3× more retry pulses, causing tail write latency ($p99$) to explode long before unrecoverable I/O errors occur.",
    "source": "Carnegie Mellon & LSI",
    "url": "https://www.usenix.org/conference/fast12/technical-sessions/presentation/cai",
    "label": "Read Paper at USENIX ↗"
  },
  {
    "venue": "30th Chaos Communication Congress (30C3)",
    "year": "2013",
    "badge": "Silicon Architecture",
    "title": "On Hacking MicroSD Cards: The Secret Microcontroller Inside",
    "summary": "Proved that all consumer SD cards contain an autonomous 32-bit ARM or 8-bit 8051 microcontroller running Flash Translation Layer (FTL) firmware that actively manages bad block tables and wear leveling invisibly from the operating system.",
    "source": "30C3 presentation",
    "url": "https://www.bunniestudios.com/blog/?p=3554",
    "label": "Read Conference Post ↗"
  },
  {
    "venue": "IEEE Transactions on Electron Devices",
    "year": "1998 / 2017",
    "badge": "Dielectric Physics",
    "title": "Percolation Model for the Breakdown of Thin Silicon Dioxide Dielectric Films",
    "summary": "Established the quantum percolation model proving that neutral trap states generated randomly across the ~8nm $SiO_2$ tunnel barrier eventually align into conductive leakage paths, explaining Stress-Induced Leakage Current (SILC).",
    "source": "IMEC",
    "url": null,
    "label": "Read Conference Post ↗"
  }
] as const;
