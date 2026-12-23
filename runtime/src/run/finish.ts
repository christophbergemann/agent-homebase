const FINISH_MESSAGES: Record<string, string> = {
  max_steps:
    "agent stopped at the step limit before finishing; increase HOMEBASE_AGENT_MAX_STEPS or narrow the task",
  attempt_timeout:
    "agent exceeded its attempt time budget before finishing",
  cancelled: "agent was cancelled before finishing",
  llm_unavailable: "the provider became unavailable before the agent finished",
  internal: "the agent loop failed before finishing",
  error: "the agent loop failed before finishing",
};

export function finishError(finish: string | undefined): string | null {
  if (!finish || finish === "stop") return null;
  return FINISH_MESSAGES[finish] ?? `agent stopped before finishing (${finish})`;
}
