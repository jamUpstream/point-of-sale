import { Pagination, PagedRows, firstPage, lastPage } from "./Pagination";
import { Skeleton } from "./ui";
import {
  useLayoutEffect,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { X, Pencil, Archive } from "lucide-react";
import "./products.css";

type Category = { id: number; name: string };
export type Product = {
  id: number;
  name: string;
  sku: string;
  barcode: string;
  category: string;
  cost: string;
  price: string;
  stock: number;
  reorder: number;
  photo: boolean;
};
export type Catalog = {
  categories: Category[];
  products: Product[];
  currency: string;
};
type Movement = {
  delta: number;
  reason: string;
  kind: string;
  actor: string;
  time: string;
};
type Perform = (task: () => Promise<string | void>, close?: boolean) => void;
const low = (p: Product) => p.stock <= p.reorder;
export function Modal({
  children,
  title,
  close,
  busy,
}: {
  children: ReactNode;
  title: string;
  close: () => void;
  busy: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const backdrop = useRef(false);
  function outside(d: HTMLDialogElement, x: number, y: number) {
    const r = d.getBoundingClientRect();
    return x < r.left || x > r.right || y < r.top || y > r.bottom;
  }
  useLayoutEffect(() => {
    const d = ref.current!;
    const input = d.querySelector<HTMLInputElement>(
      "input:enabled:not([readonly]):not([type=file]):not([type=hidden])",
    );
    if (input) input.autofocus = true;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={title}
      onPointerDown={(e) => {
        backdrop.current =
          e.target === e.currentTarget &&
          outside(e.currentTarget, e.clientX, e.clientY);
      }}
      onClick={(e) => {
        const startedOutside = backdrop.current;
        backdrop.current = false;
        if (
          startedOutside &&
          e.target === e.currentTarget &&
          !busy &&
          outside(e.currentTarget, e.clientX, e.clientY) &&
          !e.currentTarget.querySelector("input,select,textarea")
        )
          close();
      }}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
    >
      <header>
        <h2>{title}</h2>
        <button
          type="button"
          aria-label="Close"
          disabled={busy}
          onClick={close}
        >
          <X size={18} />
        </button>
      </header>
      <div className="modalBody">{children}</div>
    </dialog>
  );
}

export function Photo({
  product,
  preview,
}: {
  product: Product;
  preview?: string;
}) {
  const [src, setSrc] = useState("");
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!product.photo || preview !== undefined) return;
    let live = true;
    const obs = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        obs.disconnect();
        invoke<string>("product_photo", { id: product.id })
          .then((url) => {
            if (live) setSrc(url);
          })
          .catch(() => {
            if (live) setSrc("");
          });
      }
    });
    obs.observe(ref.current!);
    return () => {
      live = false;
      obs.disconnect();
    };
  }, [product, preview]);
  const url = preview ?? src;
  return (
    <span ref={ref} className="thumb">
      {url ? (
        <img src={url} alt="" />
      ) : (
        product.name
          .trim()
          .split(/\s+/)
          .slice(0, 2)
          .map((w) => Array.from(w)[0])
          .join("")
          .toUpperCase() || "No photo"
      )}
    </span>
  );
}

