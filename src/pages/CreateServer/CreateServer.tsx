import { useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useState } from "react";
import { EulaCheck } from "@/components/dialogs/Eula";
import { Button, Modal } from "@/components/ui";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { openDialog, useApp } from "@/stores/app";
import { memory, softwareName } from "@/utils/format";
import { DEFAULTS, toRequest, type Draft } from "./draft";
import { InfoStep, ResourcesStep, SoftwareStep, VersionStep, WorldStep } from "./steps";

const TITLES = { info: "Name your server", software: "Choose the software", version: "Choose a version", resources: "Set its resources", world: "Set up the world", review: "Review and install" };
type Step = keyof typeof TITLES;

export default function CreateServer() {
  const prefs = useApp((s) => s.prefs)!;
  const [draft, setDraft] = useState<Draft>(() => ({ ...DEFAULTS, max: prefs.default_max_ram_mb, min: prefs.default_min_ram_mb, port: prefs.default_port }));
  const [step, setStep] = useState<Step>("info");
  const [busy, setBusy] = useState(false);
  const set = useCallback((c: Partial<Draft>) => setDraft((d) => ({ ...d, ...c })), []);
  const nextPort = useQuery({ queryKey: ["next-port"], queryFn: api.nextPort, staleTime: 0, gcTime: 0 });
  useEffect(() => {
    if (nextPort.data) set({ port: nextPort.data });
  }, [nextPort.data, set]);

  const proxy = draft.software === "velocity";
  // A proxy has no world of its own.
  const steps = useMemo<Step[]>(() => ["info", "software", "version", "resources", ...(proxy ? [] : (["world"] as const)), "review"], [proxy]);
  const i = steps.indexOf(step);
  const [move, setMove] = useState({ i, dir: 1 });
  if (move.i !== i) setMove({ i, dir: i < move.i ? -1 : 1 });
  const valid = {
    info: !!draft.name.trim(),
    software: draft.software !== "custom" || !!draft.jar,
    version: !!draft.version,
    resources: draft.max >= 512 && draft.min <= draft.max && draft.port > 0,
    world: /^[^\\/:*?"<>|]+$/.test(draft.world.name) && !/^\.+$/.test(draft.world.name),
    review: draft.eula || proxy,
  }[step];

  const create = async () => {
    setBusy(true);
    const id = await attempt("The server was not created", () => api.create(toRequest(draft)));
    setBusy(false);
    if (id) openDialog({ kind: "progress", id });
  };

  return (
    <Modal
      title={TITLES[step]}
      width={720}
      onClose={() => openDialog(null)}
      footer={
        <>
          <div className="flex flex-1 gap-[5px]" aria-label={`Step ${i + 1} of ${steps.length}`} role="img">
            {steps.map((s, n) => (
              <span key={s} className={`h-[6px] rounded-full transition-all duration-200 ${n === i ? "w-6 bg-accent" : n < i ? "w-[6px] bg-fg3" : "w-[6px] bg-hover"}`} />
            ))}
          </div>
          {i > 0 && <Button onClick={() => setStep(steps[i - 1])}>Back</Button>}
          {step === "review" ? (
            <Button variant="primary" disabled={!valid || busy} onClick={() => void create()}>
              Install server
            </Button>
          ) : (
            <Button variant="primary" form="wizard" type="submit" disabled={!valid}>
              Continue
            </Button>
          )}
        </>
      }
    >
      <form
        id="wizard"
        className="min-h-[400px]"
        onSubmit={(e) => {
          e.preventDefault();
          if (valid && step !== "review") setStep(steps[i + 1]);
        }}
      >
        <div key={step} className="tab-in" style={{ "--dir": move.dir } as React.CSSProperties}>
          {step === "info" && <InfoStep draft={draft} set={set} />}
          {step === "software" && <SoftwareStep draft={draft} set={set} />}
          {step === "version" && <VersionStep draft={draft} set={set} />}
          {step === "resources" && <ResourcesStep draft={draft} set={set} />}
          {step === "world" && <WorldStep draft={draft} set={set} />}
          {step === "review" && <Review draft={draft} set={set} proxy={proxy} />}
        </div>
      </form>
    </Modal>
  );
}

function Review({ draft: d, set, proxy }: { draft: Draft; set: (c: Partial<Draft>) => void; proxy: boolean }) {
  const dir = useApp((s) => s.info?.server_dir);
  const cap = (s: string) => s.replace(/^./, (c) => c.toUpperCase());
  const rows: [string, string][] = [
    ["Name", d.name],
    ["Software", `${softwareName[d.software]} ${d.version}${d.build ? `, build ${d.build}` : ""}`],
    ["Memory", `${memory(d.min)} to ${memory(d.max)}`],
    ["Port", String(d.port)],
    ...(proxy
      ? []
      : ([
          ["World", `${d.world.name}, ${cap(d.world.gamemode)}, ${d.world.hardcore ? "Hardcore" : cap(d.world.difficulty)}`],
          ["Players", `Up to ${d.players}${d.world.whitelist ? ", whitelist on" : ""}`],
        ] as [string, string][])),
    ["Folder", d.dir || dir || ""],
  ];
  return (
    <div className="flex flex-col gap-5">
      <dl className="stack">
        {rows.map(([k, v]) => (
          <div key={k} className="row !min-h-[46px] !py-2">
            <dt className="w-[110px] flex-none text-fg2">{k}</dt>
            <dd className="min-w-0 flex-1 truncate font-[550]" title={v}>
              {v}
            </dd>
          </div>
        ))}
      </dl>
      {!d.world.online && !proxy && <p className="text-warning">Account checks are off, so anyone can join under any name. Only use this behind a proxy or on a network you trust.</p>}
      {!proxy && <EulaCheck checked={d.eula} onChange={(eula) => set({ eula })} />}
    </div>
  );
}
