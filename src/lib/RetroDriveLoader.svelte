<script lang="ts">
  import { onMount } from "svelte";
  import { mechanics, type DriveMechanicId, type HistoricalMechanic } from "./retroStorageData";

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

  // Curatorial theme rooted in design & color theory by technological era
  const eraTheme = $derived.by(() => {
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
  });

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

    switch (activeMechanic.id) {
      case "punchtape":
        interactiveMessage = `🎞️ High-speed tape feed engaged: advancing at 30 MPH (1,000 chars/sec)!`;
        break;
      case "core":
        interactiveMessage = `⚡ Coincident-current pulse fired: Ferrite ring flux flipped (0 ⇄ 1)!`;
        break;
      case "ramac":
        interactiveMessage = `🛢️ Pneumatic cylinder air burst: carriage shot vertically to Platter #${(interactiveCount % 50) + 1}!`;
        break;
      case "tape":
        interactiveMessage = `📼 Vacuum column suction activated: 112.5 IPS tape loop buffered!`;
        break;
      case "winchester":
        interactiveMessage = `🪞 Voice-coil electromagnetic burst: flying head stepped to Track #${((interactiveCount * 23) % 400) + 1} at 10nm!`;
        break;
      case "floppy":
        interactiveMessage = `💾 Metal shutter snapped open: lead-screw stepper motor clicked track-to-track!`;
        break;
      case "optical":
        interactiveMessage = `💿 780nm semiconductor laser fired: objective lens focused on sub-micron pit spiral!`;
        break;
      case "cached_hdd":
        interactiveMessage = `🧠 32 NCQ commands reordered in SDRAM buffer: elevator sweep executed!`;
        break;
      case "sshd_hybrid":
        interactiveMessage = `⚡ Hot OS boot blocks pinned into 8GB SLC NAND flash: instant 0.1ms access!`;
        break;
      case "helium_optinand":
        interactiveMessage = `🪶 Twin Mach.2 voice coils seeking in parallel: 554 MB/s dual-stream in pure Helium!`;
        break;
      default:
        interactiveMessage = `⚡ Storage mechanism activated!`;
    }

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
    <div class="kinematic-speed-pills">
      <span class="speed-pill-label">SPEED:</span>
      {#each [
        { mult: 0.5, label: "0.5× Slow-Mo" },
        { mult: 1,   label: "1× Era" },
        { mult: 2.5, label: "2.5× Turbo" }
      ] as sp}
        <button
          type="button"
          class="speed-pill-btn"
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
            <span class="task-label">{label}</span>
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

