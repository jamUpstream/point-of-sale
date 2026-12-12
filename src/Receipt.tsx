import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Modal } from "./Products";
import { createPortal } from "react-dom";

export type Quote = {
  subtotal: string;
  items: string;
  cart: string;
  tax: string;
  total: string;
  lines: { total: string; discount: string; tax: string }[];
};
export type Receipt = Omit<Quote, "lines"> & {
  header: {
    number: string;
    store: string;
    address: string;
    footer: string;
    currency: string;
    paper: number;
    time: string;
    cashier: string;
    method: string;
    cash: string | null;
    change: string | null;
    reference: string | null;
  };
  lines: Array<
    Quote["lines"][number] & { qty: number; name: string; price: string }
  >;
};
export const currency = (code: string) => (code === "PHP" ? "₱" : code + " ");
type Row = { left: string; right?: string; bold?: boolean; center?: boolean };
function rows(r: Receipt): Row[] {
  const h = r.header;
  const result: Row[] = [
    { left: h.store || "Simple POS", bold: true, center: true },
  ];
  const add = (left: string, right?: string, bold = false) =>
    result.push({ left, right, bold });
  if (h.address) add(h.address);
  add("Receipt #" + h.number);
  add(h.time);
  add("Cashier: " + h.cashier);
  add("Items", h.currency, true);
  for (const l of r.lines) {
    add(l.name, undefined, true);
    add(l.qty + " × " + l.price);
    if (l.discount !== "0.00") add("Discount", "−" + l.discount);
    add("Line total incl. tax", l.total);
  }
  add("Subtotal", r.subtotal);
  if (r.items !== "0.00") add("Item discounts", "−" + r.items);
  if (r.cart !== "0.00") add("Cart discount", "−" + r.cart);
  if (r.tax !== "0.00") add("Tax", r.tax);
  add("TOTAL", r.total, true);
  if (h.cash !== null) {
    add("Cash", h.cash);
    add("Change", h.change!, true);
  } else {
    add(h.method);
    add("Reference: " + h.reference);
  }
  if (h.footer) add(h.footer);
  add("Not an official tax receipt");
  return result;
}
// Rasterize at 12 dots/mm to preserve local glyphs without a network font.
export async function receiptPDF(receipt: Receipt, mm: number) {
  await document.fonts.ready;
  const { PDFDocument } = await import("pdf-lib");
  const pdf = await PDFDocument.create();
  const canvas = document.createElement("canvas");
  canvas.width = mm * 12;
  const ctx = canvas.getContext("2d")!;
  const pad = 42,
    step = 46,
    width = canvas.width - 2 * pad;
  const font = (bold?: boolean) =>
    (bold ? "700" : "400") + ' 34px "Inter Variable", sans-serif';
  const lines: Row[] = [];
  for (const row of rows(receipt)) {
    ctx.font = font(row.bold);
    let text = "";
    for (const ch of row.left) {
      if (ch === "\n" || ctx.measureText(text + ch).width > width) {
        lines.push({ ...row, left: text, right: undefined });
        text = "";
      }
      if (ch !== "\n") text += ch;
    }
    if (row.right && ctx.measureText(text + "  " + row.right).width > width) {
      lines.push({ ...row, left: text, right: undefined });
      text = "";
    }
    lines.push({ ...row, left: text });
  }
  const scale = 72 / 25.4;
  for (let i = 0; i < lines.length; i += 72) {
    const part = lines.slice(i, i + 72);
    canvas.height = pad * 2 + step * part.length;
    ctx.fillStyle = "white";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "black";
    part.forEach((l, n) => {
      ctx.font = font(l.bold);
      const y = pad + step * n + 34;
      ctx.textAlign = l.center ? "center" : "left";
      ctx.fillText(l.left, l.center ? canvas.width / 2 : pad, y, width);
      if (l.right) {
        ctx.textAlign = "right";
        ctx.fillText(l.right, canvas.width - pad, y, width);
      }
    });
    const page = pdf.addPage([mm * scale, (canvas.height * scale) / 12]);
    const image = await pdf.embedPng(canvas.toDataURL("image/png"));
    page.drawImage(image, { x: 0, y: 0, ...page.getSize() });
  }
  return pdf.saveAsBase64();
}
export function ReceiptDialog({
  receipt,
  close,
}: {
  receipt: Receipt;
  close: () => void;
}) {
  const [mm, set] = useState(receipt.header.paper);
  const [busy, lock] = useState(false);
  const [status, notify] = useState("");
  const slip = (
    <div className="slip" style={{ width: mm + "mm" }}>
      {rows(receipt).map((row, i) => (
        <div
          key={i}
          style={{
            fontWeight: row.bold ? 700 : 400,
            justifyContent: row.center ? "center" : "space-between",
          }}
        >
          <span>{row.left}</span>
          {row.right && <span>{row.right}</span>}
        </div>
      ))}
    </div>
  );
  async function save() {
    lock(true);
    notify("");
    try {
      const data = await receiptPDF(receipt, mm);
      if (
        await invoke<boolean>("save_pdf", {
          number: receipt.header.number,
          data,
        })
      )
        notify("PDF saved.");
    } catch (e) {
      notify(String(e));
    } finally {
      lock(false);
    }
  }
  return (
    <Modal title="Receipt" close={close} busy={busy}>
      <fieldset disabled={busy} className="receiptDialog">
        <div className="tools">
          {[58, 80].map((w) => (
            <button key={w} aria-pressed={mm === w} onClick={() => set(w)}>
              {w} mm
            </button>
          ))}
        </div>
        {slip}
        {createPortal(<div className="printOnly">{slip}</div>, document.body)}
        <div className="tools">
          <button className="primary" onClick={() => window.print()}>
            Print receipt
          </button>
          <button onClick={save}>Save PDF</button>
          <button onClick={close}>Done</button>
        </div>
        {status && <p role="status">{status}</p>}
      </fieldset>
    </Modal>
  );
}
