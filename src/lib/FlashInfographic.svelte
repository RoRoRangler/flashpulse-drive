<script lang="ts">
  let {
    type,
    compact = false,
  }: {
    type: "quantum_tunneling" | "trapped_electrons" | "charge_pump" | "tlc_levels" | "bunnie_huang" | "ispp_pulses" | "read_disturb" | "arrhenius_retention";
    compact?: boolean;
  } = $props();
</script>

<div class="infographic-container" class:compact>
  {#if type === "quantum_tunneling"}
    <!-- Quantum Fowler-Nordheim Tunneling Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-quantum">Quantum Mechanics</span>
        <span class="title">Fowler-Nordheim Wave Tunneling (+18V–20V Field)</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 180" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="gateGrad" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stop-color="#3b82f6" stop-opacity="0.8" />
            <stop offset="100%" stop-color="#1d4ed8" stop-opacity="0.9" />
          </linearGradient>
          <linearGradient id="barrierGrad" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stop-color="#64748b" stop-opacity="0.6" />
            <stop offset="50%" stop-color="#94a3b8" stop-opacity="0.2" />
            <stop offset="100%" stop-color="#64748b" stop-opacity="0.6" />
          </linearGradient>
          <linearGradient id="substrateGrad" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stop-color="#0f172a" stop-opacity="0.9" />
            <stop offset="100%" stop-color="#1e293b" stop-opacity="0.9" />
          </linearGradient>
          <filter id="glow" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="3" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <!-- Substrate Base (Silicon Channel, 0V) -->
        <rect x="20" y="125" width="500" height="40" rx="6" fill="url(#substrateGrad)" stroke="#334155" stroke-width="1.5" />
        <text x="35" y="150" fill="#94a3b8" font-size="11" font-weight="600">Silicon Substrate / Channel (Ground: 0V)</text>

        <!-- Tunnel Oxide Dielectric Barrier (SiO2 < 10nm) -->
        <rect x="180" y="45" width="80" height="75" rx="4" fill="url(#barrierGrad)" stroke="#475569" stroke-width="1.5" stroke-dasharray="3 3" />
        <text x="220" y="36" fill="#cbd5e1" font-size="9" font-weight="700" text-anchor="middle">SiO₂ Barrier</text>
        <text x="220" y="58" fill="#f59e0b" font-size="7.5" font-weight="700" text-anchor="middle">&lt; 10 nm</text>

        <!-- Control Gate / Charge Trap (+18.5V High Bias) -->
        <rect x="330" y="45" width="170" height="75" rx="6" fill="url(#gateGrad)" stroke="#60a5fa" stroke-width="1.5" />
        <text x="415" y="75" fill="#ffffff" font-size="11" font-weight="700" text-anchor="middle">Charge Trap Nitride Layer</text>
        <text x="415" y="92" fill="#bfdbfe" font-size="10" text-anchor="middle">High Potential: +18.5 Volts</text>
        <text x="415" y="107" fill="#93c5fd" font-size="9" text-anchor="middle">(Traps Stored Data Bits)</text>

        <!-- Quantum Barrier Energy Triangle (Fowler-Nordheim Band Bending) -->
        <path d="M 185 115 L 255 55 L 255 115 Z" fill="rgba(245, 158, 11, 0.15)" stroke="#f59e0b" stroke-width="1" />
        <text x="220" y="112" fill="#f59e0b" font-size="7.5" font-weight="600" text-anchor="middle">Band Bending</text>

        <!-- Tunneling Electron Wave Animation — SVG-native animateMotion keeps electrons
             on the correct path regardless of container scale. Each electron rides a
             shared motion path through the barrier, staggered by 0.67s. -->
        <g filter="url(#glow)" class="tunneling-electrons">
          <!-- Electron 1 -->
          <circle r="4" fill="#38bdf8" class="electron e1">
            <animateMotion dur="2s" repeatCount="indefinite" begin="0s">
              <mpath href="#electron-path" />
            </animateMotion>
          </circle>
          <!-- Electron 2 -->
          <circle r="4" fill="#38bdf8" class="electron e2">
            <animateMotion dur="2s" repeatCount="indefinite" begin="0.67s">
              <mpath href="#electron-path" />
            </animateMotion>
          </circle>
          <!-- Electron 3 -->
          <circle r="4" fill="#38bdf8" class="electron e3">
            <animateMotion dur="2s" repeatCount="indefinite" begin="1.33s">
              <mpath href="#electron-path" />
            </animateMotion>
          </circle>
        </g>
        <!-- Shared motion path (hidden) — runs from left channel through barrier to gate -->
        <defs>
          <path id="electron-path" d="M 70 85 L 180 85 Q 220 65, 260 85 L 330 85" />
        </defs>
        <!-- Wave crests passing barrier — marching ants with period-aligned dashoffset -->
        <path d="M 130 85 Q 155 75, 180 85 T 260 85 T 330 85" fill="none" stroke="#38bdf8" stroke-width="1.5" class="wave-anim" />

        <text x="100" y="65" fill="#38bdf8" font-size="9" font-weight="700">e⁻ Influx</text>
        <text x="350" y="30" fill="#60a5fa" font-size="9" font-weight="700">Quantum Wave Pierces Barrier ➔</text>
      </svg>
      <div class="diagram-footer">
        Under massive electrical field (~10 MV/cm), the potential barrier bends into a triangular wedge narrow enough for electron wavepackets to tunnel through without breaking the insulator.
      </div>
    </div>

  {:else if type === "trapped_electrons"}
    <!-- Trapped Electrons & Lattice Defect Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-defect">Atomic Physics</span>
        <span class="title">Dielectric Fatigue: Trapped Electrons & Silicon Lattice Defects</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 180" xmlns="http://www.w3.org/2000/svg">
        <!-- Healthy Oxide vs Damaged Oxide Split View -->
        <!-- Left: Fresh Cell -->
        <rect x="20" y="25" width="235" height="125" rx="8" fill="rgba(34, 197, 94, 0.05)" stroke="#22c55e" stroke-width="1" stroke-dasharray="2 2" />
        <text x="35" y="45" fill="#22c55e" font-size="11" font-weight="700">NEW CELL (0 P/E CYCLES)</text>
        <text x="35" y="62" fill="#94a3b8" font-size="9">Pristine Si-O-Si Atomic Lattice</text>

        <!-- Healthy Bonds -->
        <g stroke="#22c55e" stroke-width="1.5" opacity="0.6">
          <line x1="50" y1="90" x2="80" y2="90" />
          <line x1="80" y1="90" x2="110" y2="90" />
          <line x1="110" y1="90" x2="140" y2="90" />
          <line x1="140" y1="90" x2="170" y2="90" />
          <line x1="80" y1="90" x2="80" y2="120" />
          <line x1="140" y1="90" x2="140" y2="120" />
        </g>
        <circle cx="80" cy="90" r="5" fill="#22c55e" />
        <circle cx="140" cy="90" r="5" fill="#22c55e" />
        <circle cx="80" cy="120" r="5" fill="#22c55e" />
        <circle cx="140" cy="120" r="5" fill="#22c55e" />
        <text x="35" y="140" fill="#86efac" font-size="9">Clean Erase: 0mV threshold shift</text>

        <!-- Right: Aged / Worn Cell -->
        <rect x="285" y="25" width="235" height="125" rx="8" fill="rgba(239, 68, 68, 0.06)" stroke="#ef4444" stroke-width="1" />
        <text x="300" y="45" fill="#ef4444" font-size="11" font-weight="700">WORN CELL (1,500+ P/E CYCLES)</text>
        <text x="300" y="62" fill="#fca5a5" font-size="9">Broken Bonds & Permanent Traps</text>

        <!-- Damaged Bonds with Trapped Electrons -->
        <g stroke="#ef4444" stroke-width="1.5" opacity="0.7">
          <line x1="315" y1="90" x2="335" y2="90" />
          <line x1="345" y1="90" x2="370" y2="90" stroke-dasharray="2 2" />
          <line x1="380" y1="90" x2="430" y2="90" stroke-dasharray="2 2" />
          <line x1="440" y1="90" x2="480" y2="90" />
        </g>
        <!-- Broken Bond Markers -->
        <text x="340" y="93" fill="#ef4444" font-size="11" font-weight="bold" text-anchor="middle">✕</text>
        <text x="435" y="93" fill="#ef4444" font-size="11" font-weight="bold" text-anchor="middle">✕</text>

        <!-- Trapped Electron 1 -->
        <circle cx="355" cy="108" r="6" fill="#f59e0b" class="trapped-pulse" />
        <text x="355" y="112" fill="#0f172a" font-size="7" font-weight="900" text-anchor="middle">e⁻</text>
        <text x="355" y="125" fill="#fbbf24" font-size="8" font-weight="700" text-anchor="middle">Trap #1</text>

        <!-- Trapped Electron 2 -->
        <circle cx="455" cy="108" r="6" fill="#f59e0b" class="trapped-pulse" />
        <text x="455" y="112" fill="#0f172a" font-size="7" font-weight="900" text-anchor="middle">e⁻</text>
        <text x="455" y="125" fill="#fbbf24" font-size="8" font-weight="700" text-anchor="middle">Trap #2</text>

        <text x="402" y="142" fill="#fca5a5" font-size="9" text-anchor="middle">Threshold Drift: ISPP Latency Spike!</text>
      </svg>
      <div class="diagram-footer">
        Every high-voltage write micro-stresses the oxide. Trapped electrons build a permanent negative charge, narrowing the readable voltage window and forcing the controller into multiple ISPP retry pulses.
      </div>
    </div>

  {:else if type === "charge_pump"}
    <!-- Dickson Charge Pump Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-hardware">Analog Silicon</span>
        <span class="title">Dickson Voltage Multiplier (3.3V Host ➔ +18.5V Flash Bias)</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 160" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="pulseGrad" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stop-color="#38bdf8" />
            <stop offset="50%" stop-color="#818cf8" />
            <stop offset="100%" stop-color="#f43f5e" />
          </linearGradient>
        </defs>

        <!-- Stage 1 (3.3V) -->
        <rect x="25" y="45" width="90" height="65" rx="6" fill="rgba(56, 189, 248, 0.12)" stroke="#38bdf8" stroke-width="1.5" />
        <text x="70" y="70" fill="#38bdf8" font-size="10" font-weight="700" text-anchor="middle">STAGE 1</text>
        <text x="70" y="87" fill="#ffffff" font-size="12" font-weight="800" text-anchor="middle">3.3 V</text>
        <text x="70" y="100" fill="#94a3b8" font-size="8" text-anchor="middle">USB / SD Slot</text>

        <!-- Diode arrow 1 -->
        <path d="M 120 77 L 145 77 M 138 72 L 145 77 L 138 82" stroke="#60a5fa" stroke-width="2" fill="none" />

        <!-- Stage 2 (7.5V) -->
        <rect x="155" y="45" width="90" height="65" rx="6" fill="rgba(99, 102, 241, 0.12)" stroke="#6366f1" stroke-width="1.5" />
        <text x="200" y="70" fill="#818cf8" font-size="10" font-weight="700" text-anchor="middle">STAGE 2</text>
        <text x="200" y="87" fill="#ffffff" font-size="12" font-weight="800" text-anchor="middle">7.5 V</text>
        <text x="200" y="100" fill="#94a3b8" font-size="8" text-anchor="middle">Capacitor C1</text>

        <!-- Diode arrow 2 -->
        <path d="M 250 77 L 275 77 M 268 72 L 275 77 L 268 82" stroke="#818cf8" stroke-width="2" fill="none" />

        <!-- Stage 3 (12.8V) -->
        <rect x="285" y="45" width="90" height="65" rx="6" fill="rgba(168, 85, 247, 0.15)" stroke="#a855f7" stroke-width="1.5" />
        <text x="330" y="70" fill="#c084fc" font-size="10" font-weight="700" text-anchor="middle">STAGE 3</text>
        <text x="330" y="87" fill="#ffffff" font-size="12" font-weight="800" text-anchor="middle">12.8 V</text>
        <text x="330" y="100" fill="#94a3b8" font-size="8" text-anchor="middle">Capacitor C2</text>

        <!-- Diode arrow 3 -->
        <path d="M 380 77 L 405 77 M 398 72 L 405 77 L 398 82" stroke="#c084fc" stroke-width="2" fill="none" />

        <!-- Stage 4 (18.5V Target) -->
        <rect x="415" y="45" width="100" height="65" rx="6" fill="rgba(244, 63, 94, 0.18)" stroke="#f43f5e" stroke-width="2" />
        <text x="465" y="68" fill="#fda4af" font-size="10" font-weight="700" text-anchor="middle">FINAL BIAS</text>
        <text x="465" y="87" fill="#ffffff" font-size="14" font-weight="800" text-anchor="middle">+18.5 V</text>
        <text x="465" y="101" fill="#fca5a5" font-size="8" font-weight="600" text-anchor="middle">⚡ High Heat Zone</text>

        <!-- Oscillator Clock Drivers -->
        <path d="M 70 120 L 70 140 L 465 140" stroke="#475569" stroke-width="1" stroke-dasharray="3 3" fill="none" />
        <text x="260" y="135" fill="#94a3b8" font-size="9" text-anchor="middle">Non-Overlapping High-Frequency Clocks (Φ1 / Φ2) Generate Heat During Heavy Writes</text>
      </svg>
      <div class="diagram-footer">
        Flash memory cannot write at standard USB 3.3V. Multi-stage charge pumps cycle capacitors millions of times per second, converting electrical current into +18.5V tunneling voltage, causing thermal rise.
      </div>
    </div>

  {:else if type === "tlc_levels"}
    <!-- 3-Bit TLC Voltage Distribution Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-tlc">Threshold Margins</span>
        <span class="title">3-Bit TLC NAND: 8 Discrete Voltage States in One Microscopic Cell</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 160" xmlns="http://www.w3.org/2000/svg">
        <!-- 8 Voltage State Gaussian Curves -->
        <!-- States: E0, P1, P2, P3, P4, P5, P6, P7 -->
        {#each [
          { name: "E0", bits: "111", x: 45, color: "#22c55e" },
          { name: "P1", bits: "110", x: 105, color: "#38bdf8" },
          { name: "P2", bits: "101", x: 165, color: "#60a5fa" },
          { name: "P3", bits: "100", x: 225, color: "#818cf8" },
          { name: "P4", bits: "011", x: 285, color: "#a855f7" },
          { name: "P5", bits: "010", x: 345, color: "#c084fc" },
          { name: "P6", bits: "001", x: 405, color: "#f59e0b" },
          { name: "P7", bits: "000", x: 465, color: "#ef4444" },
        ] as state}
          <path
            d="M {state.x - 24} 125 Q {state.x} 45, {state.x + 24} 125 Z"
            fill="{state.color}"
            fill-opacity="0.18"
            stroke="{state.color}"
            stroke-width="1.5"
          />
          <text x="{state.x}" y="70" fill="#ffffff" font-size="9" font-weight="700" text-anchor="middle">{state.name}</text>
          <text x="{state.x}" y="84" fill="{state.color}" font-size="9" font-family="monospace" font-weight="bold" text-anchor="middle">{state.bits}</text>
        {/each}

        <!-- Base axis -->
        <line x1="20" y1="125" x2="510" y2="125" stroke="#475569" stroke-width="1.5" />
        <text x="30" y="142" fill="#94a3b8" font-size="9">Lower Voltage (Erased)</text>
        <text x="490" y="142" fill="#94a3b8" font-size="9" text-anchor="end">Higher Voltage (Programmed)</text>

        <!-- Noise Margin Callout -->
        <line x1="249" y1="40" x2="261" y2="40" stroke="#f43f5e" stroke-width="2" />
        <path d="M 249 35 L 249 45 M 261 35 L 261 45" stroke="#f43f5e" stroke-width="1.5" />
        <text x="255" y="30" fill="#f43f5e" font-size="8" font-weight="700" text-anchor="middle">&lt; 0.35V Margin</text>
      </svg>
      <div class="diagram-footer">
        To store 3 bits per cell, the controller must discern 8 hair-thin voltage distributions. If electrons leak over years (data retention drift) or neighboring cells disturb voltages, bit flips occur that require ECC.
      </div>
    </div>

  {:else if type === "bunnie_huang"}
    <!-- Bunnie Huang 30C3 Teardown Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-bunnie">30C3 Teardown Intel</span>
        <span class="title">Bunnie Huang & Sean Cross: The Hidden Computer Inside Every SD Card</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 160" xmlns="http://www.w3.org/2000/svg">
        <!-- Host Mac -->
        <rect x="20" y="35" width="85" height="85" rx="6" fill="rgba(148, 163, 184, 0.1)" stroke="#94a3b8" stroke-width="1.5" />
        <text x="62" y="65" fill="#ffffff" font-size="10" font-weight="700" text-anchor="middle">Host Mac</text>
        <text x="62" y="80" fill="#94a3b8" font-size="8" text-anchor="middle">macOS Kernel</text>
        <text x="62" y="95" fill="#64748b" font-size="8" text-anchor="middle">LBA Read/Write</text>

        <!-- SD Bus Interface Arrow -->
        <path d="M 110 77 L 140 77 M 134 72 L 140 77 L 134 82" stroke="#60a5fa" stroke-width="2" fill="none" />
        <text x="125" y="70" fill="#60a5fa" font-size="8" text-anchor="middle">SD Bus</text>

        <!-- Embedded Microcontroller (ARM Cortex-R / 8051) -->
        <rect x="145" y="25" width="175" height="105" rx="8" fill="rgba(99, 102, 241, 0.18)" stroke="#6366f1" stroke-width="2" />
        <rect x="155" y="35" width="155" height="22" rx="4" fill="#4338ca" />
        <text x="232" y="50" fill="#ffffff" font-size="10" font-weight="800" text-anchor="middle">32-Bit ARM / 8051 Core</text>
        <text x="232" y="72" fill="#c7d2fe" font-size="9" text-anchor="middle">Runs Proprietary FTL OS</text>
        <text x="232" y="88" fill="#a5b4fc" font-size="8" text-anchor="middle">• Static Wear Leveling Engine</text>
        <text x="232" y="102" fill="#a5b4fc" font-size="8" text-anchor="middle">• Hardware ECC Coprocessor</text>
        <text x="232" y="116" fill="#a5b4fc" font-size="8" text-anchor="middle">• Factory Bad-Block Remapper</text>

        <!-- Controller to Raw NAND bus -->
        <path d="M 325 77 L 355 77 M 349 72 L 355 77 L 349 82" stroke="#c084fc" stroke-width="2" fill="none" />

        <!-- Raw NAND Silicon Dies (Dirty Wafer) -->
        <rect x="360" y="25" width="160" height="105" rx="8" fill="rgba(244, 63, 94, 0.12)" stroke="#f43f5e" stroke-width="1.5" />
        <text x="440" y="50" fill="#fda4af" font-size="10" font-weight="800" text-anchor="middle">Raw NAND Dies</text>
        <text x="440" y="68" fill="#fca5a5" font-size="8" text-anchor="middle">5%–20% Factory Bad Blocks</text>
        <text x="440" y="83" fill="#cbd5e1" font-size="8" text-anchor="middle">Hidden From Host OS</text>
        <!-- Bad block visualization -->
        <g fill="#ef4444" opacity="0.8">
          <rect x="380" y="95" width="12" height="12" rx="2" />
          <rect x="400" y="95" width="12" height="12" rx="2" fill="#22c55e" />
          <rect x="420" y="95" width="12" height="12" rx="2" fill="#22c55e" />
          <rect x="440" y="95" width="12" height="12" rx="2" />
          <rect x="460" y="95" width="12" height="12" rx="2" fill="#22c55e" />
          <rect x="480" y="95" width="12" height="12" rx="2" fill="#22c55e" />
        </g>
        <text x="440" y="121" fill="#94a3b8" font-size="7" text-anchor="middle">Red = Defective Wafer Blocks Remapped by FTL</text>
      </svg>
      <div class="diagram-footer">
        Every modern flash card contains an autonomous microcontroller constantly executing wear-leveling and error correction to make imperfect raw silicon look pristine to host operating systems.
      </div>
    </div>

  {:else if type === "ispp_pulses"}
    <!-- Incremental Step Pulse Programming (ISPP) Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-ispp">Solid-State Physics</span>
        <span class="title">ISPP Pulse-Train Staircase: The Physical Cause of Write Latency Spikes</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 170" xmlns="http://www.w3.org/2000/svg">
        <!-- Axes -->
        <line x1="30" y1="130" x2="520" y2="130" stroke="#475569" stroke-width="1.5" />
        <line x1="30" y1="20" x2="30" y2="130" stroke="#475569" stroke-width="1.5" />
        <text x="25" y="15" fill="#94a3b8" font-size="8" text-anchor="middle">Volts (+20V)</text>
        <text x="520" y="145" fill="#94a3b8" font-size="8" text-anchor="end">Time (µs) ➔</text>

        <!-- Fresh cell staircase (Green, 3 pulses) -->
        <g stroke="#22c55e" stroke-width="2" fill="none">
          <path d="M 40 130 L 40 95 L 65 95 L 65 130" />
          <path d="M 80 130 L 80 75 L 105 75 L 105 130" />
          <path d="M 120 130 L 120 55 L 145 55 L 145 130" />
        </g>
        <rect x="120" y="55" width="25" height="75" fill="rgba(34, 197, 94, 0.25)" />
        <circle cx="132" cy="45" r="4" fill="#22c55e" />
        <text x="132" y="36" fill="#86efac" font-size="8" font-weight="700" text-anchor="middle">PASS (Step 3)</text>
        <text x="85" y="145" fill="#22c55e" font-size="8" font-weight="700" text-anchor="middle">Fresh Cell: 60µs</text>

        <!-- Verify Read gaps -->
        <line x1="65" y1="120" x2="80" y2="120" stroke="#64748b" stroke-width="1" stroke-dasharray="2 2" />
        <line x1="105" y1="120" x2="120" y2="120" stroke="#64748b" stroke-width="1" stroke-dasharray="2 2" />

        <!-- Fatigued cell staircase (Red/Amber, 11 pulses) -->
        <g stroke="#f59e0b" stroke-width="1.5" fill="none" opacity="0.85">
          <path d="M 180 130 L 180 95 L 195 95 L 195 130" />
          <path d="M 205 130 L 205 88 L 220 88 L 220 130" />
          <path d="M 230 130 L 230 81 L 245 81 L 245 130" />
          <path d="M 255 130 L 255 74 L 270 74 L 270 130" />
          <path d="M 280 130 L 280 67 L 295 67 L 295 130" />
          <path d="M 305 130 L 305 60 L 320 60 L 320 130" />
          <path d="M 330 130 L 330 53 L 345 53 L 345 130" />
          <path d="M 355 130 L 355 46 L 370 46 L 370 130" />
          <path d="M 380 130 L 380 39 L 395 39 L 395 130" />
          <path d="M 405 130 L 405 32 L 420 32 L 420 130" />
          <path d="M 430 130 L 430 25 L 445 25 L 445 130" stroke="#ef4444" stroke-width="2" />
        </g>
        <rect x="430" y="25" width="15" height="105" fill="rgba(239, 68, 68, 0.3)" />
        <text x="437" y="16" fill="#fca5a5" font-size="8" font-weight="700" text-anchor="middle">PASS (Step 11)</text>
        <text x="320" y="145" fill="#f59e0b" font-size="8" font-weight="700" text-anchor="middle">Fatigued Cell: 380µs (6.3× Slower!)</text>

        <!-- Delta V callout -->
        <line x1="280" y1="67" x2="305" y2="60" stroke="#38bdf8" stroke-width="1.5" />
        <text x="290" y="52" fill="#38bdf8" font-size="7" font-weight="700">ΔV = +0.35V</text>
      </svg>
      <div class="diagram-footer">
        Incremental Step Pulse Programming (ISPP) pulses a program voltage, verifies threshold voltage, and increments ΔV until the cell captures the exact charge. In worn cells with oxide trap defects, 11+ pulses are needed—ballooning p99 latency by over 600%.
      </div>
    </div>

  {:else if type === "read_disturb"}
    <!-- Read Disturb Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-disturb">Quantum Parasitics</span>
        <span class="title">Read Disturb: How Reading One Page Stresses Neighboring Flash Cells</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 170" xmlns="http://www.w3.org/2000/svg">
        <!-- Wordline 17 (Unselected) -->
        <rect x="40" y="25" width="130" height="26" rx="4" fill="rgba(239, 68, 68, 0.15)" stroke="#ef4444" stroke-width="1.5" />
        <text x="105" y="42" fill="#fca5a5" font-size="9" font-weight="700" text-anchor="middle">WL 17: Pass (+5.5V)</text>

        <!-- Wordline 16 (Selected Target Read) -->
        <rect x="40" y="62" width="130" height="34" rx="4" fill="rgba(34, 197, 94, 0.25)" stroke="#22c55e" stroke-width="2" />
        <text x="105" y="79" fill="#ffffff" font-size="10" font-weight="800" text-anchor="middle">WL 16: SENSE (1.8V)</text>
        <text x="105" y="91" fill="#86efac" font-size="7" text-anchor="middle">TARGET READ DATA</text>

        <!-- Wordline 15 (Unselected) -->
        <rect x="40" y="106" width="130" height="26" rx="4" fill="rgba(239, 68, 68, 0.15)" stroke="#ef4444" stroke-width="1.5" />
        <text x="105" y="123" fill="#fca5a5" font-size="9" font-weight="700" text-anchor="middle">WL 15: Pass (+5.5V)</text>

        <!-- Arrow showing soft tunneling into unselected cells -->
        <path d="M 180 38 L 240 38 M 232 33 L 240 38 L 232 43" stroke="#f43f5e" stroke-width="2" fill="none" />
        <text x="210" y="30" fill="#fda4af" font-size="8" font-weight="700">Parasitic Charge</text>

        <!-- Bit cell shift box -->
        <rect x="235" y="24" width="285" height="120" rx="6" fill="rgba(0, 0, 0, 0.4)" stroke="rgba(255, 255, 255, 0.08)" />
        <text x="248" y="42" fill="#f87171" font-size="9.5" font-weight="700">Unselected Cells Drift Over 100k+ Reads</text>
        <text x="248" y="58" fill="#cbd5e1" font-size="8">To read Wordline 16, the controller turns ON</text>
        <text x="248" y="70" fill="#cbd5e1" font-size="8">all other 63 wordlines in the block with +5.5V.</text>
        <text x="248" y="86" fill="#94a3b8" font-size="8">This pass-voltage causes soft Fowler-Nordheim</text>
        <text x="248" y="98" fill="#94a3b8" font-size="8">tunnel leakage into unselected neighbor cells.</text>
        <text x="248" y="118" fill="#38bdf8" font-size="8" font-weight="700">Defense: Controller patrol-reads &amp; relocates blocks.</text>
      </svg>
      <div class="diagram-footer">
        Reading flash memory is non-destructive, but not stress-free. To read a single transistor, all other cells in the serial NAND string must be driven with a high 5.5V pass-gate voltage. Over hundreds of thousands of reads, this leaks stray electrons into untouched cells.
      </div>
    </div>

  {:else if type === "arrhenius_retention"}
    <!-- Arrhenius Quantum Data Retention Infographic -->
    <div class="diagram-box">
      <div class="diagram-header">
        <span class="badge-retention">Thermodynamic Physics</span>
        <span class="title">Arrhenius Charge Leakage: Why Flash Dies in Hot Cars</span>
      </div>
      <svg class="diagram-svg" viewBox="0 0 540 170" xmlns="http://www.w3.org/2000/svg">
        <!-- Curve comparing 25°C vs 40°C vs 60°C -->
        <line x1="40" y1="130" x2="510" y2="130" stroke="#475569" stroke-width="1.5" />
        <line x1="40" y1="20" x2="40" y2="130" stroke="#475569" stroke-width="1.5" />
        <text x="35" y="15" fill="#94a3b8" font-size="8" text-anchor="middle">Stored Charge (%)</text>
        <text x="510" y="145" fill="#94a3b8" font-size="8" text-anchor="end">Time Without Power (Years) ➔</text>

        <!-- 25°C Curve (Room Temp - 10 Years) -->
        <path d="M 40 30 Q 280 40, 500 70" fill="none" stroke="#22c55e" stroke-width="2" />
        <text x="460" y="60" fill="#86efac" font-size="9" font-weight="700">25°C: 10 Years</text>

        <!-- 40°C Curve (Warm Shelf - 3 Years) -->
        <path d="M 40 30 Q 180 55, 340 120" fill="none" stroke="#f59e0b" stroke-width="2" />
        <text x="310" y="105" fill="#fde68a" font-size="9" font-weight="700">40°C: 3 Years</text>

        <!-- 60°C Curve (Parked Car Dashboard - 4 Months) -->
        <path d="M 40 30 Q 90 70, 150 128" fill="none" stroke="#ef4444" stroke-width="2.5" />
        <text x="160" y="115" fill="#fca5a5" font-size="9" font-weight="700">60°C Car: &lt; 4 Months!</text>

        <!-- Callout Arrhenius Equation -->
        <rect x="250" y="25" width="250" height="42" rx="4" fill="rgba(0, 0, 0, 0.4)" stroke="#38bdf8" stroke-width="1" />
        <text x="262" y="42" fill="#38bdf8" font-size="9" font-weight="800">AF = exp( (Ea / kB) * (1/T₁ - 1/T₂) )</text>
        <text x="262" y="56" fill="#94a3b8" font-size="8">Ea = 1.1 eV • Leakage doubles every +8°C</text>
      </svg>
      <div class="diagram-footer">
        Flash data is stored as a microscopic electric field. According to the Arrhenius rate equation (Ea = 1.1 eV), high storage temperatures dramatically accelerate quantum thermal excitation, allowing electrons to escape the dielectric trap up to 40× faster.
      </div>
    </div>
  {/if}
