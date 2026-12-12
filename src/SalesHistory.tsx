import { Pagination, firstPage, lastPage } from "./Pagination";
import { Skeleton } from "./ui";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "lucide-react";
import { Modal } from "./Products";
import { currency, ReceiptDialog, type Receipt } from "./Receipt";
import "./history.css";

type Kind = "Void" | "Refund";
type Sale = {
  id: number;
  number: string;
  time: string;
  cashier: string;
  method: string;
  total: string;
  currency: string;
  kind: Kind | null;
};
type Listing = {
  sales: Sale[];
  cashiers: { id: number; name: string }[];
  total: number;
};
type Detail = {
  receipt: Receipt;
  reversal: { kind: Kind; reason: string; admin: string; time: string } | null;
};
const status = { Void: "Voided", Refund: "Refunded" };
const initial = {
  method: "",
  status: "",
  cashier: null as number | null,
  from: "",
  to: "",
  ...firstPage,
  size: 50,
};

export default function SalesHistory({ admin }: { admin: boolean }) {
  const [filters, set] = useState(initial);
  const [list, load] = useState<Listing>();
  const [error, fail] = useState("");
  const [selected, pick] = useState<number>();
  const [version, refresh] = useState(0);
  const [message, notify] = useState("");
  useEffect(() => {
    let live = true;
    invoke<Listing>("sales_list", { filters })
      .then((v) => {
        if (!live) return;
        const last = lastPage(v.total, filters.size);
        if (filters.page > last) {
          set({ ...filters, page: last });
          return;
        }
        load(v);
      })
      .catch((e) => {
        if (live) fail(String(e));
      });
    return () => {
      live = false;
    };
  }, [filters, version]);
  function reset() {
    load(undefined);
    fail("");
    notify("");
    pick(undefined);
  }
  function filter(change: Partial<typeof initial>) {
    reset();
    set({ ...filters, page: 0, ...change });
  }
  function reload() {
    reset();
    refresh((n) => n + 1);
  }
  return (
    <div className="history">
      <section className="sales">
        <div className="tools">
          <h1>Sales history</h1>
          <button aria-label="Refresh history" onClick={reload}>
            <RefreshCw size={18} />
          </button>
        </div>
        <div className="tools">
          <button
            aria-pressed={
              !filters.method &&
              !filters.status &&
              !filters.from &&
              !filters.to &&
              !filters.cashier
            }
            onClick={() => filter({ ...initial, size: filters.size })}
          >
            All
          </button>
          {["Cash", "E-wallet"].map((method) => (
            <button
              key={method}
              aria-pressed={filters.method === method}
              onClick={() =>
                filter({ method: filters.method === method ? "" : method })
              }
            >
              {method}
            </button>
          ))}
          {(["Void", "Refund"] as const).map((kind) => (
            <button
              key={kind}
              aria-pressed={filters.status === kind}
              onClick={() =>
                filter({ status: filters.status === kind ? "" : kind })
              }
            >
              {status[kind]}
            </button>
          ))}
        </div>
        <div className="tools dates">
          <label>
            From
            <input
              type="date"
              value={filters.from}
              onChange={(e) => filter({ from: e.target.value })}
            />
          </label>
          <label>
            To
            <input
              type="date"
              value={filters.to}
              onChange={(e) => filter({ to: e.target.value })}
            />
          </label>
          {admin && (
            <label>
              Cashier
              <select
                value={filters.cashier ?? ""}
                onChange={(e) =>
                  filter({ cashier: Number(e.target.value) || null })
                }
              >
                <option value="">All cashiers</option>
                {list?.cashiers.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
        {message && <p role="status">{message}</p>}
        {error ? (
          <>
            <div role="alert">{error}</div>
            <button onClick={reload}>Retry</button>
          </>
        ) : !list ? (
          <Skeleton view="sales" />
        ) : (
          <>
            <div className="rows">
              {list.sales.length ? (
                list.sales.map((s) => (
                  <button
                    key={s.id}
                    className="saleRow"
                    aria-pressed={selected === s.id}
                    onClick={() => {
                      pick(s.id);
                      notify("");
                    }}
                  >
                    <b>#{s.number}</b>
                    <span>
                      {s.time} · {s.cashier} · {s.method}
                    </span>
                    {s.kind && <span className="warn">{status[s.kind]}</span>}
                    <b>
                      {currency(s.currency)}
                      {s.total}
                    </b>
                  </button>
                ))
              ) : (
                <p>No sales match this filter.</p>
              )}
            </div>
            <Pagination
              label="Sales"
              page={filters.page}
              size={filters.size}
              total={list.total}
              change={filter}
            />
          </>
        )}
      </section>
      <aside className="salePanel">
        {selected ? (
          <ReceiptPanel
            key={selected + ":" + version}
            id={selected}
            admin={admin}
            saved={(kind) => {
              load(undefined);
              fail("");
              notify(status[kind] + ". Stock restored.");
              refresh((n) => n + 1);
            }}
          />
        ) : (
          <p>Select a sale to see its receipt.</p>
        )}
      </aside>
    </div>
  );
}

function ReceiptPanel({
  id,
  admin,
  saved,
}: {
  id: number;
  admin: boolean;
  saved: (kind: Kind) => void;
}) {
  const [detail, show] = useState<Detail>();
  const [error, fail] = useState("");
  const [attempt, retry] = useState(0);
  const [printing, print] = useState(false);
  const [editing, edit] = useState(false);
  useEffect(() => {
    let live = true;
    invoke<Detail>("sale_detail", { id })
      .then((v) => {
        if (live) show(v);
      })
      .catch((e) => {
        if (live) fail(String(e));
      });
    return () => {
      live = false;
    };
  }, [id, attempt]);
  if (error)
    return (
      <>
        <div role="alert">{error}</div>
        <button
          onClick={() => {
            fail("");
            retry((n) => n + 1);
          }}
        >
          Retry
        </button>
      </>
    );
  if (!detail) return <Skeleton view="receipt" />;
  const { receipt: r, reversal } = detail;
  const h = r.header;
  const symbol = currency(h.currency);
  return (
    <>
      <h2>#{h.number}</h2>
      <p>
        {h.time} · {h.cashier} · {h.method}
      </p>
      {r.lines.map((l, i) => (
        <div key={i}>
          <div className="split">
            <span>
              {l.qty} × {l.name}
            </span>
            <span>
              {symbol}
              {l.total}
            </span>
          </div>
          <p>
            {symbol}
            {l.price} each
            {l.discount !== "0.00" ? " · Discount " + symbol + l.discount : ""}
          </p>
        </div>
      ))}
      {(r.cart !== "0.00" || r.items !== "0.00" || r.tax !== "0.00") && (
        <div className="breakdown">
          <p className="split">
            Subtotal
            <span>
              {symbol}
              {r.subtotal}
            </span>
          </p>
          {r.items !== "0.00" && (
            <p className="split">
              Item discounts
              <span>
                −{symbol}
                {r.items}
              </span>
            </p>
          )}
          {r.cart !== "0.00" && (
            <p className="split">
              Cart discount
              <span>
                −{symbol}
                {r.cart}
              </span>
            </p>
          )}
          {r.tax !== "0.00" && (
            <p className="split">
              Tax
              <span>
                {symbol}
                {r.tax}
              </span>
            </p>
          )}
        </div>
      )}
      <strong className="split">
        Total
        <span>
          {symbol}
          {r.total}
        </span>
      </strong>
      {h.cash !== null ? (
        <p>
          Cash {symbol}
          {h.cash} · Change {symbol}
          {h.change}
        </p>
      ) : (
        <p>Reference {h.reference}</p>
      )}
      {reversal && (
        <div className="reversal">
          <b>
            {status[reversal.kind]} by {reversal.admin}
          </b>
          <p>{reversal.time}</p>
          {reversal.reason}
        </div>
      )}
      <button onClick={() => print(true)}>Reprint receipt</button>
      {admin && !reversal && (
        <button className="warn" onClick={() => edit(true)}>
          Void or refund
        </button>
      )}
      {printing && <ReceiptDialog receipt={r} close={() => print(false)} />}
      {editing && (
        <Reverse id={id} receipt={r} close={() => edit(false)} saved={saved} />
      )}
    </>
  );
}

function Reverse({
  id,
  receipt,
  close,
  saved,
}: {
  id: number;
  receipt: Receipt;
  close: () => void;
  saved: (kind: Kind) => void;
}) {
  const [kind, choose] = useState<Kind>("Void");
  const [reason, set] = useState("");
  const [busy, lock] = useState(false);
  const [error, fail] = useState("");
  const h = receipt.header;
  async function submit() {
    if (busy || !reason.trim()) return;
    lock(true);
    fail("");
    try {
      await invoke("reverse_sale", { id, kind, reason });
      saved(kind);
    } catch (e) {
      fail(String(e));
      lock(false);
    }
  }
  return (
    <Modal title={"Void or refund #" + h.number} close={close} busy={busy}>
      <fieldset disabled={busy}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <div className="actions">
            {(["Void", "Refund"] as const).map((k) => (
              <button
                key={k}
                type="button"
                aria-pressed={k === kind}
                onClick={() => choose(k)}
              >
                {k}
              </button>
            ))}
          </div>
          <b>
            {kind === "Void"
              ? "Cancel a mistaken sale"
              : "Record a full return"}{" "}
            · {currency(h.currency)}
            {receipt.total}
          </b>
          <p>All items will return to stock. This cannot be undone.</p>
          <p>
            {h.method === "Cash"
              ? "Handle any cash return at the register."
              : "Return any funds separately in the e-wallet. Simple POS only records the reversal."}
          </p>
          <label>
            Reason (required)
            <input
              autoFocus
              required
              maxLength={240}
              value={reason}
              onChange={(e) => set(e.target.value)}
              placeholder={
                kind === "Void"
                  ? "Wrong item scanned"
                  : "Customer returned all items"
              }
            />
          </label>
          {error && <div role="alert">{error}</div>}
          <div className="actions">
            <button type="button" onClick={close}>
              Cancel
            </button>
            <button className="primary" disabled={!reason.trim() || busy}>
              {busy ? "Saving…" : "Confirm " + kind.toLowerCase()}
            </button>
          </div>
        </form>
      </fieldset>
    </Modal>
  );
}
