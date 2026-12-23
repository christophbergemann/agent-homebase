import fs from "node:fs";

const token = process.env.TELEGRAM_BOT_TOKEN;
const chatId = process.env.TELEGRAM_CHAT_ID;
if (!token || !chatId) {
  console.error(
    "TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID are not configured for this run",
  );
  process.exit(2);
}

let text = fs.readFileSync(0, "utf8").trim();
if (!text) {
  console.error("refusing to send an empty Telegram message");
  process.exit(2);
}
if (text.length > 3900) {
  text = `${text.slice(0, 3900)}…`;
}

try {
  const response = await fetch(
    `https://api.telegram.org/bot${token}/sendMessage`,
    {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        chat_id: chatId,
        text,
        disable_web_page_preview: true,
      }),
    },
  );
  if (!response.ok) {
    const body = (await response.text()).slice(0, 300);
    console.error(`telegram returned HTTP ${response.status}: ${body}`);
    process.exit(1);
  }
  console.log("telegram message sent");
} catch (error) {
  console.error(String(error).replaceAll(token, "[redacted]"));
  process.exit(1);
}
