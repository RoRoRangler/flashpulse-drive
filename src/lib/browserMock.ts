import type {
  AdvisorTelemetryEntry, Volume, DriveHealth, FilesystemCheckResult, BenchmarkSuiteResult, BenchmarkResult,
  ProcessLockInfo, UpdateInfo, FileNode, LargeFile, DuplicateGroup, CacheEntry,
  SnapshotInfo, GhostCleanResult, FlashIntegrityResult,
  LatencyJitterResult, FtlPumpingResult, ReadDisturbResult,
  JevStatus, JevTriageVerdict, SecurityAuditReport
} from "./types";

if (typeof window !== "undefined" && !(window as any).__TAURI_INTERNALS__) {
  console.info("⚡ Initializing FlashPulse Drive Browser Mock Bridge for direct agent & browser testing");

  const mockVolumes: Volume[] = [
    {
      name: "Macintosh HD",
      mount_point: "/",
      total_space: 1000 * 1024 * 1024 * 1024,
      available_space: 630 * 1024 * 1024 * 1024,
      used_space: 370 * 1024 * 1024 * 1024,
      file_system: "apfs",
      is_removable: false,
      is_read_only: false,
      device_name: "/dev/disk3s1",
      kind: "internal",
      media_name: "Apple SSD AP1024Z",
    },
    {
      name: "CAMERA_SD",
      mount_point: "/Volumes/CAMERA_SD",
      total_space: 64 * 1000 * 1000 * 1000,
      available_space: 48 * 1000 * 1000 * 1000,
      used_space: 16 * 1000 * 1000 * 1000,
      file_system: "exfat",
      is_removable: true,
      is_read_only: false,
      device_name: "/dev/disk6s1",
      kind: "sd_card",
      media_name: "Samsung SDXC 64GB EVO Plus",
    },
    {
      name: "Extreme SSD",
      mount_point: "/Volumes/ExtremeSSD",
      total_space: 1000 * 1000 * 1000 * 1000,
      available_space: 450 * 1000 * 1000 * 1000,
      used_space: 550 * 1000 * 1000 * 1000,
      file_system: "apfs",
      is_removable: true,
      is_read_only: false,
      device_name: "/dev/disk5s2",
      kind: "external_ssd",
      media_name: "SanDisk Extreme 1TB",
    }
  ];

  let callbackIdCounter = 1;
  const callbacks = new Map<number, (event: any) => void>();
  const eventListeners = new Map<string, Set<number>>();

  let stressTestRunning = false;
  let mockStressInterval: any = null;
  let lastMockSample: any = null;
  let lastMockSummary: any = null;
  let mockElapsed = 0;
  let mockTotalWritten = 0;
  let mockTelemetryLog: AdvisorTelemetryEntry[] = [];
  let nextTelemetryId = 1;
  let mockHasKey = false;

  const emitEvent = (eventName: string, payload: any) => {
    const handlers = eventListeners.get(eventName);
    if (handlers) {
      for (const handlerId of handlers) {
        const cb = callbacks.get(handlerId);
        if (cb) {
          cb({ event: eventName, payload, id: handlerId });
        }
      }
    }
  };

  (window as any).__TAURI_INTERNALS__ = {
    plugins: {
      window: {
        currentWindow: () => ({
          startDragging: async () => {},
          toggleMaximize: async () => {},
        }),
      },
    },
    transformCallback: (callback: any, once = false) => {
      const id = callbackIdCounter++;
      callbacks.set(id, (event: any) => {
        if (once) callbacks.delete(id);
        if (typeof callback === "function") callback(event);
      });
      return id;
    },
    invoke: async (cmd: string, args: any = {}) => {
      console.log(`[BrowserMock IPC] ${cmd}`);

      switch (cmd) {
        case "get_runtime_capabilities":
          return { platform: "macos", edition: "direct_lab", is_app_sandboxed: false,
            supports_raw_smart: true, supports_destructive_format: true, supports_tm_snapshots: true,
            supports_byok_network: true, supports_speed_test: true, supports_folder_scan: true
          } satisfies import("./types").RuntimeCapabilities;
        case "get_volumes":
          return mockVolumes;

        case "check_full_disk_access":
          return true;

        case "open_full_disk_access_settings":
          console.log("[BrowserMock] Opened Privacy & Security settings");
          return;

        case "check_for_updates": {
          const info: UpdateInfo = {
            current_version: "2026.12.0",
            latest_version: "2026.12.0",
            update_available: false,
            release_url: "https://github.com/RoRoRangler/flashpulse-drive/releases",
          };
          return info;
        }

        case "get_drive_locks": {
          // If checking CAMERA_SD, return empty or mock locks
          return [];
        }

        case "eject_volume": {
          return `Successfully unmounted and ejected ${args.mountPoint}`;
        }

        case "verify_filesystem": {
          await new Promise(r => setTimeout(r, 1200));
          const result: FilesystemCheckResult = {
            passed: true,
            summary: "Volume structures verified clean (cluster chains, partition map, allocation tables valid)",
            output: "Checking volume /Volumes/CAMERA_SD\n** /dev/rdisk6s1\n** Phase 1 - Checking Volume Info\n** Phase 2 - Checking Volume Bitmap\n** Phase 3 - Checking Directory Hierarchy\n** Phase 4 - Checking Cluster Chains\nVerification completed successfully (0 issues found).",
            exit_code: 0,
          };
          return result;
        }

        case "run_benchmark": {
          await new Promise(r => setTimeout(r, 1500));
          const isSd = args.mountPoint?.includes("64gb");
          const result: BenchmarkResult = {
            mount_point: args.mountPoint,
            seq_read_mb_s: isSd ? 91.4 : 2850.2,
            seq_write_mb_s: isSd ? 24.8 : 2420.0,
            duration_secs: 2.1,
          };
          return result;
        }

        case "run_multi_size_benchmark": {
          await new Promise(r => setTimeout(r, 2000));
          const isSd = args.mountPoint?.includes("64gb");
          const suite: BenchmarkSuiteResult = {
            mount_point: args.mountPoint,
            peak_read_mb_s: isSd ? 94.2 : 3150.0,
            peak_write_mb_s: isSd ? 32.6 : 2650.0,
            duration_secs: 3.8,
            video_class_rating: isSd ? "V30 (4K UHD @ 60fps Ready)" : "V90 (8K RAW Cinema Certified)",
            app_class_rating: isSd ? "A1 Qualified (1500+ Read / 500+ Write IOPS)" : "A2 Qualified (4000+ Read / 2000+ Write IOPS)",
            chunks: [
              {
                test_name: "4 KB Random (IOPS)",
                chunk_size_bytes: 4096,
                total_bytes: 4 * 1024 * 1024,
                read_mb_s: isSd ? 8.2 : 120.5,
                write_mb_s: isSd ? 2.8 : 85.0,
                read_iops: isSd ? 2050 : 30125,
                write_iops: isSd ? 700 : 21250,
              },
              {
                test_name: "1 MB Medium (Photos)",
                chunk_size_bytes: 1024 * 1024,
                total_bytes: 16 * 1024 * 1024,
                read_mb_s: isSd ? 78.5 : 2450.0,
                write_mb_s: isSd ? 28.4 : 1980.0,
                read_iops: null,
                write_iops: null,
              },
              {
                test_name: "16 MB Large (RAW)",
                chunk_size_bytes: 16 * 1024 * 1024,
                total_bytes: 32 * 1024 * 1024,
                read_mb_s: isSd ? 91.0 : 2950.0,
                write_mb_s: isSd ? 31.8 : 2520.0,
                read_iops: null,
                write_iops: null,
              },
              {
                test_name: "64 MB Video Stream (4K/8K)",
                chunk_size_bytes: 64 * 1024 * 1024,
                total_bytes: 64 * 1024 * 1024,
                read_mb_s: isSd ? 94.2 : 3150.0,
                write_mb_s: isSd ? 32.6 : 2650.0,
                read_iops: null,
                write_iops: null,
              }
            ]
          };
          return suite;
        }

        case "get_benchmark_history": {
          return [
            {
              id: 1,
              device: args.device,
              mount_point: args.device,
              timestamp: Math.floor(Date.now() / 1000) - 3600,
              peak_read_mb_s: 94.2,
              peak_write_mb_s: 32.6,
              video_class: "V30 (4K UHD @ 60fps Ready)",
              app_class: "A1 Qualified",
            }
          ];
        }

        case "get_health":
        case "get_drive_health": {
          const isSd = args.device?.includes("disk4") || args.device?.includes("disk6") || args.device?.includes("64gb") || args.mountPoint?.includes("64gb");
          const isExtSsd = args.device?.includes("disk5") || args.mountPoint?.includes("ExtremeSSD");

          if (isSd) {
            const health: DriveHealth = {
              device: args.device || "/dev/disk4s1",
              model: "Samsung EVO Plus SDXC",
              serial: "0x3d845f33",
              firmware: "PRV 3.0",
              capacity_bytes: 64005079040,
              interface: "sd_card",
              drive_type: "sd_card",
              smart_status: "not_supported",
              health_score: 95,
              temperature_celsius: 33,
              power_on_hours: null,
              power_cycle_count: null,
              percentage_used: null,
              available_spare: null,
              data_written_tb: null,
              data_read_tb: null,
              unsafe_shutdowns: null,
              reallocated_sectors: null,
              pending_sectors: null,
              trim_enabled: false,
              attributes: [],
              warnings: [],
              timestamp: Math.floor(Date.now() / 1000),
              thermal_estimate: {
                estimated_celsius: 33,
                confidence_percent: 92,
                chassis_baseline_celsius: 31,
                active_heat_delta: 2,
                thermal_zone: "cool",
                recommendation: "Flash temperature is cool and optimal. Safe for continuous multi-stream video recording and immediate physical ejection."
              },
              sd_metadata: {
                manufacturer_name: "Samsung Semiconductor",
                manufacturer_id: "0x1b",
                manufacturing_date: "2019-05",
                product_name: "SMEC2QT",
                product_revision: "3.0",
                serial_number: "0x3d845f33",
                spec_version: "SD 3.0 (UHS-I)",
                link_speed: "SDR104 (104 MB/s)",
                write_protected: false,
                allocation_block_size: 4096,
                partition_scheme: "Master Boot Record (MBR)",
                controller_architecture: "Samsung Dual-Core ARM Cortex-R / 32-bit FTL",
                wear_leveling_grade: "Tier A (Global Static & Dynamic Wear Leveling)",
                bunnie_huang_intel: "Samsung in-house ASIC controllers feature hardware dual-core ARM CPUs running deterministic wear-leveling firmware. Factory bad blocks are remapped via hardware look-up tables with minimal write amplification (Bunnie Huang & Sean Cross, 30C3).",
                factory_age_years: 7.3,
                estimated_retention_years: 8.7,
                dielectric_fatigue_score: 18,
              },
            };
            return health;
          }

          if (isExtSsd) {
            const health: DriveHealth = {
              device: args.device || "/dev/disk5s2",
              model: "SanDisk Extreme Portable SSD",
              serial: "2145A8403219",
              firmware: "1020",
              capacity_bytes: 1000000000000,
              interface: "usb",
              drive_type: "ssd",
              smart_status: "passed",
              health_score: 98,
              temperature_celsius: 41,
              power_on_hours: 840,
              power_cycle_count: 124,
              percentage_used: 4,
              available_spare: 100,
              data_written_tb: 12.4,
              data_read_tb: 28.2,
              unsafe_shutdowns: 2,
              reallocated_sectors: 0,
              pending_sectors: 0,
              trim_enabled: true,
              attributes: [],
              warnings: [],
              timestamp: Math.floor(Date.now() / 1000),
              thermal_estimate: {
                estimated_celsius: 41,
                confidence_percent: 88,
                chassis_baseline_celsius: 31,
                active_heat_delta: 10,
                thermal_zone: "warm",
                recommendation: "Normal operating temperature for USB 3.2 Gen 2 NVMe bridge under active file operations."
              },
              sd_metadata: null,
            };
            return health;
          }

          const health: DriveHealth = {
            device: args.device || "/dev/disk0",
            model: "Apple NVMe SSD AP1024Z",
            serial: "S5GNNJ0R123456",
            firmware: "3.1.2",
            capacity_bytes: 1000000000000,
            interface: "nvme",
            drive_type: "apple_silicon",
            smart_status: "passed",
            health_score: 99,
            temperature_celsius: 36,
            power_on_hours: 3450,
            power_cycle_count: 512,
            percentage_used: 2,
            available_spare: 100,
            data_written_tb: 18.5,
            data_read_tb: 42.1,
            unsafe_shutdowns: 4,
            reallocated_sectors: 0,
            pending_sectors: 0,
            trim_enabled: true,
            attributes: [],
            warnings: [],
            timestamp: Math.floor(Date.now() / 1000),
            thermal_estimate: null,
            sd_metadata: null,
          };
          return health;
        }

        case "get_trim_status": {
          return [
            {
              device: "/dev/disk0",
              enabled: true,
              can_enable: false,
              drive_type: "apple_silicon",
              notes: "Apple Silicon unified internal flash natively manages wear-leveling and block garbage collection."
            }
          ];
        }

        case "get_health_history": {
          const now = Math.floor(Date.now() / 1000);
          return [
            { timestamp: now - 86400 * 3, health_score: 99, temperature: 34 },
            { timestamp: now - 86400 * 2, health_score: 98, temperature: 35 },
            { timestamp: now - 86400 * 1, health_score: 97, temperature: 33 },
          ];
        }

        case "get_storage_insights": {
          return [
            {
              id: "xcode_derived_data",
              title: "Xcode DerivedData",
              category: "Developer Caches",
              path: "/Users/demo/Library/Developer/Xcode/DerivedData",
              size_bytes: 18_420_000_000,
              description: "Temporary intermediate compilation objects and indexing caches from active Xcode projects.",
              dependency_info: "Xcode will automatically regenerate these build files on your next project compilation.",
              safety_level: "safe",
              exists: true,
            },
            {
              id: "cargo_cache",
              title: "Cargo Package Cache",
              category: "Rust Toolchain",
              path: "/Users/demo/.cargo/registry/cache",
              size_bytes: 4_280_000_000,
              description: "Downloaded crate archives and compiled package metadata from crates.io.",
              dependency_info: "Cargo will automatically re-download dependencies if needed during future builds.",
              safety_level: "safe",
              exists: true,
            },
            {
              id: "ios_simulators",
              title: "iOS Device Simulators",
              category: "Simulators",
              path: "/Users/demo/Library/Developer/CoreSimulator/Devices",
              size_bytes: 14_900_000_000,
              description: "Installed virtual iOS, watchOS, and tvOS devices for runtime simulator testing.",
              dependency_info: "Deletes unused simulator containers. Xcode can recreate clean simulators anytime.",
              safety_level: "caution",
              exists: true,
            },
            {
              id: "homebrew_cache",
              title: "Homebrew Bottle Cache",
              category: "Package Managers",
              path: "/Users/demo/Library/Caches/Homebrew",
              size_bytes: 3_150_000_000,
              description: "Cached binary bottle packages and source tarballs from brew install and upgrade operations.",
              dependency_info: "100% safe to delete. Homebrew functions normally without cached bottles.",
              safety_level: "safe",
              exists: true,
            }
          ];
        }

        case "check_smartctl_status": {
          return true;
        }

        case "cancel_scan": {
          return true;
        }

        case "get_cached_scan_summary": {
          const mount = args.mountPoint;
          const now = Math.floor(Date.now() / 1000);
          return {
            mount_point: mount,
            scan_timestamp: now - 7200, // scanned 2 hours ago
            total_bytes: mount === "/Volumes/CAMERA_SD" ? 14.9 * 1024 * 1024 * 1024 : 370 * 1024 * 1024 * 1024,
            file_count: mount === "/Volumes/CAMERA_SD" ? 4890 : 84210,
          };
        }

        case "get_cached_scan": {
          const mount = args.mountPoint;
          const now = Math.floor(Date.now() / 1000);
          const isSd = mount === "/Volumes/CAMERA_SD";
          const root: FileNode = {
            name: mount === "/" ? "Macintosh HD" : (mount?.split("/").pop() || "Drive"),
            path: mount || "/",
            size: isSd ? 14.9 * 1024 * 1024 * 1024 : 370 * 1024 * 1024 * 1024,
            kind: "directory",
            file_type: "other",
            child_count: isSd ? 4890 : 84210,
            last_modified: now - 3600 * 4,
            last_accessed: now - 1800,
            is_symlink: false,
            children: isSd ? [
              {
                name: "DCIM (Camera Photos & Video)",
                path: `${mount}/DCIM`,
                size: 11.8 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "media_raw",
                child_count: 420,
                last_modified: now - 3600 * 5,
                last_accessed: now - 1800,
                is_symlink: false,
                children: [
                  { name: "DSC04812_4K.MOV", path: `${mount}/DCIM/DSC04812_4K.MOV`, size: 4.8 * 1024 * 1024 * 1024, kind: "file", file_type: "video", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "DSC04813_RAW.ARW", path: `${mount}/DCIM/DSC04813_RAW.ARW`, size: 3.6 * 1024 * 1024 * 1024, kind: "file", file_type: "media_raw", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "DSC04814_RAW.ARW", path: `${mount}/DCIM/DSC04814_RAW.ARW`, size: 3.4 * 1024 * 1024 * 1024, kind: "file", file_type: "media_raw", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null }
                ]
              },
              {
                name: "AUDIO (Field Recorders)",
                path: `${mount}/AUDIO`,
                size: 2.98 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "audio",
                child_count: 35,
                last_modified: now - 86400 * 1,
                last_accessed: now - 1800,
                is_symlink: false,
                children: [
                  { name: "TAKE01_Ambience_96k.wav", path: `${mount}/AUDIO/TAKE01_Ambience_96k.wav`, size: 1.8 * 1024 * 1024 * 1024, kind: "file", file_type: "audio", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "TAKE02_Dialog_Lav.wav", path: `${mount}/AUDIO/TAKE02_Dialog_Lav.wav`, size: 1.18 * 1024 * 1024 * 1024, kind: "file", file_type: "audio", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null }
                ]
              },
              {
                name: "MISC (Camera Config)",
                path: `${mount}/MISC`,
                size: 120 * 1024 * 1024,
                kind: "directory",
                file_type: "other",
                child_count: 12,
                last_modified: now - 86400 * 2,
                last_accessed: now - 1800,
                is_symlink: false,
                children: null
              }
            ] : [
              {
                name: "Applications",
                path: `${mount}/Applications`,
                size: 85 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "application",
                child_count: 4,
                last_modified: now - 86400,
                last_accessed: now,
                is_symlink: false,
                children: null
              },
              {
                name: "Developer",
                path: `${mount}/Developer`,
                size: 95 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "developer",
                child_count: 3,
                last_modified: now - 3600,
                last_accessed: now,
                is_symlink: false,
                children: null
              },
              {
                name: "Media & Raw Footage",
                path: `${mount}/Media`,
                size: 110 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "media_raw",
                child_count: 3,
                last_modified: now - 7200,
                last_accessed: now,
                is_symlink: false,
                children: null
              },
              {
                name: "System Caches",
                path: `${mount}/Caches`,
                size: 45 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "system_cache",
                child_count: 2,
                last_modified: now - 1800,
                last_accessed: now,
                is_symlink: false,
                children: null
              }
            ]
          };

          return {
            mount_point: mount,
            scan_timestamp: now - 7200,
            root_node: root,
          };
        }

        case "quick_delta_check": {
          await new Promise(resolve => setTimeout(resolve, 800));
          const mount = args.mountPoint;
          const now = Math.floor(Date.now() / 1000);
          const isSd = mount === "/Volumes/CAMERA_SD";
          const root: FileNode = {
            name: mount === "/" ? "Macintosh HD" : (mount?.split("/").pop() || "Drive"),
            path: mount || "/",
            size: isSd ? 14.9 * 1024 * 1024 * 1024 : 370 * 1024 * 1024 * 1024,
            kind: "directory",
            file_type: "other",
            child_count: isSd ? 4890 : 84210,
            last_modified: now,
            last_accessed: now,
            is_symlink: false,
            children: isSd ? [
              {
                name: "DCIM (Camera Photos & Video)",
                path: `${mount}/DCIM`,
                size: 11.8 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "media_raw",
                child_count: 420,
                last_modified: now,
                last_accessed: now,
                is_symlink: false,
                children: null
              },
              {
                name: "AUDIO (Field Recorders)",
                path: `${mount}/AUDIO`,
                size: 2.98 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "audio",
                child_count: 35,
                last_modified: now,
                last_accessed: now,
                is_symlink: false,
                children: null
              }
            ] : []
          };
          return root;
        }

        case "scan_directory": {
          const emitProgress = (progressData: any) => {
            const handlers = eventListeners.get("scan-progress");
            if (handlers) {
              for (const handlerId of handlers) {
                const cb = callbacks.get(handlerId);
                if (cb) {
                  cb({ event: "scan-progress", payload: progressData, id: handlerId });
                }
              }
            }
          };

          if (args.maxDepth && args.maxDepth <= 2) {
            // Instantaneous shallow folder load for silky transitions
            await new Promise((resolve) => setTimeout(resolve, 30));
          } else {
            emitProgress({
              root_path: args.path,
              files_scanned: 1420,
              dirs_scanned: 110,
              bytes_scanned: 4_200_000_000,
              current_path: `${args.path}/DCIM/100MEDIA/DSC04812.ARW`,
            });

            await new Promise((resolve) => setTimeout(resolve, 800));

            emitProgress({
              root_path: args.path,
              files_scanned: 4890,
              dirs_scanned: 320,
              bytes_scanned: 11_800_000_000,
              current_path: `${args.path}/DCIM/100MEDIA/DSC05190.ARW`,
            });

            await new Promise((resolve) => setTimeout(resolve, 800));
          }
          const now = Date.now() / 1000;
          const root: FileNode = {
            name: args.path === "/" ? "Macintosh HD" : (args.path?.split("/").pop() || "Drive"),
            path: args.path || "/",
            size: 370 * 1024 * 1024 * 1024,
            kind: "directory",
            file_type: "other",
            child_count: 5,
            last_modified: now,
            last_accessed: now,
            is_symlink: false,
            children: [
              {
                name: "Applications",
                path: `${args.path || ""}/Applications`,
                size: 85 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "application",
                child_count: 4,
                last_modified: now - 86400,
                last_accessed: now,
                is_symlink: false,
                children: [
                  { name: "Xcode.app", path: `${args.path || ""}/Applications/Xcode.app`, size: 35 * 1024 * 1024 * 1024, kind: "file", file_type: "application", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Final Cut Pro.app", path: `${args.path || ""}/Applications/Final Cut Pro.app`, size: 14 * 1024 * 1024 * 1024, kind: "file", file_type: "application", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "DaVinci Resolve.app", path: `${args.path || ""}/Applications/DaVinci Resolve.app`, size: 12 * 1024 * 1024 * 1024, kind: "file", file_type: "application", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Blender.app", path: `${args.path || ""}/Applications/Blender.app`, size: 4 * 1024 * 1024 * 1024, kind: "file", file_type: "creative_3d", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                ]
              },
              {
                name: "Developer",
                path: `${args.path || ""}/Developer`,
                size: 95 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "developer",
                child_count: 3,
                last_modified: now - 3600,
                last_accessed: now,
                is_symlink: false,
                children: [
                  { name: "DerivedData", path: `${args.path || ""}/Developer/DerivedData`, size: 45 * 1024 * 1024 * 1024, kind: "file", file_type: "xcode_data", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Rust target builds", path: `${args.path || ""}/Developer/rust_targets`, size: 28 * 1024 * 1024 * 1024, kind: "file", file_type: "developer", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Docker containers", path: `${args.path || ""}/Developer/docker_data`, size: 22 * 1024 * 1024 * 1024, kind: "file", file_type: "virtualization", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                ]
              },
              {
                name: "Media & Raw Footage",
                path: `${args.path || ""}/Media`,
                size: 110 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "media_raw",
                child_count: 3,
                last_modified: now - 7200,
                last_accessed: now,
                is_symlink: false,
                children: [
                  { name: "A7SIII_B-Roll_4K60.mp4", path: `${args.path || ""}/Media/A7SIII_B-Roll_4K60.mp4`, size: 48 * 1024 * 1024 * 1024, kind: "file", file_type: "video", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "CinemaDNG_RAW_Reel.dng", path: `${args.path || ""}/Media/CinemaDNG_RAW_Reel.dng`, size: 36 * 1024 * 1024 * 1024, kind: "file", file_type: "media_raw", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Podcast_Master_24bit.wav", path: `${args.path || ""}/Media/Podcast_Master_24bit.wav`, size: 8 * 1024 * 1024 * 1024, kind: "file", file_type: "audio", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                ]
              },
              {
                name: "System Caches",
                path: `${args.path || ""}/Caches`,
                size: 45 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "system_cache",
                child_count: 2,
                last_modified: now - 600,
                last_accessed: now,
                is_symlink: false,
                children: [
                  { name: "Homebrew Caches", path: `${args.path || ""}/Caches/Homebrew`, size: 15 * 1024 * 1024 * 1024, kind: "file", file_type: "system_cache", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Chrome GPU Cache", path: `${args.path || ""}/Caches/Chrome`, size: 12 * 1024 * 1024 * 1024, kind: "file", file_type: "system_cache", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                ]
              },
              {
                name: "Archives & DMGs",
                path: `${args.path || ""}/Archives`,
                size: 35 * 1024 * 1024 * 1024,
                kind: "directory",
                file_type: "archive",
                child_count: 2,
                last_modified: now - 86400 * 5,
                last_accessed: now,
                is_symlink: false,
                children: [
                  { name: "macOS_15_Sequoia.dmg", path: `${args.path || ""}/Archives/macOS_15_Sequoia.dmg`, size: 16 * 1024 * 1024 * 1024, kind: "file", file_type: "archive", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                  { name: "Ubuntu_24_Server.iso", path: `${args.path || ""}/Archives/Ubuntu_24_Server.iso`, size: 3 * 1024 * 1024 * 1024, kind: "file", file_type: "archive", child_count: 0, last_modified: null, last_accessed: null, is_symlink: false, children: null },
                ]
              }
            ]
          };
          return root;
        }

        case "find_large_files": {
          const now = Math.floor(Date.now() / 1000);
          const list: LargeFile[] = [
            { path: "/Users/demo/Downloads/macOS_15_Sequoia_Installer.dmg", size: 16_800_000_000, category: "archive", last_accessed: now - 86400 * 45, last_modified: now - 86400 * 45 },
            { path: "/Users/demo/Videos/Render_Output_Final_4K.mov", size: 12_400_000_000, category: "video", last_accessed: now - 86400 * 12, last_modified: now - 86400 * 12 },
            { path: "/Users/demo/VirtualBox/UbuntuVM/disk.vdi", size: 9_200_000_000, category: "virtualization", last_accessed: now - 86400 * 30, last_modified: now - 86400 * 30 },
            { path: "/Users/demo/Documents/ML_Model_Weights.bin", size: 5_100_000_000, category: "other", last_accessed: now - 86400 * 5, last_modified: now - 86400 * 5 },
          ];
          return list;
        }

        case "find_duplicates": {
          const dupes: DuplicateGroup[] = [
            {
              hash: "xxh3_89abc",
              size: 2_400_000_000,
              wasted_space: 2_400_000_000,
              files: [
                "/Users/demo/Downloads/Camera_Archive_May2026.zip",
                "/Users/demo/Backup/Camera_Archive_May2026_copy.zip"
              ]
            },
            {
              hash: "xxh3_ef123",
              size: 1_100_000_000,
              wasted_space: 2_200_000_000,
              files: [
                "/Users/demo/Desktop/B-Roll_Drone_Sunset.mp4",
                "/Users/demo/Movies/B-Roll_Drone_Sunset.mp4",
                "/Users/demo/Pictures/Exports/B-Roll_Drone_Sunset.mp4"
              ]
            }
          ];
          return dupes;
        }

        case "get_app_caches": {
          const caches: CacheEntry[] = [
            { app_name: "Xcode DerivedData", path: "/Users/demo/Library/Developer/Xcode/DerivedData", size: 18_400_000_000, is_safe_to_delete: true },
            { app_name: "Homebrew Caches", path: "/Users/demo/Library/Caches/Homebrew", size: 3_150_000_000, is_safe_to_delete: true },
            { app_name: "Google Chrome Cache", path: "/Users/demo/Library/Caches/Google/Chrome", size: 1_850_000_000, is_safe_to_delete: true },
            { app_name: "Slack Cache", path: "/Users/demo/Library/Caches/com.tinyspeck.slackmacgap", size: 980_000_000, is_safe_to_delete: true },
          ];
          return caches;
        }

        case "get_snapshots": {
          const snaps: SnapshotInfo[] = [
            { name: "com.apple.TimeMachine.2026-09-10-143022.local", date: "2026-09-10 14:30:22", size_bytes: 4_200_000_000 },
            { name: "com.apple.TimeMachine.2026-09-11-091500.local", date: "2026-09-11 09:15:00", size_bytes: 1_850_000_000 },
          ];
          return snaps;
        }

        case "get_old_downloads": {
          const now = Math.floor(Date.now() / 1000);
          const dl: LargeFile[] = [
            { path: "/Users/demo/Downloads/macOS_15_Sequoia_Installer.dmg", size: 16_800_000_000, category: "archive", last_accessed: now - 86400 * 95, last_modified: now - 86400 * 95 },
            { path: "/Users/demo/Downloads/Blender_4.2.0_macOS.dmg", size: 380_000_000, category: "archive", last_accessed: now - 86400 * 110, last_modified: now - 86400 * 110 },
            { path: "/Users/demo/Downloads/Rust_Toolchain_Archive.tar.gz", size: 210_000_000, category: "archive", last_accessed: now - 86400 * 125, last_modified: now - 86400 * 125 },
          ];
          return dl;
        }

        case "clean_camera_ghost_files": {
          const result: GhostCleanResult = {
            files_removed: 14,
  directories_removed: 2,
            failed_removals: 0,
            bytes_freed: 58_400_000,
            cleaned_paths: [
              `${args.mountPoint || "/Volumes/CAMERA_SD"}/._DCIM`,
              `${args.mountPoint || "/Volumes/CAMERA_SD"}/.DS_Store`,
              `${args.mountPoint || "/Volumes/CAMERA_SD"}/DCIM/100MSDCF/._DSC04891.ARW`,
              `${args.mountPoint || "/Volumes/CAMERA_SD"}/DCIM/100MSDCF/._DSC04892.ARW`,
              `${args.mountPoint || "/Volumes/CAMERA_SD"}/.Spotlight-V100/Store.db`,
            ]
          };
          return result;
        }

        case "probe_latency_jitter": {
          const result: LatencyJitterResult = {
            p50_ms: 1.84,
            p95_ms: 3.42,
            p99_ms: 5.12,
            min_ms: 1.12,
            max_ms: 6.20,
            mean_ms: 2.10,
            std_dev_ms: 0.88,
            jitter_ratio: 2.78,
            samples_count: 40,
            rating: "Low Jitter (Tight ISPP Distribution)",
            explanation: "Tunnel oxide lattice is healthy with minimal trapped electron noise. Flash cells require few ISPP voltage increment retries.",
            research_citation: "USENIX FAST '12 (Cai, Mutlu et al.): 'Flash Correct-and-Refresh: Retention-Aware Error Management for NAND Flash Memory'",
          };
          return result;
        }

        case "probe_ftl_pumping": {
          const result: FtlPumpingResult = {
            cycles_tested: args.cycles || 25,
            block_size_bytes: 2097152,
            initial_speed_mb_s: 36.8,
            final_speed_mb_s: 34.2,
            average_speed_mb_s: 35.4,
            speed_retention_pct: 92.9,
            cycle_speeds: [36.8, 36.2, 35.9, 35.5, 35.2, 34.8, 34.6, 34.9, 34.5, 34.4, 34.2],
            cycle_latencies_ms: [54.3, 55.2, 55.7, 56.3, 56.8, 57.4, 57.8, 57.3, 58.0, 58.1, 58.5],
            wear_leveling_tier: "Global Static Wear-Leveling",
            verdict: "High-grade controller actively remaps hot blocks to cold blocks across the entire flash array. No localized erase thrashing detected.",
            bunnie_huang_notes: "30C3 Bunnie Huang analysis: Controller employs dynamic pool allocation. Repeated writes to the same LBA are scattered across physical erase blocks.",
            research_citation: "IEEE Micro / Bunnie Huang & Sean Cross (30C3): 'On Hacking MicroSD Cards'",
          };
          return result;
        }

        case "probe_read_disturb": {
          const result: ReadDisturbResult = {
            read_cycles: 60,
            baseline_read_mb_s: 94.2,
            final_read_mb_s: 93.6,
            drift_pct: -0.64,
            soft_ecc_stress_detected: false,
            verdict: "Pass-through read pass gate voltage is stable. Neighbor cell threshold voltages exhibit negligible drift.",
            research_citation: "CMU SAFARI Tech Report (Cai & Mutlu): 'Read Disturb Errors in NAND Flash Memory'",
          };
          return result;
        }

        case "verify_flash_integrity": {
          const result: FlashIntegrityResult = {
            passed: true,
            tested_mb: args.testSizeMb || 32,
            corrupted_mb: 0,
            message: "Physical memory cells verified with bit-for-bit hardware pass. Flash controller and storage sectors are authentic and healthy."
          };
          return result;
        }

        case "start_continuous_stress_test": {
          stressTestRunning = true;
          mockElapsed = 0;
          mockTotalWritten = 0;
          if (mockStressInterval) clearInterval(mockStressInterval);

          mockStressInterval = setInterval(() => {
            if (!stressTestRunning) {
              clearInterval(mockStressInterval);
              return;
            }
            mockElapsed += 1;
            const isSeq = mockElapsed % 4 !== 0;
            const chunkSize = isSeq ? (mockElapsed % 8 === 0 ? 64 * 1024 * 1024 : 16 * 1024 * 1024) : 4096;
            mockTotalWritten += chunkSize;
            const speed = isSeq ? 78.5 + Math.sin(mockElapsed) * 6.5 : 3.8 + Math.cos(mockElapsed) * 1.2;
            const latency = isSeq ? 8.2 + Math.random() * 4 : 1.1 + Math.random() * 2;

            const sample = {
              timestamp_ms: Date.now(),
              elapsed_secs: mockElapsed,
              round_number: Math.floor(mockElapsed / 10) + 1,
              phase: isSeq
                ? chunkSize > 30000000
                  ? "Sequential Write 64 MB (8K Cinema)"
                  : "Sequential Write 16 MB (4K UHD)"
                : "Random Write 4 KB (IOPS & FTL Torture)",
              chunk_size_bytes: chunkSize,
              chunk_size_label: isSeq ? "16 MB (4K UHD)" : "4 KB Random",
              instant_mb_s: speed,
              avg_mb_s: 72.4,
              min_mb_s: 34.2,
              max_mb_s: 89.1,
              latency_ms: latency,
              max_latency_ms: 14.5,
              iops: isSeq ? null : 1000 / (latency / 1000),
              total_bytes_written: mockTotalWritten,
              total_bytes_verified: Math.floor(mockTotalWritten / 2),
              corrupt_bytes: 0,
              buffer_dropouts_count: 0,
            };
            lastMockSample = sample;
            emitEvent("stress-test-point", sample);

            if (args.config?.duration_seconds && mockElapsed >= args.config.duration_seconds) {
              stressTestRunning = false;
              clearInterval(mockStressInterval);
              const summary = {
                mount_point: args.mountPoint,
                total_duration_secs: mockElapsed,
                total_bytes_written: mockTotalWritten,
                total_bytes_verified: Math.floor(mockTotalWritten / 2),
                peak_seq_write_mb_s: 89.1,
                sustained_seq_write_mb_s: 76.5,
                min_instant_write_mb_s: 34.2,
                peak_random_iops: 2450,
                p99_latency_ms: 12.8,
                max_latency_ms: 18.2,
                thermal_throttling_detected: false,
                speed_degradation_pct: 1.8,
                buffer_dropouts: 0,
                corruption_detected: false,
                corrupt_bytes: 0,
                certification_badge: "Certified: 6K Video Ready (V60 Rating)",
                recommendation:
                  "Solid sustained write speed exceeding 60 MB/s without frame buffer dropouts. Fully certified for 6K and 4K 120fps video recording.",
              };
              lastMockSummary = summary;
              emitEvent("stress-test-complete", summary);
            }
          }, 800);

          return "Continuous stress test started (Mock)";
        }

        case "stop_continuous_stress_test": {
          stressTestRunning = false;
          if (mockStressInterval) clearInterval(mockStressInterval);
          return true;
        }

        case "get_stress_test_status": {
          return {
            is_running: stressTestRunning,
            mount_point: args?.mountPoint ?? null,
            current_sample: lastMockSample,
            summary: lastMockSummary,
          };
        }

        case "plugin:event|listen": {
          const eventName = args.event;
          const handlerId = args.handler;
          if (!eventListeners.has(eventName)) {
            eventListeners.set(eventName, new Set());
          }
          eventListeners.get(eventName)!.add(handlerId);
          return handlerId;
        }

        case "plugin:event|unlisten": {
          const eventName = args.event;
          const handlerId = args.handlerId;
          eventListeners.get(eventName)?.delete(handlerId);
          callbacks.delete(handlerId);
          return null;
        }

        case "get_jev_status": {
          const status: JevStatus = {
            has_key: mockHasKey,
            key_preview: mockHasKey ? "••••••••" : null,
            endpoint: "https://api.typesafe.ai/v1/systemone",
            provider_id: "jev_system_one",
            provider_name: "TypeSafe JEV System One",
            endpoint_url: "https://api.typesafe.ai/v1/systemone",
            is_offline_only: !mockHasKey,
          };
          return status;
        }

        case "save_jev_key": {
          const rawKey = typeof args?.key === "string" ? args.key.trim() : "";
          if (!rawKey) {
            throw "JEV API Key cannot be blank";
          }
          mockHasKey = true;
          const status: JevStatus = {
            has_key: true,
            key_preview: "••••••••",
            endpoint: "https://api.typesafe.ai/v1/systemone",
            provider_id: "jev_system_one",
            provider_name: "TypeSafe JEV System One",
            endpoint_url: "https://api.typesafe.ai/v1/systemone",
            is_offline_only: false,
          };
          return status;
        }

        case "remove_jev_key": {
          mockHasKey = false;
          return null;
        }

        case "get_advisor_telemetry_log":
          return structuredClone(mockTelemetryLog);
        case "clear_advisor_telemetry_log":
          mockTelemetryLog = [];
          return null;
        case "evaluate_drive_with_jev": {
          const telemetry = args?.telemetry ?? {};
          const wear = Number(telemetry.wear_percentage ?? 0);
          const temp = Number(telemetry.temperature_c ?? 33);
          const errors = Number(telemetry.read_errors ?? 0);
          const isCritical = errors >= 50 || wear >= 90 || temp >= 70;
          const isAdvisory = !isCritical && (errors > 0 || wear >= 75 || temp >= 55);
          const verdict: JevTriageVerdict = {
            safe_to_operate: !isCritical,
            risk_tier: isCritical ? "critical" : isAdvisory ? "advisory" : "optimal",
            recommended_cluster_kb: String(telemetry.filesystem || "").toLowerCase().includes("exfat")
              ? 128
              : 4,
            plain_analysis: isCritical
              ? "CRITICAL SILICON ALERT (Mock): Threshold exceeded — back up immediately before write workloads."
              : isAdvisory
                ? "ADVISORY NOTIFICATION (Mock): Elevated telemetry markers detected; monitor flash health."
                : "OPTIMAL SILICON HEALTH (Mock): Telemetry confirms nominal flash controller integrity and safe thermal margins.",
            confidence: 0.96,
            source: mockHasKey ? "JEV System One" : "Local Silicon Heuristics",
          };
          const remote = mockHasKey;
          mockTelemetryLog.length = Math.min(mockTelemetryLog.length, 49);
          mockTelemetryLog.unshift({
            id: nextTelemetryId++,
            timestamp: new Date().toISOString(),
            provider_id: remote ? "typesafe" : "local",
            provider_name: verdict.source + " (browser simulation)",
            mode: remote ? "remote_byok" : "local_offline",
            endpoint_url: remote ? "https://api.typesafe.ai/v1/systemone" : "local://advisor",
            auth_header_redacted: remote,
            redacted_fields: remote ? ["volume_name"] : [],
            request_json: remote ? { ...telemetry, volume_name: "[REDACTED]" } : { ...telemetry },
            response_json: { ...verdict },
            http_status: remote ? 200 : null,
            latency_ms: remote ? 142 : 1,
            success: true,
          });
          return verdict;
        }

        case "get_security_audit_report": {
          const report: SecurityAuditReport = {
            overall_security_score: 100,
            security_grade: "A+ (Hardened Defense)",
            checks_passed: 8,
            checks_total: 8,
            timestamp_utc: new Date().toISOString(),
            checks: [
              {
                name: "System Root Protection Shield",
                category: "Filesystem Safety",
                passed: true,
                details: "Active: Protected system roots (/, /System, /Library, /usr, /bin, /etc) blacklisted from deletion.",
                severity: "info",
              },
              {
                name: "AppleScript Command Injection Defense",
                category: "Process Safety",
                passed: true,
                details: "Active: Finder automation uses parameterized 'on run argv' invocation.",
                severity: "info",
              },
              {
                name: "Device Node Sanitization",
                category: "Hardware I/O",
                passed: true,
                details: "Active: BSD device identifiers strictly validated against /dev/disk* pattern.",
                severity: "info",
              },
              {
                name: "Boot Drive Ghost Cleaning Barrier",
                category: "Volume Isolation",
                passed: true,
                details: "Active: Ghost file cleaning blocked on root '/' and system containers.",
                severity: "info",
              },
              {
                name: "Symlink Escape & Circular Loop Guard",
                category: "Scanner Integrity",
                passed: true,
                details: "Active: Directory scanner inspects symlink_metadata to prevent traversal loops.",
                severity: "info",
              },
              {
                name: "Tauri v2 IPC Capability Scoping",
                category: "Application Sandbox",
                passed: true,
                details: "Active: withGlobalTauri disabled; window capabilities scoped to main; shell:allow-open restricted to https://.",
                severity: "info",
              },
              {
                name: "Full Disk Access (FDA) Privacy Enclave",
                category: "macOS Privacy",
                passed: true,
                details: "Active: Reads block allocation and SMART counters without touching private user credentials.",
                severity: "info",
              },
              {
                name: "Memory Safety & RAII Temporary File Hygiene",
                category: "Memory Safety",
                passed: true,
                details: "Active: Pure Rust backend with RAII FileCleanupGuard cleanup.",
                severity: "info",
              },
            ],
          };
          return report;
        }

        default:
          console.warn(`[BrowserMock] Unhandled command: ${cmd}`);
          return null;
      }
    }
  };
}
