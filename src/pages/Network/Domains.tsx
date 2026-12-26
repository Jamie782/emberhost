import { Copy, Globe, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button, IconButton, Tag } from "@/components/ui";
import { attempt, copyText } from "@/services/actions";
import { api } from "@/services/api";
import { ask } from "@/stores/app";
import type { DnsRecord, Domain, NetworkInfo, Server } from "@/types";
import { formatTime } from "@/utils/format";

export function Domains({ s, n, refresh }: { s: Server; n: NetworkInfo; refresh: () => void }) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const add = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    if (await attempt("The domain was not added", async () => (await api.addDomain(s.id, name), true))) setName("");
    setBusy(false);
    refresh();
  };
  const findIp = async () => {
    const r = await ask({
      title: "Look up your public IP?",
      body: "EmberHost asks ipify.org, which sees the address, and saves it as this server's public address. Friends can then only join if your router forwards the port. If you use a tunnel, enter its address instead.",
      confirm: "Look it up",
    });
    if (!r.ok) return;
    await attempt("Your public IP was not found", () => api.usePublicIp(s.id), "Public address saved");
    refresh();
  };
  return (
    <>
      <form className="card solo flex items-center gap-[10px] px-[21px] py-[16px]" onSubmit={(e) => void add(e)}>
        <Globe size={20} className="flex-none text-fg2" />
        <input className="input flex-1" placeholder="play.example.com" aria-label="Domain you own" spellCheck={false} value={name} onChange={(e) => setName(e.target.value)} />
        <Button type="submit" className="!h-[40px]" icon={<Plus size={16} />} disabled={!name.trim() || busy}>
          Add domain
        </Button>
      </form>
      {n.domains.length > 0 && !n.domain_target && (
        <div className="card solo fade-in mt-[6px] flex items-center gap-3 px-[21px] py-[15px]">
          <div className="min-w-0 flex-1">
            <div className="font-[600]">Where should your domain lead?</div>
            <p className="text-[13.5px] text-fg2">Open a tunnel or save a public address above. If you forward a port on your router, use your public IP.</p>
          </div>
          <Button small onClick={() => void findIp()}>
            Use my public IP
          </Button>
        </div>
      )}
      {n.domains.map((d) => (
        <DomainCard key={d.name} s={s} d={d} target={n.domain_target} refresh={refresh} />
      ))}
      <p className="mt-2 text-[13.5px] text-fg3">
        {n.domains.length
          ? "Bedrock ignores SRV records. Those players enter the domain and the port themselves."
          : "Let friends join with a name you own instead of a number. Buy one from any domain provider, then add it here to see which DNS records it needs."}
      </p>
    </>
  );
}

function DomainCard({ s, d, target, refresh }: { s: Server; d: Domain; target: string | null; refresh: () => void }) {
  const [checking, setChecking] = useState(false);
  const check = async () => {
    setChecking(true);
    await attempt("The domain could not be checked", () => api.checkDomain(s.id, d.name));
    setChecking(false);
    refresh();
  };
  const remove = async () => {
    const r = await ask({
      title: `Remove ${d.name}?`,
      body: "EmberHost forgets this domain. Its DNS records stay at your domain provider until you delete them there.",
      confirm: "Remove",
      danger: true,
    });
    if (!r.ok) return;
    await attempt("The domain was not removed", () => api.removeDomain(s.id, d.name));
    refresh();
  };
  const itself = target?.split(":")[0] === d.name;
  return (
    <div className="card solo fade-in mt-[6px] px-[21px] py-[16px]">
      <div className="flex items-center gap-[8px]">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-[9px]">
            <span className="selectable truncate font-[640]">{d.name}</span>
            {d.check?.ok ? <Tag color="var(--success)">DNS ready</Tag> : d.check ? <Tag color="var(--warning)">Not ready</Tag> : target && <Tag>Not checked</Tag>}
          </div>
          <p className="text-[13.5px] text-fg2">
            {itself
              ? "This is also saved as the public address. Change that to your public IP or tunnel address."
              : checking
                ? "Asking DNS…"
                : d.check
                  ? `${d.check.message} Checked at ${formatTime(d.check.checked_at)}.`
                  : target
                    ? `Will lead to ${target}. Add the records below, then check.`
                    : "Waiting for a public address."}
          </p>
        </div>
        <IconButton label="Copy domain" onClick={() => void copyText(d.name, "Domain copied")}>
          <Copy size={16} />
        </IconButton>
        <IconButton label="Remove domain" onClick={() => void remove()}>
          <Trash2 size={16} />
        </IconButton>
        <Button small disabled={!target || itself || checking} onClick={() => void check()}>
          {checking ? "Checking…" : "Check"}
        </Button>
      </div>
      {d.records.length > 0 &&
        (d.check?.ok ? (
          <details className="mt-3 text-[14px]">
            <summary className="cursor-pointer text-fg2">DNS records</summary>
            <Records list={d.records} />
          </details>
        ) : (
          <Records list={d.records} />
        ))}
    </div>
  );
}

function Records({ list }: { list: DnsRecord[] }) {
  return (
    <>
      <p className="mt-3 mb-2 text-[13.5px] text-fg2">Create {list.length === 1 ? "this record" : "these records"} at your domain provider:</p>
      <div className="flex flex-col gap-[4px]">
        {list.map((r) => (
          <div key={r.kind} className="flex items-start gap-4 rounded-[13px] bg-input px-4 py-[11px]">
            <span className="w-[34px] flex-none pt-[17px] text-[14px] font-[680] text-accent">{r.kind}</span>
            <div className="grid min-w-0 flex-1 grid-cols-2 gap-x-5 gap-y-[8px]">
              <Value label="Name" value={r.name} />
              <Value label={r.srv ? "Target" : "IPv4 address"} value={r.value} />
              {r.srv && (
                <div className="col-span-2 flex gap-8">
                  <Value label="Priority" value={String(r.srv[0])} />
                  <Value label="Weight" value={String(r.srv[1])} />
                  <Value label="Port" value={String(r.srv[2])} />
                </div>
              )}
            </div>
          </div>
        ))}
      </div>
      <p className="mt-2 text-[13px] text-fg3">Some providers add your domain to the end of the name by themselves. Then leave that part off. On Cloudflare, set the record to “DNS only”.</p>
    </>
  );
}

function Value({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0">
      <div className="text-[12.5px] text-fg3">{label}</div>
      <button type="button" className="tnum block max-w-full truncate text-left font-[560] hover:text-accent" title={`Copy ${value}`} onClick={() => void copyText(value, `${label} copied`)}>
        {value}
      </button>
    </div>
  );
}
