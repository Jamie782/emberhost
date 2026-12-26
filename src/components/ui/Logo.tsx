/** The EmberHost mark: a faceted ember, readable down to 16 pixels. */
export function Logo({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <path fill="#8C2F3A" d="M32 4 12 26v18l20 16z" />
      <path fill="#BC414C" d="M32 4l20 22v18L32 60z" />
      <path fill="#E07A72" d="M32 28 22 39v8l10 8z" />
      <path fill="#F6B9A6" d="M32 28l10 11v8l-10 8z" />
      <path fill="#6E2430" d="M12 26l10 13v8L12 44z" />
      <path fill="#9C3642" d="M52 26 42 39v8l10-3z" />
    </svg>
  );
}
