import { PagedRows } from "./Pagination";
import { Skeleton } from "./ui";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "lucide-react";
import { Modal } from "./Products";
import { currency } from "./Receipt";
import "./reports.css";

type Saved = {
  id: number;
  opening: string;
  expected: string;
  actual: string;
  difference: string;
  admin: string;
  time: string;
};
type Report = {
  currencies: string[];
  from: string;
  to: string;
  today: string;
  currency: string;
  sales: string;
  transactions: number;
  reversals: number;
  profit: string;
  low: number;
  tax: string;
  discounts: string;
  cash: string;
  wallet: string;
  drawer: string;
  chart: [string, string][];
  categories: [string, string][];
  best: [string, number][];
  counts: Saved[];
};
const initial = { currency: null as string | null, days: 1, from: "", to: "" };
const date = (s: string) => new Date(s + "T12:00:00");
const day = (s: string) =>
  date(s).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
const cents = (value: string) => BigInt(value.replace(".", ""));
const decimal = (amount: bigint) => {
  const n = amount < 0n ? -amount : amount;
  return (
    (amount < 0n ? "-" : "") +
    String(n / 100n) +
    "." +
    String(n % 100n).padStart(2, "0")
  );
};
function parse(s: string) {
  if (!/^[0-9]{1,17}([.][0-9]{0,2})?$/.test(s)) return null;
  const [a, b = ""] = s.split(".");
  return BigInt(a) * 100n + BigInt(b.padEnd(2, "0"));
}
function money(code: string, s: string) {
  const [a, b] = s.replace(/^-/, "").split(".");
  return (
    (s.startsWith("-") ? "−" : "") +
    currency(code) +
    a.replace(/\B(?=(\d{3})+(?!\d))/g, ",") +
    "." +
    b
  );
}
export default function Reports() {
  const [period, set] = useState(initial);
  const [report, show] = useState<Report>();
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [custom, open] = useState(false);
  const [busy, lock] = useState(false);
  function load(p: typeof initial, message = "") {
    show(undefined);
    fail("");
    notify(message);
    set({ ...p });
  }
  useEffect(() => {
    let live = true;
    invoke<Report>("report_data", { period })
      .then((r) => {
        if (live) show(r);
      })
      .catch((e) => {
        if (live) fail(String(e));
      });
    return () => {
      live = false;
    };
  }, [period]);
  async function download() {
    if (!report) return;
    lock(true);
    notify("");
    fail("");
    try {
      const saved = await invoke<boolean>("export_report", {
        period: {
          currency: report.currency,
          days: 0,
          from: report.from,
          to: report.to,
        },
      });
      if (saved) notify("Report exported.");
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  return (
    <div className="reports">
      <div className="tools">
        <h1>Reports</h1>
        {report && report.currencies.length > 1 && (
          <select
            aria-label="Report currency"
            value={report.currency}
            onChange={(e) => load({ ...period, currency: e.target.value })}
          >
            {report.currencies.map((c) => (
              <option key={c}>{c}</option>
            ))}
          </select>
        )}
        {[1, 7, 30].map((days) => (
          <button
            key={days}
            disabled={busy}
            aria-pressed={period.days === days}
            onClick={() =>
              load({ ...initial, currency: period.currency, days })
            }
          >
            {days === 1 ? "Today" : days + " days"}
          </button>
        ))}
        <button
          aria-pressed={!period.days}
          disabled={busy}
          onClick={() => open(true)}
        >
          Custom dates
        </button>
        <button disabled={!report || busy} onClick={download}>
          Export CSV
        </button>
        <button
          disabled={busy}
          aria-label="Refresh reports"
          onClick={() => load(period)}
        >
          <RefreshCw size={18} />
        </button>
      </div>
      {custom && (
        <Modal title="Custom dates" busy={false} close={() => open(false)}>
          <fieldset>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const form = new FormData(e.currentTarget);
                load({
                  currency: period.currency,
                  days: 0,
                  from: String(form.get("from")),
                  to: String(form.get("to")),
                });
                open(false);
              }}
            >
              <label>
                From
                <input
                  required
                  type="date"
                  name="from"
                  max={report?.today}
                  defaultValue={report?.from ?? period.from}
                />
              </label>
              <label>
                To
                <input
                  required
                  type="date"
                  name="to"
                  max={report?.today}
                  defaultValue={report?.to ?? period.to}
                />
              </label>
              <button className="primary">Apply dates</button>
            </form>
          </fieldset>
        </Modal>
      )}
      {error && <div role="alert">{error}</div>}
      {notice && <p role="status">{notice}</p>}
      {report ? (
        <Results
          report={report}
          saved={() => load(period, "Cash count saved.")}
        />
      ) : error ? (
        <button onClick={() => load(period)}>Retry</button>
      ) : (
        <Skeleton view="report" />
      )}
    </div>
  );
}
function Results({ report: r, saved }: { report: Report; saved: () => void }) {
  const fmt = (s: string) => money(r.currency, s);
  return (
    <>
      <p>
        {day(r.from)}
        {r.from !== r.to ? " – " + day(r.to) : ""} · {r.reversals}{" "}
        {r.reversals === 1 ? "reversal" : "reversals"} · Sales include tax and
        deduct reversals on the day recorded.
      </p>
      <div className="stats">
        {[
          ["Net sales", fmt(r.sales)],
          ["Transactions", r.transactions],
          ["Gross profit", fmt(r.profit)],
          ["Low stock now", r.low],
        ].map(([label, value]) => (
          <section key={label}>
            <p>{label}</p>
            <strong>{value}</strong>
          </section>
        ))}
      </div>
      <div className="reportGrid">
        <section>
          <h2>Sales, 7 days ending {day(r.to)}</h2>
          <Chart report={r} />
        </section>
        <section>
          <h2>Best sellers</h2>
          {r.best.length ? (
            r.best.map(([name, qty], i) => (
              <div className="split" key={i}>
                <span>{name}</span>
                <span>{qty} sold</span>
              </div>
            ))
          ) : (
            <p>No net units sold for this period.</p>
          )}
        </section>
      </div>
      <Drawer report={r} saved={saved} />
      <div className="reportGrid">
        <section>
          <h2>Sales by category</h2>
          {r.categories.length ? (
            <PagedRows items={r.categories} label="Sales by category">
              {([name, sales]) => (
                <div key={name} className="split">
                  <span>{name}</span>
                  <span>{fmt(sales)}</span>
                </div>
              )}
            </PagedRows>
          ) : (
            <p>No sales or reversals for this period.</p>
          )}
        </section>
        <section>
          <h2>Payment and pricing details</h2>
          {[
            ["Cash", r.cash],
            ["E-wallet", r.wallet],
            ["Discounts", r.discounts],
            ["Tax", r.tax],
          ].map(([label, value]) => (
            <div className="split" key={label}>
              <span>{label}</span>
              <span>{fmt(value)}</span>
            </div>
          ))}
          <p>Gross profit excludes tax and uses costs at the time of sale.</p>
        </section>
      </div>
    </>
  );
}
function Chart({ report: r }: { report: Report }) {
  const values = r.chart.map(([, value]) => cents(value));
  const max = values.reduce((a, b) => (b > a ? b : a), 0n);
  const min = values.reduce((a, b) => (b < a ? b : a), 0n);
  const scale = (value: bigint) =>
    Number((value * 1000n) / (max - min || 1n)) / 10;
  return (
    <div className="bars">
      {r.chart.map(([d, v], i) => {
        const n = values[i];
        return (
          <div key={d} title={day(d) + " · " + money(r.currency, v)}>
            <span>{v}</span>
            <div className="plot">
              <i style={{ bottom: scale(-min) + "%" }} />
              <b
                className={n < 0n ? "negative" : ""}
                style={{
                  bottom: scale((n < 0n ? n : 0n) - min) + "%",
                  height: scale(n < 0n ? -n : n) + "%",
                  minHeight: n === 0n ? 0 : 2,
                }}
              />
            </div>
            <span>
              {date(d).toLocaleDateString("en-GB", { weekday: "short" })}
            </span>
          </div>
        );
      })}
    </div>
  );
}
function Drawer({ report: r, saved }: { report: Report; saved: () => void }) {
  const last = r.counts[0];
  const [opening, start] = useState(last?.opening ?? "0.00");
  const [actual, count] = useState(last?.actual ?? "");
  const [busy, lock] = useState(false);
  const [error, fail] = useState("");
  const [confirm, ask] = useState(false);
  const a = parse(opening),
    b = parse(actual);
  const expected = a === null ? null : a + cents(r.drawer);
  const diff = expected === null || b === null ? null : b - expected;
  const fmt = (s: string) => money(r.currency, s);
  const variance =
    diff === null
      ? ""
      : diff === 0n
        ? "Balanced"
        : diff < 0n
          ? "Short " + fmt(decimal(-diff))
          : "Over " + fmt(decimal(diff));
  async function save() {
    if (expected === null || busy || diff === null) return;
    lock(true);
    fail("");
    try {
      await invoke("record_count", {
        count: {
          currency: r.currency,
          day: r.to,
          opening,
          actual,
          expected: decimal(expected),
          prior: last?.id ?? null,
        },
      });
      saved();
    } catch (e) {
      ask(false);
      fail(String(e));
      lock(false);
    }
  }
  return (
    <section className="drawer">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (last) ask(true);
          else void save();
        }}
      >
        <div>
          <h2>End-of-day cash count</h2>
          <p>
            {day(r.to)} · Net cash {fmt(r.drawer)}
          </p>
          <strong>
            Expected {expected === null ? "—" : fmt(decimal(expected))}
          </strong>
        </div>
        <label>
          Opening cash
          <input
            inputMode="decimal"
            value={opening}
            onChange={(e) => start(e.target.value)}
            disabled={busy}
          />
        </label>
        <label>
          Actual cash in drawer
          <input
            inputMode="decimal"
            placeholder="0.00"
            value={actual}
            onChange={(e) => count(e.target.value)}
            disabled={busy}
          />
        </label>
        <output className={diff ? "warn" : ""}>{variance}</output>
        <button
          className="primary"
          disabled={
            diff === null ||
            busy ||
            (!!last &&
              expected === cents(last.expected) &&
              b === cents(last.actual))
          }
        >
          {last ? "Save correction" : "Save count"}
        </button>
      </form>
      {(a === null || (actual && b === null)) && (
        <div role="alert">
          Enter nonnegative cash amounts with up to two decimal places.
        </div>
      )}
      {error && <div role="alert">{error}</div>}
      {last &&
        cents(last.expected) - cents(last.opening) !== cents(r.drawer) && (
          <p className="warn">
            Cash activity changed after the last count. Recount the drawer.
          </p>
        )}
      {last && (
        <details>
          <summary>
            Saved counts ({r.counts.length}) · Last counted by {last.admin} at{" "}
            {last.time}
          </summary>
          {
            <PagedRows items={r.counts} label="Saved counts">
              {(c) => (
                <p key={c.id}>
                  {c.time} · {c.admin} · Opening {fmt(c.opening)} · Expected{" "}
                  {fmt(c.expected)} · Actual {fmt(c.actual)} · Difference{" "}
                  {fmt(c.difference)}
                </p>
              )}
            </PagedRows>
          }
        </details>
      )}
      {confirm && (
        <Modal
          title="Save corrected count?"
          busy={busy}
          close={() => ask(false)}
        >
          <fieldset disabled={busy}>
            <p>
              {day(r.to)} · Actual {fmt(decimal(b!))} · {variance}
            </p>
            <p>The previous count will stay in the history.</p>
            <button className="primary" onClick={save}>
              Confirm correction
            </button>
          </fieldset>
        </Modal>
      )}
    </section>
  );
}
