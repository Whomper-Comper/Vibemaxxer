use crate::auth::resolve_discord_actor;
use crate::discord::interactions::{build_chats_picker, build_projects_picker};
use crate::github::poll_all_profiles;
use crate::state::AppState;
use anyhow::Result;
use chrono::Utc;
use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateCommand, CreateCommandOption,
    CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage, ResolvedOption,
    ResolvedValue,
};

pub fn build_command_definitions() -> Vec<CreateCommand> {
    vec![
        CreateCommand::new("projects")
            .description("Browse allowed projects and launch or bind an Antigravity session"),
        CreateCommand::new("chats")
            .description("Browse allowed Antigravity chats for a project and continue one")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "project",
                    "Project ID (defaults to currently bound project)",
                )
                .required(false),
            ),
        CreateCommand::new("profile")
            .description("Manage your individual Antigravity MCP profile")
            .add_option(CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "show",
                "Show your profile settings and allowed projects",
            ))
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::SubCommand,
                    "set-channel",
                    "Set default Discord reply channel for this profile",
                )
                .add_sub_option(
                    CreateCommandOption::new(
                        CommandOptionType::Channel,
                        "channel",
                        "Target channel",
                    )
                    .required(true),
                ),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::SubCommand,
                    "set-notify",
                    "Set channel for automatic long-work completion pings",
                )
                .add_sub_option(
                    CreateCommandOption::new(
                        CommandOptionType::Channel,
                        "channel",
                        "Notification channel",
                    )
                    .required(true),
                ),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::SubCommand,
                    "set-threshold",
                    "Set long-work ping threshold in seconds",
                )
                .add_sub_option(
                    CreateCommandOption::new(
                        CommandOptionType::Integer,
                        "seconds",
                        "Threshold in seconds (e.g., 120)",
                    )
                    .required(true)
                    .min_int_value(10),
                ),
            )
            .add_option(CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "rotate-token",
                "Generate a new MCP bearer token for your profile (ephemeral)",
            )),
        CreateCommand::new("grant")
            .description("Allow another Discord user to use your profile/MCP with permissions & limits")
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "user", "Guest user")
                    .required(true),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "projects",
                    "Comma-separated allowed project IDs (or *)",
                )
                .required(false),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "tools",
                    "Comma-separated allowed MCP tools (or *)",
                )
                .required(false),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "per_hour",
                    "Hourly action/tool limit (default 10)",
                )
                .required(false)
                .min_int_value(1),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "per_day",
                    "Daily action/tool limit (default 30)",
                )
                .required(false)
                .min_int_value(1),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "max_total",
                    "Optional lifetime quota",
                )
                .required(false)
                .min_int_value(1),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "expires_hours",
                    "Optional expiry in hours from now",
                )
                .required(false)
                .min_int_value(1),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "can_actions",
                    "Allow prompting/queuing actions (default true)",
                )
                .required(false),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "can_send",
                    "Allow sending Discord notifications (default false)",
                )
                .required(false),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "issue_mcp_token",
                    "Generate an ephemeral guest MCP token (default false)",
                )
                .required(false),
            ),
        CreateCommand::new("revoke")
            .description("Revoke a guest user's access to your profile & MCP")
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "user", "Guest user to revoke")
                    .required(true),
            ),
        CreateCommand::new("usage")
            .description("Check guest grants and quota usage")
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "user", "Optional guest user")
                    .required(false),
            ),
        CreateCommand::new("github")
            .description("GitHub commit history watcher")
            .add_option(CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "status",
                "Show GitHub watcher status and recent commits",
            ))
            .add_option(CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "check",
                "Run an immediate ETag-cached GitHub commit check",
            )),
        CreateCommand::new("activity")
            .description("Get the Antigravity Web UI / Discord Activity link"),
        CreateCommand::new("status")
            .description("Show active channel binding, Antigravity bridge state, and recent tasks"),
    ]
}

