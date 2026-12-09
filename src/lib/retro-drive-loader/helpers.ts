import type { DriveMechanicId, HistoricalMechanic } from "../retroStorageData";

export function getEraTheme(activeMechanic: HistoricalMechanic) {
  switch (activeMechanic.category) {
    case "early":
      return {
        glow: "rgba(245, 158, 11, 0.22)",
        border: "rgba(245, 158, 11, 0.35)",
        tagBg: "rgba(245, 158, 11, 0.12)",
        tagColor: "#fbbf24",
        badgeBorder: "rgba(245, 158, 11, 0.45)",
        pedestalGradient: "radial-gradient(ellipse at 50% 120%, rgba(245, 158, 11, 0.15) 0%, rgba(15, 23, 42, 0) 70%)",
        eraTag: "1940s–50s Electromechanical & Toroidal Core",
        provenance: "Amber phosphor CRT & woven copper core ring memory",
      };
    case "magnetic":
      return {
        glow: activeMechanic.id === "floppy" ? "rgba(16, 185, 129, 0.22)" : "rgba(56, 189, 248, 0.22)",
        border: activeMechanic.id === "floppy" ? "rgba(16, 185, 129, 0.35)" : "rgba(56, 189, 248, 0.35)",
        tagBg: activeMechanic.id === "floppy" ? "rgba(16, 185, 129, 0.12)" : "rgba(56, 189, 248, 0.12)",
        tagColor: activeMechanic.id === "floppy" ? "#34d399" : "#38bdf8",
        badgeBorder: activeMechanic.id === "floppy" ? "rgba(16, 185, 129, 0.45)" : "rgba(56, 189, 248, 0.45)",
        pedestalGradient: activeMechanic.id === "floppy"
          ? "radial-gradient(ellipse at 50% 120%, rgba(16, 185, 129, 0.15) 0%, rgba(15, 23, 42, 0) 70%)"
          : "radial-gradient(ellipse at 50% 120%, rgba(56, 189, 248, 0.15) 0%, rgba(15, 23, 42, 0) 70%)",
        eraTag: activeMechanic.id === "floppy" ? "1980s Personal Microcomputing" : "1950s–70s Mainframe Magnetic Media",
        provenance: activeMechanic.id === "floppy" ? "Terminal emerald phosphor & 3.5\" flexible magnetic mylar" : "IBM blue mainframe chassis, vacuum columns & 24\" platters",
      };
    case "optical":
      return {
        glow: "rgba(139, 92, 246, 0.22)",
        border: "rgba(139, 92, 246, 0.35)",
        tagBg: "rgba(139, 92, 246, 0.12)",
        tagColor: "#c084fc",
        badgeBorder: "rgba(139, 92, 246, 0.45)",
        pedestalGradient: "radial-gradient(ellipse at 50% 120%, rgba(139, 92, 246, 0.16) 0%, rgba(15, 23, 42, 0) 70%)",
        eraTag: "1980s Optical Laser Technology",
        provenance: "780nm semiconductor infrared laser & polycarbonate prism diffraction",
      };
    case "hybrid":
      return {
        glow: "rgba(6, 182, 212, 0.22)",
        border: "rgba(6, 182, 212, 0.35)",
        tagBg: "rgba(6, 182, 212, 0.12)",
        tagColor: "#22d3ee",
        badgeBorder: "rgba(6, 182, 212, 0.45)",
        pedestalGradient: "radial-gradient(ellipse at 50% 120%, rgba(6, 182, 212, 0.15) 0%, rgba(15, 23, 42, 0) 70%)",
        eraTag: "1990s–2010s Dynamic Caching & Solid-State Hybrid",
        provenance: "Onboard high-speed SDRAM buffers & SLC flash write caching",
      };
    case "enterprise":
    default:
      return {
        glow: "rgba(168, 85, 247, 0.24)",
        border: "rgba(168, 85, 247, 0.40)",
        tagBg: "rgba(168, 85, 247, 0.14)",
        tagColor: "#d8b4fe",
        badgeBorder: "rgba(168, 85, 247, 0.45)",
        pedestalGradient: "radial-gradient(ellipse at 50% 120%, rgba(168, 85, 247, 0.18) 0%, rgba(15, 23, 42, 0) 70%)",
        eraTag: "2020s Helium Hermetic & Silicon Packaging",
        provenance: "Laser-sealed hermetic helium atmosphere & twin independent voice coils",
      };
  }
}

export function getSeekMessage(id: DriveMechanicId, interactiveCount: number) {
  switch (id) {
    case "punchtape":
      return `🎞️ High-speed tape feed engaged: advancing at 30 MPH (1,000 chars/sec)!`;
    case "core":
      return `⚡ Coincident-current pulse fired: Ferrite ring flux flipped (0 ⇄ 1)!`;
    case "ramac":
      return `🛢️ Pneumatic cylinder air burst: carriage shot vertically to Platter #${(interactiveCount % 50) + 1}!`;
    case "tape":
      return `📼 Vacuum column suction activated: 112.5 IPS tape loop buffered!`;
    case "winchester":
      return `🪞 Voice-coil electromagnetic burst: flying head stepped to Track #${((interactiveCount * 23) % 400) + 1} at 10nm!`;
    case "floppy":
      return `💾 Metal shutter snapped open: lead-screw stepper motor clicked track-to-track!`;
    case "optical":
      return `💿 780nm semiconductor laser fired: objective lens focused on sub-micron pit spiral!`;
    case "cached_hdd":
      return `🧠 32 NCQ commands reordered in SDRAM buffer: elevator sweep executed!`;
    case "sshd_hybrid":
      return `⚡ Hot OS boot blocks pinned into 8GB SLC NAND flash: instant 0.1ms access!`;
    case "helium_optinand":
      return `🪶 Twin Mach.2 voice coils seeking in parallel: 554 MB/s dual-stream in pure Helium!`;
    default:
      return `⚡ Storage mechanism activated!`;
  }
}

export const speedPresets = [
{ mult: 0.5, label: "0.5× Slow-Mo" },
{ mult: 1,   label: "1× Era" },
{ mult: 2.5, label: "2.5× Turbo" }
];
