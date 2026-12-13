use anyhow::Result;
use discord_antigravity_bot::config::AppConfig;
use discord_antigravity_bot::db::Store;
use discord_antigravity_bot::discord::start_discord_bot;
use discord_antigravity_bot::github::spawn_github_poller;
use discord_antigravity_bot::server::start_servers;
use discord_antigravity_bot::state::AppState;
use std::path::Path;
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Arc::new(AppConfig::load()?);
    let store = Store::open(Path::new(&config.policy.global.database_path))?;

    // Ensure every policy profile exists in SQLite and print one-time MCP bootstrap tokens
    for (profile_id, prof) in &config.policy.profiles {
        let threshold = prof
            .long_work_threshold_secs
            .unwrap_or(config.policy.global.long_work_threshold_secs);
        let gh_user = if prof.github.username.trim().is_empty() {
            None
        } else {
            Some(prof.github.username.as_str())
        };
        if let Some(new_token) = store.ensure_profile(
            profile_id,
            prof.owner_discord_id,
            Some(prof.default_channel_id),
            Some(prof.notify_channel_id),
            threshold,
            gh_user,
            Some(prof.github.channel_id),
        )? {
            info!(
                "Created profile '{profile_id}' (owner {}). Initial MCP token (shown once): {new_token}",
                prof.owner_discord_id
            );
            info!(
                "Install MCP for this profile with: ant ../mcp/install.mjs --profile {profile_id} --token {new_token}"
            );
        }
    }

    let state = AppState::new(config, store);
    spawn_github_poller(state.clone());

    tokio::try_join!(start_servers(state.clone()), start_discord_bot(state))?;
    Ok(())
}
