import { Check } from "lucide-react";
import { MemorySlider } from "@/components/server/MemorySlider";
import { PolicyFields } from "@/components/server/PolicyFields";
import { Button, NumberInput, Range, Row, SectionTitle, Segmented, Switch } from "@/components/ui";
import { savePrefs } from "@/services/actions";
import { native } from "@/services/native";
import type { AppInfo, Preferences } from "@/types";
import { memory } from "@/utils/format";

export interface SectionProps {
  p: Preferences;
  info: AppInfo;
}
type Flag = { [K in keyof Preferences]: Preferences[K] extends boolean ? K : never }[keyof Preferences];

function Toggle({ p, k, title, hint }: { p: Preferences; k: Flag; title: string; hint?: string }) {
  return (
    <Row title={title} hint={hint}>
      <Switch label={title} checked={p[k]} onChange={(v) => void savePrefs({ [k]: v })} />
    </Row>
  );
}

export function Folder({ title, value, custom, onChange }: { title: string; value: string; custom: boolean; onChange: (path: string | null) => void }) {
  return (
    <Row title={title} hint={<span className="selectable wrap-anywhere">{value}</span>}>
      {custom && (
        <Button small variant="ghost" onClick={() => onChange(null)}>
          Reset
        </Button>
      )}
      <Button
        small
        onClick={async () => {
          const d = await native.pickFolder(title);
          if (d) onChange(d);
        }}
      >
        Change
      </Button>
    </Row>
  );
}

export function General({ p, info }: SectionProps) {
  return (
    <>
      <div className="stack">
        <Toggle p={p} k="launch_on_startup" title="Open when you sign in" hint="EmberHost starts with your computer." />
        <Toggle p={p} k="minimise_to_tray" title="Minimise to the system tray" hint="Servers keep running in the background." />
        <Row title="When you close the window" hint="Asks only while servers are running.">
          <select className="input !w-[230px]" aria-label="When you close the window" value={p.close_behaviour} onChange={(e) => void savePrefs({ close_behaviour: e.target.value as Preferences["close_behaviour"] })}>
            <option value="ask">Ask me</option>
            <option value="tray">Keep running in the tray</option>
            <option value="stop_and_quit">Stop servers and quit</option>
          </select>
        </Row>
        <Folder title="New servers are kept in" value={info.server_dir} custom={!!p.server_dir} onChange={(server_dir) => void savePrefs({ server_dir })} />
        <Row title="Language" hint="More languages are not available yet.">
          <span className="text-fg2">English</span>
        </Row>
      </div>
      <SectionTitle>Notifications and updates</SectionTitle>
      <div className="stack">
        <Toggle p={p} k="notifications" title="Desktop notifications" hint="When a server crashes or a scheduled backup fails while EmberHost is in the background." />
        <Row title="Check for updates automatically" hint={info.update_feed ? undefined : "This build has no update source."}>
          <Switch label="Check for updates automatically" checked={p.auto_update_check && info.update_feed} disabled={!info.update_feed} onChange={(auto_update_check) => void savePrefs({ auto_update_check })} />
        </Row>
      </div>
    </>
  );
}

const ACCENTS = [
  ["#BC414C", "Crimson"],
  ["#B4532F", "Ember"],
  ["#96702B", "Brass"],
  ["#3F7D58", "Moss"],
  ["#3E6FA3", "Slate"],
  ["#84578F", "Plum"],
];

