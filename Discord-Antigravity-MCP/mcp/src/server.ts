import { bridgeRequest, getBridgeConfig } from "./bridge.ts";
import { MCP_TOOLS, callMcpTool } from "./tools.ts";

interface JsonRpcRequest {
  jsonrpc?: string;
  id?: string | number | null;
  method: string;
  params?: Record<string, unknown>;
}

function sendResponse(obj: unknown): void {
  process.stdout.write(JSON.stringify(obj) + "\n");
}

function sendResult(id: string | number | null | undefined, result: unknown): void {
  if (id === undefined) return;
  sendResponse({ jsonrpc: "2.0", id, result });
}

function sendError(
  id: string | number | null | undefined,
  code: number,
  message: string
): void {
  if (id === undefined) return;
  sendResponse({ jsonrpc: "2.0", id, error: { code, message } });
}

async function handleRequest(req: JsonRpcRequest): Promise<void> {
  const cfg = getBridgeConfig();
  try {
    switch (req.method) {
      case "initialize": {
        const clientProto =
          typeof req.params?.protocolVersion === "string"
            ? req.params.protocolVersion
            : "2024-11-05";
        sendResult(req.id, {
          protocolVersion: clientProto,
          capabilities: {
            tools: { listChanged: false },
          },
          serverInfo: {
            name: "discord-antigravity-mcp",
            version: "0.1.0",
          },
        });
        return;
      }
      case "notifications/initialized":
      case "notifications/cancelled":
        return;
      case "ping":
        sendResult(req.id, {});
        return;
      case "tools/list":
        sendResult(req.id, { tools: MCP_TOOLS });
        return;
      case "tools/call": {
        const name = String(req.params?.name || "");
        const args =
          (req.params?.arguments as Record<string, unknown> | undefined) || {};
        try {
          const data = await callMcpTool(cfg, name, args);
          sendResult(req.id, {
            content: [{ type: "text", text: JSON.stringify(data, null, 2) }],
            isError: false,
          });
        } catch (err) {
          sendResult(req.id, {
            content: [
              {
                type: "text",
                text: err instanceof Error ? err.message : String(err),
              },
            ],
            isError: true,
          });
        }
        return;
      }
      default:
        sendError(req.id, -32601, `Method not found: ${req.method}`);
    }
  } catch (err) {
    sendError(
      req.id,
      -32603,
      err instanceof Error ? err.message : "Internal MCP error"
    );
  }
}

// Optional non-blocking LS heartbeat if Antigravity spawned this MCP with LS env vars
async function tryHeartbeat(): Promise<void> {
  const lsAddress = process.env.ANTIGRAVITY_LS_ADDRESS;
  const csrfToken = process.env.ANTIGRAVITY_CSRF_TOKEN;
  const cfg = getBridgeConfig();
  if (!lsAddress || !csrfToken || !cfg.token) return;
  try {
    await bridgeRequest(cfg, "POST", "/api/v1/ls-heartbeat", {
      lsAddress,
      csrfToken,
      conversationId: process.env.ANTIGRAVITY_CONVERSATION_ID || null,
      projectId: process.env.ANTIGRAVITY_PROJECT_ID || null,
    });
  } catch {
    // Bridge may be starting up or user is a guest; ignore silently
  }
}

void tryHeartbeat();
setInterval(() => void tryHeartbeat(), 60_000).unref?.();

let buffer = "";
process.stdin.setEncoding("utf8");
process.stdin.on("data", (chunk: string) => {
  buffer += chunk;
  let nlIdx: number;
  while ((nlIdx = buffer.indexOf("\n")) !== -1) {
    const line = buffer.slice(0, nlIdx).trim();
    buffer = buffer.slice(nlIdx + 1);
    if (!line) continue;
    try {
      const req = JSON.parse(line) as JsonRpcRequest;
      void handleRequest(req);
    } catch {
      sendError(null, -32700, "Parse error");
    }
  }
});
