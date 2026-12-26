import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Copy, ExternalLink } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Button, ErrorNote, Field, IconButton, Row, SectionTitle, Skeletons, Tag } from "@/components/ui";
import { api } from "@/services/api";
import { attempt, copyText, savePrefs } from "@/services/actions";
import { native } from "@/services/native";
import { ask, openServer, useApp } from "@/stores/app";
import type { PublicCheck, Server } from "@/types";
import { formatTime, isIdle } from "@/utils/format";
import { Domains } from "./Domains";

const CROSSPLAY = ["paper", "purpur", "velocity", "fabric", "neoforge"];

function Address({ title, value, hint, note, empty = "Unavailable" }: { title: string; value: string | null; hint: string; note?: ReactNode; empty?: string }) {
  return (
    <Row title={title} hint={hint}>
      {note}
      <span className="selectable tnum font-[600]">{value ?? empty}</span>
      {value && (
        <IconButton label="Copy" onClick={() => void copyText(value, "Address copied")}>
          <Copy size={16} />
        </IconButton>
      )}
    </Row>
  );
}

export default function NetworkPage({ s }: { s: Server }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["network", s.id], queryFn: () => api.network(s.id), staleTime: 0 });
  const running = s.status === "running";
  const ping = useQuery({ queryKey: ["ping", s.id, running], queryFn: () => api.ping(s.id), enabled: running, staleTime: 0 });
  const [check, setCheck] = useState<PublicCheck | null>(null);
  const [checking, setChecking] = useState(false);
  const refresh = () => void qc.invalidateQueries({ queryKey: ["network", s.id] });
  if (q.isPending) return <Skeletons />;
  if (q.error) return <ErrorNote error={q.error} retry={refresh} />;
  const n = q.data;
  const domain = n.domains.find((d) => d.check?.ok)?.name;
  const outside = domain ?? n.public_address;

  const test = async () => {
    const r = await ask({
      title: "Test from the internet?",
      body: outside
        ? `EmberHost asks mcsrvstat.us, an outside service, to connect to ${outside}.`
        : "EmberHost looks up your public IP address with ipify.org and asks mcsrvstat.us, an outside service, to connect to it. Both services see that address.",
      confirm: "Run test",
    });
    if (!r.ok) return;
    setChecking(true);
    setCheck((await attempt("The test did not finish", () => api.publicCheck(s.id, outside))) ?? null);
    setChecking(false);
  };

  return (
    <div className="max-w-[860px]">
      <SectionTitle>Join addresses</SectionTitle>
      <div className="stack">
        <Address title="This computer" hint="For playing on the same machine." value={n.local} />
        <Address title="Your network" hint="For people on the same Wi-Fi or LAN." value={n.lan} />
        {n.bedrock_port && <Address title="Bedrock" hint="For phones, tablets and consoles on your network." value={n.lan && `${n.lan.split(":")[0]}, port ${n.bedrock_port}`} />}
        <Address
          title="The internet"
          hint={domain ? "Your own domain." : n.public_address ? "The address you saved." : "Choose one of the ways below."}
          value={outside}
          empty="Not set up"
          note={check && check.address.split(":")[0] === outside?.split(":")[0] && <Reach c={check} />}
        />
      </div>

      <SectionTitle>Connection check</SectionTitle>
      <div className="stack">
        <Row
          title="On this computer"
          hint={!running ? "Start the server to check it." : ping.isFetching ? "Checking…" : ping.data?.ok ? `Answering in ${ping.data.latency_ms} ms.` : (ping.data?.error ?? "Could not check.")}
        >
          {running && ping.data && !ping.isFetching && <Tag color={ping.data.ok ? "var(--success)" : "var(--error)"}>{ping.data.ok ? "Working" : "Not answering"}</Tag>}
          <Button small disabled={!running || ping.isFetching} onClick={() => void ping.refetch()}>
            Check
          </Button>
        </Row>
        <Row
          title="From the internet"
          hint={check ? `${check.address}, tested at ${formatTime(check.checked_at)}` : "Never tested. EmberHost only calls a server public after a real outside connection."}
        >
          {check && <Reach c={check} />}
          <Button small disabled={!running || checking} onClick={() => void test()}>
            {checking ? "Testing…" : "Test"}
          </Button>
        </Row>
        <Row title="Who can join" hint={n.whitelist ? "Only people on the whitelist." : "Anyone who knows the address. Turn on the whitelist before going public."}>
          <Tag color={n.whitelist ? "var(--success)" : "var(--warning)"}>{n.whitelist ? "Whitelist on" : "Whitelist off"}</Tag>
          <Button small onClick={() => void openServer(s.id, n.whitelist ? "players" : "settings")}>
            {n.whitelist ? "Players" : "Settings"}
          </Button>
        </Row>
        {!n.online_mode && (
          <Row title="Account checks are off" hint="Anyone can join under any name, including yours. Do not make this server public unless a proxy checks accounts.">
            <Tag color="var(--error)">At risk</Tag>
          </Row>
        )}
      </div>

      <SectionTitle>Invite people over the internet</SectionTitle>
      <Ngrok s={s} />
      <Playit key={n.public_address} s={s} saved={n.public_address} onSaved={refresh} />
      <details className="card solo mt-[6px] px-[21px] py-[16px]">
        <summary className="font-[600]">Port forwarding on your router</summary>
        <ol className="mt-3 list-decimal space-y-1 pl-5 text-fg2">
          <li>Open your router's settings page and find port forwarding.</li>
          <li>
            Forward TCP port {n.port} to {n.lan?.split(":")[0] ?? "this computer"}
            {n.bedrock_port ? `, and UDP port ${n.bedrock_port} for Bedrock` : ""}.
          </li>
          <li>If Windows asks whether Java may accept connections, allow it for private and public networks.</li>
          <li>Run the internet test above. If it fails, your provider may share one address between customers. Use a tunnel instead.</li>
        </ol>
        <p className="mt-3 text-[13.5px] text-fg3">EmberHost never changes your router or firewall for you.</p>
      </details>

      <SectionTitle>Custom domains</SectionTitle>
      <Domains s={s} n={n} refresh={refresh} />

      {CROSSPLAY.includes(s.software) && (
        <>
          <SectionTitle>Bedrock cross-play</SectionTitle>
          <div className="stack">
            <Row
              title="Geyser and Floodgate"
              hint={
                n.geyser && n.floodgate
                  ? n.bedrock_port
                    ? `Bedrock players can join on UDP port ${n.bedrock_port}, without a Java account.`
                    : "Installed. Start the server once so Geyser can create its settings."
                  : "Lets people on phones, tablets and consoles join without a Java account. Downloaded from GeyserMC."
              }
            >
              {n.geyser && n.floodgate ? (
                <Tag color="var(--success)">Installed</Tag>
              ) : (
                <Button
                  small
                  disabled={!isIdle(s.status)}
                  title={isIdle(s.status) ? undefined : "Stop the server first"}
                  onClick={async () => {
                    await attempt("Cross-play was not installed", () => api.crossplay(s.id), "Geyser and Floodgate installed");
                    refresh();
                  }}
                >
                  Install both
                </Button>
              )}
            </Row>
          </div>
          {s.software !== "velocity" && (
            <p className="mt-2 text-[13.5px] text-fg3">
              Geyser is made for the newest Minecraft version. If this server is older, also install ViaVersion from the {s.software === "paper" || s.software === "purpur" ? "Plugins" : "Mods"} tab,
              or Geyser switches itself off.
            </p>
          )}
          {s.software === "fabric" && <p className="mt-2 text-[13.5px] text-fg3">On Fabric, Geyser also needs Fabric API from the Mods tab.</p>}
          <p className="mt-2 text-[13.5px] text-fg3">ngrok tunnels carry Java players only, because Bedrock uses UDP.</p>
        </>
      )}
    </div>
  );
}

