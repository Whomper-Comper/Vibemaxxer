use crate::antigravity::read_project_context_excerpt;
use crate::auth::{ActionKind, AuthenticatedActor, resolve_discord_actor};
use crate::config::ProjectPolicy;
use crate::state::AppState;
use anyhow::Result;
use serenity::all::{
    ActionRowComponent, ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context,
    CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, InputTextStyle, ModalInteraction,
};

pub fn build_projects_picker(
    actor: &AuthenticatedActor,
    state: &AppState,
    selected_project_id: Option<&str>,
    has_pending_prompt: bool,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    let projects = actor.allowed_projects(&state.config);
    if projects.is_empty() {
        let embed = CreateEmbed::new()
            .title("No Allowed Projects")
            .description("No projects are allowlisted for your profile/grant in `access-policy.toml`.")
            .color(0xd29922);
        return (embed, Vec::new());
    }

    let chosen = selected_project_id
        .and_then(|id| projects.iter().find(|p| p.id == id).copied())
        .unwrap_or(projects[0]);

    let ctx_preview = read_project_context_excerpt(chosen, 260)
        .map(|(rel, ex)| format!("Context (`{rel}`): ```\n{}\n```", ex.trim()))
        .unwrap_or_else(|| format!("Context file: `{}`", chosen.context_file));

    let pending_note = if has_pending_prompt {
        "\n\n*You have a queued `@Bot` prompt waiting — click **Run Prompt in Project** or **Start New Chat** to launch it.*"
    } else {
        ""
    };

    let embed = CreateEmbed::new()
        .title(format!("Projects — Profile `{}`", actor.profile.profile_id))
        .description(format!(
            "**Selected:** `{}` (`{}`)\n**Path:** `{}`\n{}{}",
            chosen.name, chosen.id, chosen.path, ctx_preview, pending_note
        ))
        .color(chosen.embed_color());

    let options: Vec<CreateSelectMenuOption> = projects
        .iter()
        .take(25)
        .map(|p| {
            CreateSelectMenuOption::new(&p.name, &p.id)
                .description(format!("id: {} • context: {}", p.id, p.context_file))
                .default_selection(p.id == chosen.id)
        })
        .collect();

    let select_row = CreateActionRow::SelectMenu(CreateSelectMenu::new(
        "ag_proj_select",
        CreateSelectMenuKind::String { options },
    ));

    let mut buttons = vec![
        CreateButton::new(format!("ag_start_new:{}", chosen.id))
            .label(if has_pending_prompt {
                "Run Prompt in Project"
            } else {
                "Start New Chat"
            })
            .style(ButtonStyle::Primary),
        CreateButton::new(format!("ag_browse_chats:{}", chosen.id))
            .label("Browse Chats")
            .style(ButtonStyle::Secondary),
        CreateButton::new(format!("ag_bind_project:{}", chosen.id))
            .label("Bind Channel")
            .style(ButtonStyle::Success),
    ];
    if !has_pending_prompt {
        buttons.push(
            CreateButton::new(format!("ag_prompt_modal:{}", chosen.id))
                .label("Prompt...")
                .style(ButtonStyle::Secondary),
        );
    }

    (embed, vec![select_row, CreateActionRow::Buttons(buttons)])
}

pub async fn build_chats_picker(
    actor: &AuthenticatedActor,
    state: &AppState,
    project: &ProjectPolicy,
    selected_chat_id: Option<&str>,
) -> (CreateEmbed, Vec<CreateActionRow>) {
    let mut chats = state
        .bridge
        .list_conversations(&state.config, &actor.profile.profile_id, project)
        .await;

    // Merge recent Discord-tracked chats for this project when live Antigravity LS isn't connected
    if let Ok(tasks) = state.store.list_tasks(&actor.profile.profile_id, None, 20) {
        for t in tasks {
            if t.project_id == project.id {
                if let Some(cid) = t.conversation_id {
                    if project.allows_chat(&cid) && !chats.iter().any(|c| c.id == cid) {
                        chats.push(crate::antigravity::ChatSummary {
                            id: cid,
                            title: t.prompt.chars().take(55).collect(),
                            summary: format!("Status: {}", t.status),
                            run_state: t.status,
                            update_time: String::new(),
                            source: "discord_history".to_string(),
                        });
                    }
                }
            }
        }
    }

    if chats.is_empty() {
        let embed = CreateEmbed::new()
            .title(format!("Chats — {}", project.name))
            .description("No active or tracked Antigravity chats found for this project yet. Click **Start New Chat** to launch one with its context file.")
            .color(project.embed_color());
        let btns = CreateActionRow::Buttons(vec![
            CreateButton::new(format!("ag_start_new:{}", project.id))
                .label("Start New Chat")
                .style(ButtonStyle::Primary),
            CreateButton::new(format!("ag_back_projects:{}", project.id))
                .label("Back to Projects")
                .style(ButtonStyle::Secondary),
        ]);
        return (embed, vec![btns]);
    }

    let chosen = selected_chat_id
        .and_then(|id| chats.iter().find(|c| c.id == id))
        .unwrap_or(&chats[0]);

    let embed = CreateEmbed::new()
        .title(format!("Chats — {}", project.name))
        .description(format!(
            "**Selected Chat:** `{}` (`{}`)\n**State:** `{}` ({})\n**Summary:** {}",
            chosen.title,
            chosen.id,
            chosen.run_state,
            chosen.source,
            if chosen.summary.is_empty() {
                "Ready to continue."
            } else {
                &chosen.summary
            }
        ))
        .color(project.embed_color());

    let options: Vec<CreateSelectMenuOption> = chats
        .iter()
        .take(25)
        .map(|c| {
            let label: String = c.title.chars().take(90).collect();
            let desc: String = format!("{} • {}", c.run_state, c.id).chars().take(95).collect();
            CreateSelectMenuOption::new(if label.is_empty() { "Chat" } else { &label }, &c.id)
                .description(desc)
                .default_selection(c.id == chosen.id)
        })
        .collect();

    let select_row = CreateActionRow::SelectMenu(CreateSelectMenu::new(
        format!("ag_chat_select:{}", project.id),
        CreateSelectMenuKind::String { options },
    ));

    let btn_row = CreateActionRow::Buttons(vec![
        CreateButton::new(format!("ag_continue_chat:{}:{}", project.id, chosen.id))
            .label("Continue Chat")
            .style(ButtonStyle::Primary),
        CreateButton::new(format!("ag_start_new:{}", project.id))
            .label("Start New Chat")
            .style(ButtonStyle::Secondary),
        CreateButton::new(format!("ag_back_projects:{}", project.id))
            .label("Back")
            .style(ButtonStyle::Secondary),
    ]);

    (embed, vec![select_row, btn_row])
}

