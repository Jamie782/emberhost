import { Suspense, lazy } from "react";
import { Shell } from "@/components/layout/Shell";
import { ConfirmHost, MenuHost, Toasts } from "@/components/ui/Overlays";
import { useAppearance } from "@/hooks/useAppearance";
import { useBackend } from "@/hooks/useBackend";
import { useShortcuts } from "@/hooks/useShortcuts";
import { useApp } from "@/stores/app";

const Dialogs = lazy(() => import("@/components/dialogs/Dialogs"));
const Palette = lazy(() => import("@/components/dialogs/Palette"));

export function App() {
  useBackend();
  useAppearance();
  useShortcuts();
  const dialog = useApp((s) => s.dialog);
  const palette = useApp((s) => s.palette);
  return (
    <>
      <Shell />
      <Suspense>
        {dialog && <Dialogs dialog={dialog} />}
        {palette && <Palette />}
      </Suspense>
      <ConfirmHost />
      <MenuHost />
      <Toasts />
    </>
  );
}