pub async fn handle_slash_command(
    ctx: &Context,
    cmd: &CommandInteraction,
    state: &AppState,
) -> Result<()> {
    let actor = match resolve_discord_actor(&state.config, &state.store, cmd.user.id.get(), None) {
        Ok(a) => a,
        Err(err) => {
            reply_ephemeral(ctx, cmd, format!("Access denied: {err:?}")).await?;
            return Ok(());
        }
    };

    match cmd.data.name.as_str() {
        "projects" => {
            let bound = state
                .store
                .get_channel_binding(cmd.channel_id.get())
                .ok()
                .flatten()
                .map(|b| b.project_id);
            let (embed, rows) = build_projects_picker(&actor, state, bound.as_deref(), false);
            cmd.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .components(rows),
                ),
            )
            .await?;
        }
        "chats" => {
            let pid_opt = cmd
                .data
                .options()
                .into_iter()
                .find(|o| o.name == "project")
                .and_then(|o| match o.value {
                    ResolvedValue::String(s) => Some(s.to_string()),
                    _ => None,
                })
                .or_else(|| {
                    state
                        .store
                        .get_channel_binding(cmd.channel_id.get())
                        .ok()
                        .flatten()
                        .map(|b| b.project_id)
                });
            let allowed = actor.allowed_projects(&state.config);
            let chosen = pid_opt
                .and_then(|id| allowed.iter().find(|p| p.id == id).copied())
                .or_else(|| allowed.first().copied());
            let Some(proj) = chosen else {
                reply_ephemeral(ctx, cmd, "No allowed projects configured.".into()).await?;
                return Ok(());
            };
            let (embed, rows) = build_chats_picker(&actor, state, proj, None).await;
            cmd.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .components(rows),
                ),
            )
            .await?;
        }
        "profile" => handle_profile_cmd(ctx, cmd, state, &actor).await?,
        "grant" => handle_grant_cmd(ctx, cmd, state, &actor).await?,
        "revoke" => handle_revoke_cmd(ctx, cmd, state, &actor).await?,
        "usage" => handle_usage_cmd(ctx, cmd, state, &actor).await?,
        "github" => handle_github_cmd(ctx, cmd, state, &actor).await?,
        "activity" => {
            let ui_url = format!("http://{}/?token={}", state.config.policy.global.ui_bind, state.ui_launch_token);
            let activity_note = if state.config.policy.global.discord_activity_enabled
                && !state.config.policy.global.activity_origin.is_empty()
            {
                format!(
                    "\n**Discord Activity Origin:** `{}`",
                    state.config.policy.global.activity_origin
                )
            } else {
                String::new()
            };
            reply_ephemeral(
                ctx,
                cmd,
                format!(
                    "**Antigravity Activity / Web UI (Firefox):**\n<{ui_url}>{activity_note}\n*(Token is private to you — keep it secret.)*"
                ),
            )
            .await?;
        }
        "status" => {
            let binding = state.store.get_channel_binding(cmd.channel_id.get()).ok().flatten();
            let live = state.bridge.get_live(&actor.profile.profile_id);
            let tasks = state
                .store
                .list_tasks(&actor.profile.profile_id, None, 5)
                .unwrap_or_default();

            let bind_str = match binding {
                Some(b) => format!(
                    "Project `{}` | Chat `{}`",
                    b.project_id,
                    b.chat_id.as_deref().unwrap_or("new/auto")
                ),
                None => "Unbound (use `/projects` or `@Bot switch <project>`)".to_string(),
            };
            let bridge_str = match live {
                Some(l) => format!("Connected (`{}`)", l.ls_address),
                None => "Standby (queueing tasks for MCP pickup)".to_string(),
            };
            let task_lines: String = if tasks.is_empty() {
                "No tasks recorded yet.".to_string()
            } else {
                tasks
                    .into_iter()
                    .map(|t| {
                        let short: String = t.prompt.chars().take(45).collect();
                        format!("• `{}` [{}] `{}` — {}", &t.task_id[..8], t.status, t.project_id, short)
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let embed = CreateEmbed::new()
                .title(format!("Status — Profile `{}`", actor.profile.profile_id))
                .description(format!(
                    "**Channel Binding:** {bind_str}\n**Antigravity Bridge:** {bridge_str}\n\n**Recent Tasks:**\n{task_lines}"
                ))
                .color(0x2f71e3);
            cmd.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(CreateInteractionResponseMessage::new().embed(embed)),
            )
            .await?;
        }
        _ => {}
    }

    Ok(())
}

