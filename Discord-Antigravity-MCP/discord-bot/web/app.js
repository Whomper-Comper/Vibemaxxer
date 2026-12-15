const state = {
  profile: null,
  role: "owner",
  projects: [],
  chats: [],
  tasks: [],
  commits: [],
  grants: [],
  policy: null,
  selectedProjectId: null,
  selectedChatId: null,
  discordConnected: false,
  bridgeConnected: false,
  ws: null,
};

const els = {
  workspaceGrid: document.getElementById("workspace-grid"),
  toggleSidebarBtn: document.getElementById("toggle-sidebar-btn"),
  refreshStateBtn: document.getElementById("refresh-state-btn"),
  toggleInspectorBtn: document.getElementById("toggle-inspector-btn"),
  closeInspectorBtn: document.getElementById("close-inspector-btn"),
  profileName: document.getElementById("profile-name"),
  activeProjectTitle: document.getElementById("active-project-title"),
  activeChatBadge: document.getElementById("active-chat-badge"),
  roleBadge: document.getElementById("role-badge"),
  discordDot: document.getElementById("discord-dot"),
  discordStatusText: document.getElementById("discord-status-text"),
  newChatBtn: document.getElementById("new-chat-btn"),
  navContextBtn: document.getElementById("nav-context-btn"),
  navGithubBtn: document.getElementById("nav-github-btn"),
  navGuestsBtn: document.getElementById("nav-guests-btn"),
  policyBtn: document.getElementById("policy-btn"),
  projectCount: document.getElementById("project-count"),
  projectsList: document.getElementById("projects-list"),
  chatCount: document.getElementById("chat-count"),
  chatsList: document.getElementById("chats-list"),
  chatStream: document.getElementById("chat-stream"),
  streamingBar: document.getElementById("streaming-bar"),
  streamingLabel: document.getElementById("streaming-label"),
  streamingPreview: document.getElementById("streaming-preview"),
  composerForm: document.getElementById("composer-form"),
  promptInput: document.getElementById("prompt-input"),
  composerProjectLabel: document.getElementById("composer-project-label"),
  bindProjectBtn: document.getElementById("bind-project-btn"),
  tasksContainer: document.getElementById("tasks-container"),
  githubUserLabel: document.getElementById("github-user-label"),
  pollGithubBtn: document.getElementById("poll-github-btn"),
  commitsContainer: document.getElementById("commits-container"),
  guestsContainer: document.getElementById("guests-container"),
  policyContainer: document.getElementById("policy-container"),
  contextDialog: document.getElementById("context-dialog"),
  contextDialogSub: document.getElementById("context-dialog-sub"),
  contextDialogBody: document.getElementById("context-dialog-body"),
  contextCloseBtn: document.getElementById("context-close-btn"),
  authDialog: document.getElementById("auth-dialog"),
  authForm: document.getElementById("auth-form"),
  authTokenInput: document.getElementById("auth-token-input"),
  authError: document.getElementById("auth-error"),
};

// Light-dismiss fallback for <dialog closedby="any"> per Modern Web Guidance
if (!("closedBy" in HTMLDialogElement.prototype)) {
  for (const dialog of document.querySelectorAll('dialog[closedby="any"]')) {
    dialog.addEventListener("click", (event) => {
      if (event.target !== dialog) return;
      const r = dialog.getBoundingClientRect();
      const inside =
        r.top <= event.clientY &&
        event.clientY <= r.top + r.height &&
        r.left <= event.clientX &&
        event.clientX <= r.left + r.width;
      if (!inside) dialog.close();
    });
  }
}

async function api(path, options = {}) {
  const res = await fetch(path, {
    credentials: "same-origin",
    headers: { "Content-Type": "application/json", ...(options.headers || {}) },
    ...options,
  });
  if (res.status === 401) {
    if (!els.authDialog.open) els.authDialog.showModal();
    throw new Error("Authentication required");
  }
  const text = await res.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = { error: text };
  }
  if (!res.ok) {
    throw new Error((data && data.error) || `HTTP ${res.status}`);
  }
  return data;
}

function formatAge(unixSec) {
  if (!unixSec) return "";
  const diff = Math.max(0, Math.floor(Date.now() / 1000 - unixSec));
  if (diff < 45) return "now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h`;
  return `${Math.floor(diff / 86400)}d`;
}

