export interface BridgeConfig {
  baseUrl: string;
  token: string;
  profile: string;
}

export function getBridgeConfig(): BridgeConfig {
  return {
    baseUrl: (process.env.DISCORD_MCP_BRIDGE_URL || "http://127.0.0.1:7842").replace(/\/+$/, ""),
    token: process.env.DISCORD_MCP_TOKEN || "",
    profile: process.env.DISCORD_MCP_PROFILE || "default",
  };
}

export async function bridgeRequest(
  cfg: BridgeConfig,
  method: "GET" | "POST",
  path: string,
  body?: unknown
): Promise<unknown> {
  if (!cfg.token) {
    throw new Error("DISCORD_MCP_TOKEN is not set. Run `ant install.mjs --profile <id> --token <tok>`.");
  }
  const url = `${cfg.baseUrl}${path}`;
  const headers: Record<string, string> = {
    Authorization: `Bearer ${cfg.token}`,
    "Content-Type": "application/json",
  };
  const res = await fetch(url, {
    method,
    headers,
    body: body !== undefined ? JSON.stringify(body) : undefined,
    signal: AbortSignal.timeout(8000),
  });
  const text = await res.text();
  let parsed: unknown = text;
  try {
    parsed = text ? JSON.parse(text) : {};
  } catch {
    // keep raw text
  }
  if (!res.ok) {
    const msg =
      typeof parsed === "object" && parsed !== null && "error" in parsed
        ? String((parsed as { error: unknown }).error)
        : text || `HTTP ${res.status}`;
    throw new Error(`Bridge error (${res.status}): ${msg}`);
  }
  return parsed;
}
