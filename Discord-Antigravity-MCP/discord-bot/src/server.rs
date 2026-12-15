use crate::antigravity::{LiveBridgeInfo, read_project_context_excerpt};
use crate::auth::{
    ActionKind, AuthRejection, AuthenticatedActor, authenticate_bearer, constant_time_eq,
    resolve_discord_actor,
};
use crate::db::TaskRecord;
use crate::github::poll_all_profiles;
use crate::state::{AppState, UiEvent};
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use rust_embed::Embed;
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use tracing::{info, warn};

#[derive(Embed)]
#[folder = "web/"]
struct WebAssets;

pub fn build_bridge_router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health", get(bridge_health))
        .route("/api/v1/context", get(bridge_context))
        .route("/api/v1/tasks", get(bridge_list_tasks))
        .route("/api/v1/tasks/{id}/claim", post(bridge_claim_task))
        .route("/api/v1/tasks/{id}/complete", post(bridge_complete_task))
        .route("/api/v1/notify", post(bridge_notify))
        .route("/api/v1/github/history", get(bridge_github_history))
        .route("/api/v1/usage", get(bridge_usage))
        .route("/api/v1/ls-heartbeat", post(bridge_ls_heartbeat))
        .with_state(state)
}

pub fn build_ui_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(ui_serve_index))
        .route("/ws", get(ui_ws_handler))
        .route("/api/auth/status", get(ui_auth_status))
        .route("/api/auth/login", post(ui_auth_login))
        .route("/api/discord/token", post(ui_discord_activity_token))
        .route("/api/state", get(ui_get_state))
        .route("/api/projects/{id}/chats", get(ui_list_project_chats))
        .route("/api/projects/{id}/context", get(ui_get_project_context))
        .route("/api/actions/prompt", post(ui_submit_prompt))
        .route("/api/actions/bind", post(ui_bind_project))
        .route("/api/tasks/{id}/cancel", post(ui_cancel_task))
        .route("/api/github/poll", post(ui_poll_github))
        .route("/api/grants/{discord_id}/revoke", post(ui_revoke_grant))
        .fallback(get(ui_serve_static))
        .with_state(state)
}

pub async fn start_servers(state: AppState) -> anyhow::Result<()> {
    let bridge_addr: SocketAddr = state.config.policy.global.bridge_bind.parse()?;
    let bridge_listener = tokio::net::TcpListener::bind(bridge_addr).await?;
    info!("MCP & Hook Bridge listening on http://{bridge_addr}");

    let bridge_router = build_bridge_router(state.clone());
    let bridge_srv = axum::serve(
        bridge_listener,
        bridge_router.into_make_service_with_connect_info::<SocketAddr>(),
    );

    if state.config.policy.global.ui_enabled {
        let ui_addr: SocketAddr = state.config.policy.global.ui_bind.parse()?;
        let ui_listener = tokio::net::TcpListener::bind(ui_addr).await?;
        info!(
            "Antigravity Web UI (Firefox): http://{ui_addr}/?token={}",
            state.ui_launch_token
        );
        let ui_router = build_ui_router(state);
        let ui_srv = axum::serve(ui_listener, ui_router);
        tokio::try_join!(bridge_srv, ui_srv)?;
    } else {
        bridge_srv.await?;
    }
    Ok(())
}

// ---------- Helpers ----------

fn rejection_to_response(err: AuthRejection) -> Response {
    match err {
        AuthRejection::Unauthorized(msg) => (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": msg })),
        )
            .into_response(),
        AuthRejection::Forbidden(msg) => (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({ "error": msg })),
        )
            .into_response(),
        AuthRejection::QuotaExceeded(msg) => (
            StatusCode::TOO_MANY_REQUESTS,
            axum::Json(serde_json::json!({ "error": msg })),
        )
            .into_response(),
    }
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string())
}

fn auth_bridge_actor(
    state: &AppState,
    headers: &HeaderMap,
    tool_name: &str,
    action_kind: ActionKind,
) -> Result<AuthenticatedActor, Response> {
    let token = extract_bearer(headers).unwrap_or_default();
    let actor = authenticate_bearer(&state.store, &token).map_err(rejection_to_response)?;
    actor
        .check_tool_and_quota(&state.config, &state.store, tool_name, action_kind)
        .map_err(rejection_to_response)?;
    Ok(actor)
}

