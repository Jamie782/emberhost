import { lazy, useState, type ComponentType } from "react";

/**
 * A page in its own chunk that can be fetched before it is needed. Once it is
 * here it renders at once, without the placeholder that lazy() always shows.
 */
export function preloadable<P extends object>(load: () => Promise<{ default: ComponentType<P> }>) {
  let ready: ComponentType<P> | null = null;
  const fetch = () => load().then((m) => ((ready = m.default), m));
  const Lazy = lazy(fetch) as unknown as ComponentType<P>;
  function Page(props: P) {
    // Fixed per mount, so a page is not remounted when its chunk arrives.
    const [View] = useState<ComponentType<P>>(() => ready ?? Lazy);
    return <View {...props} />;
  }
  return Object.assign(Page, { preload: () => void fetch().catch(() => {}) });
}

/** Fetch pages while nothing else is going on. */
export function preloadIdle(pages: { preload: () => void }[]) {
  const t = setTimeout(() => pages.forEach((p) => p.preload()), 250);
  return () => clearTimeout(t);
}
