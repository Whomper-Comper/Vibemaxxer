use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use discord_antigravity_bot::antigravity::build_discord_session_bootstrap;
use discord_antigravity_bot::auth::{ActionKind, AuthRejection, authenticate_bearer, resolve_discord_actor};
use discord_antigravity_bot::config::{
    AppConfig, GitHubProfileConfig, GlobalConfig, GuestPolicy, PolicyFile, ProfilePolicy,
    ProjectPolicy, normalize_workspace_uri,
};
use discord_antigravity_bot::db::Store;
use discord_antigravity_bot::discord::mentions::strip_bot_mention;
use discord_antigravity_bot::server::{build_bridge_router, build_ui_router};
use discord_antigravity_bot::state::AppState;
use serenity::all::UserId;
use std::collections::HashMap;
use std::sync::Arc;
use tempfile::TempDir;
use tower::ServiceExt;

fn sample_state(temp_dir: &TempDir) -> (AppState, String, String) {
    let proj_dir = temp_dir.path().join("my-project");
    std::fs::create_dir_all(&proj_dir).unwrap();
    std::fs::write(proj_dir.join("CONTEXT.md"), "# My Project\nUse ANT runtime.").unwrap();

    let mut profiles = HashMap::new();
    profiles.insert(
        "default".to_string(),
        ProfilePolicy {
            owner_discord_id: 1111111111,
            default_channel_id: 2222222222,
            notify_channel_id: 3333333333,
            long_work_threshold_secs: Some(120),
            default_model: "pro".to_string(),
            github: GitHubProfileConfig {
                username: "testuser".into(),
                channel_id: 4444444444,
                repos: vec!["*".into()],
                token_env: String::new(),
            },
            projects: vec![
                ProjectPolicy {
                    id: "proj-a".into(),
                    name: "Project A".into(),
                    path: proj_dir.to_string_lossy().to_string(),
                    antigravity_project_id: String::new(),
                    context_file: "CONTEXT.md".into(),
                    allowed_chats: vec!["chat-1".into(), "chat-2".into()],
                    allow_new_chats: true,
                    color: None,
                },
                ProjectPolicy {
                    id: "proj-secret".into(),
                    name: "Secret Project".into(),
                    path: proj_dir.to_string_lossy().to_string(),
                    antigravity_project_id: String::new(),
                    context_file: "CONTEXT.md".into(),
                    allowed_chats: vec!["*".into()],
                    allow_new_chats: false,
                    color: Some("#10b981".into()),
                },
            ],
            guests: vec![GuestPolicy {
                discord_id: 9999999999,
                label: "friend".into(),
                allowed_projects: vec!["proj-a".into()],
                allowed_tools: vec![
                    "get_mcp_context".into(),
                    "list_pending_tasks".into(),
                ],
                can_queue_actions: true,
                can_send_messages: false,
                max_per_hour: 2,
                max_per_day: 5,
                max_total: Some(10),
                expires_at_unix: None,
            }],
        },
    );

    let policy = PolicyFile {
        global: GlobalConfig::default(),
        profiles,
    };
    let config = Arc::new(AppConfig::from_policy_for_test(policy));
    let store = Store::open_in_memory().unwrap();

    let owner_token = store
        .ensure_profile(
            "default",
            1111111111,
            Some(2222222222),
            Some(3333333333),
            120,
            Some("testuser"),
            Some(4444444444),
        )
        .unwrap()
        .unwrap();

    let (_grant, guest_tok_opt) = store
        .upsert_grant(
            "default",
            9999999999,
            "friend",
            true,
            false,
            true,
            &["proj-a".into(), "proj-secret".into()], // intentionally wider than policy ceiling to test ceiling intersection
            &["get_mcp_context".into(), "list_pending_tasks".into(), "discord_notify_user".into()],
            5,
            10,
            None,
            None,
            true,
        )
        .unwrap();

    (
        AppState::new(config, store),
        owner_token,
        guest_tok_opt.unwrap(),
    )
}

