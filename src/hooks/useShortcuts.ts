import { useEffect } from "react";
import { savePrefs } from "@/services/actions";
import { native } from "@/services/native";
import { navigate, openDialog, useApp } from "@/stores/app";

/** Global shortcuts. Ctrl/Cmd+S and Ctrl/Cmd+F are also sent to the open page. */
export function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "F11") {
        e.preventDefault();
        void native.toggleFullscreen();
        return;
      }
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
      const s = useApp.getState();
      const blocked = !!s.dialog || !!s.confirm;
      const run: Record<string, () => void> = {
        n: () => openDialog({ kind: "create" }),
        ",": () => void navigate({ page: "settings" }),
        k: () => useApp.setState({ palette: !s.palette }),
        b: () => void savePrefs({ sidebar_collapsed: !s.prefs?.sidebar_collapsed }),
        s: () => window.dispatchEvent(new Event("ember:save")),
        f: () => {
          const field = document.querySelector<HTMLInputElement>("[data-search]");
          if (field) {
            field.focus();
            field.select();
          } else useApp.setState({ palette: true });
        },
      };
      const f = run[e.key.toLowerCase()];
      // The text editor has its own find.
      if (!f || (e.key === "f" && (e.target as HTMLElement).closest?.(".cm-editor"))) return;
      e.preventDefault();
      if (!blocked) f();
    };
    // Also stops WebView2 from reloading or printing the interface.
    const guard = (e: KeyboardEvent) => {
      if (!import.meta.env.DEV && (e.key === "F5" || ((e.ctrlKey || e.metaKey) && ["r", "p"].includes(e.key.toLowerCase())))) e.preventDefault();
    };
    const noMenu = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest("input, textarea, .selectable, .cm-editor, .console")) e.preventDefault();
    };
    window.addEventListener("keydown", guard);
    window.addEventListener("keydown", onKey);
    window.addEventListener("contextmenu", noMenu);
    return () => {
      window.removeEventListener("keydown", guard);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("contextmenu", noMenu);
    };
  }, []);
}

/** Subscribe to Ctrl/Cmd+S while a page is open. */
export function useSave(save: () => void) {
  useEffect(() => {
    window.addEventListener("ember:save", save);
    return () => window.removeEventListener("ember:save", save);
  }, [save]);
}