// ---------- Bridge Endpoints (127.0.0.1:7842) ----------

async fn bridge_health() -> impl IntoResponse {
    axum::Json(serde_json::json!({ "ok": true, "service": "discord-antigravity-bridge" }))
}

async fn bridge_context(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let actor = match auth_bridge_actor(&state, &headers, "get_mcp_context", ActionKind::Read) {
        Ok(a) => a,
        Err(r) => return r,
    };

    let _ = state.store.record_usage(
        &actor.profile.profile_id,
        actor.discord_id,
        actor.grant_id(),
        "mcp_tool:get_mcp_context",
        true,
        None,
    );

    let allowed_projects: Vec<serde_json::Value> = actor
        .allowed_projects(&state.config)
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "path": p.path,
                "context_file": p.context_file,
                "allow_new_chats": p.allow_new_chats,
                "color": p.css_color()
            })
        })
        .collect();

    let pending_tasks: Vec<TaskRecord> = state
        .store
        .list_tasks(&actor.profile.profile_id, Some("pending"), 20)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| actor.check_project_allowed(&state.config, &t.project_id).is_ok())
        .collect();

    let commits = state
        .store
        .list_recent_commits(&actor.profile.profile_id, 5)
        .unwrap_or_default();

    axum::Json(serde_json::json!({
        "profile": actor.profile.profile_id,
        "role": if actor.is_owner() { "owner" } else { "guest" },
        "discord_id": actor.discord_id.to_string(),
        "long_work_threshold_secs": actor.profile.long_work_threshold_secs,
        "usage": actor.usage,
        "allowed_projects": allowed_projects,
        "pending_tasks": pending_tasks,
        "recent_commits": commits
    }))
    .into_response()
}

#[derive(Deserialize)]
struct TasksQuery {
    status: Option<String>,
}

async fn bridge_list_tasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<TasksQuery>,
) -> Response {
    let actor = match auth_bridge_actor(&state, &headers, "list_pending_tasks", ActionKind::Read) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let _ = state.store.record_usage(
        &actor.profile.profile_id,
        actor.discord_id,
        actor.grant_id(),
        "mcp_tool:list_pending_tasks",
        true,
        None,
    );

    let filter = q.status.as_deref().or(Some("pending"));
    let tasks: Vec<TaskRecord> = state
        .store
        .list_tasks(&actor.profile.profile_id, filter, 30)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| actor.check_project_allowed(&state.config, &t.project_id).is_ok())
        .collect();

    axum::Json(serde_json::json!({ "tasks": tasks })).into_response()
}

#[derive(Deserialize)]
struct ClaimReq {
    conversation_id: Option<String>,
}

async fn bridge_claim_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    axum::Json(body): axum::Json<ClaimReq>,
) -> Response {
    let actor = match auth_bridge_actor(&state, &headers, "claim_task", ActionKind::QueueAction) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(task) = state.store.get_task(&task_id).ok().flatten() else {
        return (StatusCode::NOT_FOUND, "Task not found").into_response();
    };
    if task.profile_id != actor.profile.profile_id {
        return (StatusCode::FORBIDDEN, "Task belongs to another profile").into_response();
    }
    if let Err(r) = actor
        .check_project_allowed(&state.config, &task.project_id)
        .map_err(rejection_to_response)
    {
        return r;
    }

    let updated = state
        .store
        .update_task_status(&task_id, "running", body.conversation_id.as_deref(), None)
        .ok()
        .flatten()
        .unwrap_or(task);

    let _ = state.store.record_usage(
        &actor.profile.profile_id,
        actor.discord_id,
        actor.grant_id(),
        "mcp_tool:claim_task",
        true,
        Some(&task_id),
    );
    state.emit(UiEvent::TaskUpdated {
        task: updated.clone(),
    });
    axum::Json(serde_json::json!({ "task": updated })).into_response()
}

#[derive(Deserialize)]
struct CompleteReq {
    status: Option<String>,
    summary: String,
    conversation_id: Option<String>,
}

