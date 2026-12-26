import { OctagonAlert, X } from "lucide-react";
import { Button } from "@/components/ui";
import { dismissCrash, openCrash } from "@/services/actions";
import { useApp } from "@/stores/app";

export function CrashAlert() {
  const crash = useApp((s) => s.crashes[0]);
  const more = useApp((s) => s.crashes.length - 1);
  if (!crash) return null;
  const crashed = crash.kind === "crash";
  const cause = crash.findings[0]?.cause;
  return (
    <section className="group mb-[29px] flex min-h-[67px] items-center gap-[12px] rounded-[17px] border py-[11px] pr-[18px] pl-[18px]" style={{ background: "var(--alert)", borderColor: "var(--alert-border)" }} role="alert">
      <OctagonAlert size={21} strokeWidth={1.9} className="mt-[3px] flex-none self-start text-error" />
      <div className="min-w-0 flex-1 leading-[1.38]">
        <h2 className="text-[16.5px] font-[680] tracking-[-0.012em]">
          {crash.server_name} {crashed ? "crashed" : "could not start"}
          {more > 0 && <span className="font-[450] text-fg2"> and {more} more</span>}
        </h2>
        <p className="truncate text-[15px] tracking-[-0.008em] text-fg2">{cause ?? (crashed ? "It stopped by itself. The last lines of its console say why." : "The last lines of its console say why.")}</p>
      </div>
      <button type="button" className="icon-btn opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100" aria-label="Dismiss" title="Dismiss" onClick={() => void dismissCrash(crash.server_id)}>
        <X size={17} />
      </button>
      <Button onClick={() => void openCrash(crash.server_id)}>See what happened</Button>
    </section>
  );
}
