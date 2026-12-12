import { readFileSync } from "node:fs";
import { strict as assert } from "node:assert";

const built = readFileSync("src-tauri/target/release/simple-pos.exe");
const installed = readFileSync(process.argv[2]);

// Tauri stamps the bundle type during packaging and then restores the original.
const marker = Buffer.from("BUNDLE_TYPE_VAR_UNK");
const offset = built.indexOf(marker);
if (offset >= 0) {
  assert.equal(built.lastIndexOf(marker), offset, "Ambiguous Tauri marker");
  built.write("BUNDLE_TYPE_VAR_NSS", offset, "ascii");
}
assert.ok(built.equals(installed), "Installed executable differs from the NSIS build");
console.log("Verified the packaged Simple POS executable.");
