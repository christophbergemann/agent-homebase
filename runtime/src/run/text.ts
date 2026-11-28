export interface MessageLike {
  parts?: Array<{ type?: string; text?: string }>;
  info?: { role?: string };
}

export function messageText(message: MessageLike | undefined): string {
  if (!message?.parts) return "";
  return message.parts
    .filter((part) => part.type === "text" && typeof part.text === "string")
    .map((part) => part.text ?? "")
    .join("\n")
    .trim();
}

export function finalAssistantText(messages: MessageLike[]): string {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    const message = messages[index];
    if (message.info?.role !== "assistant") continue;
    const text = messageText(message);
    if (text) return text;
  }
  return "";
}
