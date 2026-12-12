import { Skeleton, ThemeSwitch } from "./ui";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
  ShoppingCart,
  Box,
  History,
  ChartColumn,
  SlidersHorizontal,
  Delete,
  LogOut,
} from "lucide-react";
import "@fontsource-variable/inter";
import "../design-tokens.css";
import "./style.css";
import Products, { Modal } from "./Products";
import Sell, { blank } from "./Sell";
import SalesHistory from "./SalesHistory";
import Reports from "./Reports";
import Settings from "./Settings";
import "./polish.css";

type Account = { id: number; name: string; role: "admin" | "cashier" };
type Theme = "light" | "dark";
type Landing = {
  accounts: Account[];
  theme: Theme;
  setup: boolean;
  demo: boolean;
};
const pages = {
  Sell: ShoppingCart,
  Products: Box,
  History,
  Reports: ChartColumn,
  Settings: SlidersHorizontal,
} as const;
type Page = keyof typeof pages;
const options = Object.keys(pages) as Page[];
function App() {
  const [message, notify] = useState("");
  const [cart, setCart] = useState(blank);
  const [confirmLogout, confirm] = useState(false);
  const [data, setData] = useState<Landing>();
  const [user, setUser] = useState<Account>();
  const [page, setPage] = useState<Page>("Sell");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function run(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function load() {
    const state = await invoke<Landing>("landing");
    document.documentElement.dataset.theme = state.theme;
    setData(state);
  }
  useEffect(() => {
    void run(load);
  }, []);
  const warning = error && <div role="alert">{error}</div>;
  if (!data)
    return (
      <main className="center">
        {error ? (
          <div className="card">
            {warning}
            <button onClick={() => run(load)}>Retry</button>
          </div>
        ) : (
          <Skeleton view="store" />
        )}
      </main>
    );
  if (!user)
    return (
      <main className="center">
        <section className="card">
          {data.demo && (
            <strong className="warn">
              Demo mode · Initial PINs
              <br />
              Admin 1234 · Cashier 5678
            </strong>
          )}
          {message && (
            <p role="status" style={{ overflowWrap: "anywhere" }}>
              {message}
            </p>
          )}
          {data.setup ? (
            <Setup
              busy={busy}
              submit={(name, pin) =>
                run(async () =>
                  setUser(await invoke<Account>("create_admin", { name, pin })),
                )
              }
            />
          ) : data.accounts.length ? (
            <Login
              accounts={data.accounts}
              busy={busy}
              clear={() => setError("")}
              submit={(id, pin) =>
                run(async () =>
                  setUser(await invoke<Account>("login", { id, pin })),
                )
              }
            />
          ) : (
            <p>No active accounts. Contact your administrator.</p>
          )}
          {warning}
        </section>
      </main>
    );
  const theme = data.theme === "light" ? "dark" : "light";
  function toggleTheme() {
    run(async () => {
      await invoke("set_theme", { theme });
      document.documentElement.dataset.theme = theme;
      setData({ ...data!, theme });
    });
  }
  function logout(message = "") {
    run(async () => {
      await invoke("logout");
      notify(message);
      confirm(false);
      setCart(blank);
      setUser(undefined);
      setData(undefined);
      setPage("Sell");
      await load();
    });
  }
  return (
    <div className="shell">
      <nav aria-label="Main">
        {data.demo && (
          <strong className="demoTag">
            Demo<span> mode</span>
          </strong>
        )}
        {options
          .filter(
            (p) =>
              user.role === "admin" || (p !== "Reports" && p !== "Settings"),
          )
          .map((p) => {
            const Item = pages[p];
            return (
              <button
                key={p}
                title={p}
                aria-current={p === page ? "page" : undefined}
                disabled={busy}
                onClick={() =>
                  run(async () => {
                    await invoke("navigate", { page: p });
                    setPage(p);
                  })
                }
              >
                <Item size={20} />
                <span>{p}</span>
              </button>
            );
          })}
        <footer>
          <ThemeSwitch
            dark={data.theme === "dark"}
            busy={busy}
            toggle={toggleTheme}
          />
          <span className="identity" title={user.name}>
            {user.name} · {user.role === "admin" ? "Admin" : "Cashier"}
          </span>
          <button
            disabled={busy}
            title="Log out"
            aria-label="Log out"
            onClick={() => (cart.lines.length ? confirm(true) : logout())}
          >
            <LogOut size={18} />
            <span>Log out</span>
          </button>
        </footer>
      </nav>
      {confirmLogout && (
        <Modal title="Log out?" close={() => confirm(false)} busy={busy}>
          <fieldset>
            <p>Unsaved cart changes will be lost. Held sales stay saved.</p>
            <div className="tools">
              <button onClick={() => confirm(false)}>Stay signed in</button>
              <button className="warn" onClick={() => logout()}>
                Discard and log out
              </button>
            </div>
          </fieldset>
        </Modal>
      )}
      <main className="workspace">
        {warning}
        {page === "Sell" ? (
          <Sell cart={cart} setCart={setCart} />
        ) : page === "Products" ? (
          <Products admin={user.role === "admin"} />
        ) : page === "History" ? (
          <SalesHistory admin={user.role === "admin"} />
        ) : page === "Reports" && user.role === "admin" ? (
          <Reports />
        ) : page === "Settings" && user.role === "admin" ? (
          <Settings
            userId={user.id}
            demo={data.demo}
            theme={data.theme}
            themeBusy={busy}
            toggle={toggleTheme}
            update={setUser}
            reset={logout}
            hasCart={!!cart.lines.length}
          />
        ) : null}
      </main>
    </div>
  );
}

function Setup({
  busy,
  submit,
}: {
  busy: boolean;
  submit: (name: string, pin: string) => void;
}) {
  const [pin, setPin] = useState("");
  const [confirm, setConfirm] = useState("");
  const [name, setName] = useState("");
  const mismatch = confirm.length === 4 && pin !== confirm;
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (!mismatch && name.trim()) {
          submit(name.trim(), pin);
          setPin("");
          setConfirm("");
        }
      }}
    >
      <h1>Set up Simple POS</h1>
      <p>Create the first administrator account on this computer.</p>
      <label>
        Administrator name
        <input
          autoFocus
          required
          maxLength={60}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
      </label>
      {["Create a 4-digit PIN", "Confirm PIN"].map((label, i) => (
        <label key={label}>
          {label}
          <input
            type="password"
            inputMode="numeric"
            autoComplete="new-password"
            required
            pattern="[0-9]{4}"
            maxLength={4}
            value={i ? confirm : pin}
            onChange={(e) =>
              (i ? setConfirm : setPin)(e.target.value.replace(/[^0-9]/g, ""))
            }
          />
        </label>
      ))}
      {mismatch && <div role="alert">PINs don’t match. Try again.</div>}
      <button
        className="primary"
        disabled={
          busy ||
          !name.trim() ||
          mismatch ||
          pin.length !== 4 ||
          confirm.length !== 4
        }
      >
        {busy ? "Creating account…" : "Create admin account"}
      </button>
    </form>
  );
}

