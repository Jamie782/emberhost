import type { AppInfo } from "@/types";

/** Only facts about the app and machine: no names, paths or addresses. */
export const diagnostics = (i: AppInfo) =>
  [
    `EmberHost ${i.version} (${i.target}${i.debug ? ", development" : ""})`,
    `System: ${i.system.os} ${i.system.arch}, ${i.system.cpus} processors`,
    `Memory: ${i.system.total_memory_mb} MB total, ${i.system.available_memory_mb} MB free, ${i.system.budget_mb} MB limit`,
  ].join("\n");
