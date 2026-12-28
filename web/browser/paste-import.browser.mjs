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
  const startupText = process.env.GRID_LOGIC_EXPECT_ONLINE === "1" ? "Loaded preset:" : "Loaded offline preset library";
  await until(() => evaluate("document.body?.innerText.includes(" + JSON.stringify(startupText) + ")"),
    "Expected preset library did not load: " + startupText);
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
  const issues = [];
  async function check(name, run) {
    try { await run(); console.log("Chromium:", name, "PASS"); }
    catch (error) { issues.push(name + ": " + error.message); console.log("Chromium:", name, "FAIL", error.message); }
  }
  const cell = i => 'document.querySelector(\'[data-cell-index="' + i + '"]\')';
  const notesButton = "[...document.querySelectorAll('button')].find(b => b.textContent.includes('Notes ('))";
  async function setNotes(on) {
    await evaluate(`if (${notesButton}.getAttribute('aria-pressed') !== '${on}') ${notesButton}.click()`);
    // Runtime.evaluate of an if statement returns undefined, so read back the state.
    await until(() => evaluate(`${notesButton}.getAttribute('aria-pressed') === '${on}'`), "Notes mode did not settle");
  }
  async function loadSize(b) {
    const size = b*b, givens = Array.from({length:size*size}, (_,i) => {
      const r = Math.floor(i/size), c = i%size;
      return (r*b + Math.floor(r/b) + c)%size + 1;
    });
    givens[1]=0; givens[2]=0; givens[size-1]=0;
    const spec={schema_version:"grid-logic/v1",id:null,dims:{size,layout:{kind:"rectangular",block_rows:b,block_cols:b}},
      variants:{classic:true,diagonal:false,jigsaw:false,anti_knight:false,killer:false,thermometer:false,arrow:false},
      givens,killer_cages:[],thermometers:[],arrows:[],allow_overlapping_cages:false,
      profile:{name:size>25?"extended64":"standard25",max_size:size>25?64:25,allow_arbitrary_rectangular:true,allow_higher_size_arithmetic_bounds_only:size>25},origin:null};
    await paste(JSON.stringify(spec));
    await until(() => evaluate(`document.querySelector('[role=grid]').getAttribute('aria-rowcount') === '${size}'`), "Wrong imported grid size");
    await setNotes(false);
  }
  async function focusCell(i) {
    await evaluate(`${cell(i)}.click(); ${cell(i)}.focus()`);
    await until(() => evaluate(`${cell(i)}.getAttribute("aria-selected")==="true"`), "Grid selection did not settle");
  }
  async function key(key, modifiers=0) {
    const code=key.length===1 && /[a-z]/i.test(key) ? "Key"+key.toUpperCase() : key;
    const windowsVirtualKeyCode=key.length===1?key.toUpperCase().charCodeAt(0):({Enter:13,ArrowRight:39,ArrowLeft:37}[key]??0);
    await send("Input.dispatchKeyEvent",{type:"keyDown",key,code,modifiers,windowsVirtualKeyCode});
    await send("Input.dispatchKeyEvent",{type:"keyUp",key,code,modifiers,windowsVirtualKeyCode});
  }
  function noteLabels(i) {
    return evaluate(`Array.from(${cell(i)}.querySelectorAll('.note-digit'), e=>e.textContent)`);
  }
  async function enterViaKeypad(label) {
    await evaluate(`[...document.querySelectorAll('.keypad-btn')].find(b=>b.textContent==='${label}').focus()`);
    await key("Enter");
  }
  await check("25x25 symbol keys H and N, modifier notes, immutable given and history", async () => {
    await loadSize(5); await focusCell(1); await key("h");
    await until(() => evaluate(`${cell(1)}.getAttribute('aria-label').includes('Entered H')`), "H was swallowed by the hint shortcut");
    await key("ArrowRight");
    assert.equal(await evaluate("document.activeElement.dataset.cellIndex"), "2");
    await key("n");
    await until(() => evaluate(`${cell(2)}.getAttribute('aria-label').includes('Entered N')`), "N was swallowed by the notes shortcut");
    await key("z", 2); // Ctrl+Z
    await until(() => evaluate(`${cell(2)}.getAttribute('aria-label').includes('Empty')`), "Undo failed");
    await key("y", 2);
    await until(() => evaluate(`${cell(2)}.getAttribute('aria-label').includes('Entered N')`), "Redo failed");
    await key("ArrowLeft"); await key("ArrowLeft");
    assert.equal(await evaluate("document.activeElement.dataset.cellIndex"), "0");
    await key("a");
    assert.ok((await evaluate(`${cell(0)}.getAttribute('aria-label')`)).includes("Given 1"));
    await key("n", 1); // Alt+N
    await until(() => evaluate(`${notesButton}.getAttribute('aria-pressed') === 'true'`), "Alt+N did not toggle notes");
  });
  await check("25x25 N is a symbol, not a notes shortcut; Ctrl+A does not type", async () => {
    await loadSize(5); await focusCell(1); await key("a",2);
    assert.ok((await evaluate(`${cell(1)}.getAttribute('aria-label')`)).includes("Empty"), "Ctrl+A entered a symbol");
    await key("n");
    await until(() => evaluate(`${cell(1)}.getAttribute('aria-label').includes('Entered N')`), "N was swallowed by the notes shortcut");
  });
  for (const [b, labels] of [[5, ["A","P"]], [6, ["Z","36"]], [8, ["Z","36","64"]]]) {
    await check(`${b*b}x${b*b} highest candidates through keyboard-accessible keypad`, async () => {
      await loadSize(b); await focusCell(1); await setNotes(true);
      for (let i=0;i<labels.length;i++) {
        await enterViaKeypad(labels[i]);
        await until(() => evaluate(`${cell(1)}.getAttribute('aria-label').includes('Notes ${labels.slice(0,i+1).join(" ")}')`), "Keypad did not enter "+labels[i]);
      }
      await until(() => evaluate(`${cell(1)}.getAttribute('aria-label').includes('Notes ${labels.join(" ")}')`), "Candidate state was not announced");
      assert.deepEqual(await noteLabels(1), labels, "A candidate was omitted from the displayed grid");
      const box = await evaluate(`Array.from(${cell(1)}.querySelectorAll('.note-digit'), e => {
        const r=e.getBoundingClientRect(), p=e.parentElement.getBoundingClientRect();
        return {label:e.textContent,positive:r.width>0&&r.height>0,inside:r.x>=p.x-1&&r.y>=p.y-1&&r.right<=p.right+1&&r.bottom<=p.bottom+1};
      })`);
      assert.ok(box.every(x=>x.positive&&x.inside), "candidate glyphs overflow their note grid: "+JSON.stringify(box));
      if (b>5) {
        const scroll = await evaluate("(()=>{const e=document.querySelector('.board-scroll-wrap');return [e.scrollWidth>e.clientWidth,e.scrollHeight>e.clientHeight]})()");
        assert.deepEqual(scroll,[true,true],"Extended board must scroll in both directions");
      }
    });
  }
  for (const b of [6,8]) {
    await check(`${b*b}x${b*b} automatic highest candidate is visible`, async () => {
      await loadSize(b);
      await evaluate("[...document.querySelectorAll('button')].find(b=>b.textContent==='Auto-Fill Notes').click()");
      const idx=b*b-1, label=String(b*b);
      await until(() => evaluate(`${cell(idx)}.getAttribute('aria-label').includes('Notes ${label}')`), "Automatic high candidate wasn't announced");
      assert.deepEqual(await noteLabels(idx), [label], "Automatically computed high candidate was visually absent");
    });
  }
  await check("9x9 legacy notes key still works and no symbol on Ctrl+A", async () => {
    await loadSize(3); await focusCell(1); await key("n");
    await until(() => evaluate(`${notesButton}.getAttribute('aria-pressed') === 'true'`), "Legacy N did not toggle");
    await setNotes(false); await key("a",2);
    assert.ok((await evaluate(`${cell(1)}.getAttribute('aria-label')`)).includes("Empty"));
  });
  assert.deepEqual(issues, [], "Large-profile interactive acceptance failed");

} finally {
  socket?.close();
  chrome.kill();
  await closed;
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
