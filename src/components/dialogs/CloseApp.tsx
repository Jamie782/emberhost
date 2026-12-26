import { Loader2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button, Modal } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { openDialog } from "@/stores/app";
import { plural } from "@/utils/format";

export function CloseApp({ live, auto }: { live: number; auto: boolean }) {
  const [stopping, setStopping] = useState(false);
  const [left, setLeft] = useState<string[]>([]);
  const started = useRef(false);
  const close = () => openDialog(null);
  const stop = useCallback(async () => {
    setStopping(true);
    setLeft([]);
    // On success the application exits, so anything returned is still running.
    setLeft((await attempt("The servers could not be stopped", api.stopAllAndQuit)) ?? []);
    setStopping(false);
  }, []);
  useEffect(() => {
    if (auto && !started.current) {
      started.current = true;
      void stop();
    }
  }, [auto, stop]);
  if (stopping)
    return (
      <Modal title="Stopping your servers" onClose={close} locked width={440}>
        <p className="flex items-center gap-3 text-fg2">
          <Loader2 size={18} className="animate-spin" /> Worlds are being saved. EmberHost quits when this is done.
        </p>
      </Modal>
    );
  return (
    <Modal title={left.length ? "Some servers are still running" : `${plural(live, "server")} still running`} onClose={close} width={510}>
      <p className="text-fg2">
        {left.length
          ? `${left.join(", ")} did not stop in time. Wait a little and try again, or end the process from the server's menu.`
          : "Players stay connected if you keep EmberHost in the tray. Quitting saves and stops every server first."}
      </p>
      <div className="mt-6 flex justify-end gap-[10px]">
        <Button onClick={close}>Cancel</Button>
        <Button onClick={() => void stop()}>Stop all and quit</Button>
        <Button variant="primary" data-focus onClick={() => (close(), void attempt("The window could not be hidden", api.hideToTray))}>
          Keep running in tray
        </Button>
      </div>
    </Modal>
  );
}
