<script lang="ts">
  import { onMount } from "svelte";
  import { mechanics, type DriveMechanicId, type HistoricalMechanic } from "./retroStorageData";

  import { getEraTheme, getSeekMessage, speedPresets } from "./retro-drive-loader/helpers";

  export type { DriveMechanicId, HistoricalMechanic };


  let {
    size = "card",
    mechanicId = null,
    showPlaque = true,
    label = "Accessing storage medium…",
    interactive = false,
    autoCycle = false,
    playbackSpeed = 1,
  }: {
    size?: "hero" | "card" | "compact";
    mechanicId?: DriveMechanicId | null;
    showPlaque?: boolean;
    label?: string;
    interactive?: boolean;
    autoCycle?: boolean;
    playbackSpeed?: number;
  } = $props();

  let currentIndex = $state(0);

  // Directly derive active mechanic so prop changes ALWAYS update the image instantly!
  const activeMechanic = $derived.by(() => {
    if (mechanicId) {
      const found = mechanics.find(m => m.id === mechanicId);
      if (found) return found;
    }
    return mechanics[currentIndex] || mechanics[0];
  });

  onMount(() => {
    if (mechanicId) {
      const found = mechanics.findIndex(m => m.id === mechanicId);
      if (found !== -1) currentIndex = found;
    } else {
      // Pick random epoch on first mount
      currentIndex = Math.floor(Math.random() * mechanics.length);
    }

    if (autoCycle) {
      const interval = setInterval(() => {
        currentIndex = (currentIndex + 1) % mechanics.length;
      }, 5000);
      return () => clearInterval(interval);
    }
  });

  function nextMechanic() {
    currentIndex = (currentIndex + 1) % mechanics.length;
  }

  function prevMechanic() {
    currentIndex = (currentIndex - 1 + mechanics.length) % mechanics.length;
  }

  const eraTheme = $derived(getEraTheme(activeMechanic));

  const catalogId = $derived(`DD-${activeMechanic.year}-${activeMechanic.id.toUpperCase().slice(0, 8)}`);

  let localSpeed = $state(1);
  $effect(() => {
    localSpeed = playbackSpeed;
  });
  let isBursting = $state(false);
  let interactiveMessage = $state<string | null>(null);
  let interactiveCount = $state(0);
  let messageTimeout: any = null;

  function triggerInteractiveSeek() {
    isBursting = true;
    interactiveCount++;
    if (messageTimeout) clearTimeout(messageTimeout);

    interactiveMessage = getSeekMessage(activeMechanic.id, interactiveCount);

    setTimeout(() => {
      isBursting = false;
    }, 1200);

    messageTimeout = setTimeout(() => {
      interactiveMessage = null;
    }, 3800);
  }

  function openFullMuseum() {
    window.dispatchEvent(new CustomEvent("open-storage-museum"));
  }
</script>

<div
  class="retro-loader-container size-{size}"
  style="--mech-accent: {activeMechanic.accentColor}; --anim-speed-mult: {1 / Math.max(0.25, localSpeed)};"
