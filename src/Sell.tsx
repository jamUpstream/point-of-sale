import { ShoppingBasket } from "lucide-react";
import { Skeleton } from "./ui";
import {
  useEffect,
  useRef,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "lucide-react";
import { Photo, Modal, type Product, type Catalog } from "./Products";
import { currency, ReceiptDialog, type Quote, type Receipt } from "./Receipt";
import "./sell.css";

type Discount = { percent: boolean; value: string };
type Line = { id: number; qty: number; price: string; discount: Discount };
export type Cart = { lines: Line[]; discount: Discount; held: number | null };
const none = { percent: true, value: "" };
export const blank: Cart = { lines: [], discount: none, held: null };
const describe = (d: Discount) =>
  d.value ? d.value + (d.percent ? "%" : "") : "Discount";
function reconcile(cart: Cart, data: Catalog) {
  const warnings: string[] = [];
  const lines = cart.lines.map((l) => {
    const p = data.products.find((p) => p.id === l.id);
    if (!p) {
      warnings.push("A product was archived. Remove it to continue.");
      return l;
    }
    if (l.price !== p.price)
      warnings.push(
        p.name + " changed from " + l.price + " to " + p.price + ".",
      );
    if (l.qty > p.stock)
      warnings.push(p.name + ": only " + p.stock + " available.");
    return { ...l, price: p.price };
  });
  return { cart: { ...cart, lines }, message: warnings.join(" ") };
}
export default function Sell({
  cart,
  setCart,
}: {
  cart: Cart;
  setCart: Dispatch<SetStateAction<Cart>>;
}) {
  const [data, setData] = useState<Catalog>();
  const [held, setHeld] = useState<Cart | null>(null);
  const [query, search] = useState("");
  const [category, choose] = useState("");
  const [busy, lock] = useState(false);
  const [notice, notify] = useState("");
  const [error, fail] = useState("");
  const [result, show] = useState<{
    cart: Cart;
    quote?: Quote;
    error?: string;
  }>();
  const [modal, open] = useState<"pay" | "cancel" | number>();
  const [receipt, print] = useState<Receipt>();
  const input = useRef<HTMLInputElement>(null);
  const request = useRef("");
  const empty = !cart.lines.length;
  const quote = result?.cart === cart ? result.quote : undefined;
  const problem = result?.cart === cart ? result.error : undefined;
  const lookup = (id: number) => data?.products.find((p) => p.id === id);
  async function reload(source: Cart = cart) {
    lock(true);
    fail("");
    notify("");
    try {
      const [catalog, saved] = await Promise.all([
        invoke<Catalog>("catalog"),
        invoke<Cart | null>("held"),
      ]);
      setData(catalog);
      setHeld(saved);
      if (!catalog.categories.some((c) => c.name === category)) choose("");
      if (source !== blank) {
        const next = reconcile(source, catalog);
        if (source.held && source.held !== saved?.held) {
          setCart(blank);
          fail(
            "This held sale was updated or completed elsewhere. Check the current hold.",
          );
          return;
        }
        setCart(next.cart);
        notify(next.message);
      }
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  useEffect(() => {
    void reload();
  }, []);
  useEffect(() => {
    let live = true;
    request.current = "";
    if (!empty)
      invoke<Quote>("preview", { cart })
        .then((quote) => {
          if (live) show({ cart, quote });
        })
        .catch((e) => {
          if (live) show({ cart, error: String(e) });
        });
    return () => {
      live = false;
    };
  }, [cart]);
  function close() {
    open(undefined);
    fail("");
    input.current?.focus();
  }
  function update(next: Cart) {
    fail("");
    notify("");
    setCart(next);
  }
  function add(p: Product) {
    const line = cart.lines.find((l) => l.id === p.id);
    if ((line?.qty ?? 0) >= p.stock) {
      fail("No more stock for " + p.name + ".");
      return;
    }
    update({
      ...cart,
      lines: line
        ? cart.lines.map((l) => (l === line ? { ...l, qty: l.qty + 1 } : l))
        : [...cart.lines, { id: p.id, qty: 1, price: p.price, discount: none }],
    });
  }
  function minus(line: Line) {
    if (cart.lines.length === 1 && line.qty === 1) {
      open("cancel");
      return;
    }
    update({
      ...cart,
      lines: cart.lines.flatMap((l) =>
        l !== line ? [l] : line.qty > 1 ? [{ ...l, qty: l.qty - 1 }] : [],
      ),
    });
  }
  async function hold() {
    if (busy) return;
    if (held && !cart.held) {
      if (!empty) {
        fail("Finish or cancel the current sale before resuming.");
        return;
      }
      await reload(held);
      return;
    }
    if (!quote) return;
    lock(true);
    try {
      await invoke("hold", { cart });
      setCart(blank);
      await reload(blank);
      notify("Sale held. Stock is not reserved.");
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  async function cancel() {
    lock(true);
    try {
      if (cart.held) {
        await invoke("discard", { id: cart.held });
        setHeld(null);
      }
      update(blank);
      close();
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  function pay() {
    if (quote && !busy) {
      fail("");
      if (!request.current) request.current = crypto.randomUUID();
      open("pay");
    }
  }
  async function complete(method: string, value: string) {
    if (!quote || busy) return;
    lock(true);
    fail("");
    try {
      const r = await invoke<Receipt>("checkout", {
        cart,
        pay: { method, value, request: request.current, expected: quote.total },
      });
      setCart(blank);
      open(undefined);
      print(r);
      search("");
      choose("");
      await reload(blank);
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  useEffect(() => {
    function keys(e: KeyboardEvent) {
      if (
        document.querySelector("dialog[open]") ||
        receipt ||
        modal !== undefined ||
        busy ||
        e.repeat ||
        e.altKey ||
        e.ctrlKey ||
        e.metaKey
      )
        return;
      switch (e.key) {
        case "F2":
          input.current?.focus();
          input.current?.select();
          break;
        case "F4":
          void hold();
          break;
        case "F9":
          pay();
          break;
        case "Escape":
          if (query) search("");
          else if (!empty) open("cancel");
          break;
        default:
          return;
      }
      e.preventDefault();
    }
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });
  if (!data)
    return error ? (
      <>
        <div role="alert">{error}</div>
        <button onClick={() => reload()}>Retry</button>
      </>
    ) : (
      <Skeleton view="register" />
    );
  const symbol = currency(data.currency);
  const term = query.trim().toLowerCase();
  const products = data.products.filter(
    (p) =>
      (!category || p.category === category) &&
      [p.name, p.sku, p.barcode].some((s) => s.toLowerCase().includes(term)),
  );
  const current =
    typeof modal === "number"
      ? (cart.lines.find((l) => l.id === modal)?.discount ?? cart.discount)
      : none;
  const resume = !!held && !cart.held;
  const alert = error && <div role="alert">{error}</div>;
  return (
    <div className="register">
      <section className="browse">
        <div className="find">
          <input
            ref={input}
            autoFocus
            aria-label="Search products"
            placeholder="Search name or scan barcode (F2)"
            value={query}
            disabled={busy}
            onChange={(e) => search(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Enter" || !term || e.repeat) return;
              const match =
                data.products.find(
                  (p) =>
                    p.sku.toLowerCase() === term ||
                    p.barcode.toLowerCase() === term,
                ) ??
                (products.length === 1 &&
                products[0].name.toLowerCase() === term
                  ? products[0]
                  : undefined);
              if (match) {
                add(match);
                search("");
              } else {
                fail("No unique product found.");
                input.current?.select();
              }
            }}
          />
          <button
            aria-label="Refresh products"
            disabled={busy}
            onClick={() => reload()}
          >
            <RefreshCw size={17} />
          </button>
        </div>
        <div className="chips">
          {["", ...data.categories.map((c) => c.name)].map((c) => (
            <button
              key={c}
              aria-pressed={category === c}
              onClick={() => choose(c)}
            >
              {c || "All"}
            </button>
          ))}
        </div>
        {modal === undefined && alert}
        {notice && <p role="status">{notice}</p>}
        {!products.length && (
          <p className="noItems">
            {data.products.length
              ? "No products found."
              : "No products yet. Add items in Products to start selling."}
          </p>
        )}
        <div className="tiles">
          {products.map((p) => (
            <button
              key={p.id}
              disabled={busy || !p.stock}
              onClick={() => add(p)}
            >
              <Photo product={p} />
              <strong>{p.name}</strong>
              <small className={p.stock <= p.reorder ? "warn" : ""}>
                {p.stock
                  ? p.stock +
                    (p.stock <= p.reorder ? " left · Low" : " in stock")
                  : "Out of stock"}
              </small>
              <b>
                {symbol}
                {p.price}
              </b>
            </button>
          ))}
        </div>
      </section>
      <aside className="basket">
        <h2>{cart.held ? "Resumed sale" : "Current sale"}</h2>
        <div className="lines">
          {empty && (
            <p className="noItems">
              <ShoppingBasket size={32} aria-hidden />
              <strong>No items yet.</strong>
              <br />
              Scan or tap a product.
            </p>
          )}
          {cart.lines.map((l, i) => {
            const p = lookup(l.id);
            return (
              <div className="line" key={l.id}>
                <strong className="split">
                  <span>{p?.name ?? "Archived product"}</span>
                  <span>{quote ? symbol + quote.lines[i].total : "—"}</span>
                </strong>
                <div className="tools">
                  <button
                    disabled={busy}
                    aria-label="Remove one"
                    onClick={() => minus(l)}
                  >
                    −
                  </button>
                  {l.qty}
                  <button
                    aria-label="Add one"
                    disabled={busy || !p || l.qty >= p.stock}
                    onClick={() => p && add(p)}
                  >
                    +
                  </button>
                  <button
                    disabled={busy}
                    aria-label={"Discount " + p?.name}
                    aria-pressed={!!l.discount.value}
                    onClick={() => open(l.id)}
                  >
                    {describe(l.discount)}
                  </button>
                </div>
                {(!p || p.stock < l.qty) && (
                  <button
                    disabled={busy}
                    onClick={() =>
                      cart.lines.length === 1
                        ? open("cancel")
                        : update({
                            ...cart,
                            lines: cart.lines.filter((x) => x !== l),
                          })
                    }
                  >
                    Remove item
                  </button>
                )}
              </div>
            );
          })}
        </div>
        {problem && <div role="alert">{problem}</div>}
        <div className="split">
          <button
            aria-pressed={!!cart.discount.value}
            disabled={empty || busy}
            onClick={() => open(0)}
          >
            {cart.discount.value
              ? "Cart: " + describe(cart.discount)
              : "Cart discount"}
          </button>
          <span>
            −{symbol}
            {quote?.cart ?? "0.00"}
          </span>
        </div>
        {quote && quote.items !== "0.00" && (
          <div className="split">
            Item discounts
            <span>
              −{symbol}
              {quote.items}
            </span>
          </div>
        )}
        {quote && quote.tax !== "0.00" && (
          <div className="split">
            Tax
            <span>
              {symbol}
              {quote.tax}
            </span>
          </div>
        )}
        <strong className="split">
          Total
          <span className="total">
            {empty ? symbol + "0.00" : quote ? symbol + quote.total : "—"}
          </span>
        </strong>
        <div className="actions">
          <button disabled={busy || (resume ? !empty : !quote)} onClick={hold}>
            {resume ? "Resume held" : "Hold"}
          </button>
          <button disabled={empty || busy} onClick={() => open("cancel")}>
            Cancel
          </button>
        </div>
        <button disabled={!quote || busy} className="primary pay" onClick={pay}>
          Pay (F9)
        </button>
      </aside>
      {typeof modal === "number" && (
        <DiscountDialog
          current={current}
          item={modal !== 0}
          close={close}
          apply={(d) => {
            update(
              modal
                ? {
                    ...cart,
                    lines: cart.lines.map((l) =>
                      l.id === modal ? { ...l, discount: d } : l,
                    ),
                  }
                : { ...cart, discount: d },
            );
            close();
          }}
        />
      )}
      {modal === "cancel" && (
        <Modal title="Cancel sale?" close={close} busy={busy}>
          <fieldset disabled={busy}>
            {alert}
            <p>
              {cart.held
                ? "This will also remove the held copy."
                : "This will clear the current cart."}
            </p>
            <div className="actions">
              <button onClick={close}>Keep sale</button>
              <button className="warn" onClick={cancel}>
                Cancel sale
              </button>
            </div>
          </fieldset>
        </Modal>
      )}
      {modal === "pay" && quote && (
        <Pay
          total={quote.total}
          symbol={symbol}
          busy={busy}
          close={close}
          error={error}
          complete={complete}
        />
      )}
      {receipt && (
        <ReceiptDialog
          receipt={receipt}
          close={() => {
            print(undefined);
            input.current?.focus();
          }}
        />
      )}
    </div>
  );
}
function DiscountDialog({
  current,
  item,
  apply,
  close,
}: {
  current: Discount;
  item: boolean;
  apply: (d: Discount) => void;
  close: () => void;
}) {
  const [d, set] = useState(current);
  return (
    <Modal
      title={item ? "Item discount" : "Cart discount"}
      close={close}
      busy={false}
    >
      <fieldset>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            apply(d);
          }}
        >
          <div className="actions">
            {[true, false].map((percent) => (
              <button
                key={String(percent)}
                type="button"
                aria-pressed={percent === d.percent}
                onClick={() => set({ ...d, percent })}
              >
                {percent ? "Percentage" : "Fixed amount"}
              </button>
            ))}
          </div>
          <label>
            {d.percent ? "Percentage (%)" : "Amount"}
            <input
              autoFocus
              inputMode="decimal"
              required
              pattern="[0-9]{1,9}([.][0-9]{1,2})?"
              value={d.value}
              onChange={(e) => set({ ...d, value: e.target.value })}
            />
          </label>
          <div className="actions">
            <button type="button" onClick={() => apply(none)}>
              Remove discount
            </button>
            <button className="primary">Apply discount</button>
          </div>
        </form>
      </fieldset>
    </Modal>
  );
}
const toCents = (s: string) => {
  const [a, b = ""] = s.split(".");
  return BigInt(a) * 100n + BigInt(b.padEnd(2, "0"));
};
const decimal = (n: bigint) =>
  String(n / 100n) + "." + String(n % 100n).padStart(2, "0");
function Pay({
  total,
  symbol,
  busy,
  error,
  complete,
  close,
}: {
  total: string;
  symbol: string;
  busy: boolean;
  error: string;
  complete: (method: string, value: string) => void;
  close: () => void;
}) {
  const [method, select] = useState("Cash");
  const [value, set] = useState("");
  const cash = method === "Cash";
  const due = toCents(total);
  const change = /^[0-9]{1,17}([.][0-9]{0,2})?$/.test(value)
    ? toCents(value) - due
    : null;
  return (
    <Modal title={"Payment · " + symbol + total} close={close} busy={busy}>
      <fieldset disabled={busy}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            complete(method, value);
          }}
        >
          <div className="actions">
            {["Cash", "E-wallet"].map((m) => (
              <button
                type="button"
                key={m}
                aria-pressed={m === method}
                onClick={() => {
                  select(m);
                  set("");
                }}
              >
                {m}
              </button>
            ))}
          </div>
          {cash ? (
            <>
              <label>
                Cash received
                <input
                  autoFocus
                  inputMode="decimal"
                  value={value}
                  onChange={(e) => set(e.target.value)}
                />
              </label>
              <div className="tools">
                <button type="button" onClick={() => set(total)}>
                  Exact
                </button>
                {[100, 200, 500, 1000]
                  .filter((n) => BigInt(n) * 100n >= due)
                  .slice(0, 3)
                  .map((n) => (
                    <button
                      type="button"
                      key={n}
                      onClick={() => set(String(n))}
                    >
                      {symbol}
                      {n}
                    </button>
                  ))}
              </div>
              <strong>
                {change === null
                  ? "Enter cash received"
                  : change < 0n
                    ? "Short by " + symbol + decimal(-change)
                    : "Change " + symbol + decimal(change)}
              </strong>
            </>
          ) : (
            <>
              <label>
                Reference number
                <input
                  autoFocus
                  maxLength={120}
                  value={value}
                  onChange={(e) => set(e.target.value)}
                />
              </label>
              <p>Confirm payment in your wallet before completing this sale.</p>
            </>
          )}
          {error && <div role="alert">{error}</div>}
          <button
            className="primary"
            disabled={
              busy || (cash ? change === null || change < 0n : !value.trim())
            }
          >
            {busy ? "Saving…" : "Complete sale"}
          </button>
        </form>
      </fieldset>
    </Modal>
  );
}
