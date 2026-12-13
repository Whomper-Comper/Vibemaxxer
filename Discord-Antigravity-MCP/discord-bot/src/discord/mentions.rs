use crate::auth::{ActionKind, resolve_discord_actor};
use crate::discord::interactions::{build_chats_picker, build_projects_picker};
use crate::state::{AppState, PendingUserPrompt};
use anyhow::Result;
use chrono::Utc;
use serenity::all::{Context, CreateMessage, Message, UserId};

pub fn strip_bot_mention(content: &str, bot_id: UserId) -> String {
    let raw_id = bot_id.get();
    content
        .replace(&format!("<@{raw_id}>"), "")
        .replace(&format!("<@!{raw_id}>"), "")
        .trim()
        .to_string()
}

pub async fn handle_bot_mention(
    ctx: &Context,
    msg: &Message,
    bot_id: UserId,
    state: &AppState,
) -> Result<()> {
    let clean = strip_bot_mention(&msg.content, bot_id);
    let actor = match resolve_discord_actor(&state.config, &state.store, msg.author.id.get(), None) {
        Ok(a) => a,
        Err(err) => {
            msg.reply(&ctx.http, format!("Access denied: {err:?}")).await?;
            return Ok(());
        }
    };

    let lower = clean.to_ascii_lowercase();
    let ch_id = msg.channel_id.get();

    // Quick discovery via @Bot (empty), @Bot projects, @Bot chats, @Bot switch, @Bot stop, @Bot status
    if clean.is_empty() || lower == "projects" || lower == "help" {
        let bound = state.store.get_channel_binding(ch_id).ok().flatten().map(|b| b.project_id);
        let (embed, rows) = build_projects_picker(&actor, state, bound.as_deref(), false);
        msg.channel_id
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .reference_message(msg)
                    .embed(embed)
                    .components(rows),
            )
            .await?;
        return Ok(());
    }

    if lower == "chats" || lower.starts_with("chats ") {
        let arg = clean.split_whitespace().nth(1);
        let allowed = actor.allowed_projects(&state.config);
        let bound = state.store.get_channel_binding(ch_id).ok().flatten().map(|b| b.project_id);
        let target_pid = arg.or(bound.as_deref());
        let chosen = target_pid
            .and_then(|id| allowed.iter().find(|p| p.id.eq_ignore_ascii_case(id) || p.name.eq_ignore_ascii_case(id)).copied())
            .or_else(|| allowed.first().copied());
        let Some(proj) = chosen else {
            msg.reply(&ctx.http, "No allowed projects found for your profile.").await?;
            return Ok(());
        };
        let (embed, rows) = build_chats_picker(&actor, state, proj, None).await;
        msg.channel_id
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .reference_message(msg)
                    .embed(embed)
                    .components(rows),
            )
            .await?;
        return Ok(());
    }

    if let Some(rest) = lower.strip_prefix("switch ") {
        let target = rest.trim();
        let allowed = actor.allowed_projects(&state.config);
        let Some(proj) = allowed
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(target) || p.name.eq_ignore_ascii_case(target))
            .copied()
        else {
            msg.reply(&ctx.http, format!("Project `{target}` is not in your allowed list. Ping `@Bot projects` to see options.")).await?;
            return Ok(());
        };
        let _ = state
            .store
            .upsert_channel_binding(ch_id, &actor.profile.profile_id, &proj.id, None, None);
        msg.reply(
            &ctx.http,
            format!("📌 Switched this channel to **`{}`** (`{}`). Ping `@Bot <prompt>` to run tasks here.", proj.name, proj.id),
        )
        .await?;
        return Ok(());
    }

    if lower == "status" {
        let binding = state.store.get_channel_binding(ch_id).ok().flatten();
        let reply = match binding {
            Some(b) => format!(
                "Active binding: **`{}`** (profile `{}`) | Chat: `{}`",
                b.project_id,
                b.profile_id,
                b.chat_id.as_deref().unwrap_or("new/auto")
            ),
            None => "This channel isn't bound yet. Ping `@Bot projects` to pick one.".to_string(),
        };
        msg.reply(&ctx.http, reply).await?;
        return Ok(());
    }

    if lower == "stop" {
        let tasks = state.store.list_tasks(&actor.profile.profile_id, Some("running"), 10)?;
        if let Some(t) = tasks.into_iter().find(|t| t.channel_id == ch_id) {
            state.store.update_task_status(&t.task_id, "cancelled", None, Some("Cancelled by user via @Bot stop"))?;
            msg.reply(&ctx.http, format!("🛑 Cancelled running task `{}`.", &t.task_id[..8])).await?;
        } else {
            let pending = state.store.list_tasks(&actor.profile.profile_id, Some("pending"), 10)?;
            if let Some(t) = pending.into_iter().find(|t| t.channel_id == ch_id) {
                state.store.update_task_status(&t.task_id, "cancelled", None, Some("Cancelled by user via @Bot stop"))?;
                msg.reply(&ctx.http, format!("🛑 Cancelled pending task `{}`.", &t.task_id[..8])).await?;
            } else {
                msg.reply(&ctx.http, "No active/pending task found for this channel.").await?;
            }
        }
        return Ok(());
    }

    // Direct @Bot <prompt> execution against bound project/chat
    let binding = state.store.get_channel_binding(ch_id)?;
    let Some(bind) = binding else {
        // Save prompt so user can pick a project with one click
        if let Ok(mut pending) = state.pending_prompts.write() {
            pending.insert(
                msg.author.id.get(),
                PendingUserPrompt {
                    user_id: msg.author.id.get(),
                    channel_id: ch_id,
                    message_id: msg.id.get(),
                    prompt: clean.clone(),
                    created_at: Utc::now().timestamp(),
                },
            );
        }
        let (embed, rows) = build_projects_picker(&actor, state, None, true);
        msg.channel_id
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .reference_message(msg)
                    .content("Pick a project to run your prompt in:")
                    .embed(embed)
                    .components(rows),
            )
            .await?;
        return Ok(());
    };

    if let Err(err) = state.check_actor_action(
        &actor,
        &bind.project_id,
        "list_pending_tasks",
        ActionKind::QueueAction,
    ) {
        msg.reply(&ctx.http, format!("Blocked: {err:?}")).await?;
        return Ok(());
    }

    let Some(proj) = actor
        .allowed_projects(&state.config)
        .into_iter()
        .find(|p| p.id == bind.project_id)
        .cloned()
    else {
        msg.reply(
            &ctx.http,
            format!("Bound project `{}` is no longer allowed in `access-policy.toml`.", bind.project_id),
        )
        .await?;
        return Ok(());
    };

    let task = state
        .dispatch_prompt_task(
            &actor,
            &proj,
            bind.chat_id.as_deref(),
            bind.chat_title.as_deref(),
            ch_id,
            msg.id.get(),
            None,
            &clean,
            "discord_action:mention",
        )
        .await?;

    let prefix = if task.conversation_id.is_some() { "🚀" } else { "⏳" };
    msg.reply(
        &ctx.http,
        format!(
            "{prefix} Sent to **`{}`** (`{}`) • Task `{}`",
            proj.name,
            bind.chat_id.as_deref().unwrap_or("new session"),
            &task.task_id[..8]
        ),
    )
    .await?;

    Ok(())
}