#[test]
fn test_owner_and_guest_policy_isolation_and_quotas() {
    let dir = TempDir::new().unwrap();
    let (state, owner_tok, guest_tok) = sample_state(&dir);

    let owner = authenticate_bearer(&state.store, &owner_tok).unwrap();
    assert!(owner.is_owner());
    assert_eq!(owner.allowed_projects(&state.config).len(), 2);

    let guest = authenticate_bearer(&state.store, &guest_tok).unwrap();
    assert!(!guest.is_owner());
    // Policy ceiling restricts guest strictly to proj-a even though DB grant included proj-secret
    let guest_projects = guest.allowed_projects(&state.config);
    assert_eq!(guest_projects.len(), 1);
    assert_eq!(guest_projects[0].id, "proj-a");

    // Denied send_messages & denied tool
    assert_eq!(
        guest.check_tool_and_quota(&state.config, &state.store, "discord_notify_user", ActionKind::SendMessage),
        Err(AuthRejection::Forbidden(
            "Guest grant does not permit sending Discord notifications.".into()
        ))
    );

    // Policy ceiling max_per_hour = 2 (stricter than DB grant's 5)
    assert!(
        guest
            .check_tool_and_quota(&state.config, &state.store, "get_mcp_context", ActionKind::Read)
            .is_ok()
    );
    state
        .store
        .record_usage("default", 9999999999, guest.grant_id(), "mcp_tool:get_mcp_context", true, None)
        .unwrap();
    state
        .store
        .record_usage("default", 9999999999, guest.grant_id(), "mcp_tool:get_mcp_context", true, None)
        .unwrap();

    let res = guest.check_tool_and_quota(&state.config, &state.store, "get_mcp_context", ActionKind::Read);
    assert!(matches!(res, Err(AuthRejection::QuotaExceeded(_))));

    // Revoking immediately blocks Discord actor lookup
    assert!(state.store.revoke_grant("default", 9999999999).unwrap());
    assert!(resolve_discord_actor(&state.config, &state.store, 9999999999, None).is_err());
}

#[test]
fn test_context_file_bootstrap_and_chat_allowlist() {
    let dir = TempDir::new().unwrap();
    let (state, _, _) = sample_state(&dir);
    let proj = &state.config.profile_by_id("default").unwrap().projects[0];

    assert!(proj.allows_chat("chat-1"));
    assert!(!proj.allows_chat("chat-999"));

    let boot = build_discord_session_bootstrap(
        "default",
        proj,
        "task-123",
        2222222222,
        None,
        "owner",
        None,
        "Fix bug",
    );
    assert!(boot.contains("[Discord Session Context]"));
    assert!(boot.contains("CONTEXT.md"));
    assert!(boot.contains("Use ANT runtime."));
    assert!(boot.contains("Fix bug"));
}

#[test]
fn test_mention_strip_and_uri_normalization() {
    let uid = UserId::new(12345);
    assert_eq!(strip_bot_mention("<@12345> projects", uid), "projects");
    assert_eq!(strip_bot_mention("<@!12345>   fix parser", uid), "fix parser");
    assert_eq!(
        normalize_workspace_uri("file:///c%3A/Users/TestUser/Downloads/Vibecode-QOL/"),
        normalize_workspace_uri("C:\\Users\\TestUser\\Downloads\\Vibecode-QOL")
    );
}

#[test]
fn test_commit_dedup() {
    let store = Store::open_in_memory().unwrap();
    assert!(!store.has_seen_commit("default", "testuser/app", "abc123").unwrap());
    store
        .mark_commit_seen("default", "testuser/app", "abc123", "init", "testuser", "https://github.com/testuser/app/commit/abc123")
        .unwrap();
    assert!(store.has_seen_commit("default", "testuser/app", "abc123").unwrap());
}

#[tokio::test]
async fn test_bridge_and_ui_http_security() {
    let dir = TempDir::new().unwrap();
    let (state, owner_tok, guest_tok) = sample_state(&dir);

    let bridge = build_bridge_router(state.clone());

    // Unauthenticated bridge call -> 401
    let res = bridge
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/context")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Owner bridge call -> 200
    let res = bridge
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/context")
                .header(header::AUTHORIZATION, format!("Bearer {owner_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // Guest calling disallowed tool -> 403
    let res = bridge
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/usage")
                .header(header::AUTHORIZATION, format!("Bearer {guest_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // UI Host/Origin validation & token auth
    let ui = build_ui_router(state.clone());
    let bad_host = ui
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/state")
                .header(header::HOST, "evil.example:3141")
                .header(header::AUTHORIZATION, format!("Bearer {}", state.ui_launch_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_host.status(), StatusCode::FORBIDDEN);

    let ok_ui = ui
        .oneshot(
            Request::builder()
                .uri("/api/state")
                .header(header::HOST, "127.0.0.1:3141")
                .header(header::AUTHORIZATION, format!("Bearer {}", state.ui_launch_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_ui.status(), StatusCode::OK);
}
