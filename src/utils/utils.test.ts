import { describe, expect, it } from "vitest";
import { levelOf, parseAnsi, stripAnsi } from "./ansi";
import { bytes, duration, memory } from "./format";
import { mergeLines } from "./console";
import { groupVersions, lineOf } from "./versions";

describe("format", () => {
  it("memory", () => expect([768, 1024, 1536, 18432].map(memory)).toEqual(["768 MB", "1 GB", "1.5 GB", "18 GB"]));
  it("bytes", () => expect([12, 2048, 5 * 1024 ** 3].map(bytes)).toEqual(["12 B", "2 KB", "5 GB"]));
  it("duration", () => expect([5, 65, 3700, 90000].map(duration)).toEqual(["5s", "1m 5s", "1h 1m", "1d 1h"]));
});

describe("console text", () => {
  it("keeps text and applies colours", () => {
    const s = parseAnsi("a\x1b[31mred\x1b[0m §aok§r end");
    expect(s.map((x) => x.text).join("")).toBe("ared ok end");
    expect(s[1].color).toBeTruthy();
    expect(s.at(-1)?.color).toBeUndefined();
  });
  it("reads true colour without treating components as styles", () => expect(parseAnsi("\x1b[38;2;1;4;3mx")[0]).toEqual({ text: "x", color: "rgb(1 4 3)" }));
  it("drops cursor movement", () => expect(stripAnsi("\x1b[2K\x1b[1Gx")).toBe("x"));
  it("levels", () => {
    expect(levelOf("[12:00:00 ERROR]: x", "stdout")).toBe("error");
    expect(levelOf("[12:00:00] [Server thread/WARN]: x", "stdout")).toBe("warn");
    expect(levelOf("\tat a.b.c", "stdout")).toBe("info");
  });
});

describe("mergeLines", () => {
  const l = (seq: number) => ({ seq, time: 0, stream: "stdout" as const, text: String(seq) });
  it("drops what a snapshot already had and stays bounded", () => {
    expect(mergeLines([l(1), l(2)], [l(2), l(3)]).map((x) => x.seq)).toEqual([1, 2, 3]);
    expect(mergeLines([l(1), l(2)], [l(3)], 2).map((x) => x.seq)).toEqual([2, 3]);
  });
});

describe("versions", () => {
  it("finds the release line", () =>
    expect(["1.21.11", "26.4", "26.1-snapshot-3", "1.21.9-rc1", "25w14a", "3.4.0-SNAPSHOT", "3D Shareware v1.34"].map(lineOf)).toEqual(["1.21", "26.4", "26.1", "1.21", "Snapshots 2025", "3.4", "Other"]));
  it("keeps order, also when a line is interrupted", () => {
    const v = ["1.21.1", "24w40a", "1.21", "1.20.6"].map((id) => ({ id, stable: true, released: null }));
    expect(groupVersions(v).map((l) => [l.name, l.versions.length])).toEqual([["1.21", 2], ["Snapshots 2024", 1], ["1.20", 1]]);
  });
});
