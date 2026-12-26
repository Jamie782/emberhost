import { AlertCircle, ChevronRight, X } from "lucide-react";
import { Slides } from "./Slides";
import { useEffect, useId, useRef, type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode } from "react";
import type { Status } from "@/types";
import { statusInfo } from "@/utils/format";
import { toError } from "@/services/backend";

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "quiet" | "ghost" | "danger"; small?: boolean; icon?: ReactNode };
export function Button({ variant, small, icon, className = "", children, ...rest }: ButtonProps) {
  return (
    <button type="button" className={`btn ${variant ?? ""} ${small ? "small" : ""} ${className}`} {...rest}>
      {icon}
      {children}
    </button>
  );
}

export function IconButton({ label, children, className = "", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button type="button" aria-label={label} data-tip={label} className={`icon-btn ${className}`} {...rest}>
      {children}
    </button>
  );
}

export function StatusDot({ status, small }: { status: Status; small?: boolean }) {
  const s = statusInfo[status];
  return <span className={`dot ${s.pulse ? "pulse" : ""}`} style={{ "--c": s.color, ...(small && { width: 8, height: 8 }) } as React.CSSProperties} aria-hidden />;
}

export function StatusBadge({ status }: { status: Status }) {
  const s = statusInfo[status];
  return (
    <span className={`badge ${status}`} style={{ "--c": s.color } as React.CSSProperties} role="status">
      {s.label}
    </span>
  );
}

export const Tag = ({ children, color }: { children: ReactNode; color?: string }) => (
  <span className="badge !h-[21px] !text-[12.5px]" style={{ "--c": color ?? "var(--text-3)" } as React.CSSProperties}>
    {children}
  </span>
);

export function Field({ label, hint, error, children, className = "" }: { label: string; hint?: ReactNode; error?: string | null; children: ReactNode; className?: string }) {
  return (
    <label className={`flex flex-col gap-[7px] ${className}`}>
      <span className="text-[13.5px] font-[550] text-fg2">{label}</span>
      {children}
      {error ? <span className="text-[13px] text-error">{error}</span> : hint && <span className="text-[13px] text-fg3">{hint}</span>}
    </label>
  );
}

export function Switch({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return <input type="checkbox" role="switch" className="switch" aria-label={label} checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />;
}

/** A labelled setting inside a `.stack` group. */
export function Row({ title, hint, children, className = "" }: { title: ReactNode; hint?: ReactNode; children?: ReactNode; className?: string }) {
  return (
    <div className={`row ${className}`}>
      <div className="min-w-0 flex-1">
        <div className="font-[550]">{title}</div>
        {hint && <div className="mt-[1px] text-[13.5px] text-fg2">{hint}</div>}
      </div>
      {children}
    </div>
  );
}

export function Range({ value, min, max, step, onChange, label }: { value: number; min: number; max: number; step: number; onChange: (v: number) => void; label: string }) {
  const p = ((value - min) / Math.max(1, max - min)) * 100;
  return (
    <input type="range" className="range" aria-label={label} {...{ value, min, max, step }} style={{ "--p": `${p}%` } as React.CSSProperties} onChange={(e) => onChange(Number(e.target.value))} />
  );
}

/** Number field that lets people clear and retype before it validates. */
export function NumberInput({
  value,
  onChange,
  min,
  max,
  ...rest
}: Omit<InputHTMLAttributes<HTMLInputElement>, "onChange" | "value"> & { value: number; onChange: (v: number) => void; min: number; max: number }) {
  return (
    <input
      key={value}
      type="number"
      className="input tnum"
      defaultValue={value}
      {...{ min, max }}
      onBlur={(e) => {
        const n = Math.round(Number(e.target.value));
        const v = Number.isFinite(n) && e.target.value !== "" ? Math.min(max, Math.max(min, n)) : value;
        e.target.value = String(v);
        if (v !== value) onChange(v);
      }}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      {...rest}
    />
  );
}

export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <Slides>
      <div className="tabs" role="tablist" aria-label={label}>
        {options.map((o) => (
          <button key={o.value} type="button" role="tab" aria-selected={o.value === value} onClick={() => onChange(o.value)}>
            {o.label}
          </button>
        ))}
      </div>
    </Slides>
  );
}

export function Progress({ value, label }: { value: number | null; label: string }) {
  return (
    <div className={`bar ${value === null ? "busy" : ""}`} role="progressbar" aria-label={label} aria-valuenow={value === null ? undefined : Math.round(value * 100)}>
      <i style={value === null ? undefined : { width: `${value * 100}%` }} />
    </div>
  );
}

/** Built on <dialog>, which traps focus and restores it when closed. */
export function Modal({ title, onClose, children, footer, width = 520, locked }: { title: ReactNode; onClose: () => void; children: ReactNode; footer?: ReactNode; width?: number; locked?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const d = ref.current!;
    if (!d.open) d.showModal();
    // React focuses before the dialog is shown, when nothing in it can take focus.
    d.querySelector<HTMLElement>("[data-focus=true]")?.focus();
    return () => d.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className="modal"
      style={{ width }}
      aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault();
        if (!locked) onClose();
      }}
    >
      <header className="flex items-center gap-3 px-6 pt-[22px] pb-4">
        <h2 id={id} className="flex-1 text-[20px] font-[650]">
          {title}
        </h2>
        {!locked && (
          <button type="button" className="icon-btn -mr-1" aria-label="Close" onClick={onClose}>
            <X size={18} />
          </button>
        )}
      </header>
      <div className="min-h-0 flex-auto overflow-y-auto px-6 pb-6">{children}</div>
      {footer && <footer className="flex items-center justify-end gap-[10px] border-t border-soft px-6 py-4">{footer}</footer>}
    </dialog>
  );
}

export function Empty({ icon, title, body, children }: { icon?: ReactNode; title: string; body?: ReactNode; children?: ReactNode }) {
  return (
    <div className="card solo flex flex-col items-center px-8 py-14 text-center">
      {icon && <div className="mb-4 text-fg3">{icon}</div>}
      <h3 className="text-[18px] font-[620]">{title}</h3>
      {body && <p className="mt-1 max-w-[440px] text-fg2">{body}</p>}
      {children && <div className="mt-5 flex gap-[10px]">{children}</div>}
    </div>
  );
}

export function ErrorNote({ error, retry }: { error: unknown; retry?: () => void }) {
  return (
    <div className="solo flex items-center gap-3 border px-5 py-4" style={{ background: "var(--alert)", borderColor: "var(--alert-border)" }} role="alert">
      <AlertCircle size={20} className="flex-none text-error" />
      <span className="flex-1">{toError(error).message}</span>
      {retry && (
        <Button small onClick={retry}>
          Try again
        </Button>
      )}
    </div>
  );
}

export function Skeletons({ rows = 4, height = 58 }: { rows?: number; height?: number }) {
  return (
    <div className="flex flex-col gap-1" aria-busy="true" aria-label="Loading">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="skeleton" style={{ height }} />
      ))}
    </div>
  );
}

export function Disclosure({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details className="group">
      <summary className="flex w-fit list-none items-center gap-1.5 rounded-lg text-[14.5px] font-[550] text-fg2 hover:text-fg">
        <ChevronRight size={16} className="transition-transform group-open:rotate-90" />
        {title}
      </summary>
      <div className="pt-4">{children}</div>
    </details>
  );
}

export function SectionTitle({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="mt-7 mb-[10px] flex min-h-8 items-center justify-between gap-3 first:mt-0">
      <h2 className="text-[17px] font-[620]">{children}</h2>
      {action}
    </div>
  );
}
