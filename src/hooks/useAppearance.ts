import { useEffect } from "react";
import { useApp } from "@/stores/app";

/** Reflect appearance preferences on the document. */
export function useAppearance() {
  const p = useApp((s) => s.prefs);
  useEffect(() => {
    if (!p) return;
    const root = document.documentElement;
    const light = window.matchMedia("(prefers-color-scheme: light)");
    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    const apply = () => {
      root.dataset.theme = p.theme === "system" ? (light.matches ? "light" : "dark") : p.theme;
      root.dataset.motion = p.reduce_motion || still.matches ? "reduced" : "full";
      root.style.setProperty("--accent", p.accent);
      root.style.zoom = String(p.ui_scale / 100);
      root.classList.toggle("compact", p.compact);
    };
    apply();
    light.addEventListener("change", apply);
    still.addEventListener("change", apply);
    return () => {
      light.removeEventListener("change", apply);
      still.removeEventListener("change", apply);
    };
  }, [p]);
}