const Reach = ({ c }: { c: PublicCheck }) => <Tag color={c.reachable ? "var(--success)" : "var(--error)"}>{c.reachable ? "Reachable" : "Not reachable"}</Tag>;

function Ngrok({ s }: { s: Server }) {
  const path = useApp((st) => st.prefs?.ngrok_path);
  const pushed = useApp((st) => st.tunnels[s.id]);
  const first = useQuery({ queryKey: ["tunnel", s.id], queryFn: () => api.tunnel(s.id) });
  const t = pushed ?? first.data;
  const active = t?.state === "open" || t?.state === "connecting";
  const choose = async () => {
    const p = await native.pickFile("Find ngrok");
    if (p) await savePrefs({ ngrok_path: p });
  };
  const open = async () => {
    const r = await ask({
      title: "Open this server to the internet?",
      body: "ngrok creates a public address for it. Anyone with the address can try to join until you close the tunnel or stop the server.",
      confirm: "Open tunnel",
    });
    if (r.ok) await attempt("The tunnel was not opened", () => api.startTunnel(s.id));
  };
  return (
    <div className="card solo px-[21px] py-[16px]">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 font-[600]">
            ngrok
            {t?.state === "open" && <Tag color="var(--success)">Tunnel open</Tag>}
            {t?.state === "connecting" && <Tag color="var(--warning)">Connecting</Tag>}
          </div>
          <p className="text-[13.5px] text-fg2">EmberHost runs it for you while the server is on. Needs ngrok installed and signed in to your account.</p>
        </div>
        {active ? (
          <Button small onClick={() => void api.stopTunnel(s.id)}>
            Close tunnel
          </Button>
        ) : path ? (
          <Button small disabled={s.status !== "running"} title={s.status === "running" ? undefined : "Start the server first"} onClick={() => void open()}>
            Open tunnel
          </Button>
        ) : (
          <>
            <Button small variant="ghost" icon={<ExternalLink size={14} />} onClick={() => void native.openExternal("https://ngrok.com/download")}>
              Get ngrok
            </Button>
            <Button small onClick={() => void choose()}>
              Find it
            </Button>
          </>
        )}
      </div>
      {t?.address && (
        <div className="mt-3 flex items-center gap-2 rounded-[13px] bg-input px-4 py-[8px]">
          <span className="selectable flex-1 font-[600]">{t.address}</span>
          <IconButton label="Copy" onClick={() => void copyText(t.address!, "Address copied")}>
            <Copy size={16} />
          </IconButton>
        </div>
      )}
      {t?.state === "failed" && <p className="mt-2 text-[14px] text-error">{t.error}</p>}
    </div>
  );
}

