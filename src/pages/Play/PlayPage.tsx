import { useQuery } from "@tanstack/react-query";
import { Copy, Gamepad2, Play } from "lucide-react";
import { useState } from "react";
import { PrimaryAction } from "@/components/overview/ServerCard";
import { Button, Empty, Field, Row, SectionTitle, StatusBadge } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, copyText } from "@/services/actions";
import { navigate, openDialog, useApp } from "@/stores/app";
import { softwareName } from "@/utils/format";

export default function PlayPage() {
  const all = useApp((s) => s.servers);
  const servers = all.filter((s) => s.launch);
  const [pick, setPick] = useState<string | null>(null);
  const s = servers.find((x) => x.id === pick) ?? servers.find((x) => x.status === "running") ?? servers[0];
  const l = useQuery({ queryKey: ["launchers"], queryFn: api.launchers, staleTime: 0 });
  const [chosen, setInstance] = useState<string | null>(null);
  if (!s)
    return (
      <div className="page">
        <h1 className="page-title mb-6">Play Minecraft</h1>
        <Empty icon={<Gamepad2 size={34} />} title="You need a server first" body="Create one, then come back here to join it.">
          <Button variant="primary" onClick={() => openDialog({ kind: "create" })}>
            Create a server
          </Button>
        </Empty>
      </div>
    );
  const address = `localhost:${s.port}`;
  const running = s.status === "running";
  const instances = l.data?.instances ?? [];
  const matching = instances.filter((i) => i.version === s.version);
  const instance = instances.find((i) => i.id === chosen) ?? matching[0] ?? instances[0];
  const mismatch = instance?.version && s.software !== "velocity" && instance.version !== s.version;
  return (
    <div className="page">
      <h1 className="page-title">Play Minecraft</h1>
      <p className="page-sub mb-[26px]">Join one of your servers from this computer.</p>
      <div className="max-w-[760px]">
        <div className="stack">
          <div className="row !min-h-[84px]">
            <Field label="Server" className="flex-1">
              <select className="input" value={s.id} onChange={(e) => setPick(e.target.value)}>
                {servers.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name} ({softwareName[x.software]} {x.version})
                  </option>
                ))}
              </select>
            </Field>
          </div>
          <Row title="Status" hint={running ? "Ready to join." : s.status === "starting" ? "This can take a minute." : "Start it before you join."}>
            <StatusBadge status={s.status} />
            {!running && <PrimaryAction s={s} className="min-w-[110px]" />}
          </Row>
          <Row title="Join address" hint="In Minecraft, choose Multiplayer, Direct Connection, and paste it.">
            <span className="selectable font-[600]">{address}</span>
            <Button small icon={<Copy size={14} />} onClick={() => void copyText(address, "Address copied")}>
              Copy
            </Button>
          </Row>
        </div>

        <SectionTitle>Open the game</SectionTitle>
        <div className="stack">
          <Row title="Minecraft Launcher" hint={l.data?.official ? `Choose version ${s.version} there, then join with the address above.` : l.isPending ? "Looking…" : "Not found on this computer."}>
            {l.data?.official ? (
              <Button small onClick={() => void attempt("The launcher did not open", api.openLauncher)}>
                Open
              </Button>
            ) : (
              <Button small onClick={() => void navigate({ page: "settings", section: "advanced" })}>
                Set location
              </Button>
            )}
          </Row>
          <Row
            title="Prism Launcher"
            hint={
              !l.data?.prism ? (
                l.isPending ? "Looking…" : "Not found on this computer. With Prism, EmberHost can start the game and join for you."
              ) : !instance ? (
                "It has no instances yet. Create one in Prism first."
              ) : mismatch ? (
                <span className="text-warning">
                  This instance is {instance.version}, and the server is {s.version}. It may not be able to join.
                </span>
              ) : (
                "Starts the game and joins for you, with the account you use in Prism."
              )
            }
          >
            {l.data?.prism && instance ? (
              <>
                <select className="input !w-[190px]" aria-label="Instance" value={instance.id} onChange={(e) => setInstance(e.target.value)}>
                  {instances.map((i) => (
                    <option key={i.id} value={i.id}>
                      {i.name}
                      {i.version && ` (${i.version})`}
                    </option>
                  ))}
                </select>
                <Button small variant="primary" icon={<Play size={14} />} disabled={!running} title={running ? undefined : "Start the server first"} onClick={() => void attempt("Prism Launcher did not open", () => api.launchInstance(instance.id, address))}>
                  Play
                </Button>
              </>
            ) : (
              !l.data?.prism && (
                <Button small onClick={() => void navigate({ page: "settings", section: "advanced" })}>
                  Set location
                </Button>
              )
            )}
          </Row>
        </div>
        <p className="mt-3 text-[13.5px] text-fg3">You sign in inside your launcher. EmberHost never sees your account.</p>
      </div>
    </div>
  );
}
