<script lang="ts">
  import { onMount, onDestroy } from "svelte";

  let {
    onOpenResearchLibrary,
  }: {
    onOpenResearchLibrary?: () => void;
  } = $props();

  export interface TickerFact {
    id: string;
    tag: string;
    icon: string;
    category: "Physics" | "Silicon" | "Performance" | "Care & Safety";
    headline: string;
    body: string;
    analogy: string;
    plainEnglish: string;
    whyItMatters: string;
    proTip: string;
    researchSource: string;
  }

  export const facts: TickerFact[] = [
    {
      id: "quantum_tunneling",
      tag: "Quantum Physics",
      icon: "⚛️",
      category: "Physics",
      headline: "How Flash Saves Data: Electrons Tunnel Through Solid Glass",
      body: "SD slots provide 3.3V, but trapping electrons in flash memory requires high voltage (~20V) to force electrons through a 10nm solid silicon dioxide barrier.",
      analogy: "Like pushing tennis balls through a thin rubber wall—eventually the rubber gets stretched and worn out.",
      plainEnglish: "In flash memory, electrons do not flow through copper wires like water in a pipe. Instead, the drive built-in voltage pump generates an immense electrical field that forces electrons to quantum-tunnel directly through a solid, glass-like insulator into a tiny storage trap.",
      whyItMatters: "Every single write or erase cycle slightly weakens this microscopic barrier. Over hundreds or thousands of writes, electrons become permanently trapped in the barrier itself, causing write speeds to slow down and eventually leading to read errors.",
      proTip: "Do not repeatedly benchmark or wipe healthy memory cards. Routine re-writes wear down this atomic barrier faster than normal file storage.",
      researchSource: "USENIX FAST 12 (Cai, Mutlu et al.)",
    },
    {
      id: "hidden_microcontroller",
      tag: "Hidden Silicon",
      icon: "🐰",
      category: "Silicon",
      headline: "Every SD Card Contains a Secret 32-Bit Microprocessor",
      body: "As revealed by Bunnie Huang at 30C3, an SD card is not just a passive memory chip—it has a built-in ARM or 8051 processor running its own hidden operating system.",
      analogy: "Like having a full miniature computer with its own CPU and RAM sealed inside a plastic postage stamp.",
      plainEnglish: "Raw silicon memory wafers come out of the factory with 5% to 20% defective blocks. To make the card usable, manufacturers bond an embedded 32-bit ARM Cortex-R or 8051 microcontroller right next to the flash die. This hidden CPU runs its own operating system (the Flash Translation Layer) that constantly remaps bad spots so macOS sees a flawless linear drive.",
      whyItMatters: "When an SD card suddenly shows 0 MB or becomes unreadable, the raw flash memory cells are often completely intact, but the hidden microcontroller internal firmware crashed or its lookup table became corrupt.",
      proTip: "If a card suddenly stops working, do not throw it away immediately. Specialized forensic recovery tools can sometimes tap directly into the microcontroller test pads.",
      researchSource: "Chaos Communication Congress (30C3) Teardown",
    },
    {
      id: "wear_leveling",
      tag: "Wear Leveling",
      icon: "🔄",
      category: "Performance",
      headline: "Like Rotating the Tires on Your Car: How Good Flash Avoids Burnout",
      body: "Basic controllers only balance blocks currently being written. Premium cards move ancient, untouched photos so fresh blocks can take the heavy write load.",
      analogy: "Like rotating the tires on your car every 6,000 miles so the front tires do not bald while the rear ones stay pristine.",
      plainEnglish: "Wear leveling is the algorithm the internal microcontroller uses to distribute write and erase cycles evenly across every memory cell. Dynamic Wear Leveling only moves blocks that are actively changing. Global Static Wear Leveling goes further: it moves old, stagnant files (like archived photos) to worn blocks, freeing up untouched blocks for new writes.",
      whyItMatters: "Without Global Static Wear Leveling, writing repeated video takes to an SD card will exhaust the same physical sectors in weeks, causing the card to fail even if 80% of its capacity is practically brand new.",
      proTip: "High-end cards (Samsung EVO Plus/Pro, SanDisk Extreme) include Global Static Wear Leveling in their firmware; bargain no-name cards often do not.",
      researchSource: "JEDEC Solid State Standards (JESD218A)",
    },
    {
      id: "tail_latency_jitter",
      tag: "Early Failure Tell",
      icon: "📈",
      category: "Performance",
      headline: "Write Latency Jitter (p99) Spikes Long Before a Drive Dies",
      body: "As memory cells wear down, the controller has to try multiple times with higher voltages to set bits, causing occasional writes to take 50x to 100x longer.",
      analogy: "Like hammering a bent nail—instead of one smooth tap, you have to hammer it three or four times to get it into the wood.",
      plainEnglish: "When flash cells accumulate trapped electrons, their electrical baseline drifts. The controller can no longer write a bit in a single pulse. It must use Incremental Step Pulse Programming (ISPP)—pulsing a slightly higher voltage, checking if it stuck, and repeating. While average speed looks fine, occasional tail writes (the 99th percentile) explode from 2ms to over 200ms.",
      whyItMatters: "This latency jitter is the single best early warning indicator of dielectric fatigue. Long before Finder displays an I/O error, tail latency spikes will cause 4K video cameras to drop frames or freeze.",
      proTip: "Run FlashPulse Write Jitter Probe on mission-critical cards before shooting a wedding or commercial video project.",
      researchSource: "IEEE Micro / Mutlu Research Group (CMU)",
    },
    {
      id: "unpowered_retention",
      tag: "Unpowered Aging",
      icon: "⏳",
      category: "Care & Safety",
      headline: "Drives Left in a Drawer Slowly Bleed Data Over Years",
      body: "Flash memory stores bits as trapped electric charges. Just like a balloon slowly deflates, trapped electrons leak out after 3 to 10 years without power.",
      analogy: "Like a party balloon slowly losing helium—after a few years in a closet, the charge floats away.",
      plainEnglish: "Flash memory is non-volatile, meaning it remembers data without a battery. However, the trapped electric charge is held in place by an ultra-thin insulating barrier. Over years of unpowered storage, quantum tunneling occurs in reverse (Stress-Induced Leakage Current), and electrons gradually escape back into the silicon substrate.",
      whyItMatters: "An SD card or USB thumb drive tucked into a drawer for 5 to 7 years can suffer bit rot. The files appear to be there, but when you open family photos or home videos, you get gray blocks or corrupt file errors.",
      proTip: "Plug in your archive flash drives at least once every 12 to 18 months. When powered, the controller background patrol reads weak cells and restores their charge.",
      researchSource: "ACM SIGMETRICS / USENIX FAST",
    },
    {
      id: "charge_pump_heat",
      tag: "Heat & Voltage",
      icon: "⚡",
      category: "Physics",
      headline: "Why Flash Drives Warm Up During Writes But Stay Cold on Reads",
      body: "Your Mac port delivers 3.3V, but writing flash requires 18V–20V. On-chip Dickson charge pumps step up voltage at ~50% efficiency, dumping the rest as heat.",
      analogy: "Like a bicycle tire pump that gets burning hot in your hands as you pump up high pressure.",
      plainEnglish: "MacBook USB ports and SD card slots deliver 3.3 Volts. Reading data only requires a gentle 1.8V sensing current, which generates virtually zero heat. But writing data requires stepping that 3.3V all the way up to 18V–20V using on-chip capacitor multiplier ladders (Dickson charge pumps). Because stepping up voltage on microscopic silicon is only 40%–60% efficient, the lost energy is turned into direct heat.",
      whyItMatters: "Continuous 4K/8K writes or sustained benchmarks can push internal die temperatures past 50°C (122°F), causing the controller to throttle write speeds to avoid melting the casing.",
      proTip: "On Apple Silicon MacBooks, the aluminum body acts as a heatsink for the SD card slot. If a card feels warm after a long export, let it rest for 30 seconds after ejecting before pulling it out.",
      researchSource: "IEEE Journal of Solid-State Circuits",
    },
    {
      id: "why_no_trim",
      tag: "Why No TRIM",
      icon: "✂️",
      category: "Silicon",
      headline: "Why Deleting Files on an SD Card Does Not Free Up Flash Blocks",
      body: "Internal SSDs use the TRIM command to erase deleted blocks. But the SD and USB standards lack TRIM, meaning the card does not know a file is gone until overwritten.",
      analogy: "Like crossing out a paragraph in pencil instead of using an eraser—the space still looks occupied to the flash chip.",
      plainEnglish: "When you empty the Trash on an internal Mac SSD, macOS sends an NVMe TRIM command telling the drive controller that those blocks are free to erase during idle time. However, the SD card bus and USB Mass Storage protocols have no native TRIM mechanism. When you delete files on an SD card, the card has no idea the data is gone until macOS tries to write new files into that space.",
      whyItMatters: "When the card runs out of pre-erased blocks, it must perform an instant read-erase-modify-write cycle on the spot, causing write speeds to drop dramatically.",
      proTip: "To completely wipe and restore maximum factory write speeds on an SD card or USB drive, perform a full format using the official SD Card Formatter tool.",
      researchSource: "SD Association Physical Layer Specification",
    },
    {
      id: "cluster_alignment",
      tag: "4K Video Care",
      icon: "📐",
      category: "Performance",
      headline: "Why Cheap Formatting Causes Dropped Frames in 4K Video",
      body: "Flash memory is built in physical 128KB to 4MB erase blocks. If formatted with tiny 4KB clusters, writing a single video frame requires thousands of file table lookups.",
      analogy: "Like trying to pour water through thousands of tiny coffee straws instead of a wide garden hose.",
      plainEnglish: "Professional video cameras (Sony, Canon, Blackmagic, RED) write uncompressed video streams at massive continuous bitrates. The physical flash inside the card can only erase and program in large blocks (typically 128KB to 4MB). If an SD card is formatted with default 4KB allocation units, the card controller has to perform thousands of metadata lookups for every single frame.",
      whyItMatters: "The internal controller queue gets saturated, the camera internal memory buffer fills up, and the recording abruptly stops with a Buffer Overflow or Dropped Frame error.",
      proTip: "Always format memory cards directly inside your camera rather than on your computer. Cameras automatically format with 128KB or 4MB cluster sizes matching the physical NAND layout.",
      researchSource: "Panasonic & Sony Professional Media Guidelines",
    },
    {
      id: "counterfeit_scams",
      tag: "Fake Storage",
      icon: "🎭",
      category: "Care & Safety",
      headline: "The 2TB Flash Drive That Is Really an 8GB Toy in Disguise",
      body: "Online marketplaces are filled with dirt-cheap 1TB and 2TB drives. Scammers flash an 8GB chip firmware so it falsely reports 2TB to your Mac.",
      analogy: "Like putting a 100-gallon label on a 1-gallon bucket—once you pour in more than 1 gallon, the rest spills silently onto the floor.",
      plainEnglish: "Counterfeit storage is one of the most common tech scams. Unscrupulous manufacturers take cheap, discarded 8GB or 16GB flash chips and reprogram their microcontroller firmware to report 1TB or 2TB to the operating system. When you plug it into a Mac, Finder displays 2 TB Available. But as soon as you copy more than 8GB, the drive loops back to sector zero and silently overwrites your earlier files.",
      whyItMatters: "Finder will report that all your files and folders are safely stored, but when you try to open them, they will be filled with empty zeros or corrupted garbage.",
      proTip: "Always run FlashPulse Bit-for-Bit Hardware Verification on any new budget drive or SD card before trusting it with valuable memories.",
      researchSource: "Bunnie Huang Teardown / CCC",
    },
    {
      id: "tlc_discrete_levels",
      tag: "3-Bit TLC Silicon",
      icon: "🔬",
      category: "Physics",
      headline: "Packing 8 Different Electron Heights Into One Microscopic Cell",
      body: "To make storage affordable, TLC flash stores 3 bits per cell by measuring 8 tightly packed voltage levels separated by less than 0.35 Volts.",
      analogy: "Like filling a thimble with water and having to measure the water level to one of 8 exact milliliter marks.",
      plainEnglish: "Early flash memory (SLC) stored 1 bit per cell: either full of electrons (0) or empty (1). Modern 3-bit TLC (Triple-Level Cell) flash squeezes 3 bits into a single microscopic cell by measuring exactly how many electrons are trapped. It divides the voltage range into 8 razor-thin tiers. If a few electrons leak out or neighbor voltage interferes, the tier shifts and a bit flips.",
      whyItMatters: "Because voltage thresholds are separated by less than 0.35V, TLC flash is much more sensitive to wear and heat than older SLC flash, requiring heavy error-correction algorithms (LDPC) to keep data intact.",
      proTip: "For security cameras, dashcams, or raspberry pis that write 24/7, buy High Endurance SD cards which use hardened TLC or simulated pSLC mode.",
      researchSource: "Kioxia / Western Digital BiCS Whitepaper",
    },
    {
      id: "write_cliff",
      tag: "The Write Cliff",
      icon: "📉",
      category: "Performance",
      headline: "Why Your Fast Drive Suddenly Slows to a Crawl on Big Transfers",
      body: "Fast drives treat part of their flash as high-speed SLC cache. When that cache fills up during big file copies, speeds drop off the write cliff.",
      analogy: "Like sprinting the first 100 meters of a marathon at top speed, then having to walk when you run out of breath.",
      plainEnglish: "To achieve advertised speeds of 100MB/s or 1,000MB/s, flash controllers use Dynamic SLC Caching. They write the first few gigabytes into flash cells using fast 1-bit mode. But once the SLC buffer fills up (usually after 10GB to 30GB of continuous copying), the drive hits the write cliff. The controller must now compress existing data into 3-bit TLC mode while simultaneously accepting new data.",
      whyItMatters: "Your write speed might plummet from 120 MB/s down to 25 MB/s. This is not a broken drive—it is the physical limitation of multi-level NAND flash once its high-speed buffer is exhausted.",
      proTip: "If copying hundreds of gigabytes of media, give the drive a 3 to 5 minute pause between batches so the controller can clean and consolidate its cache.",
      researchSource: "AnandTech Storage Deep Dive",
    },
    {
      id: "read_disturb",
      tag: "Read Disturb",
      icon: "👀",
      category: "Physics",
      headline: "Why Reading a File 50,000 Times Can Weaken Nearby Data",
      body: "In flash memory, reading a cell requires applying pass-through voltage to neighboring cells. Over time, neighbor voltages can drift and flip bits.",
      analogy: "Like turning on a bright flashlight in a library—eventually the glare fades the covers of books on nearby shelves.",
      plainEnglish: "Flash memory cells are connected together in long strings. To read the data stored in Cell #4, the controller must apply a high pass-through voltage (Vpass) to Cells #1, #2, #3, and #5 so electricity can travel through the string. While this does not erase anything, repeated exposure to pass voltage creates a mild electric field that can accidentally push stray electrons into neighbor cells.",
      whyItMatters: "If a specific file is read hundreds of thousands of times (like an operating system boot file or camera firmware), neighboring cells can suffer a Read Disturb bit flip.",
      proTip: "Modern quality flash controllers track read counts and automatically rewrite blocks before bit-error thresholds are crossed.",
      researchSource: "CMU SAFARI Research Group (Cai & Mutlu)",
    },
    {
      id: "temperature_extremes",
      tag: "Heat & Cold",
      icon: "🌡️",
      category: "Care & Safety",
      headline: "Flash Loves Warmth When Writing, But Cold When Stored",
      body: "Higher temperatures make it easier for electrons to tunnel during writes, but accelerate charge leakage when stored unpowered in a hot environment.",
      analogy: "Like warm wax—easy to mold and shape when warm, but melts and loses its shape if left in a hot car.",
      plainEnglish: "Flash memory exhibits a fascinating quirk of quantum physics: writing at moderate temperatures (30°C to 45°C) actually causes less dielectric stress because thermal energy helps electrons tunnel through the barrier. However, once data is saved and power is turned off, heat becomes the enemy. According to the Arrhenius equation, every 10°C increase in storage temperature cuts data retention time in half.",
      whyItMatters: "Leaving an unpowered SD card or backup thumb drive inside a hot car glovebox in summer (60°C / 140°F) can cause it to lose data in months rather than years.",
      proTip: "Store camera cards and backup flash drives at cool room temperature (15°C to 22°C) in dry storage cases.",
      researchSource: "JEDEC JESD218 SSD Retention Standard",
    },
    {
      id: "safe_ejection",
      tag: "Safe Ejection",
      icon: "🔌",
      category: "Care & Safety",
      headline: "What Really Happens When You Pull a USB Drive Without Ejecting",
      body: "macOS holds file catalog metadata in RAM to speed up copying. Yanking a drive out leaves the file directory incomplete or corrupts the master boot record.",
      analogy: "Like closing a book and walking away while the author is in the middle of writing the index—the chapters exist, but the table of contents is destroyed.",
      plainEnglish: "To make file transfers feel snappy, macOS utilizes delayed write caching. When Finder shows the progress bar reach 100%, the actual file data may be written, but critical filesystem metadata (exFAT Allocation Tables, APFS checkpoints, directory catalogs) may still be queued in system RAM. Furthermore, the flash controller internal garbage collector might be mid-erase.",
      whyItMatters: "Unplugging the drive without clicking Eject interrupts these pending operations, leaving files orphaned or corrupting the partition map so macOS asks you to Initialize Disk.",
      proTip: "Always click Eject in Finder or FlashPulse Drive. FlashPulse Drive will warn you if hidden background applications are holding files open.",
      researchSource: "Apple File System & I/O Kit Architecture",
    },
    {
      id: "monolithic_cob",
      tag: "Monolithic Resin",
      icon: "🪨",
      category: "Silicon",
      headline: "The Rise of Unrepairable Black Brick MicroSD Cards",
      body: "Modern cards are monolithic—the silicon dies, controller, and microscopic gold wires are fused inside a solid block of black epoxy resin.",
      analogy: "Like setting an entire smartphone inside a solid brick of concrete.",
      plainEnglish: "Traditional flash drives had separate chips soldered onto a green printed circuit board. If a component failed, a repair shop could unsolder the memory chip and read it directly. Modern microSD cards and compact USB drives use Chip-on-Board (COB) packaging: the controller and NAND silicon are wire-bonded together and cast inside a seamless block of epoxy resin.",
      whyItMatters: "Monolithic cards are completely waterproof and dustproof, but if they suffer physical trauma or internal electrical damage, standard data recovery is impossible without laser ablation under a microscope.",
      proTip: "Never flex, bend, or force microSD cards into tight slots. Microscopic silicon fractures inside the resin are permanent and fatal.",
      researchSource: "Hardware Data Recovery Institute",
    },
    {
      id: "data_scrubbing",
      tag: "Data Refresh",
      icon: "🧼",
      category: "Care & Safety",
      headline: "Exercise Your Flash Memory to Prevent Silent Bit Rot",
      body: "Reading and scanning your flash media exercises the internal controller, allowing its error-correction circuits to detect charge drift and refresh weak blocks.",
      analogy: "Like taking your classic car out for a short drive once a month so the battery does not die and the seals do not dry out.",
      plainEnglish: "When an SD card or SSD reads data, its hardware ECC (Error-Correction Code) engine evaluates the health of the bits. If a block has 3 flipped bits out of its maximum 8-bit correction budget, the read still succeeds cleanly. But a smart controller recognizes that this block is getting weak, and automatically copies the data to a fresh, clean block in the background.",
      whyItMatters: "If a drive sits untouched in a closet for years, drifting bits can exceed the ECC threshold, turning a recoverable soft error into a permanent unreadable file.",
      proTip: "Run FlashPulse non-destructive Quick Check or Integrity Verification once a year on important backup media to trigger controller self-refresh.",
      researchSource: "USENIX ATC (Luo et al.)",
    },
    {
      id: "filesystem_formats",
      tag: "exFAT vs APFS",
      icon: "🏷️",
      category: "Performance",
      headline: "Choosing the Best File System Format for Flash Storage",
      body: "exFAT is universal across Mac, Windows, and cameras. APFS is superior for Apple-only drives with crash-proof copy-on-write protection.",
      analogy: "Like choosing an international passport (exFAT) versus a specialized VIP local club pass (APFS).",
      plainEnglish: "FAT32 is an ancient format from 1996 that cannot store files larger than 4GB. exFAT was created by Microsoft specifically for flash media—it supports massive file sizes and works universally on Mac, Windows, Linux, Android, and mirrorless cameras. APFS (Apple File System) is Apple state-of-the-art format designed for solid-state storage with atomic crash protection.",
      whyItMatters: "Using APFS on a cross-platform flash drive will make it completely invisible to Windows computers and Sony/Canon cameras. Using exFAT on a Mac-only backup drive sacrifices crash-safe metadata journaling.",
      proTip: "Use exFAT with 128KB clusters for removable SD cards and USB drives; use APFS for external SSDs used exclusively on your Mac.",
      researchSource: "Apple Developer Filesystem Specifications",
    },
    {
      id: "sudden_power_loss",
      tag: "Power Cuts",
      icon: "💥",
      category: "Silicon",
      headline: "Why Server SSDs Have Big Capacitors But Thumb Drives Have None",
      body: "Enterprise drives have banks of power-loss capacitors to finish writing in-flight RAM data during a blackout. Consumer USB sticks have zero backup power.",
      analogy: "Like having a backup generator that kicks on for 5 seconds when the city power grid goes dark.",
      plainEnglish: "Flash storage controllers keep critical translation tables (which physical block holds which logical file) in high-speed RAM. Enterprise data-center SSDs include rows of tantalum capacitors (Power-Loss Protection / PLP) that provide 50 milliseconds of emergency juice if power is pulled, flushing RAM tables to flash. Consumer USB thumb drives and SD cards have no capacitors due to cost and size.",
      whyItMatters: "If power is cut mid-write on a consumer thumb drive (e.g. accidentally bumping the USB cord), the internal lookup table can be wiped, bricking the drive.",
      proTip: "FlashPulse Drive monitors Unsafe Shutdowns in the Health Dashboard so you can see if your drive has experienced abrupt power interruptions.",
      researchSource: "Storage Networking Industry Association (SNIA)",
    },
    {
      id: "gold_pin_care",
      tag: "Pin Oxidation",
      icon: "🛡️",
      category: "Care & Safety",
      headline: "Sometimes a Dead SD Card Just Needs Its Gold Pins Cleaned",
      body: "SD cards use microscopic gold-plated copper contacts. Finger oils, pocket lint, and oxidation can block electrical signals and fake a drive failure.",
      analogy: "Like trying to listen to headphones with lint stuffed into the headphone jack.",
      plainEnglish: "SD cards and USB connectors rely on spring-loaded mechanical pins pressing against gold-plated copper pads. Over months of handling, oils from human fingertips, pocket dust, and minor atmospheric oxidation form a microscopic insulating film over the contacts. The Mac cannot establish a stable high-speed clock signal, causing macOS to report that the device is unresponsive.",
      whyItMatters: "Many people throw away perfectly healthy $80 SD cards thinking they are broken when only the surface contacts are dirty.",
      proTip: "Take a clean standard pencil eraser and gently rub across the gold contacts on the back of the SD card, then wipe with a dry lint-free cloth.",
      researchSource: "SD Association Hardware Interface Standards",
    },
    {
      id: "backup_rule",
      tag: "3-2-1 Backups",
      icon: "📦",
      category: "Care & Safety",
      headline: "The Golden Rule: No Flash Drive Should Ever Be Your Only Copy",
      body: "Unlike old mechanical hard drives that click before dying, flash memory fails silently and instantly. Always follow the 3-2-1 backup strategy.",
      analogy: "Never put all your eggs in one plastic basket.",
      plainEnglish: "Old mechanical hard drives had spinning magnetic platters—when they were failing, they made clicking noises, had bad sectors you could hear, and slowly died over weeks. Solid-state flash memory is silent and instantaneous: when a controller chip fails or an electrical surge hits, the drive goes from working 100% to completely dead in one microsecond.",
      whyItMatters: "The 3-2-1 backup rule is the industry standard: keep 3 copies of any file you care about, across 2 different types of storage (e.g. Mac SSD + Cloud or Hard Drive), with 1 copy kept in a different physical location.",
      proTip: "Never leave important photos or footage sitting on an SD card. Treat camera cards as temporary transfer buckets, not permanent storage.",
      researchSource: "US Cybersecurity & Infrastructure Security Agency (CISA)",
    },
    {
      id: "write_amplification",
      tag: "Write Amplification",
      icon: "🧱",
      category: "Performance",
      headline: "Why Writing 1 MB of Data Can Cause 5 MB of Silicon Wear",
      body: "Flash can read and write small 4KB pages, but must erase huge 2MB–4MB blocks. Updating a tiny file forces the drive to rewrite the whole neighborhood.",
      analogy: "Like having to re-pave an entire city block just to paint a new crosswalk.",
      plainEnglish: "Flash memory has an architectural quirk: it can read and write data in small chunks called pages (typically 4KB to 16KB), but it cannot overwrite existing data without first erasing an entire block (which contains hundreds of pages, totaling 2MB to 8MB). To update a small 4KB file, the controller must copy all the untouched pages to temporary RAM, erase the 4MB block, and write everything back.",
      whyItMatters: "This phenomenon is called Write Amplification Factor (WAF). A WAF of 5 means your Mac wrote 1GB of data, but the flash silicon actually suffered 5GB worth of physical write wear.",
      proTip: "Writing large, continuous files (like videos or photo archives) causes much lower write amplification than saving thousands of tiny 1KB text or log files.",
      researchSource: "IEEE Transactions on Computers",
    },
    {
      id: "battery_drain",
      tag: "Battery Drain",
      icon: "🔋",
      category: "Care & Safety",
      headline: "Why Fast External SSDs Eat Up MacBook Battery Life",
      body: "High-speed PCIe NVMe drives inside USB4 or Thunderbolt enclosures draw 5W–9W of continuous power—nearly as much as the Mac display itself!",
      analogy: "Like leaving an electric space heater plugged into your car battery.",
      plainEnglish: "High-performance external SSDs use desktop-grade PCIe NVMe controllers. Even when idle, maintaining the high-frequency PCIe clock link across Thunderbolt or USB4 requires the Mac Thunderbolt controller to remain in high-power state C0. A fast external drive can easily pull 5 to 9 Watts of continuous power from your MacBook.",
      whyItMatters: "Leaving an external SSD plugged into your laptop while working on an airplane or at a coffee shop can drain your MacBook battery 25% to 35% faster.",
      proTip: "When running on battery power away from a charger, unmount and unplug external SSDs as soon as your file transfer is finished.",
      researchSource: "Apple Silicon Hardware Power Architecture",
    },
    {
      id: "cosmic_radiation",
      tag: "Cosmic Particles",
      icon: "🌌",
      category: "Physics",
      headline: "How High-Altitude Space Particles Cause Microscopic Bit Flips",
      body: "Cosmic rays from deep space create showers of energetic neutrons on Earth. A direct hit on a microscopic flash charge trap can flip a 1 to a 0.",
      analogy: "Like a microscopic stray meteor punching through a tiny electrical switch.",
      plainEnglish: "Earth is constantly bombarded by cosmic rays from deep space that collide with our upper atmosphere, creating showers of subatomic neutrons. While harmless to humans, these high-energy particles pass straight through plastic and metal. If a neutron strikes a modern 3D NAND cell directly, its ionization track can deposit enough electrical charge to change the cell state (a Single Event Upset / SEU).",
      whyItMatters: "At commercial flight altitudes (35,000 feet), neutron flux is 100 to 300 times higher than at sea level. Flash media carried on long flights experiences slightly higher rates of soft bit errors.",
      proTip: "Advanced Low-Density Parity Check (LDPC) error correction in modern flash drives detects and self-heals cosmic neutron bit flips automatically upon read.",
      researchSource: "NASA / JPL Reliability Engineering & IEEE Nuclear Science",
    },
    {
      id: "3d_skyscrapers",
      tag: "3D Skyscrapers",
      icon: "🚀",
      category: "Silicon",
      headline: "How Flash Memory Went Vertical When Physics Hit the Wall",
      body: "When cells got too small to hold electrons reliably, engineers stopped shrinking them and started building microscopic skyscrapers with 200+ vertical layers.",
      analogy: "Like Manhattan building towering skyscrapers when the island ran out of horizontal land.",
      plainEnglish: "Around 2014, planar (2D) flash memory hit a hard physical limit: the memory cells were only 15 nanometers wide—holding fewer than 20 electrons—and leaked charge continuously. Rather than continuing to shrink cells horizontally, the semiconductor industry made a revolutionary leap: they built 3D NAND. Engineers etched microscopic vertical channels and stacked flash cells on top of each other.",
      whyItMatters: "Modern memory cards stack over 200 to 300 layers of memory cells vertically, providing 1TB of storage in a chip the size of a fingernail while making individual cells larger and more durable than 2D flash.",
      proTip: "3D TLC flash has higher endurance and longer data retention than old 2D planar TLC flash because its charge traps are physically larger and more stable.",
      researchSource: "Kioxia, Micron & SK Hynix 3D NAND Technical Roadmaps",
    },
  ];

  let currentIndex = $state(0);
  let isPaused = $state(false);
  let isExpanded = $state(false);
  let activeCategory = $state<string>("All");
  let timer: any = null;

  const categories = ["All", "Physics", "Silicon", "Performance", "Care & Safety"];

  let filteredFacts = $derived(
    activeCategory === "All"
      ? facts
      : facts.filter((f) => f.category === activeCategory)
  );

  let currentFact = $derived(
    filteredFacts[currentIndex] ?? filteredFacts[0] ?? facts[0]
  );

  function nextFact() {
    currentIndex = (currentIndex + 1) % filteredFacts.length;
  }

  function prevFact() {
    currentIndex = (currentIndex - 1 + filteredFacts.length) % filteredFacts.length;
  }

  function selectCategory(cat: string) {
    activeCategory = cat;
    currentIndex = 0;
  }

  function toggleExpanded() {
    isExpanded = !isExpanded;
  }

  onMount(() => {
    timer = setInterval(() => {
      if (!isPaused && !isExpanded) {
        nextFact();
      }
    }, 8500);
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
  });
