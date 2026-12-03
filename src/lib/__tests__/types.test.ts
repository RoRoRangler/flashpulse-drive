import { describe, it, expect } from "vitest";
import {
  formatBytes,
  evaluateFileSafety,
  evaluateHeavyweightSafety,
  type HeavyweightContainer,
} from "../types";

function makeContainer(path: string, name = "Cluster"): HeavyweightContainer {
  return {
    name,
    path,
    size: 1_000_000_000,
    child_count: 10,
    pctOfDrive: 10,
    icon: "📁",
    dominantCategory: "other",
    categoryBreakdown: [],
    topChildren: [],
  };
}

describe("formatBytes", () => {
  it("handles zero, negative, NaN, and Infinity safely", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(-1)).toBe("0 B");
    expect(formatBytes(-1024 * 1024)).toBe("0 B");
    expect(formatBytes(NaN)).toBe("0 B");
    expect(formatBytes(Infinity)).toBe("0 B");
    expect(formatBytes(-Infinity)).toBe("0 B");
  });

  it("handles sub-byte positive values without NaN or undefined", () => {
    expect(formatBytes(0.5)).toBe("< 1 B");
    expect(formatBytes(0.001)).toBe("< 1 B");
  });

  it("formats standard kilobyte and petabyte boundaries", () => {
    expect(formatBytes(1024)).toBe("1 KB");
    expect(formatBytes(1024 ** 5)).toBe("1 PB");
  });

  it("clamps unit index at 1024^6 so it never outputs undefined", () => {
    const result = formatBytes(1024 ** 6);
    expect(result).toBe("1024 PB");
    expect(result).not.toContain("undefined");
    expect(result).not.toContain("NaN");
  });
});

describe("evaluateFileSafety", () => {
  it("prioritizes protected/database files inside .cache over cache heuristics", () => {
    const res1 = evaluateFileSafety("/Users/demo/.cache/app/state.sqlite", "system_cache");
    expect(res1.tier).toBe("high_caution");

    const res2 = evaluateFileSafety(
      "/Users/demo/Library/Application Support/App/.cache/db.sqlite",
      "system_cache"
    );
    expect(res2.tier).toBe("high_caution");

    const res3 = evaluateFileSafety("/Users/demo/Library/Caches/myApp/data.db");
    expect(res3.tier).toBe("high_caution");
  });

  it("marks virtual disks, credentials, and personal/repo paths as high_caution", () => {
    expect(evaluateFileSafety("/Users/demo/VMs/linux.vmdk").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/VMs/linux.qcow2").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/Library/Keychains/login.keychain-db").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/certs/signing.p12").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/certs/server.pem").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/.ssh/id_ed25519").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/Documents/.cache/draft.tmp").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/Desktop/notes.txt").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/Photos/Library.photoslibrary/db").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/Mail/V10/mbox").tier).toBe("high_caution");
    expect(evaluateFileSafety("/Users/demo/Code/app/.git/objects/pack/a.idx").tier).toBe("high_caution");
  });

  it("classifies genuine caches and node_modules as safe_to_purge", () => {
    expect(evaluateFileSafety("/Users/demo/Library/Caches/foo.tmp").tier).toBe("safe_to_purge");
    expect(evaluateFileSafety("/Users/demo/Code/web/node_modules/lodash/index.js").tier).toBe(
      "safe_to_purge"
    );
    expect(evaluateFileSafety("/Users/demo/Library/Developer/Xcode/DerivedData/MyApp").tier).toBe(
      "safe_to_purge"
    );
  });
});

describe("evaluateHeavyweightSafety", () => {
  it("does NOT classify ~/Downloads or downloads folders as safe_to_purge", () => {
    const dl1 = evaluateHeavyweightSafety(makeContainer("/Users/demo/Downloads", "Downloads"));
    expect(dl1.tier).not.toBe("safe_to_purge");
    expect(dl1.tier).toBe("review_contents");

    const dl2 = evaluateHeavyweightSafety(makeContainer("~/Downloads", "Downloads"));
    expect(dl2.tier).not.toBe("safe_to_purge");
    expect(dl2.tier).toBe("review_contents");
  });

  it("classifies DerivedData as safe_to_purge", () => {
    const dd = evaluateHeavyweightSafety(
      makeContainer("/Users/demo/Library/Developer/Xcode/DerivedData", "DerivedData")
    );
    expect(dd.tier).toBe("safe_to_purge");
  });

  it("handles null and undefined input safely without throwing", () => {
    const resNull = evaluateHeavyweightSafety(null);
    const resUndef = evaluateHeavyweightSafety(undefined);
    expect(resNull.tier).toBe("review_contents");
    expect(resUndef.tier).toBe("review_contents");
  });
});