async fn handle_profile_cmd(
    ctx: &Context,
    cmd: &CommandInteraction,
    state: &AppState,
    actor: &crate::auth::AuthenticatedActor,
) -> Result<()> {
    let opts = cmd.data.options();
    let Some(sub) = opts.first() else {
        return Ok(());
    };

    match sub.name {
        "show" => {
            let p = &actor.profile;
            let projects: Vec<String> = actor
                .allowed_projects(&state.config)
                .into_iter()
                .map(|pr| format!("`{}` ({})", pr.id, pr.context_file))
                .collect();
            reply_ephemeral(
                ctx,
                cmd,
                format!(
                    "**Profile:** `{}`\n**Role:** {}\n**Default Channel:** {}\n**Long-Work Notify Channel:** {}\n**Threshold:** `{}s`\n**Allowed Projects:** {}",
                    p.profile_id,
                    if actor.is_owner() { "Owner" } else { "Guest" },
                    p.default_channel_id.map(|id| format!("<#{id}>")).unwrap_or_else(|| "none".into()),
                    p.notify_channel_id.map(|id| format!("<#{id}>")).unwrap_or_else(|| "default".into()),
                    p.long_work_threshold_secs,
                    if projects.is_empty() { "none".into() } else { projects.join(", ") }
                ),
            )
            .await?;
        }
        "set-channel" | "set-notify" | "set-threshold" | "rotate-token" => {
            if !actor.is_owner() {
                reply_ephemeral(ctx, cmd, "Only the profile owner can modify profile settings.".into()).await?;
                return Ok(());
            }
            if sub.name == "rotate-token" {
                let tok = state.store.rotate_profile_token(&actor.profile.profile_id)?;
                reply_ephemeral(
                    ctx,
                    cmd,
                    format!(
                        "New MCP token for `{}` (shown once — install with `ant install.mjs --profile {} --token {tok}`):\n||`{tok}`||",
                        actor.profile.profile_id, actor.profile.profile_id
                    ),
                )
                .await?;
                return Ok(());
            }
            if let ResolvedValue::SubCommand(sub_opts) = &sub.value {
                match sub.name {
                    "set-channel" => {
                        if let Some(ResolvedOption { value: ResolvedValue::Channel(ch), .. }) = sub_opts.first() {
                            state.store.update_profile_channels(&actor.profile.profile_id, Some(ch.id.get()), None, None)?;
                            reply_ephemeral(ctx, cmd, format!("Default channel set to <#{}>.", ch.id.get())).await?;
                        }
                    }
                    "set-notify" => {
                        if let Some(ResolvedOption { value: ResolvedValue::Channel(ch), .. }) = sub_opts.first() {
                            state.store.update_profile_channels(&actor.profile.profile_id, None, Some(ch.id.get()), None)?;
                            reply_ephemeral(ctx, cmd, format!("Long-work notification channel set to <#{}>.", ch.id.get())).await?;
                        }
                    }
                    "set-threshold" => {
                        if let Some(ResolvedOption { value: ResolvedValue::Integer(secs), .. }) = sub_opts.first() {
                            state.store.update_profile_channels(&actor.profile.profile_id, None, None, Some(*secs as u64))?;
                            reply_ephemeral(ctx, cmd, format!("Long-work ping threshold updated to `{secs}s`.")).await?;
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    Ok(())
}

async fn handle_grant_cmd(
    ctx: &Context,
    cmd: &CommandInteraction,
    state: &AppState,
    actor: &crate::auth::AuthenticatedActor,
) -> Result<()> {
    if !actor.is_owner() {
        reply_ephemeral(ctx, cmd, "Only the profile owner can grant guest access.".into()).await?;
        return Ok(());
    }
    let mut target_user_id: Option<u64> = None;
    let mut target_label = "guest".to_string();
    let mut projects_csv = "*".to_string();
    let mut tools_csv = "get_mcp_context,list_pending_tasks,claim_task,complete_task,get_github_history".to_string();
    let mut per_hour = 10i64;
    let mut per_day = 30i64;
    let mut max_total: Option<i64> = None;
    let mut expires_hours: Option<i64> = None;
    let mut can_actions = true;
    let mut can_send = false;
    let mut issue_token = false;

    for opt in cmd.data.options() {
        match (opt.name, opt.value) {
            ("user", ResolvedValue::User(u, _)) => {
                target_user_id = Some(u.id.get());
                target_label = u.name.clone();
            }
            ("projects", ResolvedValue::String(s)) => projects_csv = s.to_string(),
            ("tools", ResolvedValue::String(s)) => tools_csv = s.to_string(),
            ("per_hour", ResolvedValue::Integer(n)) => per_hour = n,
            ("per_day", ResolvedValue::Integer(n)) => per_day = n,
            ("max_total", ResolvedValue::Integer(n)) => max_total = Some(n),
            ("expires_hours", ResolvedValue::Integer(n)) => expires_hours = Some(n),
            ("can_actions", ResolvedValue::Boolean(b)) => can_actions = b,
            ("can_send", ResolvedValue::Boolean(b)) => can_send = b,
            ("issue_mcp_token", ResolvedValue::Boolean(b)) => issue_token = b,
            _ => {}
        }
    }

    let Some(uid) = target_user_id else {
        return Ok(());
    };
    let projects: Vec<String> = projects_csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let tools: Vec<String> = tools_csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let expires_at = expires_hours.map(|h| Utc::now().timestamp() + h * 3600);

    let (grant, token_opt) = state.store.upsert_grant(
        &actor.profile.profile_id,
        uid,
        &target_label,
        true,
        can_send,
        can_actions,
        &projects,
        &tools,
        per_hour,
        per_day,
        max_total,
        expires_at,
        issue_token,
    )?;

    let token_msg = match token_opt {
        Some(t) => format!("\n**Guest MCP Token (shown once):** ||`{t}`||"),
        None => String::new(),
    };
    reply_ephemeral(
        ctx,
        cmd,
        format!(
            "Granted <@{uid}> access to profile `{}`.\nProjects: `{}` | Tools: `{}`\nQuotas: `{}/hr`, `{}/day`, total `{}` | Actions: `{can_actions}` | Send: `{can_send}`{token_msg}",
            grant.profile_id,
            grant.allowed_projects.join(", "),
            grant.allowed_tools.join(", "),
            grant.max_per_hour,
            grant.max_per_day,
            grant.max_total.map(|v| v.to_string()).unwrap_or_else(|| "unlimited".into()),
        ),
    )
    .await?;
    Ok(())
}

async fn handle_revoke_cmd(
    ctx: &Context,
    cmd: &CommandInteraction,
    state: &AppState,
    actor: &crate::auth::AuthenticatedActor,
) -> Result<()> {
    if !actor.is_owner() {
        reply_ephemeral(ctx, cmd, "Only the profile owner can revoke grants.".into()).await?;
        return Ok(());
    }
    if let Some(ResolvedOption { value: ResolvedValue::User(u, _), .. }) = cmd.data.options().first() {
        let removed = state.store.revoke_grant(&actor.profile.profile_id, u.id.get())?;
        let msg = if removed {
            format!("Revoked <@{}> from profile `{}`.", u.id.get(), actor.profile.profile_id)
        } else {
            format!("No grant found for <@{}>.", u.id.get())
        };
        reply_ephemeral(ctx, cmd, msg).await?;
    }
    Ok(())
}

async fn handle_usage_cmd(
    ctx: &Context,
    cmd: &CommandInteraction,
    state: &AppState,
    actor: &crate::auth::AuthenticatedActor,
) -> Result<()> {
    let target_uid = cmd
        .data
        .options()
        .first()
        .and_then(|o| match o.value {
            ResolvedValue::User(u, _) => Some(u.id.get()),
            _ => None,
        });

    let grants = state.store.list_grants_for_profile(&actor.profile.profile_id)?;
    let filtered: Vec<_> = grants
        .into_iter()
        .filter(|g| target_uid.is_none_or(|id| g.grantee_discord_id == id))
        .collect();

    if filtered.is_empty() {
        reply_ephemeral(ctx, cmd, "No guest grants found for this profile.".into()).await?;
        return Ok(());
    }

    let mut lines = Vec::new();
    for g in filtered {
        let u = state.store.get_grant_usage(&g.grant_id)?;
        let status = if g.enabled { "active" } else { "revoked" };
        lines.push(format!(
            "• <@{}> [{}] — Hour: `{}/{}` | Day: `{}/{}` | Total: `{}/{}` | Projects: `{}`",
            g.grantee_discord_id,
            status,
            u.used_hour,
            g.max_per_hour,
            u.used_day,
            g.max_per_day,
            u.used_total,
            g.max_total.map(|v| v.to_string()).unwrap_or_else(|| "∞".into()),
            g.allowed_projects.join(", ")
        ));
    }
    reply_ephemeral(ctx, cmd, lines.join("\n")).await?;
    Ok(())
}

async fn handle_github_cmd(
    ctx: &Context,
    cmd: &CommandInteraction,
    state: &AppState,
    actor: &crate::auth::AuthenticatedActor,
) -> Result<()> {
    let sub_name = cmd.data.options().first().map(|o| o.name).unwrap_or("status");
    if sub_name == "check" {
        let client = reqwest::Client::new();
        let posted = poll_all_profiles(state, &client).await.unwrap_or(0);
        reply_ephemeral(ctx, cmd, format!("GitHub check finished. Posted `{posted}` new commit(s).")).await?;
        return Ok(());
    }

    let p = &actor.profile;
    let commits = state.store.list_recent_commits(&p.profile_id, 5)?;
    let commit_lines = if commits.is_empty() {
        "No commits tracked yet.".to_string()
    } else {
        commits
            .into_iter()
            .map(|c| format!("• `[{}] {}` — {}", c.repo, &c.sha[..c.sha.len().min(7)], c.message))
            .collect::<Vec<_>>()
            .join("\n")
    };
    reply_ephemeral(
        ctx,
        cmd,
        format!(
            "**GitHub Watcher — `{}`**\nAccount: `{}` | Channel: {}\n\n**Recent Tracked Commits:**\n{commit_lines}",
            p.profile_id,
            p.github_username.as_deref().unwrap_or("unset (configure in access-policy.toml)"),
            p.github_channel_id.map(|id| format!("<#{id}>")).unwrap_or_else(|| "unset".into()),
            commit_lines = commit_lines
        ),
    )
    .await?;
    Ok(())
}

async fn reply_ephemeral(ctx: &Context, cmd: &CommandInteraction, content: String) -> Result<()> {
    cmd.create_response(
        &ctx.http,
        CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .ephemeral(true)
                .content(content),
        ),
    )
    .await?;
    Ok(())
}
