import { Moon, Sun } from "lucide-react";

export function ThemeSwitch({
  dark,
  busy,
  toggle,
}: {
  dark: boolean;
  busy: boolean;
  toggle: () => void;
}) {
  const Icon = dark ? Moon : Sun;
  return (
    <button
      type="button"
      className="themeSwitch"
      role="switch"
      aria-label="Dark mode"
      title="Dark mode"
      aria-checked={dark}
      aria-disabled={busy}
      onClick={busy ? undefined : toggle}
    >
      <Icon size={17} aria-hidden />
      <span>Dark mode</span>
      <i aria-hidden />
    </button>
  );
}

export function Skeleton({
  view,
}: {
  view:
    | "store"
    | "register"
    | "products"
    | "sales"
    | "receipt"
    | "history"
    | "settings"
    | "report";
}) {
  const count = {
    store: 4,
    register: 12,
    products: 8,
    sales: 6,
    receipt: 5,
    history: 3,
    settings: 3,
    report: 4,
  }[view];
  const blocks = Array.from({ length: count }, (_, i) => (
    <i key={i} aria-hidden />
  ));
  return (
    <div role="status" aria-busy="true" className={"skeleton sk-" + view}>
      <span className="srOnly">Loading {view}…</span>
      {view === "register" ? (
        <>
          <div className="skCatalog" aria-hidden>
            <i />
            <i />
            {blocks}
          </div>
          <div className="skCart" aria-hidden>
            <i />
            <i />
            <i />
          </div>
        </>
      ) : (
        blocks
      )}
    </div>
  );
}
