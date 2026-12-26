import { useLayoutEffect, useRef, type ReactNode } from "react";

/**
 * Wraps a group of tabs and glides one highlight between them. The selected
 * child is found by aria-selected or aria-current, so groups keep plain markup.
 */
export function Slides({ children, className = "" }: { children: ReactNode; className?: string }) {
  const root = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLSpanElement>(null);
  const place = () => {
    const p = pill.current!;
    const on = root.current!.querySelector<HTMLElement>('[aria-selected="true"], [aria-current="page"]');
    // Appearing from nowhere should fade in on the spot, not fly across.
    const jump = !on || p.style.opacity !== "1";
    if (jump) p.style.transitionProperty = "opacity";
    if (on) {
      p.style.transform = `translate3d(${on.offsetLeft}px, ${on.offsetTop}px, 0)`;
      p.style.width = `${on.offsetWidth}px`;
      p.style.height = `${on.offsetHeight}px`;
    }
    p.style.opacity = on ? "1" : "0";
    if (jump) {
      void p.offsetWidth;
      p.style.transitionProperty = "";
    }
  };
  // Every render: the selection, labels or order may have changed.
  useLayoutEffect(place);
  useLayoutEffect(() => {
    const o = new ResizeObserver(place);
    o.observe(root.current!);
    return () => o.disconnect();
  }, []);
  return (
    <div ref={root} className={`slides ${className}`}>
      <span ref={pill} className="slide-pill" aria-hidden />
      {children}
    </div>
  );
}
