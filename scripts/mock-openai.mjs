#!/usr/bin/env node
/**
 * Minimal OpenAI-compatible chat-completions server for local smoke tests.
 * It streams one short assistant message and ignores tools.
 */
import http from "node:http";

const port = Number(process.env.PORT ?? 4010);
const host = process.env.HOST ?? "127.0.0.1";
const delayMs = Number(process.env.MOCK_DELAY_MS ?? 0);
const reply =
  process.env.MOCK_REPLY ??
  "Hello from the mock provider. The runtime harness works.";

function chunk(model, delta, finishReason = null, usage = undefined) {
  return {
    id: "chatcmpl-mock",
    object: "chat.completion.chunk",
    created: Math.floor(Date.now() / 1000),
    model,
    choices: [{ index: 0, delta, finish_reason: finishReason }],
    ...(usage ? { usage } : {}),
  };
}

function sendJson(response, model) {
  response.writeHead(200, { "content-type": "application/json" });
  response.end(
    JSON.stringify({
      id: "chatcmpl-mock",
      object: "chat.completion",
      created: Math.floor(Date.now() / 1000),
      model,
      choices: [
        {
          index: 0,
          message: { role: "assistant", content: reply },
          finish_reason: "stop",
        },
      ],
      usage: { prompt_tokens: 8, completion_tokens: 12, total_tokens: 20 },
    }),
  );
}

function sendStream(response, model) {
  response.writeHead(200, {
    "content-type": "text/event-stream",
    "cache-control": "no-cache",
    connection: "keep-alive",
  });
  response.write(
    `data: ${JSON.stringify(chunk(model, { role: "assistant", content: reply }))}\n\n`,
  );
  response.write(
    `data: ${JSON.stringify(
      chunk(model, {}, "stop", {
        prompt_tokens: 8,
        completion_tokens: 12,
        total_tokens: 20,
      }),
    )}\n\n`,
  );
  response.write("data: [DONE]\n\n");
  response.end();
}

const server = http.createServer((request, response) => {
  if (request.method === "GET" && request.url?.endsWith("/models")) {
    response.writeHead(200, { "content-type": "application/json" });
    response.end(
      JSON.stringify({
        object: "list",
        data: [{ id: "mock-model", object: "model", owned_by: "local" }],
      }),
    );
    return;
  }

  if (request.method !== "POST" || !request.url?.endsWith("/chat/completions")) {
    response.writeHead(404, { "content-type": "application/json" });
    response.end(JSON.stringify({ error: { message: "not found" } }));
    return;
  }

  let raw = "";
  request.on("data", (part) => {
    raw += part;
  });
  request.on("end", () => {
    let body = {};
    try {
      body = JSON.parse(raw || "{}");
    } catch {
      // ignore
    }
    const model = body.model ?? "mock-model";
    const stream = body.stream !== false;
    console.log(
      `[mock-openai] ${request.method} ${request.url} model=${model} stream=${stream} delay=${delayMs}ms`,
    );

    const respond = () => {
      if (stream) sendStream(response, model);
      else sendJson(response, model);
    };

    if (delayMs > 0) setTimeout(respond, delayMs);
    else respond();
  });
});

server.listen(port, host, () => {
  console.log(`[mock-openai] listening on http://${host}:${port}/v1`);
});
