import "reflect-metadata";
import { bootstrapAgentRuntime } from "@playspawn-games/agent-runtime-base";
import { AppModule } from "./app.module.js";
import { runOnce } from "./run/execute.js";

const mode = process.argv[2] ?? "run";

if (mode === "serve") {
  await bootstrapAgentRuntime(AppModule);
} else if (mode === "run") {
  process.exitCode = await runOnce();
} else {
  console.error(`unknown mode '${mode}' (expected 'run' or 'serve')`);
  process.exitCode = 2;
}