>
  <!-- Interactive Mechanical Animation Stage -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="animation-stage"
    class:burst-active={isBursting}
    onclick={triggerInteractiveSeek}
    title="Click to interact with mechanism: {activeMechanic.interactiveActionPrompt}"
  >
    <!-- Live Interactive Seek Toast Notification -->
    {#if interactiveMessage}
      <div class="interactive-toast" style="border-color: {activeMechanic.accentColor};">
        <span class="toast-dot" style="background: {activeMechanic.accentColor};"></span>
        <span>{interactiveMessage}</span>
      </div>
    {/if}

    <!-- 1. PUNCHED PAPER TAPE (1944) -->
    {#if activeMechanic.id === "punchtape"}
      <svg viewBox="0 0 200 140" class="mech-svg punchtape-svg">
        <defs>
          <linearGradient id="ptChassis" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stop-color="#334155" />
            <stop offset="100%" stop-color="#0f172a" />
          </linearGradient>
          <linearGradient id="ptPaper" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stop-color="#fef3c7" />
            <stop offset="70%" stop-color="#fde68a" />
            <stop offset="100%" stop-color="#f59e0b" />
          </linearGradient>
        </defs>

        <!-- Reader Industrial Enclosure -->
        <rect x="15" y="15" width="170" height="110" rx="8" fill="url(#ptChassis)" stroke="#475569" stroke-width="2" />
        <rect x="25" y="25" width="150" height="90" rx="4" fill="#090d16" stroke="#1e293b" />

        <!-- Continuous Moving Paper Tape Strip -->
        <g class="moving-paper-tape">
          <rect x="10" y="46" width="180" height="48" fill="url(#ptPaper)" stroke="#b45309" stroke-width="1.2" />

          <!-- Center Drive Sprocket Holes (Small) -->
          {#each [18, 32, 46, 60, 74, 88, 102, 116, 130, 144, 158, 172, 186] as x}
            <circle {x} cy="70" r="2.2" fill="#78350f" />
          {/each}

          <!-- 8-Channel Data Holes (Patterned bits) -->
          {#each [18, 32, 46, 60, 74, 88, 102, 116, 130, 144, 158, 172, 186] as x, i}
            {#if i % 2 === 0}<circle {x} cy="52" r="3.2" fill="#451a03" />{/if}
            {#if i % 3 === 0}<circle {x} cy="58" r="3.2" fill="#451a03" />{/if}
            {#if (i + 1) % 2 === 0}<circle {x} cy="64" r="3.2" fill="#451a03" />{/if}
            {#if i % 4 !== 0}<circle {x} cy="76" r="3.2" fill="#451a03" />{/if}
            {#if (i + 2) % 3 === 0}<circle {x} cy="82" r="3.2" fill="#451a03" />{/if}
            {#if i % 2 !== 0}<circle {x} cy="88" r="3.2" fill="#451a03" />{/if}
          {/each}
        </g>

        <!-- Precision Center Sprocket Drive Wheel -->
        <g class="sprocket-wheel-group" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="100" cy="70" r="14" fill="#d97706" stroke="#78350f" stroke-width="1.5" />
          <circle cx="100" cy="70" r="5" fill="#1e293b" stroke="#fef3c7" stroke-width="1.2" />
          <!-- 8 Teeth -->
          {#each [0, 45, 90, 135, 180, 225, 270, 315] as angle}
            <rect
              x="98" y="53" width="4" height="6" rx="1" fill="#fef3c7"
              transform="rotate({angle} 100 70)"
            />
          {/each}
        </g>

        <!-- Photocell Sensor Read Station & Light Beam -->
        <rect x="94" y="28" width="12" height="12" rx="2" fill="#1e293b" stroke="#eab308" stroke-width="1.2" />
        <circle cx="100" cy="34" r="3" fill="#facc15" />
        <line x1="100" y1="40" x2="100" y2="100" stroke="#ef4444" stroke-width="2" stroke-dasharray="2,3" class="photocell-beam" />
        <rect x="94" y="100" width="12" height="12" rx="2" fill="#1e293b" stroke="#eab308" stroke-width="1.2" />
      </svg>

    <!-- 2. FERRITE CORE MEMORY (1953) -->
    {:else if activeMechanic.id === "core"}
      <svg viewBox="0 0 200 140" class="mech-svg core-svg">
        <!-- Ceramic Phenolic Board Substrate -->
        <rect x="15" y="10" width="170" height="120" rx="6" fill="#18181b" stroke="#3f3f46" stroke-width="2" />
        <rect x="22" y="17" width="156" height="106" rx="3" fill="#09090b" stroke="#27272a" />

        <!-- Woven Copper Drive Lines (X & Y) -->
        <!-- X Horizontal Drive Wires -->
        {#each [30, 48, 66, 84, 102] as y}
          <line x1="22" y1={y} x2="178" y2={y} stroke="#d97706" stroke-width="1.2" />
          <circle cx="22" cy={y} r="2.5" fill="#f59e0b" />
          <circle cx="178" cy={y} r="2.5" fill="#f59e0b" />
        {/each}

        <!-- Y Vertical Drive Wires -->
        {#each [40, 65, 90, 115, 140, 160] as x}
          <line x1={x} y1="17" x2={x} y2="123" stroke="#b45309" stroke-width="1.2" />
          <circle cx={x} cy="17" r="2.5" fill="#f59e0b" />
          <circle cx={x} cy="123" r="2.5" fill="#f59e0b" />
        {/each}

        <!-- Diagonal 45-degree Sense Wire (Green) -->
        <line x1="30" y1="118" x2="168" y2="22" stroke="#10b981" stroke-width="1.2" stroke-dasharray="4,2" />

        <!-- Ferrite Donut Toroids at every intersection -->
        {#each [30, 48, 66, 84, 102] as y}
          {#each [40, 65, 90, 115, 140, 160] as x}
            <circle cx={x} cy={y} r="6.5" fill="#27272a" stroke="#71717a" stroke-width="2.2" />
            <circle cx={x} cy={y} r="2.5" fill="#09090b" />
          {/each}
        {/each}

        <!-- Active Core with Magnetic Hysteresis Pulse -->
        <circle cx="90" cy="66" r="8" fill="none" stroke="#ec4899" stroke-width="3" class="core-flux-pulse" />
        <circle cx="90" cy="66" r="3" fill="#f43f5e" />
      </svg>

    <!-- 3. IBM 350 RAMAC (1956) -->
    {:else if activeMechanic.id === "ramac"}
      <svg viewBox="0 0 200 140" class="mech-svg ramac-svg">
        <defs>
          <linearGradient id="platterGrad" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stop-color="#334155" />
            <stop offset="45%" stop-color="#94a3b8" />
            <stop offset="55%" stop-color="#f1f5f9" />
            <stop offset="100%" stop-color="#1e293b" />
          </linearGradient>
          <linearGradient id="ramacArmGrad" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stop-color="#f59e0b" />
            <stop offset="100%" stop-color="#b45309" />
          </linearGradient>
        </defs>

        <!-- Central Spindle Shaft -->
        <rect x="108" y="10" width="10" height="120" fill="#1e293b" stroke="#475569" stroke-width="1.2" />

        <!-- 50 Disk Stack Platters (24 inch) -->
        <g class="platters-stack">
          {#each [18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122] as y}
            <ellipse cx="113" cy={y} rx="65" ry="5.5" fill="url(#platterGrad)" stroke="#0f172a" stroke-width="0.6" />
          {/each}
        </g>

        <!-- Vertical Pneumatic Lift Column -->
        <rect x="24" y="10" width="8" height="120" rx="2" fill="#0f172a" stroke="#64748b" stroke-width="1.5" />

        <!-- Seeking Dual-Head Pneumatic Access Arm -->
        <g class="ramac-seeking-arm">
          <!-- Pneumatic Carriage Collar -->
          <rect x="20" y="52" width="16" height="24" rx="3" fill="#475569" stroke="#94a3b8" stroke-width="1.5" />
          <circle cx="28" cy="64" r="3" fill="#f59e0b" />

          <!-- Pneumatic Cylinder & Horizontal Arm -->
          <path d="M 36 64 L 92 64 L 102 61 L 102 67 Z" fill="url(#ramacArmGrad)" stroke="#78350f" stroke-width="1" />
          <!-- Dual Read/Write Magnetic Heads -->
          <rect x="102" y="58" width="6" height="12" rx="1.5" fill="#f8fafc" stroke="#1e293b" />
          <circle cx="105" cy="61" r="1.5" fill="#ef4444" />
          <circle cx="105" cy="67" r="1.5" fill="#ef4444" />
        </g>
      </svg>

    <!-- 4. IBM 729 9-TRACK TAPE (1959) -->
    {:else if activeMechanic.id === "tape"}
      <svg viewBox="0 0 200 140" class="mech-svg tape-svg">
        <defs>
          <linearGradient id="reelGrad" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stop-color="#475569" />
            <stop offset="50%" stop-color="#94a3b8" />
            <stop offset="100%" stop-color="#1e293b" />
          </linearGradient>
        </defs>

        <!-- Left Reel -->
        <g class="tape-reel left-reel" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="52" cy="42" r="32" fill="url(#reelGrad)" stroke="#cbd5e1" stroke-width="2" />
          <circle cx="52" cy="42" r="22" fill="#1e293b" stroke="#475569" />
          <!-- 3-Spoke Hub -->
          <line x1="52" y1="20" x2="52" y2="64" stroke="#e2e8f0" stroke-width="2.5" />
          <line x1="33" y1="31" x2="71" y2="53" stroke="#e2e8f0" stroke-width="2.5" />
          <line x1="33" y1="53" x2="71" y2="31" stroke="#e2e8f0" stroke-width="2.5" />
          <circle cx="52" cy="42" r="7" fill="#38bdf8" stroke="#0284c7" stroke-width="1.5" />
        </g>

        <!-- Right Reel -->
        <g class="tape-reel right-reel" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="148" cy="42" r="32" fill="url(#reelGrad)" stroke="#cbd5e1" stroke-width="2" />
          <circle cx="148" cy="42" r="22" fill="#1e293b" stroke="#475569" />
          <!-- 3-Spoke Hub -->
          <line x1="148" y1="20" x2="148" y2="64" stroke="#e2e8f0" stroke-width="2.5" />
          <line x1="129" y1="31" x2="167" y2="53" stroke="#e2e8f0" stroke-width="2.5" />
          <line x1="129" y1="53" x2="167" y2="31" stroke="#e2e8f0" stroke-width="2.5" />
          <circle cx="148" cy="42" r="7" fill="#38bdf8" stroke="#0284c7" stroke-width="1.5" />
        </g>

        <!-- Center Magnetic Read/Write Head Station -->
        <rect x="92" y="34" width="16" height="18" rx="3" fill="#0f172a" stroke="#38bdf8" stroke-width="2" />
        <circle cx="100" cy="43" r="3" fill="#38bdf8" />

        <!-- Vertical Glass Vacuum Columns (Left & Right) -->
        <rect x="40" y="78" width="24" height="52" rx="4" fill="rgba(56, 189, 248, 0.08)" stroke="#64748b" stroke-width="1.5" />
        <rect x="136" y="78" width="24" height="52" rx="4" fill="rgba(56, 189, 248, 0.08)" stroke="#64748b" stroke-width="1.5" />

        <!-- Oscillating Tape Vacuum Buffer Loops -->
        <path d="M 46 76 L 46 108 Q 52 122 58 108 L 58 76" fill="none" stroke="#f8fafc" stroke-width="2.2" class="tape-loop-left" />
        <path d="M 142 76 L 142 104 Q 148 118 154 104 L 154 76" fill="none" stroke="#f8fafc" stroke-width="2.2" class="tape-loop-right" />
      </svg>

    <!-- 5. WINCHESTER VOICE-COIL HDD (1973) -->
    {:else if activeMechanic.id === "winchester"}
      <svg viewBox="0 0 200 140" class="mech-svg winchester-svg">
        <defs>
          <radialGradient id="winPlatterMirror" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#334155" />
            <stop offset="65%" stop-color="#94a3b8" />
            <stop offset="85%" stop-color="#e2e8f0" />
            <stop offset="100%" stop-color="#1e293b" />
          </radialGradient>
        </defs>

        <!-- HDD Cast Aluminum Chassis -->
        <rect x="15" y="10" width="170" height="120" rx="10" fill="#0f172a" stroke="#334155" stroke-width="2" />

        <!-- Platter with Concentric Tracks -->
        <g class="hdd-platter" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="120" cy="70" r="50" fill="url(#winPlatterMirror)" stroke="#cbd5e1" stroke-width="1" />
          <circle cx="120" cy="70" r="38" fill="none" stroke="rgba(99, 102, 241, 0.3)" stroke-width="1" stroke-dasharray="4,6" />
          <circle cx="120" cy="70" r="26" fill="none" stroke="rgba(99, 102, 241, 0.4)" stroke-width="1" stroke-dasharray="3,4" />
          <!-- Spindle Hub -->
          <circle cx="120" cy="70" r="14" fill="#1e293b" stroke="#94a3b8" stroke-width="2" />
          <circle cx="120" cy="70" r="5" fill="#6366f1" />
        </g>

        <!-- Voice Coil Magnet Base Plate -->
        <path d="M 32 36 A 26 26 0 0 1 50 86 Z" fill="#1e1b4b" stroke="#6366f1" stroke-width="2" />

        <!-- Rotary Voice-Coil Arm -->
        <g class="voice-coil-arm" style="transform-box: view-box; transform-origin: 46px 60px;">
          <circle cx="46" cy="60" r="6" fill="#94a3b8" stroke="#f8fafc" stroke-width="1.5" />
          <!-- Triangular Arm -->
          <path d="M 46 60 L 105 45 L 107 49 Z" fill="#64748b" stroke="#cbd5e1" stroke-width="1" />
          <!-- Head Slider flying at 10nm -->
          <rect x="105" y="44" width="8" height="4" rx="1" fill="#f8fafc" />
          <circle cx="111" cy="46" r="1.5" fill="#ef4444" />
        </g>
      </svg>

    <!-- 6. SONY 3.5″ MICRO-FLOPPY (1982) -->
    {:else if activeMechanic.id === "floppy"}
      <svg viewBox="0 0 200 140" class="mech-svg floppy-svg">
        <!-- Rigid Floppy Shell -->
        <rect x="30" y="10" width="140" height="120" rx="8" fill="#1e293b" stroke="#475569" stroke-width="2" />
        <!-- Corner notches -->
        <rect x="30" y="18" width="10" height="8" fill="#0f172a" />
        <rect x="160" y="18" width="10" height="8" fill="#0f172a" />

        <!-- Spring-Loaded Metal Shutter (Slid open) -->
        <rect x="65" y="10" width="70" height="54" rx="3" fill="#64748b" stroke="#94a3b8" stroke-width="1.5" />
        <rect x="85" y="16" width="30" height="42" rx="2" fill="#0f172a" stroke="#1e293b" />

        <!-- Exposed Magnetic Cookie -->
        <circle cx="100" cy="74" r="44" fill="#334155" stroke="#1e293b" />
        <!-- Spindle Clamp Hub -->
        <circle cx="100" cy="74" r="16" fill="#94a3b8" stroke="#f1f5f9" stroke-width="2" />
        <rect x="93" y="67" width="14" height="14" rx="2" fill="#0f172a" class="floppy-hub-spin" style="transform-box: fill-box; transform-origin: center;" />

        <!-- Stepper Motor Lead Screw & Head Carriage -->
        <g class="floppy-stepper-head">
          <line x1="88" y1="20" x2="88" y2="52" stroke="#f59e0b" stroke-width="2.5" stroke-dasharray="2,2" />
          <rect x="91" y="32" width="14" height="10" rx="2" fill="#10b981" stroke="#f8fafc" />
          <circle cx="98" cy="37" r="2" fill="#ef4444" />
        </g>
      </svg>

    <!-- 7. CD-ROM & OPTICAL SLED (1982) -->
    {:else if activeMechanic.id === "optical"}
      <svg viewBox="0 0 200 140" class="mech-svg optical-svg">
        <defs>
          <linearGradient id="rainbowDiffraction" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stop-color="#38bdf8" />
            <stop offset="30%" stop-color="#a855f7" />
            <stop offset="70%" stop-color="#f59e0b" />
            <stop offset="100%" stop-color="#22c55e" />
          </linearGradient>
        </defs>

        <!-- CD Disc spinning in top half -->
        <g class="cd-disc-spin" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="100" cy="45" r="52" fill="#1e293b" stroke="url(#rainbowDiffraction)" stroke-width="3" />
          <circle cx="100" cy="45" r="36" fill="none" stroke="rgba(255, 255, 255, 0.2)" stroke-width="1.2" stroke-dasharray="8,5" />
          <!-- Center Hole -->
          <circle cx="100" cy="45" r="16" fill="#0f172a" stroke="#64748b" stroke-width="2" />
          <circle cx="100" cy="45" r="7" fill="#38bdf8" />
        </g>

        <!-- Dual Steel Guide Rails -->
        <line x1="35" y1="98" x2="165" y2="98" stroke="#94a3b8" stroke-width="2.5" />
        <line x1="35" y1="120" x2="165" y2="120" stroke="#94a3b8" stroke-width="2.5" />

        <!-- Optical Sled Carriage -->
        <g class="optical-sled">
          <rect x="85" y="90" width="30" height="38" rx="4" fill="#1e293b" stroke="#8b5cf6" stroke-width="2" />
          <!-- Objective Lens -->
          <circle cx="100" cy="104" r="6" fill="#0f172a" stroke="#8b5cf6" stroke-width="2" />
          <circle cx="100" cy="104" r="3" fill="#ef4444" />
          <!-- Laser Beam -->
          <line x1="100" y1="98" x2="100" y2="56" stroke="#ef4444" stroke-width="2.5" stroke-linecap="round" class="laser-beam-pulse" />
          <circle cx="100" cy="56" r="3.5" fill="#f87171" class="laser-dot-glow" />
        </g>
      </svg>

    <!-- 8. DRAM-CACHED IDE/SCSI HDD (1995 · THE CACHE LEAP) -->
    {:else if activeMechanic.id === "cached_hdd"}
      <svg viewBox="0 0 200 140" class="mech-svg cached-hdd-svg">
        <defs>
          <linearGradient id="pcbGrad" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stop-color="#064e3b" />
            <stop offset="100%" stop-color="#022c22" />
          </linearGradient>
          <linearGradient id="platterTopMirror" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#475569" />
            <stop offset="70%" stop-color="#94a3b8" />
            <stop offset="100%" stop-color="#1e293b" />
          </linearGradient>
        </defs>

        <!-- 3.5" Drive Frame -->
        <rect x="15" y="8" width="170" height="124" rx="8" fill="#0f172a" stroke="#334155" stroke-width="2" />

        <!-- Top Half: Spinning Magnetic Platter & Head -->
        <g class="cached-platter-group" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="75" cy="52" r="36" fill="url(#platterTopMirror)" stroke="#cbd5e1" stroke-width="1" />
          <circle cx="75" cy="52" r="25" fill="none" stroke="rgba(6, 182, 212, 0.4)" stroke-width="1" stroke-dasharray="3,3" />
          <circle cx="75" cy="52" r="10" fill="#1e293b" stroke="#94a3b8" stroke-width="1.5" />
          <circle cx="75" cy="52" r="3.5" fill="#06b6d4" />
        </g>

        <!-- Elevator-Seeking Actuator Arm -->
        <g class="elevator-arm" style="transform-box: view-box; transform-origin: 28px 46px;">
          <circle cx="28" cy="46" r="4.5" fill="#94a3b8" stroke="#f8fafc" />
          <path d="M 28 46 L 68 36 L 70 39 Z" fill="#64748b" stroke="#cbd5e1" stroke-width="0.8" />
          <rect x="68" y="35" width="5" height="3" fill="#f8fafc" />
          <circle cx="72" cy="36.5" r="1.2" fill="#ef4444" />
        </g>

        <!-- Bottom/Right Half: Controller PCB & High-Speed SDRAM Buffer -->
        <rect x="122" y="16" width="56" height="108" rx="4" fill="url(#pcbGrad)" stroke="#10b981" stroke-width="1.5" />

        <!-- Gold Interconnect Bus Traces -->
        <line x1="85" y1="52" x2="122" y2="52" stroke="#eab308" stroke-width="1.5" stroke-dasharray="3,2" class="dram-bus-pulse" />
        <line x1="122" y1="78" x2="178" y2="78" stroke="#eab308" stroke-width="1" />
        <line x1="122" y1="84" x2="178" y2="84" stroke="#eab308" stroke-width="1" />

        <!-- Onboard SDRAM Disk Buffer Chip -->
        <rect x="130" y="24" width="40" height="32" rx="3" fill="#18181b" stroke="#06b6d4" stroke-width="1.8" class="dram-chip-glow" />
        <text x="150" y="36" font-size="6" font-family="monospace" fill="#06b6d4" text-anchor="middle" font-weight="bold">8MB SDRAM</text>
        <text x="150" y="46" font-size="5" font-family="monospace" fill="#94a3b8" text-anchor="middle">BUFFER</text>

        <!-- Command Queuing / NCQ Engine SoC -->
        <rect x="132" y="66" width="36" height="24" rx="2" fill="#18181b" stroke="#eab308" stroke-width="1.2" />
        <text x="150" y="78" font-size="5.5" font-family="monospace" fill="#facc15" text-anchor="middle" font-weight="bold">NCQ SoC</text>
        <text x="150" y="86" font-size="4.5" font-family="monospace" fill="#94a3b8" text-anchor="middle">ELEVATOR</text>

        <!-- Dynamic Data Packets (Pulsing Host -> Buffer -> Platter) -->
        <circle cx="100" cy="52" r="3" fill="#38bdf8" class="data-packet-pulse" />
      </svg>

    <!-- 9. SOLID-STATE HYBRID DRIVE - SSHD (2010 · DISK + NAND) -->
    {:else if activeMechanic.id === "sshd_hybrid"}
      <svg viewBox="0 0 200 140" class="mech-svg sshd-svg">
        <defs>
          <linearGradient id="sshdPlatterGrad" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#334155" />
            <stop offset="70%" stop-color="#94a3b8" />
            <stop offset="100%" stop-color="#1e293b" />
          </linearGradient>
          <linearGradient id="nandChipGrad" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stop-color="#1e293b" />
            <stop offset="100%" stop-color="#090d16" />
          </linearGradient>
        </defs>

        <!-- 2.5" Laptop Hybrid Drive Casing -->
        <rect x="15" y="10" width="170" height="120" rx="8" fill="#090d16" stroke="#334155" stroke-width="2" />

        <!-- Left Compartment: 5,400 RPM Magnetic Platter -->
        <rect x="18" y="14" width="86" height="112" rx="6" fill="#0f172a" stroke="#1e293b" />
        <g class="sshd-platter-group" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="60" cy="70" r="40" fill="url(#sshdPlatterGrad)" stroke="#cbd5e1" stroke-width="1" />
          <circle cx="60" cy="70" r="28" fill="none" stroke="rgba(245, 158, 11, 0.4)" stroke-width="1" stroke-dasharray="4,4" />
          <circle cx="60" cy="70" r="12" fill="#1e293b" stroke="#94a3b8" stroke-width="1.5" />
          <circle cx="60" cy="70" r="4" fill="#f59e0b" />
        </g>
        <!-- Actuator Arm -->
        <g class="sshd-arm" style="transform-box: view-box; transform-origin: 28px 45px;">
          <circle cx="28" cy="45" r="5" fill="#94a3b8" />
          <path d="M 28 45 L 56 60 L 58 63 Z" fill="#64748b" stroke="#cbd5e1" stroke-width="0.8" />
          <rect x="56" y="60" width="4" height="3" fill="#f8fafc" />
        </g>

        <!-- Right Compartment: Embedded High-Speed SLC NAND Flash PCB -->
        <rect x="108" y="14" width="74" height="112" rx="6" fill="#022c22" stroke="#10b981" stroke-width="1.5" />

        <!-- 8GB SLC NAND Flash Memory Chip -->
        <rect x="116" y="22" width="58" height="42" rx="4" fill="url(#nandChipGrad)" stroke="#10b981" stroke-width="1.8" class="nand-flash-glow" />
        <circle cx="122" cy="28" r="2" fill="#10b981" /> <!-- Pin 1 index -->
        <text x="145" y="38" font-size="6.5" font-family="monospace" fill="#4ade80" text-anchor="middle" font-weight="bold">8GB SLC NAND</text>
        <text x="145" y="48" font-size="5" font-family="monospace" fill="#94a3b8" text-anchor="middle">FAST FLASH CACHE</text>
        <text x="145" y="57" font-size="4.5" font-family="monospace" fill="#10b981" text-anchor="middle">0.1ms HOT ACCESS</text>

        <!-- Adaptive Memory Hybrid Controller SoC -->
        <rect x="120" y="74" width="50" height="34" rx="3" fill="#18181b" stroke="#38bdf8" stroke-width="1.5" />
        <text x="145" y="86" font-size="6" font-family="monospace" fill="#38bdf8" text-anchor="middle" font-weight="bold">ADAPTIVE</text>
        <text x="145" y="95" font-size="5" font-family="monospace" fill="#e2e8f0" text-anchor="middle">MEMORY FTL</text>

        <!-- High-Speed Data Traffic Sparkles (Flash to Host) -->
        <path d="M 145 22 L 145 10" stroke="#4ade80" stroke-width="2" stroke-linecap="round" class="flash-traffic-pulse" />
      </svg>

    <!-- 10. HELIUM OPTINAND & DUAL ACTUATOR (2022 · APEX ENTERPRISE) -->
    {:else if activeMechanic.id === "helium_optinand"}
      <svg viewBox="0 0 200 140" class="mech-svg helium-svg">
        <defs>
          <linearGradient id="heliumAura" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stop-color="#083344" />
            <stop offset="50%" stop-color="#0e7490" stop-opacity="0.3" />
            <stop offset="100%" stop-color="#083344" />
          </linearGradient>
          <radialGradient id="heliumPlatterMirror" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#1e293b" />
            <stop offset="70%" stop-color="#64748b" />
            <stop offset="85%" stop-color="#cbd5e1" />
            <stop offset="100%" stop-color="#0f172a" />
          </radialGradient>
        </defs>

        <!-- Hermetically Sealed Enclosure Chamber -->
        <rect x="15" y="8" width="170" height="124" rx="10" fill="#090d16" stroke="#06b6d4" stroke-width="2" />
        <!-- Helium Ambient Aura -->
        <rect x="18" y="11" width="164" height="118" rx="8" fill="url(#heliumAura)" stroke="#164e63" />

        <!-- Helium Hermetic Laser-Welded Port Plug -->
        <circle cx="170" cy="18" r="4.5" fill="#155e75" stroke="#22d3ee" stroke-width="1.2" />
        <circle cx="170" cy="18" r="1.5" fill="#f8fafc" />

        <!-- 10-Platter Helium Stack Spindle -->
        <g class="helium-platters-group" style="transform-box: fill-box; transform-origin: center;">
          <circle cx="110" cy="65" r="46" fill="url(#heliumPlatterMirror)" stroke="#22d3ee" stroke-width="1" />
          <circle cx="110" cy="65" r="34" fill="none" stroke="rgba(168, 85, 247, 0.4)" stroke-width="1" stroke-dasharray="4,4" />
          <circle cx="110" cy="65" r="14" fill="#090d16" stroke="#22d3ee" stroke-width="1.5" />
          <circle cx="110" cy="65" r="5" fill="#c084fc" />
        </g>

        <!-- DUAL INDEPENDENT VOICE-COIL ACTUATORS (Mach.2 Architecture) -->
        <!-- Actuator 1 (Upper Platters) -->
        <g class="mach2-arm-top" style="transform-box: view-box; transform-origin: 45px 50px;">
          <circle cx="45" cy="50" r="5.5" fill="#0891b2" stroke="#22d3ee" stroke-width="1.5" />
          <path d="M 45 50 L 96 38 L 98 42 Z" fill="#64748b" stroke="#22d3ee" stroke-width="1" />
          <rect x="96" y="37" width="5" height="3" fill="#f8fafc" />
          <circle cx="100" cy="38.5" r="1.5" fill="#22c55e" />
        </g>

        <!-- Actuator 2 (Lower Platters - Independent Seek!) -->
        <g class="mach2-arm-bottom" style="transform-box: view-box; transform-origin: 45px 80px;">
          <circle cx="45" cy="80" r="5.5" fill="#7e22ce" stroke="#c084fc" stroke-width="1.5" />
          <path d="M 45 80 L 100 88 L 98 92 Z" fill="#64748b" stroke="#c084fc" stroke-width="1" />
          <rect x="98" y="88" width="5" height="3" fill="#f8fafc" />
          <circle cx="102" cy="89.5" r="1.5" fill="#38bdf8" />
        </g>

        <!-- Embedded UFS iNAND Flash Chip (WD OptiNAND) -->
        <rect x="25" y="104" width="46" height="20" rx="3" fill="#18181b" stroke="#c084fc" stroke-width="1.5" class="optinand-chip-glow" />
        <text x="48" y="114" font-size="5" font-family="monospace" fill="#c084fc" text-anchor="middle" font-weight="bold">64GB iNAND</text>
        <text x="48" y="121" font-size="4" font-family="monospace" fill="#94a3b8" text-anchor="middle">OPTINAND UFS</text>
      </svg>
    {/if}

  </div>

  <!-- ⚡ Interactive Kinematics & Acoustics Control Dock -->
  <div class="kinematics-dock">
    <button
      type="button"
      class="btn-kinematic-action"
      onclick={triggerInteractiveSeek}
      style="--accent: {activeMechanic.accentColor};"
      title="Trigger an authentic mechanical seek and data operation"
    >
      <span class="kinematic-icon">⚡</span>
      <span class="kinematic-prompt">{activeMechanic.interactiveActionPrompt}</span>
      {#if isBursting}
        <span class="burst-badge">ACTIVE SEEK</span>
      {/if}
    </button>

    <!-- Simulated Acoustic Profile & Equalizer -->
    <div class="kinematic-acoustic-card" title="Acoustic decibel & mechanical frequency profile">
      <span class="acoustic-headset">🎧</span>
      <div class="acoustic-meta">
        <span class="acoustic-label font-mono">ACOUSTIC PROFILE</span>
        <span class="acoustic-sig">{activeMechanic.acousticSignature}</span>
      </div>
      <div class="acoustic-eq-bars" class:eq-active={isBursting}>
        <span class="eq-bar b1"></span>
        <span class="eq-bar b2"></span>
        <span class="eq-bar b3"></span>
        <span class="eq-bar b4"></span>
      </div>
    </div>

    <!-- Kinematics Speed Controls -->
    <div class="kinematic-speed-pills" role="group" aria-label="Playback speed">
      <span class="speed-pill-label">SPEED:</span>
      {#each speedPresets as sp}
        <button
          type="button"
          class="speed-pill-btn"
          aria-pressed={localSpeed === sp.mult}
          class:active={localSpeed === sp.mult}
          onclick={() => localSpeed = sp.mult}
        >
          {sp.label}
        </button>
      {/each}
    </div>
  </div>

  <!-- Loading State & Curatorial Museum Content (when in card or hero mode) -->
  {#if size !== "compact"}
    <div class="loader-content">
      <!-- 🏛️ Curatorial Exhibition Header Banner -->
      <div
        class="museum-curatorial-banner"
        style="border-color: {eraTheme.border}; background: {eraTheme.tagBg};"
      >
        <div class="banner-curatorial-left">
          <span class="museum-badge-icon">🏛️</span>
          <div class="banner-curatorial-text">
            <span class="curatorial-super-title">STORAGE SILICON & MECHANICAL HERITAGE EXHIBIT</span>
            <span class="curatorial-sub-title">{eraTheme.eraTag} · {eraTheme.provenance}</span>
          </div>
        </div>
        <div class="curatorial-catalog-pill" style="color: {eraTheme.tagColor}; border-color: {eraTheme.badgeBorder};">
          <span class="catalog-dot" style="background: {activeMechanic.accentColor};"></span>
          <span>SPECIMEN {currentIndex + 1} OF {mechanics.length}</span>
        </div>
      </div>

      <!-- 🎨 Design & Industrial Color Theory Explainer (Why you see this during wait times) -->
      <div class="museum-curatorial-explainer" style="border-left-color: {activeMechanic.accentColor};">
        <div class="explainer-badge-row">
          <span class="explainer-tag font-mono">🎨 CURATORIAL WAITING EXPERIENCE</span>
          <span class="explainer-sub">Design History & Color Theory</span>
        </div>
        <p class="explainer-desc">
          While FlashPulse Drive indexes your files in the background, you are viewing our curatorial gallery of physical computing heritage. Every era's color palette is grounded in authentic industrial finish history: <em>{eraTheme.provenance}</em>.
        </p>
      </div>

      <!-- ⚡ Live Task Activity Bar (distinct separation from historical specimen) -->
      {#if label}
        <div class="loader-task-bar" style="border-left-color: {activeMechanic.accentColor};">
          <div class="task-indicator-col">
            <span class="task-pulse-ring" style="border-color: {activeMechanic.accentColor};">
              <span class="task-pulse-center" style="background: {activeMechanic.accentColor};"></span>
            </span>
          </div>
          <div class="task-info-col">
            <span class="task-super">ACTIVE DRIVE OPERATION</span>
            <span class="task-label" role="status">{label}</span>
          </div>
        </div>
      {/if}

      <!-- 📜 Archival Museum Specimen Plaque -->
      {#if showPlaque}
        <div
          class="museum-plaque"
          style="border-color: {eraTheme.border}; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45), 0 0 20px {eraTheme.glow};"
        >
          <div class="plaque-top-meta">
            <div class="plaque-era-badge" style="color: {eraTheme.tagColor}; background: {eraTheme.tagBg}; border-color: {eraTheme.badgeBorder};">
              <span>{activeMechanic.era}</span>
            </div>
            <div class="plaque-badge-label" style="border-color: {eraTheme.badgeBorder}; color: #f8fafc;">
              {activeMechanic.badgeLabel}
            </div>
            <div class="plaque-speed font-mono">
              ⚡ {activeMechanic.rpmOrSpeed}
            </div>
          </div>

          <div class="plaque-title-row">
            <h4 class="plaque-title">{activeMechanic.title}</h4>
            <span class="plaque-subtitle">{activeMechanic.subtitle}</span>
          </div>

          <!-- Color Theory & Hardware Specifications Grid -->
          <div class="plaque-specs-grid font-mono">
            <div class="spec-cell">
              <span class="spec-label">SEEK / DRIVE ACTUATOR</span>
              <span class="spec-value" style="color: {eraTheme.tagColor};">{activeMechanic.seekTech}</span>
            </div>
            <div class="spec-cell">
              <span class="spec-label">AREAL DENSITY</span>
              <span class="spec-value">{activeMechanic.density}</span>
            </div>
            <div class="spec-cell">
              <span class="spec-label">THROUGHPUT BANDWIDTH</span>
              <span class="spec-value">{activeMechanic.transferRate}</span>
            </div>
            <div class="spec-cell">
              <span class="spec-label">TYPICAL POWER DRAW</span>
              <span class="spec-value">{activeMechanic.powerDraw}</span>
            </div>
          </div>

          <!-- Archival Citation, Lab & Patent Identification -->
          <div class="plaque-provenance-row font-mono">
            <div class="provenance-item">
              <span class="prov-label">INVENTORS & PIONEERS:</span>
              <span class="prov-val">{activeMechanic.inventor}</span>
            </div>
            <div class="provenance-item">
              <span class="prov-label">LABORATORY & PATENTS:</span>
              <span class="prov-val text-amber">{activeMechanic.patentOrLab}</span>
            </div>
          </div>

          <!-- Curatorial Engineering Note -->
          {#if size === "hero"}
            <div class="plaque-curatorial-block">
              <span class="block-label">ENGINEERING BREAKTHROUGH</span>
              <p class="plaque-note">{activeMechanic.curatorialNote}</p>
            </div>

            <!-- Historical Secret / Anecdote -->
            {#if activeMechanic.anecdote}
              <div class="plaque-anecdote-box" style="border-left-color: {activeMechanic.accentColor};">
                <span class="anecdote-icon">💡</span>
                <div class="anecdote-text">
                  <strong>Historical Secret:</strong> {activeMechanic.anecdote}
                </div>
              </div>
            {/if}
          {/if}

          <!-- Curatorial Stepper & Fullscreen Museum Launcher -->
          <div class="plaque-footer-controls">
            <div class="stepper-controls">
              <button class="step-btn" onclick={prevMechanic} title="View Previous Historical Specimen">
                ◀ Earlier Era
              </button>
              <span class="stepper-count font-mono">
                {currentIndex + 1} of {mechanics.length}
              </span>
              <button class="step-btn" onclick={nextMechanic} title="View Next Historical Specimen">
                Later Era ▶
              </button>
            </div>
            <button
              class="museum-modal-link-btn"
              onclick={openFullMuseum}
              title="Open full interactive acoustic museum and historical timeline (⌘⇧M)"
            >
              🏛️ Open Full Museum (⌘⇧M)
            </button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style lang="postcss">
  @import "./retro-drive-loader/retroDriveLoader.css";
</style>