function selectTab(tabName) {
  els.workspaceGrid.classList.remove("inspector-hidden");
  els.toggleInspectorBtn.setAttribute("aria-pressed", "true");
  for (const btn of document.querySelectorAll(".tab-btn")) {
    const active = btn.dataset.tab === tabName;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  }
  for (const panel of document.querySelectorAll(".tab-panel")) {
    panel.classList.toggle("hidden", panel.id !== `tab-${tabName}`);
  }
}

async function selectProject(projectId) {
  state.selectedProjectId = projectId;
  state.selectedChatId = null;
  renderChrome();
  renderSidebar();
  renderStream();
  try {
    const data = await api(`/api/projects/${encodeURIComponent(projectId)}/chats`);
    state.chats = data.chats || [];
  } catch {
    state.chats = [];
  }
  renderSidebar();
}

function renderChrome() {
  if (state.profile) {
    els.profileName.textContent = state.profile.profile_id;
    els.githubUserLabel.textContent = state.profile.github_username
      ? `@${state.profile.github_username}`
      : "GitHub (unset)";
  }
  els.roleBadge.textContent = state.role;

  const proj = state.projects.find((p) => p.id === state.selectedProjectId);
  els.activeProjectTitle.textContent = proj ? proj.name : "Select Project";
  els.composerProjectLabel.textContent = proj ? proj.id : "no project";

  if (state.selectedChatId) {
    els.activeChatBadge.textContent = state.selectedChatId.slice(0, 8);
    els.activeChatBadge.classList.remove("hidden");
  } else {
    els.activeChatBadge.classList.add("hidden");
  }

  let dotCls = "dot-muted";
  let statusText = "Standby";
  if (state.discordConnected && state.bridgeConnected) {
    dotCls = "dot-ready";
    statusText = "Bot + Bridge Live";
  } else if (state.discordConnected) {
    dotCls = "dot-busy";
    statusText = "Discord Live";
  } else if (state.bridgeConnected) {
    dotCls = "dot-warn";
    statusText = "Bridge Only";
  }
  els.discordDot.className = `status-dot ${dotCls}`;
  els.discordStatusText.textContent = statusText;

  const running = state.tasks.filter((t) => t.status === "running" || t.status === "pending");
  if (running.length > 0) {
    els.streamingBar.classList.remove("hidden");
    els.streamingLabel.textContent = `${running.length} active`;
    els.streamingPreview.textContent = running[0].prompt;
  } else {
    els.streamingBar.classList.add("hidden");
  }
}

function renderSidebar() {
  els.projectCount.textContent = String(state.projects.length);
  els.projectsList.replaceChildren();
  for (const p of state.projects) {
    const li = document.createElement("li");
    li.className = `session-item ${p.id === state.selectedProjectId ? "active" : ""}`;
    if (p.color) {
      li.style.borderLeft = `3px solid ${p.color}`;
    }
    const name = document.createElement("span");
    name.className = "truncate";
    name.textContent = p.name || p.id;
    name.title = `${p.path} (${p.context_file})`;
    const tag = document.createElement("span");
    tag.className = "session-age mono";
    tag.textContent = p.id;
    li.append(name, tag);
    li.addEventListener("click", () => selectProject(p.id));
    els.projectsList.appendChild(li);
  }

  els.chatCount.textContent = String(state.chats.length);
  els.chatsList.replaceChildren();
  for (const c of state.chats) {
    const li = document.createElement("li");
    li.className = `session-item ${c.id === state.selectedChatId ? "active" : ""}`;
    const name = document.createElement("span");
    name.className = "truncate";
    name.textContent = c.title || c.id;
    const tag = document.createElement("span");
    tag.className = "session-age";
    tag.textContent = c.run_state === "RUN_STATE_RUNNING" ? "live" : "idle";
    li.append(name, tag);
    li.addEventListener("click", () => {
      state.selectedChatId = c.id;
      renderChrome();
      renderSidebar();
    });
    els.chatsList.appendChild(li);
  }
}