<style>
  .retro-loader-container {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 16px;
    padding: 16px;
    position: relative;
    user-select: none;
  }

  .retro-loader-container.size-compact {
    padding: 4px;
    gap: 0;
  }

  .retro-loader-container.size-card {
    background: rgba(13, 17, 28, 0.78);
    border: 1px solid var(--mech-border, rgba(255, 255, 255, 0.12));
    border-radius: 16px;
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5), 0 0 20px var(--mech-glow, rgba(99, 102, 241, 0.12));
    max-width: 480px;
    margin: 0 auto;
    padding: 20px;
  }

  .retro-loader-container.size-hero {
    background: rgba(13, 17, 28, 0.78);
    border: 1px solid var(--mech-border, rgba(255, 255, 255, 0.12));
    border-radius: 20px;
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.6), 0 0 32px var(--mech-glow, rgba(99, 102, 241, 0.16));
    max-width: 640px;
    margin: 0 auto;
    width: 100%;
    padding: 24px;
  }

  .animation-stage {
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .mech-svg {
    filter: drop-shadow(0 6px 16px rgba(0, 0, 0, 0.45));
    transition: transform 0.2s ease;
  }

  .size-compact .mech-svg {
    width: 80px;
    height: 60px;
  }

  .size-card .mech-svg {
    width: 190px;
    height: 130px;
  }

  .size-hero .mech-svg {
    width: 280px;
    height: 190px;
  }

  /* -------------------------------------------------------------
     CSS KINEMATICS & REALISTIC MECHANICAL ANIMATIONS
     ------------------------------------------------------------- */

  /* 1. Punched Paper Tape */
  .moving-paper-tape {
    animation: advanceTape calc(2.4s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }
  @keyframes advanceTape {
    0% { transform: translateX(0); }
    100% { transform: translateX(-28px); }
  }
  .sprocket-wheel-group {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinSprocket calc(1.6s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  @keyframes spinSprocket {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  .photocell-beam {
    animation: photocellPulse calc(0.4s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes photocellPulse {
    from { opacity: 0.3; }
    to { opacity: 1; stroke-width: 2.5px; }
  }

  /* 2. Ferrite Core Memory */
  .core-flux-pulse {
    transform-box: fill-box;
    transform-origin: center;
    animation: coreFluxPulse calc(1.6s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes coreFluxPulse {
    0% { transform: scale(0.9); opacity: 0.4; stroke: #ec4899; }
    50% { transform: scale(1.22); opacity: 1; stroke: #f43f5e; }
    100% { transform: scale(0.9); opacity: 0.4; stroke: #ec4899; }
  }

  /* 3. IBM 350 RAMAC */
  .platters-stack {
    animation: ramacSpin calc(1.2s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }
  @keyframes ramacSpin {
    0% { filter: brightness(1); }
    50% { filter: brightness(1.2); }
    100% { filter: brightness(1); }
  }
  .ramac-seeking-arm {
    animation: ramacPneumaticSeek calc(3.4s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }
  @keyframes ramacPneumaticSeek {
    0% { transform: translate(0, 0); }
    20% { transform: translate(0, -24px); }
    40% { transform: translate(16px, -24px); }
    60% { transform: translate(16px, -24px); }
    75% { transform: translate(0, -24px); }
    90% { transform: translate(0, 16px); }
    100% { transform: translate(0, 0); }
  }

  /* 4. Vacuum Tape */
  .left-reel {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinReel calc(2.4s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  .right-reel {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinReel calc(2.4s * var(--anim-speed-mult, 1s)) linear infinite reverse;
  }
  @keyframes spinReel {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  .tape-loop-left {
    animation: vacuumLoopLeft calc(1.8s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes vacuumLoopLeft {
    from { transform: translateY(0); }
    to { transform: translateY(-12px); }
  }
  .tape-loop-right {
    animation: vacuumLoopRight calc(2.1s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes vacuumLoopRight {
    from { transform: translateY(-8px); }
    to { transform: translateY(6px); }
  }

  /* 5. Winchester HDD */
  .hdd-platter {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinPlatter calc(0.8s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  @keyframes spinPlatter {
    0% { transform: rotate(0deg); filter: brightness(1); }
    50% { filter: brightness(1.15); }
    100% { transform: rotate(360deg); filter: brightness(1); }
  }
  .voice-coil-arm {
    transform-box: view-box;
    transform-origin: 46px 60px;
    animation: hddVoiceCoilSeek calc(2.2s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }
  @keyframes hddVoiceCoilSeek {
    0% { transform: rotate(0deg); }
    22% { transform: rotate(18deg); }
    48% { transform: rotate(-8deg); }
    72% { transform: rotate(24deg); }
    100% { transform: rotate(0deg); }
  }

  /* 6. Floppy Disk */
  .floppy-hub-spin {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinFloppy calc(1.8s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  @keyframes spinFloppy {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  .floppy-stepper-head {
    animation: floppyHeadSeek calc(1.8s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes floppyHeadSeek {
    0% { transform: translateY(0); }
    100% { transform: translateY(14px); }
  }

  /* 7. CD-ROM */
  .cd-disc-spin {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinCD calc(1.4s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  @keyframes spinCD {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  .optical-sled {
    animation: sledTrack calc(3.2s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes sledTrack {
    0% { transform: translateX(-35px); }
    100% { transform: translateX(35px); }
  }
  .laser-beam-pulse {
    animation: laserBeam calc(0.5s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes laserBeam {
    from { opacity: 0.4; }
    to { opacity: 1; }
  }

  /* 8. DRAM-Cached HDD */
  .cached-platter-group {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinPlatter calc(0.8s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  .elevator-arm {
    transform-box: view-box;
    transform-origin: 28px 46px;
    animation: elevatorArmSeek calc(2.4s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes elevatorArmSeek {
    0% { transform: rotate(-5deg); }
    50% { transform: rotate(12deg); }
    100% { transform: rotate(-2deg); }
  }
  .dram-chip-glow {
    animation: dramGlow calc(1.2s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes dramGlow {
    from { filter: drop-shadow(0 0 2px rgba(6, 182, 212, 0.3)); }
    to { filter: drop-shadow(0 0 10px rgba(6, 182, 212, 0.9)); stroke: #22d3ee; }
  }
  .dram-bus-pulse {
    animation: busPulse calc(0.6s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  @keyframes busPulse {
    from { stroke-dashoffset: 0; }
    to { stroke-dashoffset: 10; }
  }
  .data-packet-pulse {
    animation: packetTravel calc(1.4s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }
  @keyframes packetTravel {
    0% { transform: translate(25px, 0); opacity: 0; }
    50% { opacity: 1; }
    100% { transform: translate(-30px, 0); opacity: 0; }
  }

  /* 9. SSHD Hybrid */
  .sshd-platter-group {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinPlatter calc(0.9s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  .sshd-arm {
    transform-box: view-box;
    transform-origin: 28px 45px;
    animation: sshdSeek calc(2.8s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes sshdSeek {
    0% { transform: rotate(-4deg); }
    100% { transform: rotate(14deg); }
  }
  .nand-flash-glow {
    animation: nandPulse calc(1.6s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes nandPulse {
    from { filter: drop-shadow(0 0 3px rgba(16, 185, 129, 0.3)); }
    to { filter: drop-shadow(0 0 12px rgba(74, 222, 128, 0.9)); stroke: #4ade80; }
  }
  .flash-traffic-pulse {
    animation: flashTraffic calc(0.5s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes flashTraffic {
    from { opacity: 0.2; }
    to { opacity: 1; }
  }

  /* 10. Helium OptiNAND & Dual Actuator */
  .helium-platters-group {
    transform-box: fill-box;
    transform-origin: center;
    animation: spinPlatter calc(0.6s * var(--anim-speed-mult, 1s)) linear infinite;
  }
  .mach2-arm-top {
    transform-box: view-box;
    transform-origin: 45px 50px;
    animation: mach2TopSeek calc(1.5s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes mach2TopSeek {
    0% { transform: rotate(-6deg); }
    100% { transform: rotate(18deg); }
  }
  .mach2-arm-bottom {
    transform-box: view-box;
    transform-origin: 45px 80px;
    animation: mach2BottomSeek calc(1.9s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate-reverse;
  }
  @keyframes mach2BottomSeek {
    0% { transform: rotate(14deg); }
    100% { transform: rotate(-10deg); }
  }
  .optinand-chip-glow {
    animation: optinandPulse calc(1.4s * var(--anim-speed-mult, 1s)) cubic-bezier(0.4, 0, 0.2, 1) infinite alternate;
  }
  @keyframes optinandPulse {
    from { filter: drop-shadow(0 0 2px rgba(192, 132, 252, 0.3)); }
    to { filter: drop-shadow(0 0 10px rgba(192, 132, 252, 0.9)); stroke: #e879f9; }
  }

  /* -------------------------------------------------------------
     Museum Plaque Styling
     ------------------------------------------------------------- */
  .loader-content {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    width: 100%;
  }

  .loader-status-text {
    display: none;
  }

  /* Curatorial Exhibition Header Banner */
  .museum-curatorial-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 14px;
    border: 1px solid;
    border-radius: 10px;
    width: 100%;
    box-sizing: border-box;
    text-align: left;
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
  }

  .banner-curatorial-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .museum-badge-icon {
    font-size: 18px;
    line-height: 1;
    flex-shrink: 0;
  }

  .banner-curatorial-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .curatorial-super-title {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: #f8fafc;
    text-transform: uppercase;
  }

  .curatorial-sub-title {
    font-size: 10.5px;
    color: #94a3b8;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .curatorial-catalog-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    padding: 3px 8px;
    border-radius: 6px;
    border: 1px solid;
    background: rgba(0, 0, 0, 0.25);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .catalog-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  /* Curatorial Design & Color Theory Explainer */
  .museum-curatorial-explainer {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 12px;
    background: rgba(15, 23, 42, 0.70);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-left: 3px solid;
    border-radius: 8px;
    text-align: left;
    box-sizing: border-box;
    width: 100%;
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
  }
  .explainer-badge-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .explainer-tag {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: #a5b4fc;
    text-transform: uppercase;
  }
  .explainer-sub {
    font-size: 10px;
    color: #94a3b8;
  }
  .explainer-desc {
    font-size: 11px;
    line-height: 1.4;
    color: #cbd5e1;
    margin: 0;
  }
  .explainer-desc em {
    color: #f1f5f9;
    font-style: normal;
    text-decoration: underline dotted rgba(255, 255, 255, 0.3);
  }

  /* Active Live Task Activity Bar */
  .loader-task-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    background: rgba(15, 23, 42, 0.85);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-left: 3px solid;
    border-radius: 8px;
    width: 100%;
    box-sizing: border-box;
    text-align: left;
  }

  .task-indicator-col {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .task-pulse-ring {
    position: relative;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 1.5px solid;
    display: flex;
    align-items: center;
    justify-content: center;
    animation: ringPulse 2s infinite ease-out;
  }

  .task-pulse-center {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  @keyframes ringPulse {
    0% { transform: scale(0.9); opacity: 0.8; }
    50% { transform: scale(1.15); opacity: 1; }
    100% { transform: scale(0.9); opacity: 0.8; }
  }

  .task-info-col {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .task-super {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: #64748b;
    text-transform: uppercase;
  }

  .task-label {
    font-size: 12.5px;
    font-weight: 600;
    color: #f1f5f9;
  }

  /* Archival Museum Specimen Plaque */
  .museum-plaque {
    background: rgba(11, 15, 25, 0.92);
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 12px;
    padding: 16px 18px;
    width: 100%;
    box-sizing: border-box;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .plaque-top-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .plaque-era-badge {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    padding: 2px 7px;
    border-radius: 4px;
    border: 1px solid;
  }

  .plaque-badge-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.05em;
    padding: 2px 7px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid;
  }

  .plaque-speed {
    font-size: 10px;
    color: #94a3b8;
    background: rgba(255, 255, 255, 0.04);
    padding: 2px 7px;
    border-radius: 4px;
    margin-left: auto;
  }

  .plaque-title-row {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .plaque-title {
    font-size: 16px;
    font-weight: 700;
    color: #ffffff;
    margin: 0;
    letter-spacing: -0.01em;
  }

  .plaque-subtitle {
    font-size: 12px;
    color: #94a3b8;
  }

  /* Hardware Specifications Grid */
  .plaque-specs-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 10px 12px;
  }

  .spec-cell {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .spec-label {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: #64748b;
    text-transform: uppercase;
  }

  .spec-value {
    font-size: 11px;
    color: #cbd5e1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Curatorial Engineering Note */
  .plaque-curatorial-block {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    padding-top: 10px;
  }

  .block-label {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: #64748b;
    text-transform: uppercase;
  }

  .plaque-note {
    font-size: 12px;
    color: #cbd5e1;
    line-height: 1.5;
    margin: 0;
  }

  /* Anecdote Box */
  .plaque-anecdote-box {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 12px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-left: 3px solid;
    border-radius: 6px;
  }

  .anecdote-icon {
    font-size: 14px;
    line-height: 1.2;
    flex-shrink: 0;
  }

  .anecdote-text {
    font-size: 11.5px;
    color: #94a3b8;
    line-height: 1.45;
  }

  .anecdote-text strong {
    color: #e2e8f0;
  }

  /* Controls Footer */
  .plaque-footer-controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    padding-top: 10px;
    flex-wrap: wrap;
  }

  .stepper-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .step-btn {
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.12);
    color: #cbd5e1;
    border-radius: 6px;
    padding: 5px 10px;
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .step-btn:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #ffffff;
  }

  .stepper-count {
    font-size: 10px;
    color: #64748b;
  }

  .museum-modal-link-btn {
    background: rgba(99, 102, 241, 0.15);
    border: 1px solid rgba(99, 102, 241, 0.35);
    color: #a5b4fc;
    border-radius: 6px;
    padding: 5px 12px;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    margin-left: auto;
  }

  .museum-modal-link-btn:hover {
    background: rgba(99, 102, 241, 0.25);
    border-color: rgba(99, 102, 241, 0.55);
    color: #ffffff;
  }

  /* Interactive Stage & Burst Kinematics */
  .animation-stage {
    position: relative;
    cursor: pointer;
    border-radius: 12px;
    padding: 6px;
    transition: transform 0.25s cubic-bezier(0.16, 1, 0.3, 1), filter 0.25s ease;
  }
  .animation-stage:hover {
    transform: scale(1.015);
    filter: drop-shadow(0 0 16px var(--mech-accent));
  }
  .animation-stage.burst-active {
    transform: scale(1.035);
    filter: drop-shadow(0 0 28px var(--mech-accent)) brightness(1.2);
  }

  .interactive-toast {
    position: absolute;
    top: 6px;
    left: 50%;
    transform: translateX(-50%);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    background: rgba(15, 23, 42, 0.94);
    border: 1px solid var(--mech-accent);
    border-radius: 20px;
    padding: 5px 14px;
    font-size: 11px;
    font-weight: 600;
    color: #f8fafc;
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.7);
    z-index: 50;
    white-space: nowrap;
    animation: toastPop 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .toast-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    animation: dotPulse 0.8s infinite alternate;
  }
  @keyframes toastPop {
    from { opacity: 0; transform: translate(-50%, -8px); }
    to { opacity: 1; transform: translate(-50%, 0); }
  }
  @keyframes dotPulse {
    from { opacity: 0.5; transform: scale(0.8); }
    to { opacity: 1; transform: scale(1.3); }
  }

  /* Kinematics Dock */
  .kinematics-dock {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 10px;
    width: 100%;
    margin-top: 4px;
    margin-bottom: 6px;
  }

  .btn-kinematic-action {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    background: rgba(15, 23, 42, 0.85);
    border: 1px solid var(--accent, rgba(99, 102, 241, 0.5));
    border-radius: 20px;
    color: #f8fafc;
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    box-shadow: 0 0 12px rgba(0, 0, 0, 0.4), inset 0 1px 1px rgba(255, 255, 255, 0.1);
  }
  .btn-kinematic-action:hover {
    background: rgba(30, 41, 59, 0.95);
    transform: translateY(-1px);
    box-shadow: 0 4px 16px var(--accent);
  }
  .burst-badge {
    padding: 2px 6px;
    background: var(--accent);
    color: #0f172a;
    border-radius: 10px;
    font-size: 9px;
    font-weight: 800;
  }

  /* Acoustic Sound Card */
  .kinematic-acoustic-card {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    background: rgba(15, 23, 42, 0.6);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 20px;
    font-size: 11px;
  }
  .acoustic-headset {
    font-size: 13px;
  }
  .acoustic-meta {
    display: flex;
    flex-direction: column;
    text-align: left;
    line-height: 1.2;
  }
  .acoustic-label {
    font-size: 8.5px;
    color: #94a3b8;
    font-weight: 700;
    letter-spacing: 0.05em;
  }
  .acoustic-sig {
    font-size: 10.5px;
    color: #cbd5e1;
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .acoustic-eq-bars {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
    padding-left: 4px;
  }
  .eq-bar {
    width: 2.5px;
    background: #06b6d4;
    border-radius: 1px;
  }
  .b1 { height: 4px; animation: eqBounce 0.9s infinite alternate; }
  .b2 { height: 9px; animation: eqBounce 0.6s infinite 0.2s alternate; }
  .b3 { height: 6px; animation: eqBounce 0.75s infinite 0.1s alternate; }
  .b4 { height: 11px; animation: eqBounce 0.5s infinite 0.3s alternate; }
  .eq-active .eq-bar {
    background: #f43f5e;
    animation-duration: 0.25s;
  }
  @keyframes eqBounce {
    from { height: 3px; }
    to { height: 12px; }
  }

  /* Speed Controls */
  .kinematic-speed-pills {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: rgba(15, 23, 42, 0.6);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 20px;
    padding: 3px 6px;
  }
  .speed-pill-label {
    font-size: 9px;
    font-weight: 700;
    color: #64748b;
    padding-left: 4px;
  }
  .speed-pill-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 12px;
    cursor: pointer;
    transition: all 0.12s ease;
  }
  .speed-pill-btn:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.08);
  }
  .speed-pill-btn.active {
    background: rgba(99, 102, 241, 0.25);
    color: #a5b4fc;
    border: 1px solid rgba(99, 102, 241, 0.4);
  }

  /* Provenance Row */
  .plaque-provenance-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    background: rgba(15, 23, 42, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 6px;
    padding: 7px 10px;
    text-align: left;
    margin-top: 6px;
  }
  .provenance-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .prov-label {
    font-size: 8.5px;
    color: #64748b;
    font-weight: 700;
    letter-spacing: 0.05em;
  }
  .prov-val {
    font-size: 10.5px;
    color: #cbd5e1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text-amber {
    color: #fbbf24;
  }

  @media (max-width: 600px) {
    .plaque-specs-grid {
      grid-template-columns: 1fr;
    }
    .plaque-provenance-row {
      grid-template-columns: 1fr;
    }
    .plaque-footer-controls {
      flex-direction: column;
      align-items: stretch;
    }
    .museum-modal-link-btn {
      margin-left: 0;
      text-align: center;
    }
  }
</style>
