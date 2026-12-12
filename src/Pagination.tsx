import { useState, useRef, type ReactNode } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import "./pagination.css";

export type Page = { page: number; size: number };
export const firstPage: Page = { page: 0, size: 25 };
export function lastPage(total: number, size: number) {
  return Math.max(0, Math.ceil(total / size) - 1);
}

type Props = Page & {
  total: number;
  label: string;
  change: (next: Page) => void;
  disabled?: boolean;
};
export function Pagination({
  page,
  size,
  total,
  label,
  change,
  disabled,
}: Props) {
  if (!total) return null;
  const last = lastPage(total, size);
  const current = Math.min(page, last);
  const start = Math.max(0, Math.min(current - 1, last - 2));
  const fmt = (n: number) => n.toLocaleString("en-US");
  return (
    <div role="group" aria-label={label + " pagination"} className="pager">
      <div className="pageSummary">
        <span role="status">
          Showing {fmt(current * size + 1)}–
          {fmt(Math.min(total, (current + 1) * size))} of {fmt(total)}
        </span>
        <label>
          Rows
          <select
            disabled={disabled}
            aria-label={label + " rows per page"}
            value={size}
            onChange={(e) => change({ page: 0, size: Number(e.target.value) })}
          >
            {[10, 25, 50, 100].map((n) => (
              <option key={n}>{n}</option>
            ))}
          </select>
        </label>
      </div>
      {last > 0 && (
        <div className="pageButtons">
          <button
            type="button"
            title="Previous page"
            aria-label="Previous page"
            disabled={disabled || !current}
            onClick={() => change({ page: current - 1, size })}
          >
            <ChevronLeft size={18} />
          </button>
          {Array.from(
            { length: Math.min(3, last + 1) },
            (_, i) => start + i,
          ).map((n) => (
            <button
              type="button"
              key={n}
              aria-current={n === current ? "page" : undefined}
              aria-label={"Page " + (n + 1)}
              disabled={disabled}
              onClick={() => {
                if (n !== current) change({ page: n, size });
              }}
            >
              {n + 1}
            </button>
          ))}
          <button
            type="button"
            title="Next page"
            aria-label="Next page"
            disabled={disabled || current === last}
            onClick={() => change({ page: current + 1, size })}
          >
            <ChevronRight size={18} />
          </button>
        </div>
      )}
    </div>
  );
}

export function PagedRows<T>({
  items,
  label,
  children,
}: {
  items: T[];
  label: string;
  children: (item: T) => ReactNode;
}) {
  const [state, set] = useState({ ...firstPage, size: 10 });
  const top = useRef<HTMLDivElement>(null);
  const { size } = state;
  const page = Math.min(state.page, lastPage(items.length, size));
  return (
    <>
      <div className="pageRows" ref={top}>
        {items
          .slice(page * size, (page + 1) * size)
          .map((item) => children(item))}
      </div>
      <Pagination
        label={label}
        page={page}
        size={size}
        total={items.length}
        change={(next) => {
          set(next);
          if (top.current && top.current.getBoundingClientRect().top < 48)
            top.current.scrollIntoView({ block: "start" });
        }}
      />
    </>
  );
}