function renderStream() {
  els.chatStream.replaceChildren();
  const visibleTasks = state.selectedProjectId
    ? state.tasks.filter((t) => t.project_id === state.selectedProjectId)
    : state.tasks;

  if (visibleTasks.length === 0) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    const logo = document.createElement("div");
    logo.className = "empty-logo";
    logo.textContent = "▲";
    const h2 = document.createElement("h2");
    h2.textContent = "Discord-Antigravity-MCP";
    const p = document.createElement("p");
    p.textContent = "Pick an allowed project on the left or prompt from Discord with @Bot.";
    empty.append(logo, h2, p);
    els.chatStream.appendChild(empty);
    return;
  }

  const col = document.createElement("div");
  col.className = "chat-column";

  const sorted = [...visibleTasks].sort((a, b) => a.created_at - b.created_at);
  for (const task of sorted) {
    const userTurn = document.createElement("div");
    userTurn.className = "user-turn";
    const bubble = document.createElement("div");
    bubble.className = "user-bubble";
    bubble.textContent = task.prompt;
    userTurn.appendChild(bubble);
    col.appendChild(userTurn);

    const card = document.createElement("details");
    card.className = "tool-card";
    if (task.status === "running" || task.status === "pending") card.open = true;

    const sum = document.createElement("summary");
    const verb = document.createElement("span");
    verb.className = "tool-verb mono";
    verb.textContent = task.project_id;
    const target = document.createElement("span");
    target.className = "tool-target mono";
    target.textContent = task.conversation_id
      ? `chat ${task.conversation_id.slice(0, 8)}`
      : `task ${task.task_id.slice(0, 8)}`;
    const status = document.createElement("span");
    const cls = task.status === "completed" ? "ok" : task.status === "failed" ? "err" : "warn";
    status.className = `tool-meta-right ${cls}`;
    status.textContent = `${task.status} • ${formatAge(task.updated_at)}`;
    sum.append(verb, target, status);

    const body = document.createElement("div");
    body.className = "tool-body";
    if (task.result_summary) {
      const pre = document.createElement("pre");
      pre.className = "tool-pre";
      pre.textContent = task.result_summary;
      body.appendChild(pre);
    } else {
      const note = document.createElement("div");
      note.className = "muted";
      note.textContent =
        task.status === "pending"
          ? "Waiting for Antigravity session / MCP pickup..."
          : "Running in Antigravity...";
      body.appendChild(note);
    }
    card.append(sum, body);

    const wrap = document.createElement("div");
    wrap.className = "assistant-turn";
    wrap.appendChild(card);
    col.appendChild(wrap);
  }

  els.chatStream.appendChild(col);
  els.chatStream.scrollTop = els.chatStream.scrollHeight;
}