export function Appearance({ p }: SectionProps) {
  return (
    <>
      <div className="stack">
        <Row title="Theme">
          <Segmented
            label="Theme"
            value={p.theme}
            onChange={(theme) => void savePrefs({ theme })}
            options={[
              { value: "dark", label: "Dark" },
              { value: "light", label: "Light" },
              { value: "system", label: "System" },
            ]}
          />
        </Row>
        <Row title="Accent colour">
          <div className="flex items-center gap-[9px]">
            {ACCENTS.map(([c, name]) => (
              <button key={c} type="button" title={name} aria-label={name} aria-pressed={p.accent.toUpperCase() === c} className="grid h-[28px] w-[28px] place-items-center rounded-full text-white" style={{ background: c }} onClick={() => void savePrefs({ accent: c })}>
                {p.accent.toUpperCase() === c && <Check size={15} strokeWidth={3} />}
              </button>
            ))}
            <input
              type="color"
              aria-label="Custom accent colour"
              title="Custom"
              className="h-[28px] w-[34px] cursor-pointer bg-transparent"
              key={p.accent}
              defaultValue={p.accent}
              onBlur={(e) => e.target.value.toUpperCase() !== p.accent.toUpperCase() && void savePrefs({ accent: e.target.value })}
            />
          </div>
        </Row>
        <Toggle p={p} k="ambient_glow" title="Edge glow" hint="A faint warm light around the window." />
      </div>
      <SectionTitle>Size and motion</SectionTitle>
      <div className="stack">
        <Row title="Interface size">
          <select className="input !w-[110px]" aria-label="Interface size" value={p.ui_scale} onChange={(e) => void savePrefs({ ui_scale: Number(e.target.value) })}>
            {[80, 90, 100, 110, 125, 150].map((n) => (
              <option key={n} value={n}>
                {n}%
              </option>
            ))}
          </select>
        </Row>
        <Row title="Sidebar width">
          <div className="w-[210px]">
            <Range label="Sidebar width" value={p.sidebar_width} min={240} max={360} step={4} onChange={(sidebar_width) => void savePrefs({ sidebar_width })} />
          </div>
        </Row>
        <Toggle p={p} k="compact" title="Compact mode" hint="Fits more on the screen." />
        <Toggle p={p} k="reduce_motion" title="Reduce motion" hint="Always on if your system asks for it." />
      </div>
    </>
  );
}

export function Servers({ p, info }: SectionProps) {
  return (
    <>
      <h2 className="mb-3 text-[17px] font-[640]">Defaults for new servers</h2>
      <div className="card solo mb-[6px] p-[22px]">
        <MemorySlider value={p.default_max_ram_mb} onChange={(v) => void savePrefs({ default_max_ram_mb: v, default_min_ram_mb: Math.min(p.default_min_ram_mb, v) })} />
      </div>
      <div className="stack">
        <Row title="First port to try" hint="If it is taken, the next free one is used.">
          <div className="w-[110px]">
            <NumberInput aria-label="First port to try" value={p.default_port} min={1024} max={65535} onChange={(default_port) => void savePrefs({ default_port })} />
          </div>
        </Row>
        <Toggle p={p} k="auto_restart" title="Restart after a crash" hint="Pauses if a server crashes more than 3 times in 10 minutes." />
      </div>
      <SectionTitle>All servers</SectionTitle>
      <div className="stack">
        <Row
          title="Memory limit for all servers (GB)"
          hint={`EmberHost warns you above this. 0 picks a safe limit, now ${memory(info.system.budget_mb)} of ${memory(info.system.total_memory_mb)}.`}
        >
          <div className="w-[100px]">
            <NumberInput aria-label="Memory limit in gigabytes" value={Math.round(p.memory_budget_mb / 1024)} min={0} max={Math.max(1, Math.floor(info.system.total_memory_mb / 1024))} onChange={(g) => void savePrefs({ memory_budget_mb: g * 1024 })} />
          </div>
        </Row>
        <Row title="Time to stop (seconds)" hint="How long a server may take to save before you are asked whether to end it. It is never ended without asking.">
          <div className="w-[100px]">
            <NumberInput aria-label="Time to stop in seconds" value={p.stop_timeout_secs} min={10} max={600} onChange={(stop_timeout_secs) => void savePrefs({ stop_timeout_secs })} />
          </div>
        </Row>
      </div>
      <p className="mt-3 text-[13.5px] text-fg3">To start a server whenever EmberHost opens, turn that on in the server's own settings.</p>
    </>
  );
}

export function Backups({ p, info }: SectionProps) {
  return (
    <>
      <div className="stack">
        <Folder title="Backups are kept in" value={info.backup_dir} custom={!!p.backup_dir} onChange={(backup_dir) => void savePrefs({ backup_dir })} />
        <Row title="Compression" hint="Higher is smaller but slower.">
          <select className="input !w-[150px]" aria-label="Compression" value={p.compression_level} onChange={(e) => void savePrefs({ compression_level: Number(e.target.value) })}>
            {![1, 6, 9].includes(p.compression_level) && <option value={p.compression_level}>Level {p.compression_level}</option>}
            <option value={1}>Fastest</option>
            <option value={6}>Balanced</option>
            <option value={9}>Smallest</option>
          </select>
        </Row>
      </div>
      <SectionTitle>Schedule for new servers</SectionTitle>
      <PolicyFields value={p.backup_policy} onChange={(backup_policy) => void savePrefs({ backup_policy })} />
      <p className="mt-3 text-[13.5px] text-fg3">Existing servers keep their own schedule, under Backups on each server.</p>
    </>
  );
}
