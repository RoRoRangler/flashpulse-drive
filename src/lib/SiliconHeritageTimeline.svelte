<script lang="ts">
  interface Era {
    id: string;
    year: string;
    badge: string;
    badgeColor: string;
    title: string;
    heroImage?: string;
    subtitle: string;
    summary: string;
    architectureNotes: string;
    keyInnovators: string;
    secretsRevealed: string;
    technicalSpecs: { label: string; value: string }[];
  }

  const eras: Era[] = [
    {
      id: "compactflash_1994",
      year: "1994",
      badge: "Pioneering Era",
      badgeColor: "#f59e0b",
      title: "CompactFlash: Shrinking the IDE Hard Drive Bus",
      subtitle: "SanDisk compresses an entire 50-pin PCMCIA parallel bus into a matchbook-sized plastic card.",
      summary: "Before SD cards, removable solid-state storage was massive. CompactFlash used a true 50-pin IDE/ATA interface, meaning digital cameras literally spoke the exact same ATA command protocol as 3.5-inch spinning hard drives.",
      architectureNotes: "Discrete PCB containing separate controller IC, two planar TSOP SLC NAND packages, and dual rows of female socket pins. Required 5.0V or 3.3V power and consumed up to 1 Watt.",
      keyInnovators: "Eli Harari & Sanjay Mehrotra (SanDisk)",
      secretsRevealed: "Early DSLR cameras were essentially running miniature IDE hard drive host controllers in their firmware.",
      technicalSpecs: [
        { label: "Bus Protocol", value: "Parallel ATA / True IDE 50-Pin" },
        { label: "Max Throughput", value: "8.3 MB/s (PIO Mode 2)" },
        { label: "Typical Capacities", value: "4 MB – 64 MB" },
        { label: "Cell Technology", value: "Planar SLC (Single-Level Cell)" },
      ],
    },
    {
      id: "mmc_1997",
      year: "1997",
      badge: "Serial Bus Revolution",
      badgeColor: "#38bdf8",
      title: "MultiMediaCard (MMC): The Ancestor of the SD Pinout",
      subtitle: "Siemens and SanDisk eliminate 43 pins, inventing the lean 7-pin SPI/serial flash card standard.",
      summary: "Recognizing that mobile devices like Nokia phones could never fit 50-pin sockets, Siemens and SanDisk created MMC. It operated on a single serial data line (DAT0) and a clock line, establishing the thin form factor that paved the way for modern smartphones.",
      architectureNotes: "First card to integrate thin-film transfer molding. Surface contacts replaced delicate recessed socket holes, drastically lowering manufacturing cost and eliminating bent pins.",
      keyInnovators: "Siemens Semiconductors & SanDisk Consortium",
      secretsRevealed: "Every modern SD card slot can still drop back into legacy 1-bit MMC SPI mode for low-power microcontroller communication (Arduino, Raspberry Pi Pico).",
      technicalSpecs: [
        { label: "Dimensions", value: "32.0 × 24.0 × 1.4 mm" },
        { label: "Pin Count", value: "7 Surface Contact Pads" },
        { label: "Bus Width", value: "1-bit Serial / SPI" },
        { label: "Max Frequency", value: "20 MHz (2.5 MB/s)" },
      ],
    },
    {
      id: "sda_1999",
      year: "1999",
      badge: "The Genesis Alliance",
      badgeColor: "#6366f1",
      title: "The Genesis Trio & Why It's Called 'Secure' Digital",
      subtitle: "SanDisk, Toshiba, and Matsushita (Panasonic) form the SD Card Association to defeat Sony's Memory Stick.",
      summary: "In 1999, the consumer tech world was locked in a brutal format war. Sony pushed its proprietary purple Memory Stick. In response, SanDisk, Toshiba, and Panasonic created the SD Card Association. But why 'Secure'? The record industry (RIAA) was terrified of MP3 piracy, so the founders baked hardware CPRM (Content Protection for Recordable Media) encryption engines directly into the card controller!",
      architectureNotes: "Thickened the card slightly from 1.4mm to 2.1mm to make room for a mechanical write-protect switch and 9 pins (adding a 4-bit parallel bus). The card's ARM controller handles 56-bit CPRM hardware DES decryption keys.",
      keyInnovators: "Matsushita Electric, SanDisk, Toshiba Corporation (The SD-3)",
      secretsRevealed: "Almost no consumer ever used the CPRM music encryption features, but every SD card sold for the next 25 years carried the hardware cryptographic silicon engine in its ROM.",
      technicalSpecs: [
        { label: "Security Hardware", value: "CPRM (Content Protection for Recordable Media)" },
        { label: "Bus Width", value: "4-bit Parallel Bus (DAT0–DAT3)" },
        { label: "Max Speed", value: "12.5 MB/s (Default Speed 25MHz)" },
        { label: "Initial Launch", value: "32 MB & 64 MB Cards" },
      ],
    },
    {
      id: "microsd_2005",
      year: "2005",
      badge: "Monolithic Miracles",
      badgeColor: "#a855f7",
      title: "TransFlash & MicroSD: Stacking Silicon at 30 Microns",
      subtitle: "SanDisk engineer Sanjiv Verma miniaturizes flash into a 15x11mm monolith for Motorola flip phones.",
      summary: "As Motorola planned the RAZR and early camera phones, standard SD cards were far too bulky. Sanjiv Verma designed TransFlash (later renamed MicroSD by the SD Association). To fit within 1.0mm thickness, discrete PCBs were abandoned in favor of System-in-Package (SiP) monolithic molding.",
      architectureNotes: "Silicon wafers are back-ground and chemically etched down to 30 microns (thinner than a human hair). Multiple NAND dies are stacked like playing cards, connected with 15-micron gold wires to the controller die, and cast in solid epoxy resin.",
      keyInnovators: "Sanjiv Verma (SanDisk) & Motorola Mobile Group",
      secretsRevealed: "Because the card is a solid block of epoxy, there is zero room for a physical write-protect notch. Write protection is purely a software bit inside the CSD register.",
      technicalSpecs: [
        { label: "Dimensions", value: "15.0 × 11.0 × 1.0 mm (165 mm²)" },
        { label: "Silicon Stack", value: "Up to 16 Vertically Stacked 30µm Dies" },
        { label: "Wire Bonds", value: "15µm Gold Bond Wires" },
        { label: "Encapsulation", value: "Solid Injection-Molded Epoxy Resin" },
      ],
    },
    {
      id: "eyefi_2007",
      year: "2007",
      badge: "Autonomous Computer",
      badgeColor: "#ec4899",
      title: "Eye-Fi: Cramming an Entire Linux Computer & Wi-Fi into an SD Card",
      subtitle: "Yuval Koren and team pack an ARM9 CPU, 32MB RAM, Linux 2.6, and 802.11b/g radio inside an SD shell.",
      summary: "Eye-Fi shocked the technology world by demonstrating that an SD card could be a standalone autonomous network appliance. It connected to home Wi-Fi networks and uploaded camera photos to the cloud automatically while resting inside an ordinary Nikon or Canon DSLR camera.",
      architectureNotes: "Engineered a bespoke multi-layer PCB with an Atheros AR6001 Wi-Fi radio, custom miniature antenna etched into the plastic tip, Samsung 32MB SDRAM, and an ARM9 processor running embedded Linux 2.6 with BusyBox.",
      keyInnovators: "Yuval Koren, Ziv Amidon, and the Eye-Fi Engineering Team",
      secretsRevealed: "The card tricked the host camera by intercepting sector writes. When a JPEG was committed by the camera, the embedded Linux kernel piped the sector stream to an internal HTTP client queue.",
      technicalSpecs: [
        { label: "Embedded CPU", value: "ARM9 SoC (400 MHz)" },
        { label: "On-Board RAM", value: "32 MB High-Speed Mobile SDRAM" },
        { label: "Operating System", value: "Embedded Linux 2.6 Kernel + BusyBox" },
        { label: "Wireless Radio", value: "Atheros 802.11b/g/n Single-Stream" },
      ],
    },
    {
      id: "bunnie_30c3_2013",
      year: "2013",
      badge: "Reverse Engineering Landmark",
      badgeColor: "#10b981",
      title: "Bunnie Huang & Sean Cross at 30C3: The Hidden Controller Exposed",
      subtitle: "Reverse-engineering the 8051 microcontroller inside flash cards and revealing dirty factory wafers.",
      summary: "At the 30th Chaos Communication Congress (30C3) in Hamburg, legendary hardware hacker Bunnie Huang and Sean Cross presented their landmark research: 'On Hacking MicroSD Cards'. They revealed that flash memory is fundamentally defective, and every card contains a secret microcontroller running an operating system to hide wafer flaws.",
      architectureNotes: "Dumped the firmware ROM of Appotech and Silicon Motion controllers. Showed how low-level vendor-specific commands (VSC) allow arbitrary code execution inside the controller's internal SRAM.",
      keyInnovators: "Andrew 'Bunnie' Huang & Sean Cross (xobs)",
      secretsRevealed: "Between 5% and 20% of raw NAND silicon dies have broken blocks right out of the foundry. Without the embedded microcontroller running wear leveling and ECC, flash storage would be unusable.",
      technicalSpecs: [
        { label: "Controller Core", value: "Embedded 8051 / ARM Cortex-M0/R4" },
        { label: "Internal SRAM", value: "64 KB – 256 KB On-Die Memory" },
        { label: "Wafer Defect Rate", value: "5% – 20% Factory Bad Blocks" },
        { label: "Research Venue", value: "30th Chaos Communication Congress (30C3)" },
      ],
    },
    {
      id: "counterfeits_2015",
      year: "2015–Present",
      badge: "Forensic Battlefield",
      badgeColor: "#ef4444",
      title: "The Shenzhen Counterfeit Epidemic: Modulo-Wrapping Firmware",
      subtitle: "How malicious factories reprogram controller ROMs to claim 1TB/2TB while silently overwriting files.",
      summary: "Online marketplaces were flooded with suspiciously cheap '1TB' and '2TB' microSD cards for $15. Forensic teardowns revealed the scam: rogue factories took discarded 16GB or 32GB factory-reject dies, flashed patched FTL firmware to report a fake high C_SIZE in the CSD register, and looped the write pointer.",
      architectureNotes: "When writes exceed the real physical capacity (16GB), the controller's modified FTL wraps modulo 16GB (LBA % 16GB), writing new files directly on top of older sectors. File tables appear normal, but family photos and videos are silently obliterated.",
      keyInnovators: "Shenzhen Gray-Market Firmware Modders vs. Forensic Researchers",
      secretsRevealed: "Standard operating systems (macOS, Windows) trust the card's CSD register blindly. They only discover the fraud when users try to read back files written days or weeks earlier.",
      technicalSpecs: [
        { label: "Real Die Size", value: "8 GB – 32 GB Factory Discards" },
        { label: "Spoofed Size", value: "512 GB, 1 TB, or 2 TB in CSD" },
        { label: "Destruction Mode", value: "Silent Modulo Sector Overwrite (LBA % Size)" },
        { label: "Detection Tell", value: "FlashPulse Flash Integrity Pattern Verification" },
      ],
    },
    {
      id: "bics_3d_2024",
      year: "Present Day",
      badge: "Quantum Frontier",
      badgeColor: "#3b82f6",
      title: "The 3D Vertical NAND Revolution: 232+ Layer Skyscrapers",
      subtitle: "Overcoming the 15nm quantum tunneling limit by drilling microscopic charge-trap towers.",
      summary: "By 2014, planar 2D NAND hit a physical quantum roadblock: at 15 nanometers, a floating gate holds fewer than 20 electrons. A single escaping electron flipped a bit! To survive, the industry stopped shrinking horizontally and began building vertical skyscrapers (BiCS / 3D V-NAND).",
      architectureNotes: "Instead of floating gates, 3D NAND uses Charge-Trap Nitride (CTN) layers. Holes with a 40:1 aspect ratio are etched through 128 to 232+ alternating layers of oxide and silicon nitride, forming vertical cylindrical transistors.",
      keyInnovators: "Kioxia, Western Digital, Samsung Electronics, Micron",
      secretsRevealed: "3D NAND actually uses much larger lithography (~40nm) than the old 15nm planar cells, vastly improving electron retention and write durability while multiplying gigabytes.",
      technicalSpecs: [
        { label: "Vertical Layers", value: "162 to 232+ Active Wordline Layers" },
        { label: "Cell Geometry", value: "Cylindrical Charge-Trap Nitride (CTN)" },
        { label: "Density per Die", value: "1 Terabit (128 GB) on a single fingernail die" },
        { label: "Aspect Ratio", value: "> 50:1 Microscopic Deep Reactive-Ion Etch" },
      ],
    },
  ];

  let selectedEraId = <string>("sda_1999");
  const selectedEra = (eras.find((e) => e.id === selectedEraId) ?? eras[0]);
