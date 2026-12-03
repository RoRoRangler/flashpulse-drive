<script lang="ts">
  import { onMount } from "svelte";

  let {
    size = "hero",
    label = "Interrogating NAND flash architecture…",
    subStatus,
    autoCycle = true,
  }: {
    size?: "hero" | "card" | "compact";
    label?: string;
    subStatus?: string;
    autoCycle?: boolean;
  } = $props();

  const telemetryList = [
    "Interrogating NAND silicon registers",
    "Measuring Direct-I/O latency",
    "Calculating Wear-Leveling telemetry",
    "Analyzing controller health",
    "Reading Fowler-Nordheim dielectric barrier",
    "Auditing bad block remapping table",
    "Cross-referencing CID factory fuses",
  ];

  let currentSubIndex = $state(0);
  let isFading = $state(false);

  const activeStatus = $derived(
    subStatus ?? telemetryList[currentSubIndex]
  );

  onMount(() => {
    if (!autoCycle || subStatus) return;

    const interval = setInterval(() => {
      isFading = true;
      setTimeout(() => {
        currentSubIndex = (currentSubIndex + 1) % telemetryList.length;
        isFading = false;
      }, 200);
    }, 2400);

    return () => clearInterval(interval);
  });
</script>

<div class="silicon-pulse-container mode-{size}" role="status" aria-live="polite">
  {#if size === "compact"}
    <div class="compact-silicon-chip">
      <div class="chip-pin pin-top"></div>
      <div class="chip-pin pin-bottom"></div>
      <div class="chip-core-pulse"></div>
    </div>
    <div class="compact-text-stack">
      <span class="loader-main-label">
        {label}
        <span class="ellipsis-wrap">
          <span class="dot dot-1">.</span><span class="dot dot-2">.</span><span class="dot dot-3">.</span>
        </span>
      </span>
      {#if subStatus}
        <span class="compact-sub-label">{subStatus}</span>
      {/if}
    </div>
  {:else}
    <!-- Concentric Breathing Aura Rings -->
    <div class="aura-stage">
      <div class="aura-ring ring-outer"></div>
      <div class="aura-ring ring-mid"></div>
      <div class="aura-ring ring-inner"></div>

      <!-- Silicon NAND Die Package -->
      <div class="silicon-package">
        <!-- Perimeter metallic solder contacts -->
        <div class="solder-pins pins-top">
          {#each Array(6) as _, i}
            <span class="solder-pin"></span>
          {/each}
        </div>
        <div class="solder-pins pins-bottom">
          {#each Array(6) as _, i}
            <span class="solder-pin"></span>
          {/each}
        </div>
        <div class="solder-pins pins-left">
          {#each Array(6) as _, i}
            <span class="solder-pin"></span>
          {/each}
        </div>
        <div class="solder-pins pins-right">
          {#each Array(6) as _, i}
            <span class="solder-pin"></span>
          {/each}
        </div>

        <!-- Micro-die silicon body with beveled substrate -->
        <div class="silicon-die">
          <!-- Hardware Silicon Graphic SVG -->
          <svg
            class="die-circuit-svg"
            viewBox="0 0 100 100"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
          >
            <defs>
              <linearGradient id="pulse-gradient-{size}" x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stop-color="#06b6d4" />
                <stop offset="50%" stop-color="#38bdf8" />
                <stop offset="85%" stop-color="#ec4899" />
                <stop offset="100%" stop-color="#a855f7" />
              </linearGradient>

              <radialGradient id="die-glow-{size}" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#06b6d4" stop-opacity="0.3" />
                <stop offset="60%" stop-color="#ec4899" stop-opacity="0.12" />
                <stop offset="100%" stop-color="#0f172a" stop-opacity="0" />
              </radialGradient>

              <filter id="glow-filter-{size}" x="-20%" y="-20%" width="140%" height="140%">
                <feGaussianBlur stdDeviation="2.5" result="blur" />
                <feComposite in="SourceGraphic" in2="blur" operator="over" />
              </filter>
            </defs>

            <!-- Radial Background Glow -->
            <rect x="2" y="2" width="96" height="96" rx="12" fill="url(#die-glow-{size})" />

            <!-- Silicon Micro-bus Lines (Etched circuitry) -->
            <g class="circuit-bus-lines" stroke="rgba(255, 255, 255, 0.08)" stroke-width="0.75">
              <line x1="8" y1="20" x2="34" y2="20" />
              <line x1="34" y1="20" x2="42" y2="28" />
              <line x1="66" y1="20" x2="92" y2="20" />
              <line x1="58" y1="28" x2="66" y2="20" />

              <line x1="8" y1="80" x2="34" y2="80" />
              <line x1="34" y1="80" x2="42" y2="72" />
              <line x1="66" y1="80" x2="92" y2="80" />
              <line x1="58" y1="72" x2="66" y2="80" />

              <circle cx="8" cy="20" r="1.5" fill="#38bdf8" opacity="0.6" />
              <circle cx="92" cy="20" r="1.5" fill="#ec4899" opacity="0.6" />
              <circle cx="8" cy="80" r="1.5" fill="#38bdf8" opacity="0.6" />
              <circle cx="92" cy="80" r="1.5" fill="#ec4899" opacity="0.6" />
            </g>

            <!-- Memory Cell Array Grid Matrix -->
            <g class="nand-gate-matrix" stroke="rgba(6, 182, 212, 0.15)" stroke-width="0.6">
              <line x1="28" y1="36" x2="72" y2="36" stroke-dasharray="2 2" />
              <line x1="28" y1="64" x2="72" y2="64" stroke-dasharray="2 2" />
              <line x1="36" y1="28" x2="36" y2="72" stroke-dasharray="2 2" />
              <line x1="64" y1="28" x2="64" y2="72" stroke-dasharray="2 2" />
            </g>

            <!-- Physical Oscilloscope Pulse Wave (ISPP stepped voltage & tunneling heartbeat) -->
            <path
              class="oscilloscope-wave-bg"
              d="M 6 50 L 22 50 L 28 32 L 35 68 L 42 40 L 48 50 L 60 50 L 66 24 L 73 76 L 80 44 L 86 50 L 94 50"
              stroke="rgba(6, 182, 212, 0.25)"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
            <path
              class="oscilloscope-wave-active"
              d="M 6 50 L 22 50 L 28 32 L 35 68 L 42 40 L 48 50 L 60 50 L 66 24 L 73 76 L 80 44 L 86 50 L 94 50"
              stroke="url(#pulse-gradient-{size})"
              stroke-width="2.4"
              stroke-linecap="round"
              stroke-linejoin="round"
              filter="url(#glow-filter-{size})"
            />

            <!-- Central Microcontroller Die Heartbeat Indicator -->
            <circle cx="50" cy="50" r="4.5" class="die-core-dot" fill="#06b6d4" />
            <circle cx="50" cy="50" r="8" class="die-core-ripple" stroke="#ec4899" stroke-width="1.2" />
          </svg>

          <!-- Subtle Die Labeling -->
          <div class="die-monogram">NAND</div>
        </div>
      </div>
    </div>

    <!-- Typography & Live Telemetry Ticker -->
    <div class="telemetry-stack">
      <div class="loader-main-label">
        {label}
        <span class="ellipsis-wrap">
          <span class="dot dot-1">.</span><span class="dot dot-2">.</span><span class="dot dot-3">.</span>
        </span>
      </div>

      <div class="telemetry-pill">
        <span class="telemetry-pulse-dot"></span>
        <span class="telemetry-text" class:fading={isFading}>
          {activeStatus}
        </span>
      </div>
    </div>
  {/if}
</div>

<style>
  .silicon-pulse-container {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    user-select: none;
    -webkit-user-select: none;
    color: var(--flashpulse-text, #f1f5f9);
    position: relative;
  }

  /* --- Compact Mode --- */
  .silicon-pulse-container.mode-compact {
    flex-direction: row;
    gap: 10px;
    align-items: center;
    justify-content: flex-start;
  }

  .compact-silicon-chip {
    width: 22px;
    height: 22px;
    background: #0f172a;
    border-radius: 5px;
    border: 1px solid rgba(6, 182, 212, 0.6);
    box-shadow: 0 0 10px rgba(6, 182, 212, 0.4), inset 0 0 4px rgba(236, 72, 153, 0.3);
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .chip-core-pulse {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: radial-gradient(circle, #38bdf8 0%, #ec4899 100%);
    animation: corePulse 1.4s ease-in-out infinite alternate;
  }

  .compact-text-stack {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .compact-text-stack .loader-main-label {
    font-size: 12px;
    font-weight: 600;
    color: #e2e8f0;
  }

  .compact-sub-label {
    font-size: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: #38bdf8;
  }

  /* --- Hero & Card Sizes --- */
  .silicon-pulse-container.mode-hero {
    padding: 32px 16px;
    gap: 24px;
    min-height: 280px;
  }

  .silicon-pulse-container.mode-card {
    padding: 20px 12px;
    gap: 16px;
    min-height: 200px;
  }

  /* Aura Stage */
  .aura-stage {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .mode-hero .aura-stage {
    width: 190px;
    height: 190px;
  }

  .mode-card .aura-stage {
    width: 130px;
    height: 130px;
  }

  /* Breathing Aura Rings */
  .aura-ring {
    position: absolute;
    border-radius: 50%;
    pointer-events: none;
    box-sizing: border-box;
  }

  .ring-outer {
    inset: 0;
    border: 1.5px solid rgba(6, 182, 212, 0.28);
    box-shadow: 0 0 28px rgba(6, 182, 212, 0.2), inset 0 0 20px rgba(236, 72, 153, 0.15);
    animation: ringBreatheOuter 3s cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }

  .ring-mid {
    inset: 16px;
    border: 1px solid rgba(236, 72, 153, 0.35);
    box-shadow: 0 0 18px rgba(236, 72, 153, 0.25);
    animation: ringBreatheMid 2.6s cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }

  .ring-inner {
    inset: 32px;
    border: 1px dashed rgba(56, 189, 248, 0.35);
    animation: ringSpinInner 16s linear infinite;
  }

  .mode-card .ring-mid {
    inset: 10px;
  }

  .mode-card .ring-inner {
    inset: 20px;
  }

  /* Silicon Die Hardware Package */
  .silicon-package {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .mode-hero .silicon-die {
    width: 96px;
    height: 96px;
  }

  .mode-card .silicon-die {
    width: 68px;
    height: 68px;
  }

  .silicon-die {
    background: radial-gradient(circle at 35% 30%, #1e293b 0%, #0f172a 60%, #090d16 100%);
    border-radius: 16px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.8),
      inset 0 1px 2px rgba(255, 255, 255, 0.25),
      inset 0 -1px 2px rgba(0, 0, 0, 0.6),
      0 12px 30px rgba(0, 0, 0, 0.6),
      0 0 24px rgba(6, 182, 212, 0.3);
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }

  .die-circuit-svg {
    width: 100%;
    height: 100%;
    position: absolute;
    inset: 0;
  }

  .die-monogram {
    position: absolute;
    bottom: 5px;
    font-size: 8px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    letter-spacing: 1.5px;
    color: rgba(255, 255, 255, 0.28);
    pointer-events: none;
  }

  /* Solder Pins */
  .solder-pins {
    position: absolute;
    display: flex;
    gap: 7px;
    pointer-events: none;
    z-index: 1;
  }

  .solder-pin {
    background: linear-gradient(180deg, #e2e8f0 0%, #94a3b8 100%);
    box-shadow: 0 0 4px rgba(255, 255, 255, 0.4);
    border-radius: 1px;
  }

  .pins-top, .pins-bottom {
    flex-direction: row;
    left: 50%;
    transform: translateX(-50%);
  }
  .pins-top { top: -4px; }
  .pins-bottom { bottom: -4px; }
  .pins-top .solder-pin, .pins-bottom .solder-pin {
    width: 3.5px;
    height: 4.5px;
  }

  .pins-left, .pins-right {
    flex-direction: column;
    top: 50%;
    transform: translateY(-50%);
  }
  .pins-left { left: -4px; }
  .pins-right { right: -4px; }
  .pins-left .solder-pin, .pins-right .solder-pin {
    width: 4.5px;
    height: 3.5px;
  }

  .mode-card .solder-pins {
    gap: 5px;
  }
  .mode-card .pins-top .solder-pin, .mode-card .pins-bottom .solder-pin {
    width: 2.5px;
    height: 3.5px;
  }
  .mode-card .pins-left .solder-pin, .mode-card .pins-right .solder-pin {
    width: 3.5px;
    height: 2.5px;
  }

  /* SVG Animations */
  .oscilloscope-wave-active {
    stroke-dasharray: 140;
    stroke-dashoffset: 280;
    animation: wavePulseSweep 2.2s cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }

  .die-core-dot {
    animation: coreHeartbeat 1.6s ease-in-out infinite alternate;
  }

  .die-core-ripple {
    transform-origin: 50px 50px;
    animation: coreRipple 1.6s cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }

  /* Typography Stack */
  .telemetry-stack {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    text-align: center;
    max-width: 460px;
  }

  .loader-main-label {
    font-weight: 700;
    color: #ffffff;
    letter-spacing: -0.2px;
    line-height: 1.3;
    display: inline-flex;
    align-items: baseline;
    gap: 1px;
  }

  .mode-hero .loader-main-label {
    font-size: 15px;
  }

  .mode-card .loader-main-label {
    font-size: 13px;
  }

  .ellipsis-wrap {
    display: inline-flex;
    width: 14px;
    text-align: left;
  }

  .dot {
    display: inline-block;
    animation: dotPulse 1.4s infinite ease-in-out;
    opacity: 0.2;
    color: #38bdf8;
  }

  .dot-1 { animation-delay: 0s; }
  .dot-2 { animation-delay: 0.2s; }
  .dot-3 { animation-delay: 0.4s; }

  /* Telemetry Pill */
  .telemetry-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 4px 12px;
    border-radius: 20px;
    background: rgba(15, 23, 42, 0.7);
    border: 1px solid rgba(6, 182, 212, 0.25);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3), 0 0 12px rgba(6, 182, 212, 0.1);
  }

  .telemetry-pulse-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #06b6d4;
    box-shadow: 0 0 8px #06b6d4;
    animation: teleDotPulse 1.2s infinite ease-in-out alternate;
    flex-shrink: 0;
  }

  .telemetry-text {
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    color: #94a3b8;
    letter-spacing: 0.3px;
    transition: opacity 0.2s ease, transform 0.2s ease;
    white-space: nowrap;
  }

  .telemetry-text.fading {
    opacity: 0;
    transform: translateY(2px);
  }

  /* Keyframe Animations */
  @keyframes ringBreatheOuter {
    0%, 100% {
      transform: scale(0.92);
      opacity: 0.35;
      box-shadow: 0 0 16px rgba(6, 182, 212, 0.15);
    }
    50% {
      transform: scale(1.06);
      opacity: 0.85;
      box-shadow: 0 0 32px rgba(6, 182, 212, 0.45);
    }
  }

  @keyframes ringBreatheMid {
    0%, 100% {
      transform: scale(1.04);
      opacity: 0.75;
      box-shadow: 0 0 24px rgba(236, 72, 153, 0.35);
    }
    50% {
      transform: scale(0.94);
      opacity: 0.35;
      box-shadow: 0 0 12px rgba(236, 72, 153, 0.15);
    }
  }

  @keyframes ringSpinInner {
    0% { transform: rotate(0deg); }
    100% { transform: rotate(360deg); }
  }

  @keyframes wavePulseSweep {
    0% {
      stroke-dashoffset: 280;
      opacity: 0.3;
    }
    50% {
      opacity: 1;
    }
    100% {
      stroke-dashoffset: 0;
      opacity: 0.3;
    }
  }

  @keyframes coreHeartbeat {
    0% {
      transform: scale(0.85);
      fill: #06b6d4;
      filter: drop-shadow(0 0 3px rgba(6, 182, 212, 0.6));
    }
    100% {
      transform: scale(1.2);
      fill: #ec4899;
      filter: drop-shadow(0 0 8px rgba(236, 72, 153, 0.9));
    }
  }

  @keyframes coreRipple {
    0% {
      transform: scale(0.6);
      opacity: 0.9;
    }
    100% {
      transform: scale(2.2);
      opacity: 0;
    }
  }

  @keyframes corePulse {
    0% { transform: scale(0.8); opacity: 0.6; }
    100% { transform: scale(1.2); opacity: 1; filter: drop-shadow(0 0 6px #06b6d4); }
  }

  @keyframes dotPulse {
    0%, 100% { opacity: 0.2; transform: translateY(0); }
    50% { opacity: 1; transform: translateY(-1.5px); }
  }

  @keyframes teleDotPulse {
    0% { transform: scale(0.8); opacity: 0.6; }
    100% { transform: scale(1.3); opacity: 1; box-shadow: 0 0 10px #22d3ee; }
  }

  /* Accessibility: Prefers Reduced Motion */
  @media (prefers-reduced-motion: reduce) {
    .ring-outer,
    .ring-mid,
    .ring-inner,
    .oscilloscope-wave-active,
    .die-core-dot,
    .die-core-ripple,
    .chip-core-pulse,
    .dot,
    .telemetry-pulse-dot {
      animation: none !important;
      transition: none !important;
    }

    .oscilloscope-wave-active {
      stroke-dashoffset: 0 !important;
      opacity: 0.9 !important;
    }

    .ring-outer {
      transform: scale(1) !important;
      opacity: 0.5 !important;
    }

    .ring-mid {
      transform: scale(1) !important;
      opacity: 0.5 !important;
    }
  }
</style>
