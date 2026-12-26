import { closeBrackets } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { json } from "@codemirror/lang-json";
import { yaml } from "@codemirror/lang-yaml";
import { bracketMatching, HighlightStyle, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { properties } from "@codemirror/legacy-modes/mode/properties";
import { toml } from "@codemirror/legacy-modes/mode/toml";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { EditorState } from "@codemirror/state";
import { drawSelection, EditorView, highlightActiveLine, highlightActiveLineGutter, keymap, lineNumbers } from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { useEffect, useRef } from "react";

const theme = EditorView.theme({
  "&": { backgroundColor: "transparent", color: "var(--text)" },
  ".cm-scroller": { fontFamily: "var(--mono)", lineHeight: "1.6" },
  ".cm-gutters": { backgroundColor: "transparent", color: "var(--text-3)", border: "none", paddingLeft: "8px" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--nav)" },
  ".cm-cursor": { borderLeftColor: "var(--text)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": { backgroundColor: "color-mix(in oklab, var(--accent) 38%, transparent) !important" },
  ".cm-panels": { backgroundColor: "var(--elevated)", color: "var(--text)", borderColor: "var(--border-soft) !important" },
  ".cm-panel.cm-search": { padding: "9px 12px", fontFamily: "var(--font)" },
  ".cm-textfield": { backgroundColor: "var(--input)", border: "1px solid var(--border-soft)", borderRadius: "8px", padding: "4px 8px" },
  ".cm-button": { backgroundColor: "var(--button)", backgroundImage: "none", border: "1px solid var(--border-soft)", borderRadius: "8px", color: "var(--text)" },
  ".cm-searchMatch": { backgroundColor: "color-mix(in oklab, var(--warning) 30%, transparent)" },
});
const colours = HighlightStyle.define([
  { tag: [t.propertyName, t.definition(t.variableName), t.definition(t.propertyName), t.attributeName], color: "var(--info)" },
  { tag: [t.string, t.special(t.string)], color: "var(--success)" },
  { tag: [t.number, t.bool, t.null, t.atom, t.keyword], color: "var(--warning)" },
  { tag: [t.comment, t.meta], color: "var(--text-3)", fontStyle: "italic" },
  { tag: t.heading, color: "var(--error)" },
]);

function language(name: string) {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  if (["json", "json5", "mcmeta"].includes(ext)) return json();
  if (["yml", "yaml"].includes(ext)) return yaml();
  if (ext === "toml") return StreamLanguage.define(toml);
  if (["properties", "cfg", "conf", "ini"].includes(ext)) return StreamLanguage.define(properties);
  return [];
}

export function Editor({ name, value, onChange }: { name: string; value: string; onChange: (text: string) => void }) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  const change = useRef(onChange);
  useEffect(() => {
    change.current = onChange;
  }, [onChange]);
  useEffect(() => {
    const v = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc: value,
        extensions: [
          lineNumbers(),
          history(),
          drawSelection(),
          bracketMatching(),
          closeBrackets(),
          highlightActiveLine(),
          highlightActiveLineGutter(),
          highlightSelectionMatches(),
          search({ top: true }),
          keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
          language(name),
          syntaxHighlighting(colours),
          theme,
          EditorView.updateListener.of((u) => u.docChanged && change.current(u.state.doc.toString())),
        ],
      }),
    });
    view.current = v;
    v.focus();
    return () => v.destroy();
    // The editor owns its text after mounting; a new file mounts a new editor.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [name]);
  useEffect(() => {
    const v = view.current;
    if (v && v.state.doc.toString() !== value) v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: value } });
  }, [value]);
  return <div ref={host} className="h-full min-h-0 select-text" />;
}