async fn bridge_complete_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    axum::Json(body): axum::Json<CompleteReq>,
) -> Response {
    let actor = match auth_bridge_actor(&state, &headers, "complete_task", ActionKind::QueueAction)
    {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(task) = state.store.get_task(&task_id).ok().flatten() else {
        return (StatusCode::NOT_FOUND, "Task not found").into_response();
    };
    if task.profile_id != actor.profile.profile_id {
        return (StatusCode::FORBIDDEN, "Task belongs to another profile").into_response();
    }
    if let Err(r) = actor
        .check_project_allowed(&state.config, &task.project_id)
        .map_err(rejection_to_response)
    {
        return r;
    }

    let final_status = match body.status.as_deref() {
        Some("failed") => "failed",
        _ => "completed",
    };
    let updated = state
        .store
        .update_task_status(
            &task_id,
            final_status,
            body.conversation_id.as_deref(),
            Some(&body.summary),
        )
        .ok()
        .flatten()
        .unwrap_or(task);

    if let Some(cid) = updated.conversation_id.as_deref() {
        state.mark_conversation_notified(cid);
    }

    let _ = state.store.record_usage(
        &actor.profile.profile_id,
        actor.discord_id,
        actor.grant_id(),
        "mcp_tool:complete_task",
        true,
        Some(&task_id),
    );
    state.emit(UiEvent::TaskUpdated {
        task: updated.clone(),
    });

    let icon = if final_status == "failed" { "❌" } else { "✅" };
    let msg = format!(
        "{icon} <@{}> Task `{}` (`{}`) **{final_status}**:\n{}",
        updated.requested_by_discord_id,
        &updated.task_id[..updated.task_id.len().min(8)],
        updated.project_id,
        body.summary
    );
    let _ = state
        .post_discord_text(
            updated.channel_id,
            if updated.message_id > 0 { Some(updated.message_id) } else { None },
            &msg,
        )
        .await;

    axum::Json(serde_json::json!({ "task": updated })).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotifyReq {
    message: Option<String>,
    conversation_id: Option<String>,
    workspace: Option<String>,
    elapsed_secs: Option<u64>,
    termination_reason: Option<String>,
    source: Option<String>,
}

async fn bridge_notify(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<NotifyReq>,
) -> Response {
    let has_bearer = extract_bearer(&headers).is_some();

    let (profile, actor_opt) = if has_bearer {
        let actor = match auth_bridge_actor(
            &state,
            &headers,
            "discord_notify_user",
            ActionKind::SendMessage,
        ) {
            Ok(a) => a,
            Err(r) => return r,
        };
        (actor.profile.clone(), Some(actor))
    } else {
        // Local Stop hook path: strictly loopback only
        if !peer.ip().is_loopback() {
            return (StatusCode::FORBIDDEN, "Loopback required for hook notifications").into_response();
        }
        let Ok(profiles) = state.store.list_profiles() else {
            return (StatusCode::INTERNAL_SERVER_ERROR, "DB error").into_response();
        };
        let Some(p) = profiles.into_iter().next() else {
            return axum::Json(serde_json::json!({ "sent": false, "reason": "no_profiles" }))
                .into_response();
        };
        (p, None)
    };

    if let Some(cid) = body.conversation_id.as_deref() {
        if body.source.as_deref() == Some("stop_hook") && state.was_recently_notified(cid) {
            return axum::Json(serde_json::json!({ "sent": false, "reason": "already_notified" }))
                .into_response();
        }
        state.mark_conversation_notified(cid);
    }

    let threshold = profile.long_work_threshold_secs;
    if body.source.as_deref() == Some("stop_hook") {
        if let Some(elapsed) = body.elapsed_secs {
            if elapsed < threshold {
                return axum::Json(serde_json::json!({
                    "sent": false,
                    "reason": "below_threshold",
                    "threshold": threshold
                }))
                .into_response();
            }
        }
        if body.termination_reason.as_deref() == Some("ERROR")
            && !state.config.policy.global.ping_on_error
        {
            return axum::Json(serde_json::json!({ "sent": false, "reason": "ping_on_error_disabled" }))
                .into_response();
        }
        if body.termination_reason.as_deref() != Some("ERROR")
            && !state.config.policy.global.ping_on_complete
        {
            return axum::Json(serde_json::json!({ "sent": false, "reason": "ping_on_complete_disabled" }))
                .into_response();
        }
    }

    let target_channel = profile
        .notify_channel_id
        .or(profile.default_channel_id)
        .unwrap_or(0);

    let text = if let Some(m) = body.message.as_deref().filter(|s| !s.trim().is_empty()) {
        format!("🔔 <@{}> {}", profile.owner_discord_id, m.trim())
    } else {
        let dur = body
            .elapsed_secs
            .map(|s| format!("{}m {}s", s / 60, s % 60))
            .unwrap_or_else(|| "a while".into());
        let ws = body
            .workspace
            .as_deref()
            .and_then(|w| std::path::Path::new(w).file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("workspace");
        let reason = body.termination_reason.as_deref().unwrap_or("FINISHED");
        let icon = if reason == "ERROR" { "⚠️" } else { "✅" };
        format!(
            "{icon} <@{}> Antigravity finished long work in **{ws}** ({dur}, `{reason}`).",
            profile.owner_discord_id
        )
    };

    if let Some(actor) = actor_opt {
        let _ = state.store.record_usage(
            &actor.profile.profile_id,
            actor.discord_id,
            actor.grant_id(),
            "mcp_tool:discord_notify_user",
            true,
            None,
        );
    }

    state.emit(UiEvent::NotificationSent {
        profile_id: profile.profile_id.clone(),
        message: text.clone(),
    });

    if target_channel > 0 {
        if let Err(err) = state.post_discord_text(target_channel, None, &text).await {
            warn!("Failed posting notification to channel {target_channel}: {err}");
        }
    }

    axum::Json(serde_json::json!({
        "sent": target_channel > 0,
        "channel_id": target_channel.to_string()
    }))
    .into_response()
}

async fn bridge_github_history(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let actor = match auth_bridge_actor(&state, &headers, "get_github_history", ActionKind::Read) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let _ = state.store.record_usage(
        &actor.profile.profile_id,
        actor.discord_id,
        actor.grant_id(),
        "mcp_tool:get_github_history",
        true,
        None,
    );
    let commits = state
        .store
        .list_recent_commits(&actor.profile.profile_id, 20)
        .unwrap_or_default();
    axum::Json(serde_json::json!({ "commits": commits })).into_response()
}

async fn bridge_usage(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let actor = match auth_bridge_actor(&state, &headers, "get_usage_status", ActionKind::Read) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let grants = state
        .store
        .list_grants_for_profile(&actor.profile.profile_id)
        .unwrap_or_default();
    axum::Json(serde_json::json!({
        "profile": actor.profile.profile_id,
        "role": if actor.is_owner() { "owner" } else { "guest" },
        "your_usage": actor.usage,
        "grants": grants
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeartbeatReq {
    ls_address: String,
    csrf_token: String,
    conversation_id: Option<String>,
    project_id: Option<String>,
}

async fn bridge_ls_heartbeat(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<HeartbeatReq>,
) -> Response {
    let token = extract_bearer(&headers).unwrap_or_default();
    let Ok(actor) = authenticate_bearer(&state.store, &token) else {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    };
    if !actor.is_owner() {
        return (StatusCode::FORBIDDEN, "Only owners may register LS bridge").into_response();
    }
    state.bridge.update_heartbeat(
        &actor.profile.profile_id,
        LiveBridgeInfo {
            ls_address: body.ls_address,
            csrf_token: body.csrf_token,
            conversation_id: body.conversation_id,
            project_id: body.project_id,
            last_heartbeat_unix: Utc::now().timestamp(),
        },
    );
    axum::Json(serde_json::json!({ "ok": true })).into_response()
}

// ---------- Web UI & Discord Activity Endpoints (127.0.0.1:3141) ----------

fn validate_ui_host(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let h = host.to_ascii_lowercase();
    let port = state
        .config
        .policy
        .global
        .ui_bind
        .rsplit(':')
        .next()
        .unwrap_or("3141");
    if h == format!("127.0.0.1:{port}")
        || h == format!("localhost:{port}")
        || h == format!("[::1]:{port}")
    {
        return true;
    }
    if state.config.policy.global.discord_activity_enabled {
        let ao = state
            .config
            .policy
            .global
            .activity_origin
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_ascii_lowercase();
        if (!ao.is_empty() && h == ao) || h.ends_with(".discordsays.com") {
            return true;
        }
    }
    false
}

fn validate_ui_origin(state: &AppState, headers: &HeaderMap, require_present: bool) -> bool {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return !require_present;
    };
    let o = origin.to_ascii_lowercase();
    let port = state
        .config
        .policy
        .global
        .ui_bind
        .rsplit(':')
        .next()
        .unwrap_or("3141");
    if o == format!("http://127.0.0.1:{port}")
        || o == format!("http://localhost:{port}")
        || o == format!("http://[::1]:{port}")
    {
        return true;
    }
    if state.config.policy.global.discord_activity_enabled {
        let ao = state
            .config
            .policy
            .global
            .activity_origin
            .trim_end_matches('/')
            .to_ascii_lowercase();
        if (!ao.is_empty() && o == ao)
            || (o.starts_with("https://") && o.ends_with(".discordsays.com"))
        {
            return true;
        }
    }
    false
}

fn extract_ui_cookie(headers: &HeaderMap) -> Option<String> {
    for val in headers.get_all(header::COOKIE) {
        if let Ok(s) = val.to_str() {
            for part in s.split(';') {
                if let Some(tok) = part.trim().strip_prefix("ag_ui_session=") {
                    return Some(tok.trim().to_string());
                }
            }
        }
    }
    None
}

enum UiSession {
    LocalOwner,
    DiscordUser(u64),
}

fn authenticate_ui_request(state: &AppState, headers: &HeaderMap) -> Option<UiSession> {
    let candidate = extract_bearer(headers).or_else(|| extract_ui_cookie(headers))?;
    if constant_time_eq(&candidate, &state.ui_launch_token) {
        return Some(UiSession::LocalOwner);
    }
    if let Ok(map) = state.activity_sessions.read() {
        if let Some(&uid) = map.get(&candidate) {
            return Some(UiSession::DiscordUser(uid));
        }
    }
    None
}

fn resolve_ui_actor(
    state: &AppState,
    session: UiSession,
) -> Result<AuthenticatedActor, AuthRejection> {
    match session {
        UiSession::LocalOwner => {
            let profiles = state
                .store
                .list_profiles()
                .map_err(|e| AuthRejection::Forbidden(e.to_string()))?;
            let first = profiles.into_iter().next().ok_or_else(|| {
                AuthRejection::Forbidden(
                    "No profiles initialized yet. Configure access-policy.toml and restart."
                        .into(),
                )
            })?;
            Ok(AuthenticatedActor {
                discord_id: first.owner_discord_id,
                profile: first,
                role: crate::auth::ActorRole::Owner,
                usage: None,
            })
        }
        UiSession::DiscordUser(uid) => resolve_discord_actor(&state.config, &state.store, uid, None),
    }
}

fn guard_ui(state: &AppState, headers: &HeaderMap) -> Result<AuthenticatedActor, Response> {
    if !validate_ui_host(state, headers) || !validate_ui_origin(state, headers, false) {
        return Err((StatusCode::FORBIDDEN, "Invalid Host or Origin").into_response());
    }
    let Some(sess) = authenticate_ui_request(state, headers) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": "Authentication required" })),
        )
            .into_response());
    };
    resolve_ui_actor(state, sess).map_err(rejection_to_response)
}

fn session_cookie_header(token: &str, cross_site_https: bool) -> HeaderValue {
    let attrs = if cross_site_https {
        "HttpOnly; SameSite=None; Secure; Path=/"
    } else {
        "HttpOnly; SameSite=Strict; Path=/"
    };
    HeaderValue::from_str(&format!("ag_ui_session={token}; {attrs}"))
        .expect("valid cookie header")
}

async fn ui_serve_index(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if !validate_ui_host(&state, &headers) {
        return (StatusCode::FORBIDDEN, "Invalid Host header").into_response();
    }
    if let Some(tok) = params.get("token") {
        if constant_time_eq(tok.trim(), &state.ui_launch_token) {
            let mut resp = Redirect::to("/").into_response();
            resp.headers_mut()
                .insert(header::SET_COOKIE, session_cookie_header(&state.ui_launch_token, false));
            return resp;
        }
    }
    serve_embedded("index.html")
}

async fn ui_serve_static(State(state): State<AppState>, headers: HeaderMap, uri: Uri) -> Response {
    if !validate_ui_host(&state, &headers) {
        return (StatusCode::FORBIDDEN, "Invalid Host header").into_response();
    }
    let path = uri.path().trim_start_matches('/');
    if path.is_empty() {
        return serve_embedded("index.html");
    }
    serve_embedded(path)
}

fn serve_embedded(path: &str) -> Response {
    match WebAssets::get(path) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [
                    (header::CONTENT_TYPE, mime.as_ref()),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                ],
                content.data,
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}

async fn ui_auth_status(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !validate_ui_host(&state, &headers) {
        return (StatusCode::FORBIDDEN, "Invalid Host").into_response();
    }
    let ok = authenticate_ui_request(&state, &headers).is_some();
    axum::Json(serde_json::json!({
        "authenticated": ok,
        "activity_enabled": state.config.policy.global.discord_activity_enabled,
        "discord_client_id": if state.config.policy.global.discord_activity_enabled {
            state.config.discord_client_id.clone()
        } else {
            String::new()
        }
    }))
    .into_response()
}

#[derive(Deserialize)]
struct LoginReq {
    token: String,
}

async fn ui_auth_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<LoginReq>,
) -> Response {
    if !validate_ui_host(&state, &headers) || !validate_ui_origin(&state, &headers, false) {
        return (StatusCode::FORBIDDEN, "Invalid Host or Origin").into_response();
    }
    if !constant_time_eq(body.token.trim(), &state.ui_launch_token) {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": "Invalid launch token" })),
        )
            .into_response();
    }
    let mut resp = axum::Json(serde_json::json!({ "authenticated": true })).into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, session_cookie_header(&state.ui_launch_token, false));
    resp
}