function Playit({ s, saved, onSaved }: { s: Server; saved: string | null; onSaved: () => void }) {
  const [value, setValue] = useState(saved ?? "");
  return (
    <div className="card solo mt-[6px] px-[21px] py-[16px]">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <div className="font-[600]">playit.gg, or a public address</div>
          <p className="text-[13.5px] text-fg2">
            playit runs as its own program. Create a Minecraft Java tunnel to port {s.port} there, then paste the address it gives you. A public IP works too. For a domain of your own, see below.
          </p>
        </div>
        <Button small variant="ghost" icon={<ExternalLink size={14} />} onClick={() => void native.openExternal("https://playit.gg/download")}>
          Get playit
        </Button>
      </div>
      <form
        className="mt-3 flex items-end gap-[10px]"
        onSubmit={async (e) => {
          e.preventDefault();
          await attempt("The address was not saved", () => api.setPublicAddress(s.id, value), value.trim() ? "Address saved" : "Address removed");
          onSaved();
        }}
      >
        <Field label="Public address" className="flex-1">
          <input className="input" placeholder="203.0.113.5:25565" value={value} onChange={(e) => setValue(e.target.value)} />
        </Field>
        <Button type="submit" className="!h-[40px]" disabled={value.trim() === (saved ?? "")}>
          Save
        </Button>
      </form>
    </div>
  );
}