</script>

<div class="heritage-container">
  <div class="heritage-header">
    <div class="badge-row">
      <span class="badge-archive">Historical Silicon Archives</span>
      <span class="badge-years">1994 – 2026</span>
    </div>
    <h3 class="heritage-title">The Silicon Chronicle: 30 Years of SD & Flash Hardware Evolution</h3>
    <p class="heritage-subtitle">
      From 50-pin CompactFlash hard drive buses and Matsushita's DRM patent wars to Bunnie Huang's 30C3 microcontroller exploit and 232-layer vertical quantum skyscrapers.
    </p>
  </div>

  <!-- Interactive Timeline Ribbon -->
  <div class="timeline-ribbon">
    {#each eras as era}
      <button
        type="button"
        class="timeline-node"
        class:active={selectedEraId === era.id}
        onclick={() => (selectedEraId = era.id)}
      >
        <span class="node-year">{era.year}</span>
        <span class="node-dot" style="background: {era.badgeColor};"></span>
        <span class="node-title">{era.title.split(":")[0]}</span>
      </button>
    {/each}
  </div>

  <!-- Detailed Feature Presentation Card -->
  <div class="era-card animate-fade">
    <div class="era-top">
      <div class="era-titles">
        <div class="era-badge-row">
          <span class="era-year-badge">{selectedEra.year}</span>
          <span class="era-tag" style="background: {selectedEra.badgeColor}22; color: {selectedEra.badgeColor}; border: 1px solid {selectedEra.badgeColor}55;">
            {selectedEra.badge}
          </span>
        </div>
        <h4 class="era-heading">{selectedEra.title}</h4>
        <p class="era-subheading">{selectedEra.subtitle}</p>
      </div>
    </div>

    <div class="era-grid">
      <div class="era-narrative">
        <div class="narrative-block">
          <h5 class="section-label">Historical Background</h5>
          <p>{selectedEra.summary}</p>
        </div>

        <div class="narrative-block">
          <h5 class="section-label">Silicon Architecture & Manufacturing</h5>
          <p>{selectedEra.architectureNotes}</p>
        </div>

        <div class="narrative-callout">
          <span class="callout-icon">💡</span>
          <div>
            <strong class="callout-title">The Secret Revealed:</strong>
            <p class="callout-text">{selectedEra.secretsRevealed}</p>
          </div>
        </div>

        <div class="innovators-row">
          <span class="innovator-label">Key Innovators:</span>
          <span class="innovator-names">{selectedEra.keyInnovators}</span>
        </div>
      </div>

      <!-- Right Column: Technical Specs Card -->
      <div class="specs-sidebar">
        <h5 class="specs-header">ARCHITECTURAL SPECIFICATIONS</h5>
        <div class="specs-table">
          {#each selectedEra.technicalSpecs as spec}
            <div class="spec-row">
              <span class="spec-name">{spec.label}</span>
              <span class="spec-val">{spec.value}</span>
            </div>
          {/each}
        </div>

        <div class="specs-footer">
          Archive Entry #{selectedEra.id.toUpperCase()} • Authenticated Physical Reference
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .heritage-container {
    background: rgba(15, 23, 42, 0.75);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 14px;
    padding: 20px;
    margin: 16px 0;
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
  }

  .heritage-header {
    margin-bottom: 20px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding-bottom: 16px;
  }

  .badge-row {
    display: flex;
    gap: 8px;
    margin-bottom: 6px;
  }

  .badge-archive, .badge-years {
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 3px 8px;
    border-radius: 4px;
  }

  .badge-archive {
    background: rgba(245, 158, 11, 0.2);
    color: #fbbf24;
    border: 1px solid rgba(245, 158, 11, 0.4);
  }

  .badge-years {
    background: rgba(255, 255, 255, 0.08);
    color: #cbd5e1;
  }

  .heritage-title {
    font-size: 16px;
    font-weight: 800;
    color: #ffffff;
    margin: 0 0 4px;
  }

  .heritage-subtitle {
    font-size: 12px;
    color: #94a3b8;
    margin: 0;
    line-height: 1.45;
  }

  /* Timeline Horizontal Scroller */
  .timeline-ribbon {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding: 8px 4px 14px;
    margin-bottom: 16px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }

  .timeline-ribbon::-webkit-scrollbar {
    height: 4px;
  }

  .timeline-ribbon::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.15);
    border-radius: 2px;
  }

  .timeline-node {
    flex: 0 0 auto;
    background: rgba(20, 26, 42, 0.6);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    cursor: pointer;
    transition: all 0.15s ease;
    min-width: 130px;
    text-align: left;
    font-family: inherit;
  }

  .timeline-node:hover {
    border-color: rgba(255, 255, 255, 0.25);
    background: rgba(30, 41, 59, 0.7);
    transform: translateY(-2px);
  }

  .timeline-node.active {
    border-color: #38bdf8;
    background: rgba(56, 189, 248, 0.15);
    box-shadow: 0 4px 14px rgba(56, 189, 248, 0.25);
  }

  .node-year {
    font-size: 11px;
    font-weight: 800;
    color: #ffffff;
    font-family: monospace;
  }

  .node-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    margin-bottom: 2px;
  }

  .node-title {
    font-size: 10px;
    font-weight: 600;
    color: #94a3b8;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 120px;
  }

  .timeline-node.active .node-title {
    color: #e2e8f0;
  }

  /* Era Card */
  .era-card {
    background: rgba(10, 15, 29, 0.6);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 12px;
    padding: 20px;
  }

  .era-top {
    margin-bottom: 16px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    padding-bottom: 14px;
  }

  .era-badge-row {
    display: flex;
    gap: 8px;
    margin-bottom: 8px;
  }

  .era-year-badge {
    background: #3b82f6;
    color: #ffffff;
    font-size: 10px;
    font-weight: 800;
    padding: 2px 8px;
    border-radius: 4px;
    font-family: monospace;
  }

  .era-tag {
    font-size: 10px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 4px;
  }

  .era-heading {
    font-size: 18px;
    font-weight: 800;
    color: #ffffff;
    margin: 0 0 6px;
  }

  .era-subheading {
    font-size: 13px;
    color: #cbd5e1;
    margin: 0;
    line-height: 1.4;
  }

  .era-grid {
    display: grid;
    grid-template-columns: 1.4fr 1fr;
    gap: 24px;
  }

  @media (max-width: 900px) {
    .era-grid {
      grid-template-columns: 1fr;
    }
  }

  .era-narrative {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .narrative-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .section-label {
    font-size: 10px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #94a3b8;
    margin: 0;
  }

  .narrative-block p {
    font-size: 12px;
    line-height: 1.6;
    color: #e2e8f0;
    margin: 0;
  }

  .narrative-callout {
    background: rgba(245, 158, 11, 0.1);
    border: 1px solid rgba(245, 158, 11, 0.3);
    border-radius: 8px;
    padding: 12px 14px;
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }

  .callout-icon {
    font-size: 18px;
  }

  .callout-title {
    font-size: 11px;
    font-weight: 800;
    color: #fbbf24;
    display: block;
    margin-bottom: 2px;
  }

  .callout-text {
    font-size: 11px;
    line-height: 1.45;
    color: #fde68a;
    margin: 0;
  }

  .innovators-row {
    font-size: 11px;
    color: #94a3b8;
    padding-top: 6px;
  }

  .innovator-label {
    font-weight: 700;
    color: #cbd5e1;
    margin-right: 6px;
  }

  .innovator-names {
    color: #a5b4fc;
    font-weight: 600;
  }

  .specs-sidebar {
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 10px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 14px;
  }

  .specs-header {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.05em;
    color: #38bdf8;
    margin: 0;
  }

  .specs-table {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .spec-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    padding-bottom: 8px;
    font-size: 11px;
  }

  .spec-name {
    color: #94a3b8;
    font-weight: 500;
  }

  .spec-val {
    color: #ffffff;
    font-weight: 700;
    font-family: monospace;
    text-align: right;
  }

  .specs-footer {
    font-size: 9px;
    color: #64748b;
    font-style: italic;
    border-top: 1px solid rgba(255, 255, 255, 0.04);
    padding-top: 8px;
  }

  .animate-fade {
    animation: fadeIn 0.25s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(4px); }
    to { opacity: 1; transform: translateY(0); }
  }
</style>
