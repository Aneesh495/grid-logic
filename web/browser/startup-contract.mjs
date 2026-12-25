import assert from "node:assert/strict";
import test from "node:test";
import { waitForPort } from "./startup.mjs";

test("new browser can publish a complete port after a slow cold start", async () => {
  let elapsed = 0;
  const port = await waitForPort({
    read: async () => elapsed < 12_000 ? "" : "9222\n/devtools/browser/test\n",
    failure: () => null,
    now: () => elapsed,
    pause: async ms => { elapsed += ms; },
  });
  assert.equal(port, "9222");
  assert.equal(elapsed, 12_000);
});

test("launch error or process exit is surfaced immediately", async () => {
  let reads = 0;
  await assert.rejects(waitForPort({
    read: async () => { reads++; return ""; },
    failure: () => "spawn failed: ENOENT",
  }), /spawn failed: ENOENT/);
  assert.equal(reads, 0);
});

test("invalid and partial port records do not pass readiness", async () => {
  let elapsed = 0;
  await assert.rejects(waitForPort({
    read: async () => "65536\n",
    failure: () => null,
    now: () => elapsed,
    pause: async ms => { elapsed += ms; },
    timeoutMs: 300,
  }), /Chromium did not start/);
  assert.equal(elapsed, 300);
});
