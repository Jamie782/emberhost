import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface AppError {
  code: string;
  message: string;
}

export interface Backend {
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  listen<T>(event: string, handler: (payload: T) => void): Promise<() => void>;
}

let current: Backend = {
  invoke: (command, args) => invoke(command, args),
  listen: (event, handler) => listen(event, (e) => handler(e.payload as never)),
};

/** Used by the development-only demo to stand in for the native side. */
export function setBackend(b: Backend) {
  current = b;
}

export const isNative = () => "__TAURI_INTERNALS__" in window;

export function toError(e: unknown): AppError {
  if (e && typeof e === "object" && "message" in e) {
    const { code, message } = e as Partial<AppError>;
    return { code: typeof code === "string" ? code : "error", message: String(message) };
  }
  return { code: "error", message: String(e) };
}

export const call = <T>(command: string, args?: Record<string, unknown>) => current.invoke<T>(command, args);
export const on = <T>(event: string, handler: (payload: T) => void) => current.listen<T>(event, handler);