#[derive(Deserialize)]
struct DiscordTokenReq {
    code: String,
}

async fn ui_discord_activity_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<DiscordTokenReq>,
) -> Response {
    if !state.config.policy.global.discord_activity_enabled {
        return (StatusCode::FORBIDDEN, "Discord Activity mode is disabled in policy").into_response();
    }
    if state.config.discord_client_id.is_empty() || state.config.discord_client_secret.is_empty() {
        return (StatusCode::BAD_REQUEST, "DISCORD_CLIENT_ID/SECRET not configured").into_response();
    }
    if !validate_ui_host(&state, &headers) {
        return (StatusCode::FORBIDDEN, "Invalid Host").into_response();
    }

    let http = reqwest::Client::new();
    let token_res = http
        .post("https://discord.com/api/oauth2/token")
        .form(&[
            ("client_id", state.config.discord_client_id.as_str()),
            ("client_secret", state.config.discord_client_secret.as_str()),
            ("grant_type", "authorization_code"),
            ("code", body.code.trim()),
        ])
        .send()
        .await;

    let Ok(res) = token_res else {
        return (StatusCode::BAD_GATEWAY, "Discord OAuth request failed").into_response();
    };
    let Ok(tok_json) = res.json::<serde_json::Value>().await else {
        return (StatusCode::BAD_GATEWAY, "Invalid Discord OAuth response").into_response();
    };
    let Some(access_token) = tok_json.get("access_token").and_then(|v| v.as_str()) else {
        return (StatusCode::UNAUTHORIZED, axum::Json(tok_json)).into_response();
    };

    let Ok(me_res) = http
        .get("https://discord.com/api/users/@me")
        .bearer_auth(access_token)
        .send()
        .await
    else {
        return (StatusCode::BAD_GATEWAY, "Failed fetching Discord user").into_response();
    };
    let Ok(me_json) = me_res.json::<serde_json::Value>().await else {
        return (StatusCode::BAD_GATEWAY, "Invalid user payload").into_response();
    };
    let Some(uid) = me_json
        .get("id")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<u64>().ok())
    else {
        return (StatusCode::UNAUTHORIZED, "Missing user ID").into_response();
    };

    if let Err(err) = resolve_discord_actor(&state.config, &state.store, uid, None) {
        return rejection_to_response(err);
    }

    let sess_token = crate::db::generate_secret_token("act");
    if let Ok(mut map) = state.activity_sessions.write() {
        map.insert(sess_token.clone(), uid);
    }
    let mut resp = axum::Json(serde_json::json!({
        "access_token": access_token,
        "session_token": sess_token,
        "user_id": uid.to_string()
    }))
    .into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, session_cookie_header(&sess_token, true));
    resp
}

