import { setTimeout as delay } from "node:timers/promises";

// Startup has a separate cold-launch budget from each application assertion.
// A partially written port file is not proof that the process is ready.
export async function waitForPort({ read, failure, now = Date.now, pause = delay,
  timeoutMs = 30_000 }) {
  const end = now() + timeoutMs;
  while (now() < end) {
    const problem = failure();
    if (problem) throw new Error(problem);
    const text = await read();
    const lines = text.split("\n");
    const port = lines[0];
    if (lines.length >= 2 && /^\d+$/.test(port) && Number(port) > 0 &&
        Number(port) <= 65535 && lines[1].startsWith("/devtools/browser/")) {
      const exited = failure();
      if (exited) throw new Error(exited);
      return port;
    }
    await pause(Math.min(100, Math.max(0, end - now())));
  }
  throw new Error(failure() || "Chromium did not start within the cold-launch budget");
}