const empty: Product = {
  id: 0,
  name: "",
  category: "",
  sku: "",
  barcode: "",
  cost: "",
  price: "",
  stock: 0,
  reorder: 0,
  photo: false,
};
export default function Products({ admin }: { admin: boolean }) {
  const [data, setData] = useState<Catalog & { total: number; low: number }>();
  const [paging, setPaging] = useState(firstPage);
  const [version, refresh] = useState(0);
  const [pending, waiting] = useState(false);
  const [query, search] = useState("");
  const [only, toggle] = useState(false);
  const [modal, open] = useState<Product | 0 | "categories" | "import">();
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [busy, lock] = useState(false);
  const [file, pick] = useState<File>();
  const [confirmation, ask] = useState<{ text: string; yes: () => void }>();
  const confirm = (text: string, yes: () => void) => ask({ text, yes });
  const close = () => {
    open(undefined);
    fail("");
    pick(undefined);
  };
  function reload() {
    refresh((n) => n + 1);
  }
  useEffect(() => {
    let live = true;
    waiting(true);
    const timer = setTimeout(
      () => {
        invoke<Catalog & { total: number; low: number }>("product_list", {
          ...paging,
          query,
          only,
        })
          .then((result) => {
            if (!live) return;
            const last = lastPage(result.total, paging.size);
            if (paging.page > last) {
              setPaging({ ...paging, page: last });
              return;
            }
            setData(result);
            waiting(false);
          })
          .catch((e) => {
            if (live) {
              waiting(false);
              setData(undefined);
              fail(String(e));
            }
          });
      },
      query ? 120 : 0,
    );
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [paging, query, only, version]);
  const perform: Perform = async (task, dismiss = true) => {
    if (busy) return;
    lock(true);
    fail("");
    notify("");
    try {
      const message = await task();
      if (dismiss) close();
      if (message) notify(message);
      reload();
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  };
  const alert = error && <div role="alert">{error}</div>;
  if (!data)
    return (
      <>
        {error ? (
          <>
            {alert}
            <button
              onClick={() => {
                fail("");
                reload();
              }}
            >
              Retry
            </button>
          </>
        ) : (
          <Skeleton view="products" />
        )}
      </>
    );
  const visible = data.products;
  const product = typeof modal === "object" ? modal : empty;
  const start = (id: typeof modal) => {
    open(id);
    fail("");
    notify("");
  };
  const amount = (value: string) =>
    (data.currency === "PHP" ? "₱" : data.currency + " ") + value;
  return (
    <div className="products">
      <div className="tools">
        <h1>Products</h1>
        <button
          aria-pressed={only}
          onClick={() => {
            toggle(!only);
            setPaging({ ...paging, page: 0 });
          }}
        >
          Low or out of stock ({data.low})
        </button>
        {admin && (
          <>
            <button disabled={busy} onClick={() => start("categories")}>
              Categories
            </button>
            <button disabled={busy} onClick={() => start("import")}>
              Import CSV
            </button>
            <button
              disabled={busy}
              onClick={() =>
                perform(async () =>
                  (await invoke<boolean>("export_csv"))
                    ? "Products exported."
                    : undefined,
                )
              }
            >
              Export CSV
            </button>
            <button
              disabled={busy}
              className="primary"
              onClick={() => start(0)}
            >
              Add product
            </button>
          </>
        )}
      </div>
      <input
        type="search"
        aria-label="Search product list"
        placeholder="Search products by name, SKU or barcode"
        value={query}
        onChange={(e) => {
          search(e.target.value);
          setPaging({ ...paging, page: 0 });
        }}
      />
      {modal === undefined &&
        (alert || (notice && <div role="status">{notice}</div>))}
      <div className="pt head">
        <span>Name</span>
        <span>Category</span>
        <span>Cost</span>
        <span>Price</span>
        <span>Stock</span>
      </div>
      <div
        className="rows"
        key={JSON.stringify([paging, query, only])}
        aria-busy={pending}
      >
        {visible.length ? (
          visible.map((p) => (
            <button
              className="pt"
              key={p.id}
              disabled={busy || pending}
              onClick={() => start(p)}
            >
              <span>
                <Photo product={p} />
                {p.name}
              </span>
              <span>{p.category || "—"}</span>
              <span>
                <small>Cost </small>
                {amount(p.cost)}
              </span>
              <span>
                <small>Price </small>
                {amount(p.price)}
              </span>
              <span className={low(p) ? "warn" : ""}>
                <small>Stock </small>
                {p.stock}
                {low(p) ? (p.stock ? " · Low" : " · Out") : ""}
              </span>
            </button>
          ))
        ) : (
          <p>
            {query.trim() || only
              ? "No matching products."
              : admin
                ? "No products yet. Add a product or import a CSV."
                : "No products yet."}
          </p>
        )}
      </div>
      <Pagination
        label="Products"
        {...paging}
        total={data.total}
        change={setPaging}
        disabled={busy || pending}
      />
      {modal !== undefined && (
        <Modal
          title={
            modal === "categories"
              ? "Categories"
              : modal === "import"
                ? "Import CSV"
                : !admin
                  ? "Product details"
                  : modal
                    ? "Edit product"
                    : "Add product"
          }
          close={close}
          busy={busy}
        >
          {alert}
          <fieldset disabled={busy}>
            {modal === "categories" ? (
              <Categories
                items={data.categories}
                perform={perform}
                confirm={confirm}
              />
            ) : modal === "import" ? (
              <>
                <p>
                  Choose a UTF-8 CSV up to 8 MB. Use these column names in
                  order, or export the product list as a template.
                </p>
                <code>name,sku,barcode,category,cost,price,stock,reorder</code>
                <input
                  aria-label="CSV file"
                  type="file"
                  accept=".csv"
                  onChange={(e) => pick(e.target.files?.[0])}
                />
                <p>
                  Matching SKUs replace product details and stock counts. New
                  SKUs create products. Photos and unlisted products stay
                  unchanged.
                </p>
                <button
                  className="primary"
                  disabled={!file}
                  onClick={() =>
                    file &&
                    confirm(
                      "Import " +
                        file.name +
                        " and replace matching product details and stock counts?",
                      () =>
                        perform(async () => {
                          if (file.size > 8388608)
                            throw Error("CSV exceeds 8 MB.");
                          const text = new TextDecoder("utf-8", {
                            fatal: true,
                          }).decode(await file.arrayBuffer());
                          const count = await invoke<number>("import_csv", {
                            text,
                          });
                          setPaging({ ...paging, page: 0 });
                          search("");
                          toggle(false);
                          return "Products imported: " + count;
                        }),
                    )
                  }
                >
                  Import products
                </button>
              </>
            ) : (
              <Editor
                product={product}
                adjusted={(stock) => open({ ...product, stock })}
                admin={admin}
                categories={data.categories}
                perform={perform}
                confirm={confirm}
                done={() => {
                  setPaging({ ...paging, page: 0 });
                  search("");
                  toggle(false);
                }}
              />
            )}
          </fieldset>
        </Modal>
      )}
      {confirmation && (
        <Modal title="Confirm change" close={() => ask(undefined)} busy={false}>
          <fieldset>
            <p>{confirmation.text}</p>
            <div className="tools">
              <button onClick={() => ask(undefined)}>Cancel</button>
              <button
                className="primary"
                onClick={() => {
                  ask(undefined);
                  confirmation.yes();
                }}
              >
                Confirm
              </button>
            </div>
          </fieldset>
        </Modal>
      )}
    </div>
  );
}

type Actions = {
  perform: Perform;
  confirm: (text: string, yes: () => void) => void;
};
const change = (change: object) => invoke<void>("change_inventory", { change });
function Categories({
  items,
  perform,
  confirm,
}: Actions & { items: Category[] }) {
  const [edit, set] = useState({ id: 0, name: "" });
  return (
    <>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          perform(async () => {
            await change({
              action: "Category",
              id: edit.id || null,
              name: edit.name,
            });
            set({ id: 0, name: "" });
          }, false);
        }}
      >
        <label>
          Category name
          <input
            required
            maxLength={80}
            value={edit.name}
            onChange={(e) => set({ ...edit, name: e.target.value })}
          />
        </label>
        <div className="tools">
          <button className="primary">
            {edit.id ? "Save name" : "Add category"}
          </button>
          {!!edit.id && (
            <button type="button" onClick={() => set({ id: 0, name: "" })}>
              Cancel edit
            </button>
          )}
        </div>
      </form>
      {!items.length && <p>No categories yet.</p>}
      {
        <PagedRows items={items} label="Categories">
          {(c) => (
            <div key={c.id} className="tools">
              <strong>{c.name}</strong>
              <button aria-label={"Rename " + c.name} onClick={() => set(c)}>
                <Pencil size={16} />
              </button>
              <button
                className="warn"
                aria-label={"Archive " + c.name}
                onClick={() =>
                  confirm("Archive " + c.name + "?", () =>
                    perform(async () => {
                      await change({ action: "RemoveCategory", id: c.id });
                      set({ id: 0, name: "" });
                    }, false),
                  )
                }
              >
                <Archive size={16} />
              </button>
            </div>
          )}
        </PagedRows>
      }
    </>
  );
}
function Editor({
  product: p,
  adjusted,
  admin,
  categories,
  perform,
  confirm,
  done,
}: Actions & {
  product: Product;
  adjusted: (stock: number) => void;
  admin: boolean;
  categories: Category[];
  done: () => void;
}) {
  const [name, rename] = useState(p.name);
  const [photo, select] = useState<string>();
  const [photoError, invalid] = useState("");
  const [reading, read] = useState(false);
  const [mode, setMode] = useState("Stock in");
  const [moves, history] = useState<Movement[]>();
  const [total, setTotal] = useState(0);
  const [paging, setPaging] = useState({ ...firstPage, size: 10 });
  const movementTop = useRef<HTMLElement>(null);
  const [err, setError] = useState("");
  const id = p.id;
  useEffect(() => {
    if (!id) return;
    let live = true;
    setError("");
    history(undefined);
    invoke<[Movement[], number]>("history", { id, ...paging })
      .then((v) => {
        if (live) {
          history(v[0]);
          setTotal(v[1]);
        }
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [id, p.stock, paging]);
  function choose(file: File) {
    invalid("");
    if (
      file.size > 8388608 ||
      !["image/jpeg", "image/png", "image/webp"].includes(file.type)
    ) {
      invalid("Choose a JPG, PNG or WebP up to 8 MB.");
      return;
    }
    read(true);
    const reader = new FileReader();
    reader.onload = () => select(String(reader.result));
    reader.onerror = () => invalid("Could not read photo.");
    reader.onloadend = () => read(false);
    reader.readAsDataURL(file);
  }
  return (
    <>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!admin || reading) return;
          const fields = Object.fromEntries(new FormData(e.currentTarget));
          const save = () =>
            perform(async () => {
              await change({
                action: "Save",
                id: id || null,
                fields: {
                  ...fields,
                  stock: id ? p.stock : Number(fields.stock),
                  reorder: Number(fields.reorder),
                },
                photo: photo === undefined ? null : photo.split(",").pop(),
              });
              done();
              return id ? "Product saved." : "Product added.";
            });
          if (p.photo && photo !== undefined)
            confirm(
              photo ? "Replace the saved photo?" : "Remove the saved photo?",
              save,
            );
          else save();
        }}
      >
        <div className="picture">
          <Photo product={p} preview={photo} />
          {admin && (
            <label>
              Photo (optional)
              <input
                type="file"
                disabled={reading}
                accept="image/jpeg,image/png,image/webp"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) choose(f);
                  e.target.value = "";
                }}
              />
            </label>
          )}
        </div>
        {photoError && <div role="alert">{photoError}</div>}
        {admin && (photo === undefined ? p.photo : photo) && (
          <button
            type="button"
            disabled={reading}
            onClick={() => {
              select("");
              invalid("");
            }}
          >
            Remove photo
          </button>
        )}
        <label>
          Name
          <input
            required
            name="name"
            maxLength={180}
            readOnly={!admin}
            value={name}
            onChange={(e) => rename(e.target.value)}
          />
        </label>
        <div className="pair">
          {(
            [
              "sku",
              "barcode",
              "category",
              "cost",
              "price",
              "reorder",
              "stock",
            ] as const
          ).map((k) => {
            const money = k === "cost" || k === "price";
            const count = k === "stock" || k === "reorder";
            return (
              <label key={k}>
                {
                  {
                    sku: "SKU",
                    barcode: "Barcode",
                    category: "Category",
                    cost: "Cost",
                    price: "Price",
                    reorder: "Reorder level",
                    stock: id ? "Stock on hand" : "Opening stock",
                  }[k]
                }
                <input
                  name={k}
                  list={k === "category" ? "categories" : undefined}
                  readOnly={!admin || (!!id && k === "stock")}
                  required={!["barcode", "category"].includes(k)}
                  inputMode={money ? "decimal" : count ? "numeric" : "text"}
                  maxLength={count ? 9 : money ? 12 : 80}
                  pattern={
                    money
                      ? "[0-9]{1,9}([.][0-9]{1,2})?"
                      : count
                        ? "[0-9]{1,9}"
                        : undefined
                  }
                  defaultValue={p[k]}
                  key={k === "stock" ? p.stock : k}
                />
              </label>
            );
          })}
          <datalist id="categories">
            {categories.map((c) => (
              <option value={c.name} key={c.id} />
            ))}
          </datalist>
        </div>
        {admin && (
          <div className="tools">
            <button className="primary" disabled={reading}>
              Save product
            </button>
            {!!id && (
              <button
                type="button"
                className="warn"
                onClick={() =>
                  confirm(
                    "Archive " +
                      p.name +
                      "? It will no longer appear in the catalog. Stock history will be kept.",
                    () =>
                      perform(async () => {
                        await change({ action: "Archive", id });
                        return "Product archived.";
                      }),
                  )
                }
              >
                Archive product
              </button>
            )}
          </div>
        )}
      </form>
      {!!id && admin && (
        <form
          className="adjust"
          onSubmit={(e) => {
            e.preventDefault();
            const form = e.currentTarget;
            const f = new FormData(form);
            const qty = Number(f.get("qty"));
            const apply = () =>
              perform(async () => {
                await change({
                  action: "Adjust",
                  id,
                  mode,
                  qty,
                  reason: f.get("reason"),
                  expected: p.stock,
                });
                adjusted(
                  mode === "Set count"
                    ? qty
                    : p.stock + (mode === "Stock in" ? qty : -qty),
                );
                setPaging({ ...paging, page: 0 });
                form.reset();
                setMode("Stock in");
              }, false);
            if (mode !== "Stock in")
              confirm(
                mode === "Set count"
                  ? "Set stock to " + qty + "?"
                  : "Remove " + qty + " from stock?",
                apply,
              );
            else apply();
          }}
        >
          <strong>Adjust stock · {p.stock} on hand</strong>
          <div className="pair">
            <label>
              Type
              <select value={mode} onChange={(e) => setMode(e.target.value)}>
                <option>Stock in</option>
                <option>Stock out</option>
                <option>Set count</option>
              </select>
            </label>
            <label>
              {mode === "Set count" ? "New count" : "Quantity"}
              <input
                required
                name="qty"
                inputMode="numeric"
                pattern="[0-9]{1,9}"
              />
            </label>
          </div>
          <label>
            Reason
            <input
              required
              name="reason"
              maxLength={240}
              placeholder="Delivery, damage or physical count"
            />
          </label>
          <button>Apply stock change</button>
        </form>
      )}
      {!!id && (
        <>
          <strong ref={movementTop}>Stock history</strong>
          {err ? (
            <div role="alert">{err}</div>
          ) : !moves ? (
            <Skeleton view="history" />
          ) : !moves.length ? (
            <p>No stock changes yet.</p>
          ) : (
            moves.map((m, i) => (
              <div className="movement" key={i}>
                <b>
                  {m.delta > 0 ? "+" : ""}
                  {m.delta} · {m.kind}
                </b>
                {m.reason !== m.kind && " — " + m.reason}
                <p>
                  {m.actor} ·{" "}
                  {new Date(m.time.replace(" ", "T") + "Z").toLocaleString()}
                </p>
              </div>
            ))
          )}
          {moves && (
            <Pagination
              label="Stock history"
              {...paging}
              total={total}
              change={(next) => {
                setPaging(next);
                movementTop.current?.scrollIntoView({ block: "start" });
              }}
            />
          )}
        </>
      )}
    </>
  );
}
