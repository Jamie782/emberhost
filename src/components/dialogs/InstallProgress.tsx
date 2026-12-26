import { AlertCircle, Check, Loader2, Play } from "lucide-react";
import { Button, Modal, Progress } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, startServer } from "@/services/actions";
import { openDialog, openServer, useApp, useServer } from "@/stores/app";
import type { Progress as P } from "@/types";
import { bytes } from "@/utils/format";

const STEPS: [P["step"], string][] = [
  ["directory", "Creating the server folder"],
  ["java", "Checking Java"],
  ["download", "Downloading the server"],
  ["verify", "Verifying the download"],
  ["dependencies", "Installing dependencies"],
  ["configuration", "Preparing the configuration"],
  ["finish", "Finishing setup"],
];

export function InstallProgress({ id }: { id: string }) {
  const s = useServer(id);
  const p = useApp((st) => st.progress[id]);
  const close = () => openDialog(null);
  if (!s) return null;
  // After a restart there is no event to go by, only the stored state.
  const state = p?.state ?? (s.status === "failed" ? "failed" : s.launch && s.status !== "updating" ? "done" : "running");
  const at = p ? STEPS.findIndex(([k]) => k === p.step) : -1;
  const failed = state === "failed" || state === "cancelled";
  const updating = !!s.launch && state !== "done";
  const title = state === "done" ? `${s.name} is ready` : failed ? (state === "cancelled" ? "Installation cancelled" : "Installation stopped") : updating ? `Updating ${s.name}` : `Installing ${s.name}`;

  const footer =
    state === "done" ? (
      <>
        <Button onClick={() => (close(), void openServer(id))}>Open server</Button>
        <Button variant="primary" icon={<Play size={15} />} onClick={() => (close(), void openServer(id, "console"), void startServer(id))}>
          Start server
        </Button>
      </>
    ) : failed ? (
      <>
        <Button onClick={close}>Close</Button>
        {!s.launch && (
          <Button variant="primary" onClick={() => void attempt("The installation did not restart", () => api.retryInstall(id))}>
            Try again
          </Button>
        )}
      </>
    ) : (
      <>
        <Button onClick={() => void api.cancelJob(id)}>Cancel</Button>
        <Button onClick={close}>Continue in background</Button>
      </>
    );

  return (
    <Modal title={title} onClose={close} footer={footer} width={500}>
      <ol className="flex flex-col gap-[3px]">
        {STEPS.map(([key, label], i) => {
          const done = state === "done" || i < at;
          const now = i === at && state !== "done";
          return (
            <li key={key} className="flex min-h-[40px] items-start gap-[13px] py-[6px]" aria-current={now ? "step" : undefined}>
              <span className="mt-[2px] grid h-[21px] w-[21px] flex-none place-items-center">
                {done ? (
                  <Check size={18} className="text-success" strokeWidth={2.4} />
                ) : now && failed ? (
                  <AlertCircle size={18} className="text-error" />
                ) : now ? (
                  <Loader2 size={18} className="animate-spin text-fg2" />
                ) : (
                  <span className="h-[7px] w-[7px] rounded-[2px] bg-hover" />
                )}
              </span>
              <div className="min-w-0 flex-1">
                <div className={done || now ? "" : "text-fg3"}>{label}</div>
                {now && !failed && p?.detail && <div className="truncate text-[13px] text-fg3">{p.detail}</div>}
                {now && !failed && (p?.done ?? 0) > 0 && (
                  <div className="mt-[7px] flex items-center gap-3">
                    <div className="flex-1">
                      <Progress label={label} value={p?.total ? p.done / p.total : null} />
                    </div>
                    <span className="tnum text-[13px] text-fg2">
                      {bytes(p!.done)}
                      {p?.total ? ` of ${bytes(p.total)}` : ""}
                    </span>
                  </div>
                )}
              </div>
            </li>
          );
        })}
      </ol>
      {state === "failed" && (
        <p className="solo selectable mt-3 border px-4 py-3" style={{ background: "var(--alert)", borderColor: "var(--alert-border)" }} role="alert">
          {p?.error ?? "The last installation did not finish. EmberHost may have been closed while it was running."}
          {updating && " Your server is unchanged and still uses the previous version."}
        </p>
      )}
    </Modal>
  );
}
