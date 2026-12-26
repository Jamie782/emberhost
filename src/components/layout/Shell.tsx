import { Suspense, useEffect } from "react";
import { Sidebar } from "@/components/sidebar/Sidebar";
import { Skeletons } from "@/components/ui";
import { Overview } from "@/pages/Overview/Overview";
import { useApp } from "@/stores/app";
import { preloadable, preloadIdle } from "@/utils/preloadable";
import { ErrorBoundary } from "./ErrorBoundary";
import { WindowControls } from "./WindowControls";

const ServerPage = preloadable(() => import("@/pages/ServerDashboard/ServerPage"));
const SettingsPage = preloadable(() => import("@/pages/Settings/SettingsPage"));
const PlayPage = preloadable(() => import("@/pages/Play/PlayPage"));
const HelpPage = preloadable(() => import("@/pages/Help/HelpPage"));

export function Shell() {
  const route = useApp((s) => s.route);
  const prefs = useApp((s) => s.prefs);
  const width = prefs?.sidebar_collapsed ? 78 : (prefs?.sidebar_width ?? 300);
  const key = route.page === "server" ? `server-${route.id}` : route.page;
  useEffect(() => preloadIdle([ServerPage, SettingsPage, PlayPage, HelpPage]), []);
  return (
    <div className={`window ${prefs?.ambient_glow === false ? "" : "glow"}`} style={{ "--seam": `${width + 18}px` } as React.CSSProperties}>
      <Sidebar width={width} collapsed={!!prefs?.sidebar_collapsed} />
      <main className="panel main-panel">
        <div data-tauri-drag-region className="absolute inset-x-0 top-0 z-10 h-[42px]" />
        <WindowControls />
        {/* No fade-out: a page that is leaving must not take clicks meant for the next one. */}
        <div key={key} className="page-in h-full">
          <ErrorBoundary>
            <Suspense
              fallback={
                <div className="page">
                  <Skeletons rows={5} height={72} />
                </div>
              }
            >
              {route.page === "overview" && <Overview />}
              {route.page === "play" && <PlayPage />}
              {route.page === "settings" && <SettingsPage section={route.section} />}
              {route.page === "help" && <HelpPage topic={route.topic} />}
              {route.page === "server" && <ServerPage id={route.id} tab={route.tab} path={route.path} />}
            </Suspense>
          </ErrorBoundary>
        </div>
      </main>
    </div>
  );
}
