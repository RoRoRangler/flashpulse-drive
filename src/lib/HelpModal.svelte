<script lang="ts">
  import { capabilities } from "./capabilities";
  import Icon from "./ui/Icon.svelte";

  const helpTabs = [
    { id: "quickstart", label: "Start Here", icon: "bolt" },
    { id: "security", label: "Security & Verification", icon: null },
    { id: "guide5th", label: "5th-Grade Guide", icon: "info" },
    { id: "format_advisor", label: "Format Advisor (Read vs Write)", icon: "sliders" },
    { id: "safe_delete", label: "What's Safe to Delete?", icon: "shield" },
    { id: "health", label: "SSD Health Explained", icon: "health" },
    { id: "mysteries", label: "\"System Data\" Solved", icon: "map" },
    { id: "privacy", label: "Safety & Privacy", icon: "lock" },
    { id: "about", label: "About FlashPulse Drive", icon: "drive" },
    { id: "faq", label: "FAQ", icon: "insights" },
  ] as const;

  interface Props {
    initialTab?: string;
    isOpen: boolean;
    onClose: () => void;
    onOpenSecurityAudit?: () => void;
  }

  let { initialTab = "quickstart", isOpen, onClose, onOpenSecurityAudit }: Props = $props();

  let activeSection = $state("quickstart");
  $effect(() => {
    if (isOpen) activeSection = initialTab || "quickstart";
  });

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
  <!-- Backdrop -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={onClose}>
    <!-- Modal Window -->
    <div class="modal-window" role="dialog" tabindex="-1" aria-modal="true" aria-label="FlashPulse Drive Help &amp; About Guide" onclick={(e) => e.stopPropagation()}>
      
      <!-- Modal Header -->
      <div class="modal-header">
        <div class="header-branding">
          <span class="help-icon"><Icon name="info" size={22} /></span>
          <div>
            <h2 class="header-title">FlashPulse Drive Help & About Guide</h2>
            <p class="header-subtitle">Plain-English explanations, format advisors (Read vs Write), and hardware safety.</p>
          </div>
        </div>
        <button class="close-btn" onclick={onClose} title="Close Help (Esc)" aria-label="Close Help">
          <Icon name="close" size={14} />
        </button>
      </div>

      <!-- Navigation tabs -->
      <div class="help-nav">
        {#each helpTabs as tab (tab.id)}
          <button
            class="nav-tab"
            class:active={activeSection === tab.id}
            aria-pressed={activeSection === tab.id}
            onclick={() => activeSection = tab.id}
          >
            {#if tab.icon}
              <Icon name={tab.icon} size={13} />
              <span>{tab.label}</span>
            {:else}
              {tab.label}
            {/if}
          </button>
        {/each}
      </div>

      <!-- Modal Body -->
      <div class="modal-body">
        
        <!-- SECTION 1: 5TH GRADE GUIDE -->
        {#if activeSection === "guide5th"}
          <div class="help-section">
            <h3>🧒 5th-Grade Guide: How Computer Storage Actually Works</h3>
            <p class="section-intro">
              Computer storage words can sound scary and complicated. Here is what is actually happening inside your Mac, SSD, and SD card using simple everyday examples that anyone can understand!
            </p>

            <div class="kid-card">
              <div class="kid-icon">🪣</div>
              <div class="kid-content">
                <div class="kid-title">1. Clusters & Block Sizes: "Buckets and Scoops"</div>
                <div class="kid-analogy">
                  Imagine your drive is a huge sandbox. Whenever your computer saves data, it cannot just sprinkle it anywhere—it has to use fixed-size <strong>buckets</strong> (called <em>clusters</em>).
                </div>
                <p>
                  • <strong>Moving a Giant Rock (AI Models & Movies):</strong> If you want to load a giant 10-gigabyte AI model file or video, you want <strong>giant buckets (like 256 KB or 512 KB)</strong>! Why? Because each scoop carries a huge amount of data. The computer moves the whole rock in just a few giant scoops without stopping! That gives you the <strong>fastest read speed</strong>.<br>
                  • <strong>Storing Grains of Sand (Tiny Text Files):</strong> If you have 10,000 tiny text notes (each only 1 KB), a giant 256 KB bucket has to be used for every single note, leaving 255 KB of empty space wasted. So for tiny files, smaller buckets (32 KB) save space.<br>
                  • <strong>Bottom Line:</strong> For loading AI models, write speed doesn't matter and you aren't storing tiny notes—so <strong>big buckets (256 KB to 512 KB) are king</strong>!
                </p>
              </div>
            </div>

            <div class="kid-card">
              <div class="kid-icon">🚪</div>
              <div class="kid-content">
                <div class="kid-title">2. Dielectric Fatigue: "Microscopic Glass Walls"</div>
                <div class="kid-analogy">
                  Why do flash memory cards and SSDs wear out over time?
                </div>
                <p>
                  Inside your SD card or SSD are billions of microscopic rooms called flash cells. To store a 1 or a 0, electrons are pushed with high electrical voltage through an ultra-thin glass wall (called a <em>silicon dioxide tunnel oxide</em>).<br><br>
                  Every time you write and erase data, electrons get trapped in the wall, creating tiny microscopic cracks and stress. This stress is called <strong>Dielectric Fatigue</strong>. Think of it like bending a paperclip back and forth. FlashPulse Drive reads the card's factory age and direct hardware registers to test if that microscopic wall is still thick and strong (like 72% health) or getting tired!
                </p>
              </div>
            </div>

            <div class="kid-card">
              <div class="kid-icon">🧹</div>
              <div class="kid-content">
                <div class="kid-title">3. What is TRIM? "The Digital Broom"</div>
                <div class="kid-analogy">
                  When you drag a file to the Mac Trash and empty it, macOS doesn't actually erase the memory cells immediately.
                </div>
                <p>
                  It just crosses the file off its checklist. <strong>TRIM</strong> is a digital broom that tells the drive controller: <em>"Hey, the computer is resting right now. Go sweep out those empty rooms so the next time the user wants to save a file, the room is already clean and ready to write at full speed!"</em> Without TRIM, writing new files gets slower and slower over time.
                </p>
              </div>
            </div>

            <div class="kid-card">
              <div class="kid-icon">📚</div>
              <div class="kid-content">
                <div class="kid-title">4. The Flash Controller (FTL): "The Smart Librarian"</div>
                <div class="kid-analogy">
                  Who manages all these flash cells?
                </div>
                <p>
                  Every SSD and SD card has a tiny microchip called the <strong>Controller</strong> running a mini-brain called the <strong>Flash Translation Layer (FTL)</strong>. It acts like a smart librarian. When you save a file, the librarian makes sure data is spread evenly across all bookshelves so no single room burns out too quickly. This is called <strong>Wear Leveling</strong>.
                </p>
              </div>
            </div>

            <div class="kid-card">
              <div class="kid-icon">⚡</div>
              <div class="kid-content">
                <div class="kid-title">5. Direct Silicon I/O: "Testing the Real Metal"</div>
                <div class="kid-analogy">
                  Why do other speed test tools give fake numbers?
                </div>
                <p>
                  macOS has a super-fast memory cache (RAM). When an app writes a small file, macOS tricks the app by catching it in RAM and claiming it finished instantly! FlashPulse Drive uses <strong>Direct Silicon I/O (<code>F_NOCACHE</code>)</strong> to bypass the Mac's memory shortcuts and test the true, raw physical speed of the card itself.
                </p>
              </div>
            </div>
          </div>

        <!-- SECTION 2: FORMAT ADVISOR (READ VS WRITE) -->
        {:else if activeSection === "format_advisor"}
          <div class="help-section">
            <h3>⚖️ Best Format Settings Advisor: Read Speed vs Write Speed</h3>
            <p class="section-intro">
              Should you format for Read Speed or Write Speed? Here is exactly what settings to choose based on what you actually do with your drive.
            </p>

            <!-- Workload 1: AI Models -->
            <div class="advisor-card highlight-ai">
              <div class="advisor-badge">🧠 SCENARIO A · FASTEST READ SPEED</div>
              <div class="advisor-title">Loading AI Models, LLM Checkpoints & Big Game Textures</div>
              <div class="advisor-specs">
                <span class="spec-chip">Best Filesystem: <strong>ExFAT</strong></span>
                <span class="spec-chip">Best Cluster Size: <strong>256 KB or 512 KB</strong></span>
                <span class="spec-chip">Priority: <strong>100% Sequential Read Speed</strong></span>
              </div>
              <div class="advisor-text">
                <strong>Why Write Speed Does NOT Matter for AI Models:</strong><br>
                When you run an AI tool like Ollama, LM Studio, or PyTorch, you only copy or download the model file (like a 4GB–16GB <code>.gguf</code> or <code>.safetensors</code> file) once! But every time you launch the AI or ask a question, your Mac has to read gigabytes of weights into memory.<br><br>
                <strong>Why 256 KB / 512 KB Clusters Win:</strong><br>
                With large clusters, the filesystem index table has 8x fewer entries to look up. The card controller can stream huge contiguous bursts of data directly through the UHS bus without stopping to check fragmented pointers. Reading does not erase or wear out flash blocks, so large clusters provide maximum uninhibited read throughput!
              </div>
              <div class="advisor-current-check">
                🔍 <strong>Checking Your Current SD Card:</strong> If FlashPulse Drive detects your card (like <code>SD_CARD</code>) is currently using <strong>256 KB ExFAT</strong>, you are <strong>already in the top 1% optimal setup for reading AI models</strong>! You do NOT need to reformat.
              </div>
            </div>

            <!-- Workload 2: Video Cameras -->
            <div class="advisor-card highlight-video">
              <div class="advisor-badge">🎥 SCENARIO B · FASTEST WRITE SPEED</div>
              <div class="advisor-title">4K/8K Cinema Cameras, Video Capture & High-Speed Bursts</div>
              <div class="advisor-specs">
                <span class="spec-chip">Best Filesystem: <strong>ExFAT</strong></span>
                <span class="spec-chip">Best Cluster Size: <strong>128 KB, 256 KB, or 512 KB</strong></span>
                <span class="spec-chip">Priority: <strong>Sustained Write Speed & Zero Dropped Frames</strong></span>
              </div>
              <div class="advisor-text">
                <strong>Why Write Speed is Critical:</strong><br>
                Cameras write continuous streams of high-bitrate video (e.g. Sony XAVC S-I 600 Mbps or Canon 8K RAW). If writing hesitates even for a split second, the camera's internal buffer overflows and recording abruptly stops.<br><br>
                <strong>Why Matching Cluster Size Matters:</strong><br>
                Writing to flash requires erasing physical NAND blocks first. Matching the filesystem cluster size to the card's physical erase blocks (typically 128KB–512KB) eliminates "read-modify-write" delays, allowing smooth, uninterrupted filming.
              </div>
            </div>

            <!-- Workload 3: General Storage -->
            <div class="advisor-card">
              <div class="advisor-badge">📁 SCENARIO C · GENERAL STORAGE</div>
              <div class="advisor-title">Mixed Everyday Files (Documents, Photos, Code Repositories)</div>
              <div class="advisor-specs">
                <span class="spec-chip">Best Filesystem: <strong>APFS</strong> (Mac only) or <strong>ExFAT</strong> (Cross-Platform)</span>
                <span class="spec-chip">Best Cluster Size: <strong>32 KB or 64 KB</strong></span>
                <span class="spec-chip">Priority: <strong>Storage Efficiency (Zero Wasted Space)</strong></span>
              </div>
              <div class="advisor-text">
                When you store thousands of small files (like 2 KB recipes, PDF receipts, or source code files), using 32 KB or 64 KB clusters ensures you don't waste gigabytes of empty slack space.
              </div>
            </div>

            <!-- Summary Comparison Table -->
            <div class="table-card">
              <h4>Quick Recommendation Matrix</h4>
              <table class="advisor-table">
                <thead>
                  <tr>
                    <th>Your Main Goal</th>
                    <th>Best Filesystem</th>
                    <th>Best Cluster Size</th>
                    <th>Why This is Best</th>
                  </tr>
                </thead>
                <tbody>
                  <tr>
                    <td><strong>AI Models (.gguf / LLMs)</strong></td>
                    <td><span class="tag-pill">ExFAT</span></td>
                    <td><strong class="text-sky">256 KB – 512 KB</strong></td>
                    <td>Fastest sequential read; eliminates file table seek delays.</td>
                  </tr>
                  <tr>
                    <td><strong>Camera 4K/8K Video</strong></td>
                    <td><span class="tag-pill">ExFAT</span></td>
                    <td><strong class="text-emerald">128 KB – 512 KB</strong></td>
                    <td>Aligns with hardware erase blocks; prevents dropped frames.</td>
                  </tr>
                  <tr>
                    <td><strong>Steam Deck / Switch Games</strong></td>
                    <td><span class="tag-pill">ExFAT</span></td>
                    <td><strong class="text-purple">128 KB</strong></td>
                    <td>Balances fast texture streaming with random 4K read access.</td>
                  </tr>
                  <tr>
                    <td><strong>Everyday Documents & Notes</strong></td>
                    <td><span class="tag-pill">ExFAT / APFS</span></td>
                    <td><strong class="text-amber">32 KB – 64 KB</strong></td>
                    <td>Minimizes wasted slack space on thousands of small files.</td>
                  </tr>
                </tbody>
              </table>
            </div>

            <!-- Filesystem Architecture & Controller Breakdown -->
            <div class="fs-deep-dive-card">
              <div class="deep-dive-header">
                <span class="deep-dive-badge">🔬 SILICON ARCHITECTURE & CONTROLLER TUNING</span>
                <h3>ExFAT vs FAT32 vs APFS vs APFS (Encrypted): The Speed Truth</h3>
              </div>

              <div class="fs-cards-grid">
                <!-- ExFAT -->
                <div class="fs-card winner">
                  <div class="fs-card-header">
                    <span class="fs-icon">⚡</span>
                    <div>
                      <span class="fs-name">ExFAT</span>
                      <span class="fs-tag rec">BEST FOR SD CARDS</span>
                    </div>
                  </div>
                  <div class="fs-stat-row">
                    <span class="fs-stat">Seq Read: <strong>95–99% Max Bus</strong></span>
                    <span class="fs-stat">Seq Write: <strong>Fastest</strong></span>
                    <span class="fs-stat">Compatibility: <strong>Universal</strong></span>
                  </div>
                  <p class="fs-desc">
                    <strong>Why it wins on SD cards:</strong> SD card microcontrollers (from SanDisk, Samsung, Lexar) are physically manufactured, microcoded, and tested specifically for ExFAT. Its lightweight File Allocation Table has zero journaling or Copy-on-Write overhead. The card controller can stream massive contiguous blocks (like AI weights) directly through the UHS bus without stalling to update tree nodes.
                  </p>
                </div>

                <!-- APFS (Standard) -->
                <div class="fs-card warning">
                  <div class="fs-card-header">
                    <span class="fs-icon">🍎</span>
                    <div>
                      <span class="fs-name">APFS (Standard)</span>
                      <span class="fs-tag mac">GREAT FOR NVMe SSD · POOR FOR SD</span>
                    </div>
                  </div>
                  <div class="fs-stat-row">
                    <span class="fs-stat">Seq Read: <strong>Fast (When Fresh)</strong></span>
                    <span class="fs-stat">Seq Write: <strong>15–30% Slower on SD</strong></span>
                    <span class="fs-stat">Compatibility: <strong>Mac Only</strong></span>
                  </div>
                  <p class="fs-desc">
                    <strong>Why it struggles on SD cards:</strong> APFS was designed for blazing-fast internal Apple Silicon SSDs with multi-core controllers and gigabytes of RAM. APFS uses <em>Copy-on-Write (CoW)</em>—it never overwrites in place; it writes new blocks and checkpoints everywhere. On an SD card with a simple 8-bit or 32-bit controller, this causes <strong>severe Write Amplification (3×–10×)</strong>, buffer stalls, and rapid silicon wear.
                  </p>
                </div>

                <!-- APFS (Encrypted) -->
                <div class="fs-card danger">
                  <div class="fs-card-header">
                    <span class="fs-icon">🔒</span>
                    <div>
                      <span class="fs-name">APFS (Encrypted)</span>
                      <span class="fs-tag enc">HIGH SECURITY · SLOWEST ON SD</span>
                    </div>
                  </div>
                  <div class="fs-stat-row">
                    <span class="fs-stat">Seq Read: <strong>5–15% Slower</strong></span>
                    <span class="fs-stat">Seq Write: <strong>25–40% Slower on SD</strong></span>
                    <span class="fs-stat">Compatibility: <strong>Mac Only</strong></span>
                  </div>
                  <p class="fs-desc">
                    <strong>The encryption reality:</strong> Apple Silicon chips (M1–M4) have dedicated hardware AES crypto-engines that can encrypt at 20 GB/s. The CPU is NOT the slowdown. Instead, APFS Encrypted forces extra cryptographic metadata, per-block initialization vectors (IVs), and authentication tags onto the card. The SD controller's simple sequential buffer cannot prefetch cleanly, resulting in erratic latency spikes.
                  </p>
                </div>

                <!-- FAT32 -->
                <div class="fs-card legacy">
                  <div class="fs-card-header">
                    <span class="fs-icon">📜</span>
                    <div>
                      <span class="fs-name">FAT32</span>
                      <span class="fs-tag leg">LEGACY · 4 GB FILE LIMIT</span>
                    </div>
                  </div>
                  <div class="fs-stat-row">
                    <span class="fs-stat">Seq Read: <strong>Moderate</strong></span>
                    <span class="fs-stat">Max File Size: <strong>4 GB Hard Limit</strong></span>
                    <span class="fs-stat">Compatibility: <strong>Universal</strong></span>
                  </div>
                  <p class="fs-desc">
                    <strong>Why you shouldn't use it today:</strong> Released in 1996 for Windows 95 OSR2. It strictly cannot store any single file larger than 4 GB—so modern AI models (.gguf), 4K videos, or virtual machines will error out immediately. On drives larger than 32 GB, its cluster map bloats the SD controller's tiny internal SRAM.
                  </p>
                </div>
              </div>

              <!-- Controller Hardware & How We Know Section -->
              <div class="controller-intel-box">
                <h4>🧠 Does This Come Down to the Controller Configuration? (Yes!)</h4>
                <p>
                  Inside your SD card or thumb drive is a tiny computer chip called the <strong>Controller</strong> (usually a single-core 8051 or 32-bit ARM processor) running proprietary firmware called the <strong>Flash Translation Layer (FTL)</strong>.
                </p>
                <div class="intel-columns">
                  <div class="intel-col">
                    <strong>1. Allocation Unit (AU) Tuning:</strong>
                    <p>Flash memory cannot erase individual 4KB sectors; it must erase massive physical blocks (usually <strong>4 MB to 64 MB</strong> called Allocation Units). The SD controller's internal garbage collection is factory-aligned specifically to the sequential write patterns of ExFAT.</p>
                  </div>
                  <div class="intel-col">
                    <strong>2. Pre-Allocated SRAM Caches:</strong>
                    <p>The SD controller only has <strong>16 KB to 64 KB of internal RAM</strong>. It hardcodes the expected sector location of ExFAT's File Allocation Table into internal fast SRAM so it never has to perform slow physical flash reads just to follow where your file continues.</p>
                  </div>
                </div>

                <div class="how-to-verify-box">
                  <div class="verify-head">🔍 How Can We Know, Look This Up, or Test This?</div>
                  <ul>
                    <li><strong>Look Up the Hardware Specs:</strong> The <strong>SD Association (SDA) Physical Layer Specification</strong> officially mandates ExFAT for all cards 64 GB and larger (SDXC / SDUC). The card's internal <strong>SD Status Register (SSR)</strong> reports the factory <code>AU_SIZE</code> (Allocation Unit) tuned at the fabrication plant.</li>
                    <li><strong>Test It in FlashPulse Drive:</strong> Use FlashPulse Drive's <strong>Fast Silicon Sweep</strong> or <strong>Benchmark Lab</strong>. FlashPulse Drive bypasses macOS memory caching using Direct-I/O (<code>F_NOCACHE</code>) to test the raw physical silicon throughput, revealing the exact read/write latency penalty of mismatched filesystems!</li>
                  </ul>
                </div>
              </div>
            </div>
          </div>

        <!-- SECTION 3: QUICK START -->
        {:else if activeSection === "quickstart"}
          <div class="help-section">
            <h3>Your first 30 seconds</h3>
            <p>Check drive speed and health, find large folders, or recover lost photos.</p>
            <ol><li>Drag FlashPulse Drive into Applications, then open it.</li>
              <li>Choose a drive or SD card in the sidebar.</li>
              <li>Select Start Speed Test, or choose a task on the overview.</li></ol>
            {#if $capabilities?.is_app_sandboxed === false}<p>macOS may request access to removable volumes. Full Disk Access allows scans of protected folders. You can change permissions in System Settings → Privacy &amp; Security.</p>{:else}<p>Select files or folders to grant access.</p>{/if}
            <p>Drive tools work offline. To use a remote advisor, connect your own provider key (BYOK). Its requests appear in the Advisor Telemetry Log.</p>
          </div>
        {:else if activeSection === "security"}
          <div class="help-section">
            <h3>Security &amp; Verification</h3>
            <p>Shared safety rules live in <code>crates/flashpulse-core</code>, the single source of truth. The APFS boot-disk firewall protects your startup disk from destructive drive operations.</p>
            <p>FlashPulse avoids <code>chmod 666</code>, which would give every user write access. Recovery compares filesystem device IDs (<code>st_dev</code>) to keep recovered files off the source volume. Choose another physical drive as your destination.</p>
            <p>Optional BYOK credentials stay in macOS Keychain. Open Tools &amp; Labs → Advisor Telemetry Log to inspect requests and replies.</p>
            <p>From the source checkout, run <code>./scripts/verify-all.sh</code> to run the project checks and inspect their results.</p>
          </div>
        {:else if activeSection === "safe_delete"}
          <div class="help-section">
            <h3>What is Safe to Delete?</h3>
            <p class="section-intro">FlashPulse Drive organizes files with strict safety ratings so you never have to guess whether clearing a folder will hurt your Mac.</p>

            <div class="safety-group safe">
              <h4>✅ 100% Safe to Delete (Zero Risk)</h4>
              <ul>
                <li><strong>Xcode DerivedData (`~/Library/Developer/Xcode/DerivedData`)</strong>: Temporary compiler build files. Xcode automatically rebuilds what it needs on next compile. Usually reclaims <strong>15 to 60 GB</strong>!</li>
                <li><strong>Homebrew Downloads Cache (`~/Library/Caches/Homebrew`)</strong>: Installer archives from past software downloads. Completely safe to purge.</li>
                <li><strong>Node / NPM Cache (`~/.npm`)</strong>: Cached package archives. npm will re-download packages if a project ever needs them again.</li>
                <li><strong>Rust Cargo Cache (`~/.cargo/registry/cache`)</strong>: Downloaded crate archives. Re-downloaded on demand.</li>
                <li><strong>macOS Crash Reports (`~/Library/Logs/DiagnosticReports`)</strong>: Old logs from past app crashes. Safe to clear.</li>
              </ul>
            </div>

            <div class="safety-group caution">
              <h4>⚠️ Review First (Think for a Moment Before Deleting)</h4>
              <ul>
                <li><strong>iOS Device Backups (`MobileSync/Backup`)</strong>: Local copies of your iPhone or iPad. If you use iCloud Backup, you rarely need these local gigabytes.</li>
                <li><strong>iOS Simulator Devices</strong>: Test phones inside Xcode. Deleting them resets test apps; simulators can be recreated anytime.</li>
                <li><strong>Docker Storage</strong>: Container disks. Deleting this resets local Docker images and containers.</li>
                <li><strong>Duplicate Files</strong>: Keep the original in your main work folder and trash the extra copy.</li>
              </ul>
            </div>

            <div class="safety-group danger">
              <h4>🛑 What You Should Never Delete</h4>
              <ul>
                <li>Never delete system files inside `/System` or `/usr` (macOS protects these automatically).</li>
                <li>Never delete files starting with `com.apple.` unless instructed by Apple support.</li>
                <li>Never delete database files (`.sqlite`, `.db`) while the associated program is open.</li>
              </ul>
            </div>
          </div>

        <!-- SECTION 5: HEALTH EXPLAINED -->
        {:else if activeSection === "health"}
          <div class="help-section">
            <h3>SSD Health Numbers Explained in Simple Terms</h3>
            <p class="section-intro">Solid-State Drives and SD cards use flash memory chips. Unlike old spinning hard drives, they have no moving motors, but their memory cells experience gradual wear over years of writing data.</p>

            <div class="metric-explain">
              <div class="metric-title">1. Health Score (0 to 100)</div>
              <p>Like a report card grade for your drive. <strong>90–100</strong> is an A+; <strong>70–89</strong> is normal everyday wear; below <strong>50</strong> means the drive has seen heavy writing and you should make regular backups.</p>
            </div>

            <div class="metric-explain">
              <div class="metric-title">2. Wear Level (% Used)</div>
              <p>Think of this like the <strong>tread on a car tire</strong>. A new Mac starts at 0% or 1%. If it shows 5% used, you still have <strong>95% of your drive's tire tread remaining</strong>. Most users only consume 2% to 5% per year!</p>
            </div>

            <div class="metric-explain">
              <div class="metric-title">3. Available Spare Blocks</div>
              <p>SSDs contain hidden reserve memory blocks. If an active flash block wears out, the drive's internal brain silently swaps in one of these spares. Healthy drives show <strong>100%</strong>.</p>
            </div>

            <div class="metric-explain">
              <div class="metric-title">4. Temperature</div>
              <p><strong>Under 45°C</strong> is cool and normal. <strong>45°C–60°C</strong> occurs during heavy video exports or AI model runs. <strong>Above 70°C</strong> means the drive is hot and will automatically slow down to protect itself.</p>
            </div>
          </div>

        <!-- SECTION 6: SYSTEM DATA SOLVED -->
        {:else if activeSection === "mysteries"}
          <div class="help-section">
            <h3>Solving Common Mac Storage Mysteries</h3>

            <div class="qa-block">
              <div class="qa-q">❓ Why does macOS show 100 GB of "System Data" or "Other"?</div>
              <div class="qa-a">
                Apple's default storage bar groups any file it doesn't recognize as a photo, video, or music into "System Data". In reality, this mysterious bucket almost always consists of:
                <ul>
                  <li><strong>Xcode build caches</strong> (<code>DerivedData</code> can easily be 40+ GB)</li>
                  <li><strong>Docker virtual machine disks</strong></li>
                  <li><strong>App caches</strong> from Slack, Spotify, Chrome, Discord, and Adobe</li>
                  <li><strong>Time Machine local snapshots</strong></li>
                </ul>
                FlashPulse Drive reveals the real folders behind this mystery so you can see where every gigabyte went.
              </div>
            </div>

            <div class="qa-block">
              <div class="qa-q">❓ Why does Finder say I have less free space than Disk Utility?</div>
              <div class="qa-a">
                This is almost always caused by <strong>Time Machine Local Snapshots</strong>. When Time Machine is enabled, macOS takes automatic hourly snapshots on your internal drive. macOS marks these as "purgeable" (it will automatically clear them if your drive fills up), but Finder counts them as used space. You can view and safely purge these in FlashPulse Drive's <strong>Deep Clean</strong> tab.
              </div>
            </div>
          </div>

        <!-- SECTION 7: SAFETY & PRIVACY -->
        {:else if activeSection === "privacy"}
          <div class="help-section">
            <h3>Privacy, BYOK & Transparent Permissions</h3>
            <p class="section-intro">
              FlashPulse Drive is engineered with zero-compromise safety boundaries and transparent macOS permission controls so you can inspect, clean, and test drives with total confidence.
            </p>

            <div class="privacy-card">
              <div class="privacy-card-icon"><Icon name="globe" size={20} /></div>
              <div>
                <strong style="color: var(--fp-cyan-text); font-size: 14px;">100% Offline by Default · Optional Multi-Provider BYOK Advisor</strong>
                <p style="font-size: 12.5px; color: var(--fp-text); margin-top: 4px; line-height: 1.5;">
                  FlashPulse Drive operates 100% offline with zero telemetry, zero analytics, and zero background pings. Outbound HTTPS calls occur <strong>only</strong> if you explicitly configure your own API key in the <strong>Decision Advisor (⌘J)</strong> — supporting <strong>TypeSafe JEV</strong>, <strong>SubQ</strong>, <strong>Cloudflare Clef</strong>, or a <strong>Custom HTTPS Endpoint</strong>, stored securely in macOS Keychain. TypeSafe JEV is an independent third-party service with no affiliation to the FlashPulse Drive author. It is one of several equal options and is never contacted unless you add a key.
                </p>
              </div>
            </div>

            <div class="privacy-card">
              <div class="privacy-card-icon"><Icon name="lock" size={20} /></div>
              <div>
                <strong style="color: var(--fp-accent-text); font-size: 14px;">Transparent Permissions Policy (Why • Benefit • Revoke)</strong>
                <p style="font-size: 12.5px; color: var(--fp-text); margin-top: 4px; line-height: 1.5;">
                  Review app permissions in Security Shield.
                </p>
              </div>
            </div>

            <div class="privacy-card">
              <div class="privacy-card-icon"><Icon name="shield" size={20} /></div>
              <div>
                <strong style="color: var(--fp-green-text); font-size: 14px;">Strict Mount-Point Isolation & Cross-Volume Rescue Lock</strong>
                <p style="font-size: 12.5px; color: var(--fp-text); margin-top: 4px; line-height: 1.5;">
                  When scanning, cleaning, recovering, or stress-testing a removable drive (SD card, microSD, or USB drive), operations are strictly locked to that volume's mount point, and File Recovery blocks writing back to the same physical <code>st_dev</code>. FlashPulse never touches core macOS directories (<code>/System</code>, <code>/usr</code>, <code>/bin</code>).
                </p>
              </div>
            </div>

            <div class="privacy-card">
              <div class="privacy-card-icon"><Icon name="trash" size={20} /></div>
              <div>
                <strong style="color: var(--fp-accent-text); font-size: 14px;">Mac Trash Integration & Instant Undo</strong>
                <p style="font-size: 12.5px; color: var(--fp-text); margin-top: 4px; line-height: 1.5;">
                  Cleaned files are sent to the standard macOS Finder Trash using native Apple APIs. You can open your Mac Trash bin in the Dock and click "Put Back" (or press Command-Z in Finder) to immediately restore any file.
                </p>
              </div>
            </div>

            <div class="privacy-card">
              <div class="privacy-card-icon"><Icon name="bolt" size={20} /></div>
              <div>
                <strong style="color: var(--fp-yellow-text); font-size: 14px;">Direct Silicon I/O (Safe Stress Testing & Auto-Cleanup)</strong>
                <p style="font-size: 12.5px; color: var(--fp-text); margin-top: 4px; line-height: 1.5;">
                  Speed benchmarking and continuous endurance testing use direct silicon I/O (<code>F_NOCACHE</code>). All test files use strict automatic cleanup (RAII) and are 100% deleted the moment testing stops.
                </p>
              </div>
            </div>

            <div class="privacy-card">
              <div class="privacy-card-icon"><Icon name="check" size={20} /></div>
              <div>
                <strong style="color: var(--fp-green-text); font-size: 14px;">Signed System Volume Protection</strong>
                <p style="font-size: 12.5px; color: var(--fp-text); margin-top: 4px; line-height: 1.5;">
                  Modern macOS uses a cryptographically sealed, read-only system volume (SSV). It is physically impossible for user-space applications to damage core macOS operating system files.
                </p>
              </div>
            </div>

            {#if onOpenSecurityAudit}
              <div class="tech-audit-row">
                <span style="font-size: 11.5px; color: var(--fp-text-muted);">View live guardrails and the Permission Transparency Dashboard:</span>
                <button
                  type="button"
                  class="btn-tech-audit"
                  onclick={() => onOpenSecurityAudit?.()}
                >
                  <Icon name="shield" size={12} />
                  <span>Open Security & Permissions (⌘0)</span>
                </button>
              </div>
            {/if}
          </div>

        <!-- SECTION 8: ABOUT FLASHPULSE DRIVE -->
        {:else if activeSection === "about"}
          <div class="help-section">
            <h3>About FlashPulse Drive</h3>
            <p class="section-intro">
              The hardware-transparent, local-first Mac disk doctor and storage laboratory.
            </p>

            <div class="about-hero-box">
              <div class="about-logo"><Icon name="bolt" size={34} /></div>
              <div class="about-info">
                <h4 class="about-app-name">FlashPulse Drive</h4>
                <div class="about-version-badge">Version 2026.12.0 · Universal macOS App (Apple Silicon & Intel)</div>
                <p class="about-tagline">
                  Crafted with Tauri v2, Rust, and Svelte 5. Engineered for maximum physical accuracy, safety, and transparent permission control.
                </p>
              </div>
            </div>

            <div class="about-grid">
              <div class="about-card">
                <div class="about-card-title">Why FlashPulse Drive Exists</div>
                <p>
                  Most Mac cleaning utilities are black boxes: they push paid subscriptions, upload telemetric trackers, give vague "System Data" warnings, or accidentally delete operating system files. FlashPulse Drive was built to do the opposite: show you exactly what is happening in plain English, read true hardware registers from silicon, and never touch your private data.
                </p>
              </div>

              <div class="about-card">
                <div class="about-card-title">The 5 Golden Safety Locks</div>
                <p>
                  1. <strong>Internal Drive Lock:</strong> Formatting is locked to removable media only. Startup disks cannot be wiped.<br>
                  2. <strong>Finder Trash Undo:</strong> Cleaned caches are moved to Mac Trash with full Command-Z restore support.<br>
                  3. <strong>Offline-First & Optional BYOK:</strong> 100% offline by default; optional BYOK Advisor (TypeSafe JEV, SubQ, Cloudflare Clef, Custom HTTPS) uses your own Keychain key.<br>
                  4. <strong>Transparent Permissions:</strong> Every permission card documents Why, Benefit, and Revoke steps.<br>
                  5. <strong>Auto-Cleaning Probes:</strong> Speed test payloads clean up automatically on finish.
                </p>
              </div>
            </div>

            <div class="about-features-summary">
              <h4>Key Built-in Capabilities</h4>
              <div class="features-pills">
                <span class="feat-pill">Interactive Zoomable Storage Map</span>
                <span class="feat-pill">SSD Wear & Health Telemetry</span>
                <span class="feat-pill">Physical Dielectric Fatigue Analysis</span>
                <span class="feat-pill">Cluster Size Optimization Lab</span>
                <span class="feat-pill">Lost File & Photo Recovery Lab</span>
                <span class="feat-pill">Multi-Provider BYOK Decision Advisor (⌘J)</span>
                <span class="feat-pill">Mechanical Drive Museum (1944–2026)</span>
                <span class="feat-pill">Direct Silicon I/O Endurance Probes</span>
                <span class="feat-pill">Developer Cache Purge & Insights</span>
                <span class="feat-pill">Deep Clean & Time Machine Snapshot Pruning</span>
              </div>
            </div>
          </div>

        <!-- SECTION 9: FAQ -->
        {:else if activeSection === "faq"}
          <div class="help-section">
            <h3>Frequently Asked Questions & Safety</h3>

            <div class="qa-block">
              <div class="qa-q">If I delete a file in FlashPulse Drive, can I undo it?</div>
              <div class="qa-a">
                <strong>Yes!</strong> FlashPulse Drive sends files to the standard <strong>macOS Trash</strong> using Apple Finder events. You can open your Mac Trash bin in the Dock, right-click the file, and choose <strong>Put Back</strong> (or press Command-Z in Finder) to restore it immediately.
              </div>
            </div>

            <div class="qa-block">
              <div class="qa-q">Does FlashPulse Drive upload any of my files or send data to the internet?</div>
              <div class="qa-a">
                <strong>Not by default.</strong> FlashPulse Drive is 100% offline, local-first software with zero tracking or analytics. Outbound HTTPS requests occur <strong>only</strong> when you explicitly add a BYOK API key in the Decision Advisor (<code>⌘J</code>) for TypeSafe JEV, SubQ, Cloudflare Clef, or a Custom HTTPS endpoint — and only send sanitized drive telemetry summaries, never your personal files.
              </div>
            </div>

            <div class="qa-block">
              <div class="qa-q">❓ ExFAT vs FAT32 vs APFS vs APFS (Encrypted): Which is faster, and does the controller matter?</div>
              <div class="qa-a">
                <strong>For SD cards and USB drives, ExFAT is much faster.</strong> SD card hardware controllers are specifically microcoded at the factory to match the SD Association's ExFAT physical layout. APFS uses Copy-on-Write (CoW), which forces tiny SD card microcontrollers into massive Write Amplification (3×–10×), reducing write speed by 15–30% and causing latency stalls. APFS Encrypted drops write speeds even more (25–40%) due to cryptographic tree metadata overhead. Save APFS for high-speed internal Mac NVMe SSDs; use ExFAT with 256 KB clusters for SD cards!
              </div>
            </div>

            <div class="qa-block">
              <div class="qa-q">❓ I want to load AI models from my SD card. What cluster size should I use?</div>
              <div class="qa-a">
                <strong>Use 256 KB or 512 KB ExFAT.</strong> For loading AI models, write speed does not matter at all—only sequential read speed matters! Big cluster sizes allow your Mac to read large model weight files in giant, uninterrupted chunks without stopping to search the filesystem directory table. (If your card is already 256 KB ExFAT, it is already optimal!)
              </div>
            </div>

            {#if $capabilities?.is_app_sandboxed === false}<div class="qa-block">
              <div class="qa-q">❓ Why does FlashPulse Drive ask for Full Disk Access?</div>
              <div class="qa-a">
                macOS restricts apps from seeing inside other applications' caches (like Safari, Mail, and Messages) or reading raw hardware device nodes (<code>/dev/disk0</code>). Full Disk Access allows FlashPulse Drive to calculate complete cache sizes and read accurate SSD health telemetry. (Note: Removable SD cards and external USB drives do not require Full Disk Access!)
              </div>
            </div>

            {/if}

            <div class="qa-block">
              <div class="qa-q">❓ Can FlashPulse Drive break my operating system?</div>
              <div class="qa-a">
                <strong>No.</strong> Modern macOS uses a cryptographically sealed, read-only system volume (Signed System Volume). Core operating system files cannot be modified or deleted by user-space apps.
              </div>
            </div>
          </div>
        {/if}

      </div>

      <!-- Modal Footer -->
      <div class="modal-footer">
        <span class="footer-note">FlashPulse Drive 2026.12.0 · 100% Local & Safe macOS Storage Lab</span>
        <button class="btn-primary" onclick={onClose}>Got It</button>
      </div>

    </div>
  </div>
{/if}

<style lang="postcss">
  @import "./help-modal/helpModal.css";
</style>