function renderInspector() {
  // Tasks tab
  els.tasksContainer.replaceChildren();
  if (state.tasks.length === 0) {
    const d = document.createElement("div");
    d.className = "empty-hint";
    d.textContent = "No tasks queued yet.";
    els.tasksContainer.appendChild(d);
  } else {
    for (const t of state.tasks) {
      const card = document.createElement("div");
      card.className = "diff-card";
      const hdr = document.createElement("div");
      hdr.className = "diff-card-header";
      const left = document.createElement("span");
      left.className = "mono";
      left.textContent = `${t.project_id} • ${t.status}`;
      hdr.appendChild(left);
      if (t.status === "pending" || t.status === "running") {
        const cancelBtn = document.createElement("button");
        cancelBtn.type = "button";
        cancelBtn.className = "flat-btn flat-btn-xs flat-btn-danger";
        cancelBtn.textContent = "Cancel";
        cancelBtn.addEventListener("click", async () => {
          await api(`/api/tasks/${encodeURIComponent(t.task_id)}/cancel`, { method: "POST" });
          await loadState();
        });
        hdr.appendChild(cancelBtn);
      }
      const body = document.createElement("div");
      body.className = "card-body";
      body.textContent = t.prompt;
      card.append(hdr, body);
      els.tasksContainer.appendChild(card);
    }
  }

  // GitHub tab
  els.commitsContainer.replaceChildren();
  if (state.commits.length === 0) {
    const d = document.createElement("div");
    d.className = "empty-hint";
    d.textContent = "No commits tracked yet.";
    els.commitsContainer.appendChild(d);
  } else {
    for (const c of state.commits) {
      const card = document.createElement("div");
      card.className = "diff-card";
      const hdr = document.createElement("div");
      hdr.className = "diff-card-header";
      const link = document.createElement("a");
      link.href = c.url;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.className = "mono";
      link.style.color = "var(--text-inline-code)";
      link.textContent = `${c.repo} @ ${c.sha.slice(0, 7)}`;
      const age = document.createElement("span");
      age.className = "muted";
      age.textContent = formatAge(c.posted_at);
      hdr.append(link, age);
      const body = document.createElement("div");
      body.className = "card-body";
      body.textContent = `${c.message} — ${c.author}`;
      card.append(hdr, body);
      els.commitsContainer.appendChild(card);
    }
  }

  // Guests tab
  els.guestsContainer.replaceChildren();
  if (state.grants.length === 0) {
    const d = document.createElement("div");
    d.className = "empty-hint";
    d.textContent = "No guest grants configured. Use /grant in Discord to share MCP access.";
    els.guestsContainer.appendChild(d);
  } else {
    for (const item of state.grants) {
      const g = item.grant;
      const u = item.usage || { used_hour: 0, used_day: 0, used_total: 0 };
      const card = document.createElement("div");
      card.className = "diff-card";
      const hdr = document.createElement("div");
      hdr.className = "diff-card-header";
      const title = document.createElement("span");
      title.className = "mono";
      title.textContent = `${g.label} (${g.grantee_discord_id}) • ${g.enabled ? "active" : "revoked"}`;
      hdr.appendChild(title);
      if (g.enabled && state.role === "owner") {
        const revBtn = document.createElement("button");
        revBtn.type = "button";
        revBtn.className = "flat-btn flat-btn-xs flat-btn-danger";
        revBtn.textContent = "Revoke";
        revBtn.addEventListener("click", async () => {
          await api(`/api/grants/${encodeURIComponent(g.grantee_discord_id)}/revoke`, { method: "POST" });
          await loadState();
        });
        hdr.appendChild(revBtn);
      }
      const body = document.createElement("div");
      body.className = "card-body";
      const l1 = document.createElement("div");
      l1.textContent = `Hour: ${u.used_hour}/${g.max_per_hour} | Day: ${u.used_day}/${g.max_per_day} | Total: ${u.used_total}/${g.max_total ?? "∞"}`;
      const l2 = document.createElement("div");
      l2.className = "muted mono";
      l2.textContent = `Projects: ${(g.allowed_projects || []).join(", ")} | Tools: ${(g.allowed_tools || []).join(", ")}`;
      body.append(l1, l2);
      card.append(hdr, body);
      els.guestsContainer.appendChild(card);
    }
  }

  // Policy tab (read-only view of immutable access-policy.toml)
  els.policyContainer.replaceChildren();
  if (state.policy) {
    const card = document.createElement("div");
    card.className = "diff-card";
    const hdr = document.createElement("div");
    hdr.className = "diff-card-header";
    hdr.textContent = "Immutable access-policy.toml (Agent-Protected)";
    const pre = document.createElement("pre");
    pre.className = "tool-pre";
    pre.textContent = JSON.stringify(state.policy, null, 2);
    card.append(hdr, pre);
    els.policyContainer.appendChild(card);
  }
}

async function loadState() {
  const data = await api("/api/state");
  state.profile = data.profile;
  state.role = data.role;
  state.projects = data.projects || [];
  state.tasks = data.tasks || [];
  state.commits = data.commits || [];
  state.grants = data.grants || [];
  state.policy = data.policy;
  state.discordConnected = Boolean(data.discord_connected);
  state.bridgeConnected = Boolean(data.bridge_connected);

  if (!state.selectedProjectId && state.projects.length > 0) {
    state.selectedProjectId = state.projects[0].id;
    try {
      const chatData = await api(`/api/projects/${encodeURIComponent(state.selectedProjectId)}/chats`);
      state.chats = chatData.chats || [];
    } catch {
      state.chats = [];
    }
  }
  renderChrome();
  renderSidebar();
  renderStream();
  renderInspector();
}

function connectWs() {
  if (state.ws) return;
  const proto = location.protocol === "https:" ? "wss:" : "ws:";
  const ws = new WebSocket(`${proto}//${location.host}/ws`);
  state.ws = ws;
  ws.addEventListener("message", () => {
    loadState().catch(() => {});
  });
  ws.addEventListener("close", () => {
    state.ws = null;
    setTimeout(() => connectWs(), 2500);
  });
}

