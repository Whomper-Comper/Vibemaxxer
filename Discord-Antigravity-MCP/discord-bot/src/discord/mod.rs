pub mod commands;
pub mod interactions;
pub mod mentions;

use crate::state::AppState;
use serenity::async_trait;
use serenity::model::application::Interaction;
use serenity::model::channel::Message;
use serenity::model::gateway::Ready;
use serenity::prelude::*;
use tracing::{error, info, warn};

pub struct Handler {
    pub state: AppState,
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        info!("Discord bot connected as {} ({})", ready.user.name, ready.user.id);
        self.state.set_discord_http(ctx.http.clone());

        let defs = commands::build_command_definitions();
        if let Some(guild_id) = self.state.config.discord_guild_id {
            let gid = serenity::all::GuildId::new(guild_id);
            if let Err(err) = gid.set_commands(&ctx.http, defs).await {
                error!("Failed registering guild slash commands: {err}");
            } else {
                info!("Registered slash commands in guild {guild_id}");
            }
        } else if let Err(err) = serenity::all::Command::set_global_commands(&ctx.http, defs).await {
            error!("Failed registering global slash commands: {err}");
        } else {
            info!("Registered global slash commands");
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        match interaction {
            Interaction::Command(cmd) => {
                if let Err(err) = commands::handle_slash_command(&ctx, &cmd, &self.state).await {
                    warn!("Slash command /{} error: {err:#}", cmd.data.name);
                }
            }
            Interaction::Component(comp) => {
                if let Err(err) = interactions::handle_component(&ctx, &comp, &self.state).await {
                    warn!("Component {} error: {err:#}", comp.data.custom_id);
                }
            }
            Interaction::Modal(modal) => {
                if let Err(err) = interactions::handle_modal(&ctx, &modal, &self.state).await {
                    warn!("Modal {} error: {err:#}", modal.data.custom_id);
                }
            }
            _ => {}
        }
    }

    async fn message(&self, ctx: Context, msg: Message) {
        if msg.author.bot {
            return;
        }
        let bot_id = ctx.cache.current_user().id;
        let mentioned = msg.mentions_user_id(bot_id);
        if !mentioned {
            return;
        }
        if let Err(err) = mentions::handle_bot_mention(&ctx, &msg, bot_id, &self.state).await {
            warn!("Mention handler error: {err:#}");
        }
    }
}

pub async fn start_discord_bot(state: AppState) -> anyhow::Result<()> {
    let token = state.config.discord_token.trim();
    if token.is_empty() || token == "your_discord_bot_token_here" {
        warn!("DISCORD_TOKEN is not configured; Discord Gateway client is paused (Web UI & MCP bridge still active).");
        return Ok(());
    }

    let intents = GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::DIRECT_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT
        | GatewayIntents::GUILDS;

    let mut client = Client::builder(token, intents)
        .event_handler(Handler { state })
        .await?;

    client.start().await?;
    Ok(())
}