</div>

<style>
  .infographic-container {
    background: rgba(15, 23, 42, 0.85);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 12px;
    padding: 16px;
    margin: 12px 0;
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
  }

  .infographic-container.compact {
    padding: 10px;
    margin: 6px 0;
  }

  .diagram-box {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .diagram-header {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .badge-quantum, .badge-defect, .badge-hardware, .badge-tlc, .badge-bunnie, .badge-ispp, .badge-disturb, .badge-retention {
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 3px 7px;
    border-radius: 4px;
  }

  .badge-quantum {
    background: rgba(56, 189, 248, 0.2);
    color: #38bdf8;
    border: 1px solid rgba(56, 189, 248, 0.4);
  }

  .badge-defect {
    background: rgba(239, 68, 68, 0.2);
    color: #fca5a5;
    border: 1px solid rgba(239, 68, 68, 0.4);
  }

  .badge-hardware {
    background: rgba(168, 85, 247, 0.2);
    color: #c084fc;
    border: 1px solid rgba(168, 85, 247, 0.4);
  }

  .badge-tlc {
    background: rgba(245, 158, 11, 0.2);
    color: #fbbf24;
    border: 1px solid rgba(245, 158, 11, 0.4);
  }

  .badge-bunnie {
    background: rgba(99, 102, 241, 0.2);
    color: #a5b4fc;
    border: 1px solid rgba(99, 102, 241, 0.4);
  }

  .badge-ispp {
    background: rgba(16, 185, 129, 0.2);
    color: #6ee7b7;
    border: 1px solid rgba(16, 185, 129, 0.4);
  }

  .badge-disturb {
    background: rgba(244, 63, 94, 0.2);
    color: #fda4af;
    border: 1px solid rgba(244, 63, 94, 0.4);
  }

  .badge-retention {
    background: rgba(234, 179, 8, 0.2);
    color: #fde047;
    border: 1px solid rgba(234, 179, 8, 0.4);
  }

  .title {
    font-size: 13px;
    font-weight: 700;
    color: #f1f5f9;
  }

  .diagram-svg {
    width: 100%;
    height: auto;
    max-height: 180px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.06);
  }

  .diagram-footer {
    font-size: 11px;
    line-height: 1.45;
    color: #94a3b8;
    background: rgba(0, 0, 0, 0.25);
    padding: 8px 12px;
    border-radius: 6px;
    border-left: 3px solid #38bdf8;
  }

  /* ─── Electron Flow (quantum tunneling) ──────────────────────────────────
     CSS translateX on SVG elements uses the SVG user-unit coordinate system
     but transforms are applied in the wrong space when the SVG scales with the
     container. Fix: use SVG-native `animateMotion` on the SVG side, and use
     CSS only for opacity so the GPU composites correctly.                      */
  .electron {
    animation: electronOpacity 2s linear infinite;
    will-change: opacity;
  }
  .e2 { animation-delay: 0.67s; }
  .e3 { animation-delay: 1.33s; }

  @keyframes electronOpacity {
    0%   { opacity: 0; }
    10%  { opacity: 0.9; }
    80%  { opacity: 0.9; }
    100% { opacity: 0; }
  }

  /* Wave marching-ants: dashoffset must be a clean multiple of the dash period.
     dasharray="6 3" → period = 9. Offset by 9 per cycle = perfectly smooth.    */
  .wave-anim {
    stroke-dasharray: 6 3;
    animation: wavePulse 1.2s linear infinite;
    will-change: stroke-dashoffset;
  }

  @keyframes wavePulse {
    0%   { stroke-dashoffset: 0; }
    100% { stroke-dashoffset: -18; }   /* 2 full periods of 9px */
  }

  /* Trapped electron pulse: transform-box:fill-box makes transform-origin:"center"
     relative to the element's own bounding box, not the SVG viewport.
     Without this, scale() anchors to the SVG origin (top-left) and the circles
     fly wildly across the diagram.                                              */
  .trapped-pulse {
    transform-box: fill-box;
    transform-origin: center;
    will-change: transform, opacity;
    animation: trapPulse 2.4s ease-in-out infinite;
  }

  @keyframes trapPulse {
    0%, 100% {
      transform: scale(1);
      opacity: 0.75;
    }
    50% {
      transform: scale(1.35);
      opacity: 1;
      filter: drop-shadow(0 0 5px #f59e0b);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .electron,
    .wave-anim,
    .trapped-pulse {
      animation: none !important;
    }
  }
</style>