async function tryDiscordActivityBootstrap(authStatus) {
  const params = new URLSearchParams(location.search);
  if (!params.has("frame_id") || !authStatus.activity_enabled || !authStatus.discord_client_id) {
    return false;
  }
  try {
    // Load Discord Embedded App SDK from official CDN only when running inside a Discord Activity iframe
    const { DiscordSDK } = await import("https://esm.sh/@discord/embedded-app-sdk@1");
    const sdk = new DiscordSDK(authStatus.discord_client_id);
    await sdk.ready();
    const { code } = await sdk.commands.authorize({
      client_id: authStatus.discord_client_id,
      response_type: "code",
      state: "",
      prompt: "none",
      scope: ["identify"],
    });
    const tokRes = await api("/api/discord/token", {
      method: "POST",
      body: JSON.stringify({ code }),
    });
    await sdk.commands.authenticate({ access_token: tokRes.access_token });
    return true;
  } catch (err) {
    console.warn("Discord Activity auth failed:", err);
    return false;
  }
}

// Event wiring
els.toggleSidebarBtn.addEventListener("click", () => {
  els.workspaceGrid.classList.toggle("sidebar-collapsed");
});

els.toggleInspectorBtn.addEventListener("click", () => {
  const hidden = els.workspaceGrid.classList.toggle("inspector-hidden");
  els.toggleInspectorBtn.setAttribute("aria-pressed", String(!hidden));
});

els.closeInspectorBtn.addEventListener("click", () => {
  els.workspaceGrid.classList.add("inspector-hidden");
  els.toggleInspectorBtn.setAttribute("aria-pressed", "false");
});

for (const btn of document.querySelectorAll(".tab-btn")) {
  btn.addEventListener("click", () => selectTab(btn.dataset.tab));
}

els.navGithubBtn.addEventListener("click", () => selectTab("github"));
els.navGuestsBtn.addEventListener("click", () => selectTab("guests"));
els.policyBtn.addEventListener("click", () => selectTab("policy"));
els.refreshStateBtn.addEventListener("click", () => loadState());
els.newChatBtn.addEventListener("click", () => {
  state.selectedChatId = null;
  renderChrome();
  renderSidebar();
  els.promptInput.focus();
});

els.navContextBtn.addEventListener("click", async () => {
  if (!state.selectedProjectId) return;
  const ctx = await api(`/api/projects/${encodeURIComponent(state.selectedProjectId)}/context`);
  els.contextDialogSub.textContent = ctx.file || "";
  els.contextDialogBody.textContent = ctx.content || "";
  els.contextDialog.showModal();
});
els.contextCloseBtn.addEventListener("click", () => els.contextDialog.close());

els.pollGithubBtn.addEventListener("click", async () => {
  await api("/api/github/poll", { method: "POST" });
  await loadState();
});

els.bindProjectBtn.addEventListener("click", async () => {
  if (!state.selectedProjectId) return;
  await api("/api/actions/bind", {
    method: "POST",
    body: JSON.stringify({
      project_id: state.selectedProjectId,
      chat_id: state.selectedChatId,
    }),
  });
  await loadState();
});

els.composerForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const prompt = els.promptInput.value.trim();
  if (!prompt || !state.selectedProjectId) return;
  els.promptInput.value = "";
  await api("/api/actions/prompt", {
    method: "POST",
    body: JSON.stringify({
      project_id: state.selectedProjectId,
      chat_id: state.selectedChatId,
      prompt,
    }),
  });
  await loadState();
});

els.promptInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    els.composerForm.requestSubmit();
  }
});

els.authForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.authError.textContent = "";
  try {
    await api("/api/auth/login", {
      method: "POST",
      body: JSON.stringify({ token: els.authTokenInput.value }),
    });
    els.authDialog.close();
    await loadState();
    connectWs();
  } catch (err) {
    els.authError.textContent = err.message;
  }
});

(async function init() {
  try {
    const status = await api("/api/auth/status");
    if (!status.authenticated) {
      const ok = await tryDiscordActivityBootstrap(status);
      if (!ok) {
        els.authDialog.showModal();
        return;
      }
    }
    await loadState();
    connectWs();
  } catch (err) {
    console.error(err);
  }
})();
