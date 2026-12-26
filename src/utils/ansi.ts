export interface Span {
  text: string;
  color?: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
}

const MC: Record<string, string> = {
  "0": "#5a5a66", "1": "#5b6fd6", "2": "#3fa35b", "3": "#3ca6a6", "4": "#c9474f", "5": "#b06bd0", "6": "#e0a24a", "7": "#b4b4bd",
  "8": "#85858f", "9": "#7f95f0", a: "#6bcc91", b: "#6fd3dc", c: "#f28b8b", d: "#e79ae0", e: "#ecd576", f: "var(--text)",
};
const SGR: Record<number, string> = {
  30: MC["0"], 31: MC["4"], 32: MC["2"], 33: MC["6"], 34: MC["1"], 35: MC["5"], 36: MC["3"], 37: MC["7"],
  90: MC["8"], 91: MC.c, 92: MC.a, 93: MC.e, 94: MC["9"], 95: MC.d, 96: MC.b, 97: MC.f,
};

/** Turn ANSI escapes and § codes into styled spans; other escapes are dropped. */
export function parseAnsi(input: string): Span[] {
  const out: Span[] = [];
  let style: Omit<Span, "text"> = {};
  // eslint-disable-next-line no-control-regex
  const re = /\x1b\[([0-9;?]*)([A-Za-z])|§([0-9a-fk-orx])/gi;
  let last = 0;
  const push = (text: string) => text && out.push({ text, ...style });
  for (let m = re.exec(input); m; m = re.exec(input)) {
    push(input.slice(last, m.index));
    last = re.lastIndex;
    if (m[3]) {
      const c = m[3].toLowerCase();
      if (MC[c]) style = { color: MC[c] };
      else if (c === "l") style = { ...style, bold: true };
      else if (c === "o") style = { ...style, italic: true };
      else if (c === "n") style = { ...style, underline: true };
      else if (c === "r") style = {};
    } else if (m[2] === "m") {
      const p = (m[1] || "0").split(";").map(Number);
      for (let i = 0; i < p.length; i++) {
        const n = p[i];
        if (n === 0) style = {};
        else if (n === 1) style = { ...style, bold: true };
        else if (n === 3) style = { ...style, italic: true };
        else if (n === 4) style = { ...style, underline: true };
        else if (n === 39) style = { ...style, color: undefined };
        else if (n === 38 && p[i + 1] === 2) {
          style = { ...style, color: `rgb(${p[i + 2] || 0} ${p[i + 3] || 0} ${p[i + 4] || 0})` };
          i += 4;
        } else if (n === 38 && p[i + 1] === 5) i += 2;
        else if (SGR[n]) style = { ...style, color: SGR[n] };
      }
    }
  }
  push(input.slice(last));
  return out;
}

export const stripAnsi = (s: string) => parseAnsi(s).map((p) => p.text).join("");

export type Level = "error" | "warn" | "info";
export function levelOf(plain: string, stream: string): Level {
  const head = plain.slice(0, 80);
  if (/[/ [](ERROR|FATAL|SEVERE)\]/.test(head) || /^\s*(Exception in|Caused by:|java\.\S+(Exception|Error))/.test(plain)) return "error";
  if (/[/ []WARN(ING)?\]/.test(head)) return "warn";
  return stream === "stderr" && !/INFO\]/.test(head) && plain.trim() ? "warn" : "info";
}