function Login({
  accounts,
  busy,
  clear,
  submit,
}: {
  accounts: Account[];
  busy: boolean;
  clear: () => void;
  submit: (id: number, pin: string) => void;
}) {
  const [selected, select] = useState(accounts[0].id);
  const [pin, setPin] = useState("");
  function press(key: string) {
    if (busy) return;
    clear();
    if (key === "Clear" || key === "Escape") setPin("");
    else if (key === "Backspace") setPin(pin.slice(0, -1));
    else if (pin.length === 3) {
      setPin("");
      submit(selected, pin + key);
    } else setPin(pin + key);
  }
  useEffect(() => {
    function keydown(e: KeyboardEvent) {
      if (
        !e.repeat &&
        !e.ctrlKey &&
        !e.altKey &&
        !e.metaKey &&
        /^(?:[0-9]|Backspace|Escape)$/.test(e.key)
      ) {
        e.preventDefault();
        press(e.key);
      }
    }
    window.addEventListener("keydown", keydown);
    return () => window.removeEventListener("keydown", keydown);
  });
  return (
    <>
      <h1>Simple POS</h1>
      <p>Choose your account and enter your PIN.</p>
      <div className="accounts">
        {accounts.map((a) => (
          <button
            disabled={busy}
            key={a.id}
            aria-pressed={selected === a.id}
            onClick={() => {
              select(a.id);
              setPin("");
              clear();
            }}
          >
            {a.name}
          </button>
        ))}
      </div>
      <div
        className="dots"
        role="status"
        aria-label={busy ? "Signing in" : pin.length + " digits entered"}
      >
        {"●".repeat(busy ? 4 : pin.length)}
      </div>
      <div className="pad">
        {[
          "1",
          "2",
          "3",
          "4",
          "5",
          "6",
          "7",
          "8",
          "9",
          "Clear",
          "0",
          "Backspace",
        ].map((k) => (
          <button
            key={k}
            disabled={busy}
            aria-label={k}
            onClick={() => press(k)}
          >
            {k === "Backspace" ? <Delete size={21} /> : k}
          </button>
        ))}
      </div>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
