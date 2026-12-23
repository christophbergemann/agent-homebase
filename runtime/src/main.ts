import "reflect-metadata";
import { bootstrapAgentRuntime } from "@playspawn-games/agent-runtime-base";
import { AppModule } from "./app.module.js";
import { runOnce } from "./run/execute.js";

const mode = process.argv[2] ?? "run";

if (mode === "serve") {
  await bootstrapAgentRuntime(AppModule);
} else if (mode === "run") {
  const code = await runOnce();
  process.exitCode = code;
  // The agent runtime can keep sockets or timers open after persisting the
  // result. Do not let a lingering handle hold the container for hours.
  const forced = setTimeout(() => process.exit(code), 1_000);
  forced.unref();
} else {
  console.error(`unknown mode '${mode}' (expected 'run' or 'serve')`);
  process.exitCode = 2;
}
