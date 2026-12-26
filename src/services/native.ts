import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isNative } from "./backend";

/** Thin wrappers, so the interface also renders in a plain browser during development. */
export const native = {
  openExternal: (url: string) => (isNative() ? openUrl(url) : Promise.resolve(void window.open(url, "_blank", "noopener"))),
  pickFile: async (title: string, extensions?: string[]) =>
    isNative() ? ((await open({ title, multiple: false, filters: extensions && [{ name: extensions.join(", "), extensions }] })) as string | null) : null,
  pickFiles: async (title: string, extensions?: string[]) =>
    isNative() ? ((await open({ title, multiple: true, filters: extensions && [{ name: extensions.join(", "), extensions }] })) as string[] | null) : null,
  pickFolder: async (title: string) => (isNative() ? ((await open({ title, directory: true })) as string | null) : null),
  saveFile: async (title: string, defaultPath: string) => (isNative() ? save({ title, defaultPath }) : null),
  minimise: () => isNative() && getCurrentWindow().minimize(),
  toggleMaximise: () => isNative() && getCurrentWindow().toggleMaximize(),
  close: () => isNative() && getCurrentWindow().close(),
  toggleFullscreen: async () => {
    if (!isNative()) return;
    const w = getCurrentWindow();
    await w.setFullscreen(!(await w.isFullscreen()));
  },
  onDrop: async (h: { over: (yes: boolean) => void; drop: (paths: string[]) => void }) => {
    if (!isNative()) return () => {};
    return getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === "drop") h.drop(p.paths);
      h.over(p.type === "enter" || p.type === "over");
    });
  },
};

export const isMac = navigator.userAgent.includes("Mac");
export const modKey = isMac ? "⌘" : "Ctrl";
