import { BridgeConfig, bridgeRequest } from "./bridge.ts";

export interface McpToolDef {
  name: string;
  description: string;
  inputSchema: {
    type: "object";
    properties: Record<string, unknown>;
    required?: string[];
  };
}

export const MCP_TOOLS: McpToolDef[] = [
  {
    name: "get_mcp_context",
    description:
      "Get active profile, role/quotas, allowed projects (context_file paths), pending tasks, and recent GitHub commits. Call only from Discord sessions or when asked.",
    inputSchema: { type: "object", properties: {} },
  },
  {
    name: "list_pending_tasks",
    description: "List Discord-triggered tasks for the active profile.",
    inputSchema: {
      type: "object",
      properties: {
        status: {
          type: "string",
          enum: ["pending", "running", "completed", "failed", "cancelled"],
          description: "Filter by status (default: pending).",
        },
      },
    },
  },
  {
    name: "claim_task",
    description: "Claim a pending Discord task and link the conversation ID.",
    inputSchema: {
      type: "object",
      properties: {
        task_id: { type: "string", description: "Task UUID." },
        conversation_id: { type: "string", description: "Optional conversation ID." },
      },
      required: ["task_id"],
    },
  },
  {
    name: "complete_task",
    description: "Mark a Discord task completed/failed and post a concise summary back to Discord.",
    inputSchema: {
      type: "object",
      properties: {
        task_id: { type: "string", description: "Task UUID." },
        summary: { type: "string", description: "Concise Discord summary." },
        status: {
          type: "string",
          enum: ["completed", "failed"],
          description: "Final status (default: completed).",
        },
        conversation_id: { type: "string", description: "Optional conversation ID." },
      },
      required: ["task_id", "summary"],
    },
  },
  {
    name: "discord_notify_user",
    description: "Ping the profile owner in their configured Discord notification channel.",
    inputSchema: {
      type: "object",
      properties: {
        message: { type: "string", description: "Notification message." },
        conversation_id: {
          type: "string",
          description: "Optional conversation ID (suppresses duplicate Stop-hook ping).",
        },
      },
      required: ["message"],
    },
  },
  {
    name: "get_github_history",
    description: "Get recent tracked GitHub commits for the active profile.",
    inputSchema: { type: "object", properties: {} },
  },
  {
    name: "get_usage_status",
    description: "Get guest grants and remaining hourly/daily/total usage quotas.",
    inputSchema: { type: "object", properties: {} },
  },
];

export async function callMcpTool(
  cfg: BridgeConfig,
  name: string,
  args: Record<string, unknown> = {}
): Promise<unknown> {
  switch (name) {
    case "get_mcp_context":
      return bridgeRequest(cfg, "GET", "/api/v1/context");
    case "list_pending_tasks": {
      const status = typeof args.status === "string" && args.status ? `?status=${encodeURIComponent(args.status)}` : "";
      return bridgeRequest(cfg, "GET", `/api/v1/tasks${status}`);
    }
    case "claim_task": {
      const id = String(args.task_id || "");
      return bridgeRequest(cfg, "POST", `/api/v1/tasks/${encodeURIComponent(id)}/claim`, {
        conversation_id: args.conversation_id ?? process.env.ANTIGRAVITY_CONVERSATION_ID ?? null,
      });
    }
    case "complete_task": {
      const id = String(args.task_id || "");
      return bridgeRequest(cfg, "POST", `/api/v1/tasks/${encodeURIComponent(id)}/complete`, {
        status: args.status ?? "completed",
        summary: String(args.summary || ""),
        conversation_id: args.conversation_id ?? process.env.ANTIGRAVITY_CONVERSATION_ID ?? null,
      });
    }
    case "discord_notify_user":
      return bridgeRequest(cfg, "POST", "/api/v1/notify", {
        message: String(args.message || ""),
        conversationId: args.conversation_id ?? process.env.ANTIGRAVITY_CONVERSATION_ID ?? null,
        source: "mcp",
      });
    case "get_github_history":
      return bridgeRequest(cfg, "GET", "/api/v1/github/history");
    case "get_usage_status":
      return bridgeRequest(cfg, "GET", "/api/v1/usage");
    default:
      throw new Error(`Unknown MCP tool: ${name}`);
  }
}
