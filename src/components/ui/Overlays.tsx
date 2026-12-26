import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { dismissToast, useApp } from "@/stores/app";
import { Button, Modal } from ".";

export function ConfirmHost() {
  const c = useApp((s) => s.confirm);
  return c ? <ConfirmDialog key={c.title} c={c} /> : null;
}

function ConfirmDialog({ c }: { c: NonNullable<ReturnType<typeof useApp.getState>["confirm"]> }) {
  const [text, setText] = useState(c.input?.value ?? "");
  const [checked, setChecked] = useState(c.checkbox?.checked ?? false);
  const finish = (ok: boolean) => c.resolve({ ok, text: text.trim(), checked });
  return (
    <Modal title={c.title} onClose={() => finish(false)} width={460}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!c.input || text.trim()) finish(true);
        }}
      >
        <div className="text-fg2">{c.body}</div>
        {c.input && (
          <label className="mt-4 flex flex-col gap-[7px]">
            <span className="text-[13.5px] font-[550] text-fg2">{c.input.label}</span>
            <input data-focus className="input" value={text} placeholder={c.input.placeholder} onFocus={(e) => e.target.select()} onChange={(e) => setText(e.target.value)} />
          </label>
        )}
        {c.checkbox && (
          <label className="mt-4 flex items-start gap-3">
            <input type="checkbox" className="check" checked={checked} onChange={(e) => setChecked(e.target.checked)} />
            <span className="min-w-0 pt-[1px] wrap-anywhere">{c.checkbox.label}</span>
          </label>
        )}
        <div className="mt-6 flex justify-end gap-[10px]">
          <Button data-focus={!c.input && !!c.danger} onClick={() => finish(false)}>
            Cancel
          </Button>
          <Button type="submit" variant="primary" data-focus={!c.input && !c.danger} disabled={!!c.input && !text.trim()}>
            {c.confirm}
          </Button>
        </div>
      </form>
    </Modal>
  );
}

export function MenuHost() {
  const menu = useApp((s) => s.menu);
  const ref = useRef<HTMLDivElement>(null);
  const back = useRef<HTMLElement | null>(null);
  const [pos, setPos] = useState({ left: 0, top: 0 });
  const close = () => useApp.setState({ menu: null });
  useLayoutEffect(() => {
    if (!menu || !ref.current) return;
    if (!ref.current.contains(document.activeElement)) back.current = document.activeElement as HTMLElement | null;
    const { offsetWidth: w, offsetHeight: h } = ref.current;
    const z = Number(document.documentElement.style.zoom) || 1;
    setPos({ left: Math.max(8, Math.min(menu.x / z, innerWidth / z - w - 8)), top: Math.max(8, Math.min(menu.y / z, innerHeight / z - h - 8)) });
    ref.current.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus({ preventScroll: true });
  }, [menu]);
  useEffect(() => {
    if (!menu) return;
    const away = (e: Event) => !ref.current?.contains(e.target as Node) && close();
    window.addEventListener("pointerdown", away, true);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("pointerdown", away, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
      back.current?.focus({ preventScroll: true });
    };
  }, [menu]);
  if (!menu) return null;
  return (
    <div
      ref={ref}
      className="menu"
      role="menu"
      style={{ ...pos, width: menu.width }}
      onKeyDown={(e) => {
        const items = [...ref.current!.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
        const i = items.indexOf(document.activeElement as HTMLButtonElement);
        const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: -1 }[e.key];
        if (to !== undefined) items.at(to % items.length)?.focus();
        else if (e.key === "Escape" || e.key === "Tab") close();
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {menu.items.map((m, i) =>
        m.separator ? (
          <hr key={i} />
        ) : (
          <button
            key={i}
            type="button"
            role="menuitem"
            disabled={m.disabled}
            style={m.danger ? { color: "var(--error)" } : undefined}
            onClick={() => {
              close();
              m.onClick?.();
            }}
          >
            {m.icon}
            {m.label}
          </button>
        ),
      )}
    </div>
  );
}

const toastIcon = {
  info: <Info size={19} className="text-info" />,
  success: <CheckCircle2 size={19} className="text-success" />,
  error: <AlertCircle size={19} className="text-error" />,
};

export function Toasts() {
  const toasts = useApp((s) => s.toasts);
  const box = useRef<HTMLDivElement>(null);
  // Popovers share the top layer with modal dialogs, so toasts stay visible above them.
  useEffect(() => {
    const el = box.current;
    if (!el?.showPopover) return;
    if (el.matches(":popover-open")) el.hidePopover();
    if (toasts.length) el.showPopover();
  }, [toasts]);
  return (
    <div ref={box} popover="manual" className="fixed inset-auto right-6 bottom-6 m-0 w-[370px] overflow-visible border-0 bg-transparent p-0 text-fg" aria-live="polite">
      <div className="flex flex-col gap-2">
        <AnimatePresence>
          {toasts.map((t) => (
            <motion.div
              key={t.id}
              layout
              initial={{ opacity: 0, x: 24 }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: 24 }}
              transition={{ duration: 0.18 }}
              className="flex gap-3 rounded-[18px] border border-line bg-elevated py-3 pr-2 pl-4"
              role={t.kind === "error" ? "alert" : "status"}
            >
              <span className="mt-[2px] flex-none">{toastIcon[t.kind]}</span>
              <div className="min-w-0 flex-1 py-[1px]">
                <div className="text-[14.5px] font-[600]">{t.title}</div>
                {t.body && <div className="selectable text-[13.5px] text-fg2 wrap-anywhere">{t.body}</div>}
              </div>
              <button type="button" className="icon-btn !h-7 !w-7" aria-label="Dismiss" onClick={() => dismissToast(t.id)}>
                <X size={15} />
              </button>
            </motion.div>
          ))}
        </AnimatePresence>
      </div>
    </div>
  );
}
