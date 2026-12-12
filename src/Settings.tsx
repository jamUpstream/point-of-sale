import { PagedRows } from "./Pagination";
import { Skeleton, ThemeSwitch } from "./ui";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pencil } from "lucide-react";
import { Modal } from "./Products";
import "./settings.css";

type Account = { id: number; name: string; role: "admin" | "cashier" };
type User = Account & { active: boolean };
type Details = {
  name: string;
  address: string;
  footer: string;
  currency: string;
  tax: string;
  paper: number;
  backup: string | null;
};
type State = { users: User[]; details: Details };
type Props = {
  userId: number;
  demo: boolean;
  theme: string;
  themeBusy: boolean;
  toggle: () => void;
  update: (a: Account) => void;
  reset: (message: string) => void;
  hasCart: boolean;
};
const fresh: User = { id: 0, name: "", role: "cashier", active: true };
type Confirm = {
  title: string;
  text: string;
  button: string;
  action: () => Promise<string | void>;
};
export default function Settings({
  userId,
  demo,
  theme,
  themeBusy,
  toggle,
  update,
  reset,
  hasCart,
}: Props) {
  const [data, show] = useState<State>();
  const [edit, select] = useState<User>();
  const [question, ask] = useState<Confirm>();
  const [busy, lock] = useState(false);
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  async function load() {
    show(await invoke<State>("settings"));
  }
  useEffect(() => {
    load().catch((e) => fail(String(e)));
  }, []);
  function clear() {
    fail("");
    notify("");
  }
  function confirm(q: Confirm) {
    clear();
    ask(q);
  }
  async function run(action: Confirm["action"]) {
    if (busy) return;
    lock(true);
    clear();
    try {
      const result = await action();
      ask(undefined);
      if (result) {
        select(undefined);
        notify(result);
        await load();
      }
    } catch (e) {
      ask(undefined);
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  const warning = error && <div role="alert">{error}</div>;
  if (!data)
    return error ? (
      <>
        {warning}
        <button onClick={() => run(load)}>Retry</button>
      </>
    ) : (
      <Skeleton view="settings" />
    );
  const d = data.details;
  const cartWarning = hasCart ? " Unsaved cart changes will be lost." : "";
  function saveUser(user: User, pin: string) {
    const action = async () => {
      const actor = await invoke<Account>("save_user", {
        user: { ...user, id: user.id || null, pin },
      });
      update(actor);
      return user.id ? "Account updated." : "Account created.";
    };
    if (
      edit?.id &&
      ((edit.active && !user.active) || edit.role !== user.role || pin)
    ) {
      confirm({
        title: "Update account?",
        text:
          edit.active && !user.active
            ? "Deactivate " +
              edit.name +
              "? This account will no longer be able to sign in."
            : "Apply the new sign-in or role settings for " + edit.name + "?",
        button: "Confirm changes",
        action,
      });
    } else void run(action);
  }
  return (
    <div className="settings">
      <h1>Settings</h1>
      {!edit && warning}
      {notice && <p role="status">{notice}</p>}
      <div className="settingGrid">
        <section>
          <h2>Store</h2>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const values = Object.fromEntries(new FormData(e.currentTarget));
              const action = async () => {
                await invoke("save_details", {
                  details: { ...values, paper: Number(values.paper) },
                });
                return "Store settings saved.";
              };
              if (values.currency !== d.currency)
                confirm({
                  title: "Change store currency?",
                  text: "Product prices and costs keep their numeric values. No conversion is applied. Past sales stay in their original currency and appear separately in Reports.",
                  button: "Change currency",
                  action,
                });
              else void run(action);
            }}
          >
            <label>
              Store name
              <input
                name="name"
                maxLength={100}
                placeholder="Simple POS"
                defaultValue={d.name}
              />
            </label>
            <label>
              Address
              <input name="address" maxLength={240} defaultValue={d.address} />
            </label>
            <label>
              Receipt footer
              <input name="footer" maxLength={240} defaultValue={d.footer} />
            </label>
            <label>
              Currency
              <select name="currency" defaultValue={d.currency}>
                <option value="PHP">PHP (₱)</option>
                <option value="USD">USD ($)</option>
                <option value="EUR">EUR (€)</option>
              </select>
            </label>
            <label>
              Tax rate (%)
              <input
                inputMode="decimal"
                required
                pattern="[0-9]{1,3}([.][0-9]{1,2})?"
                name="tax"
                defaultValue={d.tax}
              />
            </label>
            <label>
              Receipt paper
              <select name="paper" defaultValue={d.paper}>
                <option value="58">58 mm</option>
                <option value="80">80 mm</option>
              </select>
            </label>
            <button disabled={busy} className="primary">
              Save changes
            </button>
          </form>
        </section>
        <div className="settingStack">
          <section>
            <h2>Users</h2>
            {
              <PagedRows items={data.users} label="Users">
                {(u) => (
                  <button
                    className="userRow"
                    aria-label={"Edit " + u.name}
                    key={u.id}
                    disabled={busy}
                    onClick={() => {
                      clear();
                      select(u);
                    }}
                  >
                    <span>
                      {u.name} · {u.role === "admin" ? "Admin" : "Cashier"}
                      {!u.active && <b className="warn"> · Inactive</b>}
                    </span>
                    <Pencil size={16} />
                  </button>
                )}
              </PagedRows>
            }
            <button
              disabled={busy}
              onClick={() => {
                clear();
                select(fresh);
              }}
            >
              Add user
            </button>
          </section>
          <section>
            <h2>Appearance</h2>
            <ThemeSwitch
              dark={theme === "dark"}
              busy={busy || themeBusy}
              toggle={toggle}
            />
          </section>
          <section>
            <h2>Data</h2>
            {demo ? (
              <>
                <p>
                  This temporary demo store is separate from your live store.
                  Restarting the app also returns you to live mode.
                </p>
                <button
                  className="warn"
                  disabled={busy}
                  onClick={() =>
                    confirm({
                      title: "Clear demo data?",
                      text: "Discard the demo store and return to live sign-in. Your live records will stay unchanged.",
                      button: "Clear demo data",
                      action: async () => {
                        await invoke("demo_mode", { enable: false });
                        reset("Demo cleared. Sign in to your live store.");
                      },
                    })
                  }
                >
                  Clear demo data
                </button>
              </>
            ) : (
              <>
                <p>Last backup · {d.backup ?? "Never"}</p>
                <button
                  disabled={busy}
                  onClick={() =>
                    run(async () =>
                      (await invoke<boolean>("backup_store"))
                        ? "Backup saved."
                        : undefined,
                    )
                  }
                >
                  Back up now
                </button>
                <button
                  disabled={busy}
                  onClick={() =>
                    confirm({
                      title: "Restore from backup?",
                      text:
                        "Choosing a valid backup will replace this store, including its users and photos. A recovery copy is saved first. Sign in with a PIN from the backup." +
                        cartWarning,
                      button: "Choose backup to restore",
                      action: async () => {
                        const path = await invoke<string | null>(
                          "restore_store",
                        );
                        if (path)
                          reset(
                            "Store restored. Recovery copy saved at " + path,
                          );
                      },
                    })
                  }
                >
                  Restore from backup
                </button>
                <p>
                  Backups include the store database and photos. They are
                  unencrypted. Keep them private.
                </p>
                <button
                  disabled={busy}
                  onClick={() =>
                    confirm({
                      title: "Load demo data?",
                      text:
                        "Switch to a temporary store with 24 products and three sales. Your live data stays separate. Demo changes are discarded when you clear the demo or restart." +
                        cartWarning,
                      button: "Start demo",
                      action: async () => {
                        await invoke("demo_mode", { enable: true });
                        reset("");
                      },
                    })
                  }
                >
                  Load demo data
                </button>
              </>
            )}
          </section>
        </div>
      </div>
      {edit && (
        <Modal
          title={edit.id ? "Edit user" : "Add user"}
          close={() => {
            clear();
            select(undefined);
          }}
          busy={busy}
        >
          {warning}
          <UserForm
            initial={edit}
            self={edit.id === userId}
            busy={busy}
            save={saveUser}
          />
        </Modal>
      )}
      {question && (
        <Modal title={question.title} close={() => ask(undefined)} busy={busy}>
          <fieldset disabled={busy}>
            <p>{question.text}</p>
            <div className="tools">
              <button onClick={() => ask(undefined)}>Cancel</button>
              <button className="primary" onClick={() => run(question.action)}>
                {busy ? "Working…" : question.button}
              </button>
            </div>
          </fieldset>
        </Modal>
      )}
    </div>
  );
}
function UserForm({
  initial,
  self,
  busy,
  save,
}: {
  initial: User;
  self: boolean;
  busy: boolean;
  save: (user: User, pin: string) => void;
}) {
  const [user, set] = useState(initial);
  const [pin, enter] = useState("");
  const [again, repeat] = useState("");
  const mismatch = pin !== again;
  return (
    <fieldset disabled={busy}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!mismatch) save(user, pin);
        }}
      >
        <label>
          Account name
          <input
            autoFocus
            required
            name="account"
            maxLength={60}
            value={user.name}
            onChange={(e) => set({ ...user, name: e.target.value })}
          />
        </label>
        <label>
          Role
          <select
            disabled={self}
            value={user.role}
            onChange={(e) =>
              set({ ...user, role: e.target.value as User["role"] })
            }
          >
            <option value="cashier">Cashier</option>
            <option value="admin">Admin</option>
          </select>
        </label>
        {initial.id !== 0 && !self && (
          <label>
            Status
            <select
              value={user.active ? "active" : "inactive"}
              onChange={(e) =>
                set({ ...user, active: e.target.value === "active" })
              }
            >
              <option value="active">Active</option>
              <option value="inactive">Inactive</option>
            </select>
          </label>
        )}
        {[
          initial.id ? "New PIN (leave blank to keep)" : "4-digit PIN",
          "Confirm PIN",
        ].map((label, i) => (
          <label key={i}>
            {label}
            <input
              type="password"
              autoComplete="new-password"
              inputMode="numeric"
              pattern="[0-9]{4}"
              maxLength={4}
              required={!initial.id || !!pin}
              value={i ? again : pin}
              onChange={(e) =>
                (i ? repeat : enter)(e.target.value.replace(/[^0-9]/g, ""))
              }
            />
          </label>
        ))}
        {mismatch && again.length === 4 && (
          <div role="alert">PINs don’t match.</div>
        )}
        <button disabled={mismatch || !user.name.trim()} className="primary">
          Save user
        </button>
      </form>
    </fieldset>
  );
}