</script>

<div
  class="ticker-card"
  class:expanded={isExpanded}
  onmouseenter={() => (isPaused = true)}
  onmouseleave={() => (isPaused = false)}
  role="region"
  aria-label="Storage engineering learning ticker"
>
  <!-- Top Control Bar -->
  <div class="ticker-top">
    <div class="ticker-badge-row">
      <span class="ticker-label">💡 Flash Science & Storage Facts</span>
      <span class="ticker-tag">{currentFact.icon} {currentFact.tag}</span>
      <span class="ticker-counter">{currentIndex + 1} / {filteredFacts.length}</span>
    </div>

    <div class="ticker-actions">
      <button class="nav-btn" onclick={prevFact} title="Previous insight" aria-label="Previous fact">‹</button>
      <button class="nav-btn" onclick={nextFact} title="Next insight" aria-label="Next fact">›</button>
      
      <button
        class="expand-btn"
        class:is-active={isExpanded}
        onclick={toggleExpanded}
        title={isExpanded ? "Collapse breakdown" : "Read simple explanation & pro tips"}
      >
        <span>{isExpanded ? "✕ Collapse" : "📖 Learn More"}</span>
      </button>

      {#if onOpenResearchLibrary}
        <button
          class="research-btn"
          onclick={onOpenResearchLibrary}
          title="Open Peer-Reviewed Research Library & Citations"
        >
          <span>Research</span>
          <span class="btn-arrow">↗</span>
        </button>
      {/if}
    </div>
  </div>

  <!-- Headline & Rotating Summary -->
  <div class="ticker-content" onclick={toggleExpanded} role="button" tabindex="0" onkeydown={(e) => e.key === "Enter" && toggleExpanded()}>
    <h4 class="ticker-headline">{currentFact.headline}</h4>
    <p class="ticker-body">{currentFact.body}</p>
  </div>

  <!-- Expandable Deep-Dive Drawer (Click down to unfold) -->
  {#if isExpanded}
    <div class="deep-dive-drawer">
      <!-- Analogy Callout -->
      <div class="drawer-box analogy-callout">
        <div class="box-header">
          <span class="box-icon">🏎️</span>
          <span class="box-title">Simple Everyday Analogy</span>
        </div>
        <p class="box-text">{currentFact.analogy}</p>
      </div>

      <!-- Plain English Breakdown -->
      <div class="drawer-box plain-breakdown">
        <div class="box-header">
          <span class="box-icon">📖</span>
          <span class="box-title">What Is Actually Happening (In Plain English)</span>
        </div>
        <p class="box-text">{currentFact.plainEnglish}</p>
      </div>

      <!-- Why It Matters to Your Files -->
      <div class="drawer-box why-matters">
        <div class="box-header">
          <span class="box-icon">⚠️</span>
          <span class="box-title">Why This Matters for Your Photos, Videos & Files</span>
        </div>
        <p class="box-text">{currentFact.whyItMatters}</p>
      </div>

      <!-- Actionable Pro Tip -->
      <div class="drawer-box pro-tip">
        <div class="box-header">
          <span class="box-icon">💡</span>
          <span class="box-title">Practical Pro Tip for Your Mac & Drives</span>
        </div>
        <p class="box-text">{currentFact.proTip}</p>
      </div>

      <!-- Category Filter Pills inside expanded view -->
      <div class="category-filter-row">
        <span class="filter-label">Explore by topic:</span>
        <div class="pills-wrap">
          {#each categories as cat}
            <button
              class="filter-pill"
              class:active={activeCategory === cat}
              onclick={() => selectCategory(cat)}
            >
              {cat}
            </button>
          {/each}
        </div>
      </div>
    </div>
  {/if}

  <!-- Footer Info Bar -->
  <div class="ticker-bottom">
    <span class="research-cite">📄 Source: {currentFact.researchSource}</span>
    <span class="auto-advance">
      {#if isExpanded}
        ⏸ Paused for reading (Click Collapse when done)
      {:else if isPaused}
        ⏸ Paused (hovering)
      {:else}
        ▶ Rotates every 8s
      {/if}
    </span>
  </div>
</div>

<style>
  .ticker-card {
    background: var(--fp-card-bg);
    border: 1px solid var(--fp-border);
    border-radius: 12px;
    padding: 14px 18px;
    margin: 12px 0;
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    box-shadow: var(--fp-shadow-card);
    transition: all 0.2s ease;
  }

  .ticker-card:hover {
    border-color: var(--fp-border-strong);
    box-shadow: var(--fp-shadow-card);
  }

  .ticker-card.expanded {
    border-color: var(--fp-border-strong);
    background: var(--fp-surface);
  }

  .ticker-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 10px;
    flex-wrap: wrap;
    gap: 8px;
  }

  .ticker-badge-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .ticker-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fp-text-secondary);
  }

  .ticker-tag {
    font-size: 11px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border: 1px solid var(--fp-border);
  }

  .ticker-counter {
    font-size: 11px;
    color: var(--fp-text-muted);
    font-family: monospace;
  }

  .ticker-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .nav-btn {
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    background: var(--fp-surface2);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-primary);
    font-size: 14px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .nav-btn:hover {
    background: var(--fp-surface-hover);
    color: var(--fp-text-primary);
  }

  .expand-btn {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: 6px;
    background: var(--fp-accent-soft);
    border: 1px solid var(--fp-border);
    color: var(--fp-accent-text);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .expand-btn:hover, .expand-btn.is-active {
    background: var(--fp-accent-soft);
    color: var(--fp-text-primary);
    border-color: var(--fp-border-strong);
  }

  .research-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 10px;
    border-radius: 6px;
    background: var(--fp-cyan-soft);
    border: 1px solid var(--fp-border);
    color: var(--fp-cyan-text);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .research-btn:hover {
    background: var(--fp-cyan-soft);
    color: var(--fp-text-primary);
  }

  .btn-arrow {
    font-size: 11px;
    transition: transform 0.15s ease;
  }

  .research-btn:hover .btn-arrow {
    transform: translate(2px, -2px);
  }

  .ticker-content {
    cursor: pointer;
    padding: 4px 0;
    border-radius: 6px;
    transition: background 0.15s;
  }

  .ticker-content:focus-visible {
    outline: 2px solid var(--flashpulse-accent);
  }

  .ticker-headline {
    font-size: 14.5px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0 0 6px 0;
    letter-spacing: -0.01em;
    line-height: 1.35;
  }

  .ticker-body {
    font-size: 13px;
    line-height: 1.5;
    color: var(--fp-text-secondary);
    margin: 0;
  }

  /* Expandable Deep-Dive Drawer */
  .deep-dive-drawer {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--fp-border);
    display: flex;
    flex-direction: column;
    gap: 12px;
    animation: drawerFadeIn 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes drawerFadeIn {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .drawer-box {
    padding: 12px 14px;
    border-radius: 8px;
    border: 1px solid var(--fp-border);
    background: var(--fp-surface2);
  }

  .box-header {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
  }

  .box-icon {
    font-size: 14px;
  }

  .box-title {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--fp-text-muted);
  }

  .box-text {
    font-size: 13px;
    line-height: 1.55;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .analogy-callout {
    background: var(--fp-accent-soft);
    border-color: var(--fp-border-strong);
    border-left: 3px solid var(--fp-accent);
  }

  .analogy-callout .box-title {
    color: var(--fp-accent-text);
  }

  .analogy-callout .box-text {
    color: var(--fp-text-secondary);
    font-style: italic;
  }

  .why-matters {
    background: var(--fp-yellow-soft);
    border-color: var(--fp-border-strong);
    border-left: 3px solid var(--fp-yellow);
  }

  .why-matters .box-title {
    color: var(--fp-yellow-text);
  }

  .pro-tip {
    background: var(--fp-green-soft);
    border-color: var(--fp-border-strong);
    border-left: 3px solid var(--fp-green);
  }

  .pro-tip .box-title {
    color: var(--fp-green-text);
  }

  .category-filter-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 0 4px 0;
    flex-wrap: wrap;
  }

  .filter-label {
    font-size: 11px;
    color: var(--fp-text-muted);
  }

  .pills-wrap {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .filter-pill {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 5px;
    background: var(--fp-surface2);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-muted);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .filter-pill:hover {
    background: var(--fp-surface2);
    color: var(--fp-text-primary);
  }

  .filter-pill.active {
    background: var(--fp-accent-soft);
    border-color: var(--fp-border-strong);
    color: var(--fp-text-primary);
  }

  .ticker-bottom {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 10px;
    font-size: 11px;
    color: var(--fp-text-muted);
    flex-wrap: wrap;
    gap: 6px;
  }

  .research-cite {
    font-style: italic;
    color: var(--fp-text-muted);
  }

  .auto-advance {
    font-family: monospace;
    font-size: 10.5px;
  }

  @media (prefers-reduced-motion: reduce) {
    .deep-dive-drawer {
      animation: none !important;
    }
  }
</style>