pub async fn handle_component(
    ctx: &Context,
    comp: &ComponentInteraction,
    state: &AppState,
) -> Result<()> {
    let actor = match resolve_discord_actor(&state.config, &state.store, comp.user.id.get(), None) {
        Ok(a) => a,
        Err(err) => {
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content(format!("Access denied: {err:?}")),
                ),
            )
            .await?;
            return Ok(());
        }
    };

    let cid = comp.data.custom_id.as_str();
    let ch_id = comp.channel_id.get();

    if cid == "ag_proj_select" {
        if let ComponentInteractionDataKind::StringSelect { values } = &comp.data.kind {
            if let Some(pid) = values.first() {
                let has_pending = state
                    .pending_prompts
                    .read()
                    .ok()
                    .is_some_and(|m| m.contains_key(&comp.user.id.get()));
                let (embed, rows) = build_projects_picker(&actor, state, Some(pid), has_pending);
                comp.create_response(
                    &ctx.http,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(embed)
                            .components(rows),
                    ),
                )
                .await?;
            }
        }
        return Ok(());
    }

    if let Some(pid) = cid.strip_prefix("ag_back_projects:") {
        let (embed, rows) = build_projects_picker(&actor, state, Some(pid), false);
        comp.create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(rows),
            ),
        )
        .await?;
        return Ok(());
    }

    if let Some(pid) = cid.strip_prefix("ag_browse_chats:") {
        if let Some(proj) = actor
            .allowed_projects(&state.config)
            .into_iter()
            .find(|p| p.id == pid)
        {
            let (embed, rows) = build_chats_picker(&actor, state, proj, None).await;
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .components(rows),
                ),
            )
            .await?;
        }
        return Ok(());
    }

    if let Some(pid) = cid.strip_prefix("ag_chat_select:") {
        if let ComponentInteractionDataKind::StringSelect { values } = &comp.data.kind {
            if let (Some(chat_id), Some(proj)) = (
                values.first(),
                actor
                    .allowed_projects(&state.config)
                    .into_iter()
                    .find(|p| p.id == pid),
            ) {
                let (embed, rows) = build_chats_picker(&actor, state, proj, Some(chat_id)).await;
                comp.create_response(
                    &ctx.http,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(embed)
                            .components(rows),
                    ),
                )
                .await?;
            }
        }
        return Ok(());
    }

    if let Some(pid) = cid.strip_prefix("ag_bind_project:") {
        if let Err(err) = state.check_actor_action(&actor, pid, "get_mcp_context", ActionKind::Read) {
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content(format!("Blocked: {err:?}")),
                ),
            )
            .await?;
            return Ok(());
        }
        let _ = state.store.upsert_channel_binding(
            ch_id,
            &actor.profile.profile_id,
            pid,
            None,
            None,
        );
        comp.create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(format!(
                    "📌 Bound this channel to project **`{pid}`** (profile `{}`). You can now ping `@Bot <prompt>` directly.",
                    actor.profile.profile_id
                )),
            ),
        )
        .await?;
        return Ok(());
    }

    if let Some(pid) = cid.strip_prefix("ag_prompt_modal:") {
        let modal = CreateModal::new(
            format!("ag_modal_submit:{pid}"),
            format!("Prompt {pid}"),
        )
        .components(vec![CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "Instruction", "prompt_text")
                .placeholder("What should Antigravity work on? (Context file will load automatically)")
                .required(true),
        )]);
        comp.create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
            .await?;
        return Ok(());
    }

    if let Some(pid) = cid.strip_prefix("ag_start_new:") {
        if let Err(err) =
            state.check_actor_action(&actor, pid, "list_pending_tasks", ActionKind::QueueAction)
        {
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content(format!("Blocked: {err:?}")),
                ),
            )
            .await?;
            return Ok(());
        }
        let Some(proj) = actor
            .allowed_projects(&state.config)
            .into_iter()
            .find(|p| p.id == pid)
            .cloned()
        else {
            return Ok(());
        };
        if !proj.allow_new_chats {
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content("Starting new chats is disabled for this project in `access-policy.toml`."),
                ),
            )
            .await?;
            return Ok(());
        }

        let pending = state
            .pending_prompts
            .write()
            .ok()
            .and_then(|mut m| m.remove(&comp.user.id.get()));

        let prompt_text = pending
            .as_ref()
            .map(|p| p.prompt.clone())
            .unwrap_or_else(|| {
                format!(
                    "Initialize Discord session for `{}`. Read `{}` and report ready.",
                    proj.name, proj.context_file
                )
            });

        let task = state
            .dispatch_prompt_task(
                &actor,
                &proj,
                None,
                None,
                ch_id,
                pending.as_ref().map(|p| p.message_id).unwrap_or(0),
                None,
                &prompt_text,
                "discord_action:start_new",
            )
            .await?;

        let status_note = if task.conversation_id.is_some() {
            format!(
                "🚀 Started new Antigravity session in **`{}`** (loaded context `{}`).\nTask ID: `{}`",
                proj.name, proj.context_file, task.task_id
            )
        } else {
            format!(
                "⏳ Queued new session in **`{}`** with context `{}` (waiting for Antigravity MCP pickup).\nTask ID: `{}`",
                proj.name, proj.context_file, task.task_id
            )
        };

        comp.create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(status_note),
            ),
        )
        .await?;
        return Ok(());
    }

    if let Some(rest) = cid.strip_prefix("ag_continue_chat:") {
        let mut parts = rest.splitn(2, ':');
        let pid = parts.next().unwrap_or("");
        let chat_id = parts.next().unwrap_or("");
        if let Err(err) =
            state.check_actor_action(&actor, pid, "list_pending_tasks", ActionKind::QueueAction)
        {
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content(format!("Blocked: {err:?}")),
                ),
            )
            .await?;
            return Ok(());
        }
        let Some(proj) = actor
            .allowed_projects(&state.config)
            .into_iter()
            .find(|p| p.id == pid)
            .cloned()
        else {
            return Ok(());
        };
        if !proj.allows_chat(chat_id) {
            comp.create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content("That chat is not in `allowed_chats` for this project."),
                ),
            )
            .await?;
            return Ok(());
        }

        let task = state
            .dispatch_prompt_task(
                &actor,
                &proj,
                Some(chat_id),
                Some(chat_id),
                ch_id,
                0,
                None,
                &format!("Continue work from chat `{chat_id}` in `{}`. Summarize state and proceed.", proj.name),
                "discord_action:continue_chat",
            )
            .await?;

        comp.create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(format!(
                    "▶ Continuing **`{}`** (ref chat `{chat_id}`, context `{}`).\nTask ID: `{}`\nYou can now `@Bot <prompt>` in this channel.",
                    proj.name, proj.context_file, task.task_id
                )),
            ),
        )
        .await?;
    }

    Ok(())
}