async fn ui_get_state(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };

    let projects: Vec<serde_json::Value> = actor
        .allowed_projects(&state.config)
        .into_iter()
        .map(|p| {
            let ctx_excerpt = read_project_context_excerpt(p, 500).map(|(f, text)| {
                serde_json::json!({ "file": f, "excerpt": text })
            });
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "path": p.path,
                "context_file": p.context_file,
                "allow_new_chats": p.allow_new_chats,
                "color": p.css_color(),
                "context_preview": ctx_excerpt
            })
        })
        .collect();

    let tasks = state
        .store
        .list_tasks(&actor.profile.profile_id, None, 40)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| actor.check_project_allowed(&state.config, &t.project_id).is_ok())
        .collect::<Vec<_>>();

    let commits = state
        .store
        .list_recent_commits(&actor.profile.profile_id, 25)
        .unwrap_or_default();

    let grants = if actor.is_owner() {
        state
            .store
            .list_grants_for_profile(&actor.profile.profile_id)
            .unwrap_or_default()
            .into_iter()
            .map(|g| {
                let usage = state.store.get_grant_usage(&g.grant_id).ok();
                serde_json::json!({ "grant": g, "usage": usage })
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    let live = state.bridge.get_live(&actor.profile.profile_id);
    let binding = actor
        .profile
        .default_channel_id
        .and_then(|cid| state.store.get_channel_binding(cid).ok().flatten());

    axum::Json(serde_json::json!({
        "profile": actor.profile,
        "role": if actor.is_owner() { "owner" } else { "guest" },
        "usage": actor.usage,
        "discord_connected": state.get_discord_http().is_some(),
        "bridge_connected": live.is_some(),
        "bridge_address": live.map(|l| l.ls_address),
        "binding": binding,
        "projects": projects,
        "tasks": tasks,
        "commits": commits,
        "grants": grants,
        "policy": {
            "bridge_bind": state.config.policy.global.bridge_bind,
            "ui_bind": state.config.policy.global.ui_bind,
            "long_work_threshold_secs": actor.profile.long_work_threshold_secs,
            "github_poll_interval_secs": state.config.policy.global.github_poll_interval_secs,
            "immutable": true
        }
    }))
    .into_response()
}

async fn ui_list_project_chats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if let Err(r) = actor
        .check_project_allowed(&state.config, &project_id)
        .map_err(rejection_to_response)
    {
        return r;
    }
    let Some(proj) = actor
        .allowed_projects(&state.config)
        .into_iter()
        .find(|p| p.id == project_id)
    else {
        return (StatusCode::NOT_FOUND, "Project not found").into_response();
    };
    let chats = state
        .bridge
        .list_conversations(&state.config, &actor.profile.profile_id, proj)
        .await;
    axum::Json(serde_json::json!({ "chats": chats })).into_response()
}

async fn ui_get_project_context(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if let Err(r) = actor
        .check_project_allowed(&state.config, &project_id)
        .map_err(rejection_to_response)
    {
        return r;
    }
    let Some(proj) = actor
        .allowed_projects(&state.config)
        .into_iter()
        .find(|p| p.id == project_id)
    else {
        return (StatusCode::NOT_FOUND, "Project not found").into_response();
    };
    let ctx = read_project_context_excerpt(proj, 3000)
        .map(|(file, text)| serde_json::json!({ "file": file, "content": text }))
        .unwrap_or_else(|| serde_json::json!({ "file": proj.context_file, "content": "(Context file not found on disk yet)" }));
    axum::Json(ctx).into_response()
}

#[derive(Deserialize)]
struct UiPromptReq {
    project_id: String,
    chat_id: Option<String>,
    prompt: String,
}

async fn ui_submit_prompt(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<UiPromptReq>,
) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if let Err(r) = state
        .check_actor_action(&actor, &body.project_id, "list_pending_tasks", ActionKind::QueueAction)
        .map_err(rejection_to_response)
    {
        return r;
    }
    let Some(proj) = actor
        .allowed_projects(&state.config)
        .into_iter()
        .find(|p| p.id == body.project_id)
        .cloned()
    else {
        return (StatusCode::NOT_FOUND, "Project not found").into_response();
    };
    if let Some(cid) = body.chat_id.as_deref() {
        if !proj.allows_chat(cid) {
            return (StatusCode::FORBIDDEN, "Chat not in allowed_chats").into_response();
        }
    }
    let ch_id = actor.profile.default_channel_id.unwrap_or(0);
    match state
        .dispatch_prompt_task(
            &actor,
            &proj,
            body.chat_id.as_deref(),
            body.chat_id.as_deref(),
            ch_id,
            0,
            None,
            body.prompt.trim(),
            "ui_action:prompt",
        )
        .await
    {
        Ok(task) => axum::Json(serde_json::json!({ "task": task })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UiBindReq {
    project_id: String,
    chat_id: Option<String>,
}

async fn ui_bind_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<UiBindReq>,
) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if let Err(r) = state
        .check_actor_action(&actor, &body.project_id, "get_mcp_context", ActionKind::Read)
        .map_err(rejection_to_response)
    {
        return r;
    }
    let ch_id = actor.profile.default_channel_id.unwrap_or(0);
    let _ = state.store.upsert_channel_binding(
        ch_id,
        &actor.profile.profile_id,
        &body.project_id,
        body.chat_id.as_deref(),
        body.chat_id.as_deref(),
    );
    state.emit(UiEvent::BindingUpdated {
        channel_id: ch_id,
        profile_id: actor.profile.profile_id,
        project_id: body.project_id,
    });
    axum::Json(serde_json::json!({ "ok": true })).into_response()
}

async fn ui_cancel_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(task) = state.store.get_task(&task_id).ok().flatten() else {
        return (StatusCode::NOT_FOUND, "Task not found").into_response();
    };
    if task.profile_id != actor.profile.profile_id {
        return (StatusCode::FORBIDDEN, "Wrong profile").into_response();
    }
    if !actor.is_owner() && task.requested_by_discord_id != actor.discord_id {
        return (StatusCode::FORBIDDEN, "Guests can only cancel their own tasks").into_response();
    }
    let updated = state
        .store
        .update_task_status(&task_id, "cancelled", None, Some("Cancelled from Web UI"))
        .ok()
        .flatten();
    if let Some(ref t) = updated {
        state.emit(UiEvent::TaskUpdated { task: t.clone() });
    }
    axum::Json(serde_json::json!({ "task": updated })).into_response()
}

