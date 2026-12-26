import { Minus, Square, X } from "lucide-react";
import { isMac, native } from "@/services/native";

/** Windows and Linux controls. macOS keeps its own traffic lights. */
export function WindowControls() {
  if (isMac) return null;
  return (
    <div className="absolute top-[9px] right-[13px] z-20 flex gap-[2px]">
      <button type="button" tabIndex={-1} className="win-btn" aria-label="Minimise" onClick={() => void native.minimise()}>
        <Minus size={15} />
      </button>
      <button type="button" tabIndex={-1} className="win-btn" aria-label="Maximise" onClick={() => void native.toggleMaximise()}>
        <Square size={11.5} strokeWidth={2.2} />
      </button>
      <button type="button" tabIndex={-1} className="win-btn close" aria-label="Close" onClick={() => void native.close()}>
        <X size={16} />
      </button>
    </div>
  );
}
