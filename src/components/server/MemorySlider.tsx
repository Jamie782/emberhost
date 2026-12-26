import { Range } from "@/components/ui";
import { useApp } from "@/stores/app";
import { memory } from "@/utils/format";

export function MemorySlider({ value, onChange, exclude }: { value: number; onChange: (mb: number) => void; exclude?: string }) {
  const sys = useApp((s) => s.info?.system);
  const others = useApp((s) => s.servers.filter((x) => x.id !== exclude).reduce((n, x) => n + x.max_ram_mb, 0));
  const total = sys?.total_memory_mb ?? 16384;
  const budget = sys?.budget_mb ?? 12288;
  // The top of the slider still leaves a gigabyte for the system.
  const max = Math.max(1024, Math.floor((total - 1024) / 512) * 512);
  const note =
    value > budget
      ? { bad: true, text: `This is more than the ${memory(budget)} that is safe on this computer. It may become slow or run out of memory.` }
      : value + others > budget
        ? { bad: true, text: `If every server runs at once they could need ${memory(value + others)}, more than the safe ${memory(budget)}.` }
        : { bad: false, text: `${memory(budget)} can safely be shared by your servers. ${memory(sys?.available_memory_mb ?? 0)} is free right now.` };
  return (
    <div>
      <div className="mb-1 flex items-baseline justify-between">
        <span className="text-[13.5px] font-[550] text-fg2">Maximum memory</span>
        <span className="tnum text-[18px] font-[650]">{memory(value)}</span>
      </div>
      <Range label="Maximum memory" min={512} max={max} step={512} value={Math.min(value, max)} onChange={onChange} />
      <p className={`mt-1 text-[13px] ${note.bad ? "text-warning" : "text-fg3"}`}>{note.text}</p>
    </div>
  );
}