async fn ui_poll_github(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = guard_ui(&state, &headers) {
        return r;
    }
    let client = reqwest::Client::new();
    let posted = poll_all_profiles(&state, &client).await.unwrap_or(0);
    axum::Json(serde_json::json!({ "posted": posted })).into_response()
}

async fn ui_revoke_grant(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(discord_id): Path<u64>,
) -> Response {
    let actor = match guard_ui(&state, &headers) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if !actor.is_owner() {
        return (StatusCode::FORBIDDEN, "Only owners can revoke grants").into_response();
    }
    let ok = state
        .store
        .revoke_grant(&actor.profile.profile_id, discord_id)
        .unwrap_or(false);
    state.emit(UiEvent::StateRefresh);
    axum::Json(serde_json::json!({ "revoked": ok })).into_response()
}

async fn ui_ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    if !validate_ui_host(&state, &headers) || !validate_ui_origin(&state, &headers, true) {
        return (StatusCode::FORBIDDEN, "Forbidden WebSocket origin").into_response();
    }
    if authenticate_ui_request(&state, &headers).is_none() {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(socket: WebSocket, state: AppState) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = state.events.subscribe();

    let send_task = tokio::spawn(async move {
        while let Ok(ev) = rx.recv().await {
            if let Ok(json) = serde_json::to_string(&ev) {
                if sink.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    while let Some(Ok(msg)) = stream.next().await {
        if matches!(msg, Message::Close(_)) {
            break;
        }
    }
    send_task.abort();
}