pub async fn handle_modal(
    ctx: &Context,
    modal: &ModalInteraction,
    state: &AppState,
) -> Result<()> {
    let Some(pid) = modal.data.custom_id.strip_prefix("ag_modal_submit:") else {
        return Ok(());
    };
    let actor = match resolve_discord_actor(&state.config, &state.store, modal.user.id.get(), None) {
        Ok(a) => a,
        Err(err) => {
            modal
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .ephemeral(true)
                            .content(format!("Access denied: {err:?}")),
                    ),
                )
                .await?;
            return Ok(());
        }
    };
    if let Err(err) =
        state.check_actor_action(&actor, pid, "list_pending_tasks", ActionKind::QueueAction)
    {
        modal
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .content(format!("Blocked: {err:?}")),
                ),
            )
            .await?;
        return Ok(());
    }
    let Some(proj) = actor
        .allowed_projects(&state.config)
        .into_iter()
        .find(|p| p.id == pid)
        .cloned()
    else {
        return Ok(());
    };

    let mut prompt_text = String::new();
    for row in &modal.data.components {
        for comp in &row.components {
            if let ActionRowComponent::InputText(input) = comp {
                if input.custom_id == "prompt_text" {
                    prompt_text = input.value.clone().unwrap_or_default();
                }
            }
        }
    }

    let task = state
        .dispatch_prompt_task(
            &actor,
            &proj,
            None,
            None,
            modal.channel_id.get(),
            0,
            None,
            prompt_text.trim(),
            "discord_action:modal",
        )
        .await?;

    modal
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(format!(
                    "🚀 Queued/started prompt in **`{}`** (`{}`).\nTask ID: `{}`",
                    proj.name, proj.context_file, task.task_id
                )),
            ),
        )
        .await?;

    Ok(())
}
