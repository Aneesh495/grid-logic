import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { waitForPort } from "./startup.mjs";

async function until(check, reason) {
  const end = Date.now() + 10_000;
  while (Date.now() < end) {
    const value = await check();
    if (value) return value;
    await delay(100);
  }
  throw new Error(reason);
}

const profile = await mkdtemp(join(tmpdir(), "grid-chrome-"));
const chrome = spawn(process.env.CHROME_BIN || "google-chrome", [
  "--headless", "--no-first-run", "--disable-dev-shm-usage", "--remote-debugging-port=0",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
let launchError = null;
let stderr = "";
chrome.stderr.on("data", bytes => { stderr = (stderr + bytes.toString()).slice(-4000); });
chrome.once("error", error => { launchError = error.message; });
const closed = new Promise((resolve) => {
  chrome.once("error", resolve);
  chrome.once("close", resolve);
});
let socket;
try {
  const port = await waitForPort({
    read: async () => {
      try { return await readFile(join(profile, "DevToolsActivePort"), "utf8"); }
      catch (error) { if (error.code !== "ENOENT") throw error; return ""; }
    },
    failure: () => launchError ? `Chromium spawn failed: ${launchError}` :
      chrome.exitCode !== null || chrome.signalCode !== null
        ? `Chromium exited during startup: ${chrome.exitCode ?? chrome.signalCode}\n${stderr}`
        : null,
  }).catch(error => { throw new Error(`${error.message}\n${stderr}`); });
  const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  socket = new WebSocket(pages.find((page) => page.type === "page").webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  let next = 0;
  function send(method, params) {
    return new Promise((resolve, reject) => {
      const id = ++next;
      const timer = setTimeout(() => {
        socket.removeEventListener("message", receive);
        reject(new Error(`Chromium timed out: ${method}`));
      }, 10_000);
      function receive(event) {
        const message = JSON.parse(event.data);
        if (message.id !== id) return;
        clearTimeout(timer);
        socket.removeEventListener("message", receive);
        if (message.error) reject(new Error(message.error.message));
        else resolve(message.result);
      }
      socket.addEventListener("message", receive);
      socket.send(JSON.stringify({ id, method, params }));
    });
  }
  async function evaluate(expression) {
    const response = await send("Runtime.evaluate", { expression, returnByValue: true });
    if (response.exceptionDetails) throw new Error(response.exceptionDetails.exception?.description);
    return response.result.value;
  }
  await send("Page.navigate", { url: process.argv[2] || "http://127.0.0.1:4173" });
  await until(() => evaluate("document.body?.innerText.includes('Loaded offline preset library')"),
    "Offline preset did not load");
  await evaluate("[...document.querySelectorAll('[role=tab]')].find(t => t.textContent === 'History & Save').click()");
  const board = "Array.from(document.querySelectorAll('[role=gridcell]'), c => c.getAttribute('aria-label'))";
  const initial = await until(async () => {
    const cells = await evaluate(board);
    return cells.length && cells;
  }, "No puzzle board appeared");
  async function paste(input) {
    await evaluate("document.querySelector('textarea[placeholder^=\"Paste 81-char\"]').focus()");
    await send("Input.insertText", { text: input });
    await evaluate("[...document.querySelectorAll('button')].find(b => b.textContent === 'Import Paste').click()");
  }
  await paste('{"dims":{},"givens":[]}');
  await until(() => evaluate("document.querySelector('.error-text')?.textContent === 'Invalid JSON puzzle specification'"),
    "Incomplete JSON was not rejected with an inline error");
  assert.deepEqual(await evaluate(board), initial, "Rejected JSON changed the board");
  await evaluate("document.querySelector('textarea[placeholder^=\"Paste 81-char\"]').select()");
  await paste(".".repeat(initial.length));
  await until(() => evaluate("document.querySelector('.history-node-btn.active')?.textContent.includes('Imported from paste')"),
    "Valid paste did not load after the error");
  assert.equal(await evaluate("document.querySelector('.error-text')"), null);
  assert.equal((await evaluate(board)).length, initial.length);
  console.log("Chromium: incomplete paste leaves the board intact; valid paste still works.");
} finally {
  socket?.close();
  chrome.kill();
  await closed;
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
