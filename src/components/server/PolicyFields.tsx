import { NumberInput, Row, Switch } from "@/components/ui";
import type { BackupPolicy } from "@/types";

const EVERY: [number, string][] = [
  [1, "Every hour"],
  [3, "Every 3 hours"],
  [6, "Every 6 hours"],
  [12, "Every 12 hours"],
  [24, "Every day"],
  [72, "Every 3 days"],
  [168, "Every week"],
];

export function PolicyFields({ value: p, onChange }: { value: BackupPolicy; onChange: (p: BackupPolicy) => void }) {
  const put = (c: Partial<BackupPolicy>) => onChange({ ...p, ...c });
  return (
    <div className="stack">
      <Row title="Scheduled backups" hint="Made while EmberHost is open, and only if the server was used since the last one.">
        <Switch label="Scheduled backups" checked={p.enabled} onChange={(enabled) => put({ enabled })} />
      </Row>
      <Row title="How often">
        <select className="input !w-[180px]" aria-label="How often" disabled={!p.enabled} value={p.every_hours} onChange={(e) => put({ every_hours: Number(e.target.value) })}>
          {!EVERY.some(([h]) => h === p.every_hours) && <option value={p.every_hours}>Every {p.every_hours} hours</option>}
          {EVERY.map(([h, l]) => (
            <option key={h} value={h}>
              {l}
            </option>
          ))}
        </select>
      </Row>
      <Row title="World only" hint="Smaller, but leaves out plugins, mods and settings.">
        <Switch label="World only" checked={p.world_only} disabled={!p.enabled} onChange={(world_only) => put({ world_only })} />
      </Row>
      <Row title="Keep at most" hint="Older scheduled backups are deleted. Ones you make yourself are always kept.">
        <div className="w-[90px]">
          <NumberInput aria-label="Backups to keep" value={p.max_count} min={1} max={500} disabled={!p.enabled} onChange={(max_count) => put({ max_count })} />
        </div>
      </Row>
      <Row title="Storage limit (GB)" hint="0 means no limit.">
        <div className="w-[90px]">
          <NumberInput aria-label="Storage limit in gigabytes" value={p.max_total_gb} min={0} max={100000} disabled={!p.enabled} onChange={(max_total_gb) => put({ max_total_gb })} />
        </div>
      </Row>
    </div>
  );
}
