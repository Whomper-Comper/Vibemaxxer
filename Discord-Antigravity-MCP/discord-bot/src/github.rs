use crate::db::CommitRecord;
use crate::state::{AppState, UiEvent};
use anyhow::Result;
use chrono::Utc;
use reqwest::header::{ACCEPT, ETAG, IF_NONE_MATCH, USER_AGENT};
use serde::Deserialize;
use serenity::all::{ChannelId, CreateEmbed, CreateEmbedFooter, CreateMessage};
use std::collections::HashSet;
use std::env;
use tokio::time::{Duration, sleep};
use tracing::{info, warn};

#[derive(Debug, Deserialize)]
struct GitHubEvent {
    #[serde(rename = "type")]
    event_type: String,
    repo: GitHubEventRepo,
    payload: serde_json::Value,
    actor: Option<GitHubActor>,
}

#[derive(Debug, Deserialize)]
struct GitHubEventRepo {
    name: String,
}

#[derive(Debug, Deserialize)]
struct GitHubActor {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GitHubPushCommit {
    sha: String,
    message: String,
    author: Option<GitHubCommitAuthor>,
}

#[derive(Debug, Deserialize)]
struct GitHubCommitAuthor {
    name: Option<String>,
}

pub fn spawn_github_poller(state: AppState) {
    tokio::spawn(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();

        // Wait briefly so Discord Gateway connects before initial poll
        sleep(Duration::from_secs(4)).await;

        loop {
            let interval = state.config.policy.global.github_poll_interval_secs.max(15);
            if let Err(err) = poll_all_profiles(&state, &client).await {
                warn!("GitHub poller cycle error: {err:#}");
            }
            sleep(Duration::from_secs(interval)).await;
        }
    });
}

pub async fn poll_all_profiles(state: &AppState, client: &reqwest::Client) -> Result<usize> {
    let profiles = state.store.list_profiles()?;
    let mut posted_count = 0usize;

    for profile in profiles {
        let Some(username) = profile
            .github_username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(channel_id) = profile.github_channel_id.filter(|&id| id > 0) else {
            continue;
        };

        let policy_gh = state
            .config
            .profile_by_id(&profile.profile_id)
            .map(|p| &p.github);

        let token = policy_gh
            .and_then(|g| {
                let k = g.token_env.trim();
                if k.is_empty() { None } else { env::var(k).ok() }
            })
            .filter(|t| !t.trim().is_empty());

        let allowed_repos: HashSet<String> = policy_gh
            .map(|g| g.repos.iter().map(|r| r.to_ascii_lowercase()).collect())
            .unwrap_or_else(|| HashSet::from(["*".to_string()]));

        let n = poll_single_profile(
            state,
            client,
            &profile.profile_id,
            username,
            channel_id,
            profile.github_etag.as_deref(),
            token.as_deref(),
            &allowed_repos,
        )
        .await?;
        posted_count += n;
    }

    Ok(posted_count)
}

#[allow(clippy::too_many_arguments)]
async fn poll_single_profile(
    state: &AppState,
    client: &reqwest::Client,
    profile_id: &str,
    username: &str,
    channel_id: u64,
    etag: Option<&str>,
    token: Option<&str>,
    allowed_repos: &HashSet<String>,
) -> Result<usize> {
    let url = format!("https://api.github.com/users/{username}/events?per_page=30");
    let mut req = client
        .get(&url)
        .header(USER_AGENT, "discord-antigravity-mcp/0.1")
        .header(ACCEPT, "application/vnd.github+json");

    if let Some(tok) = token {
        req = req.bearer_auth(tok);
    }
    if let Some(tag) = etag {
        req = req.header(IF_NONE_MATCH, tag);
    }

    let resp = req.send().await?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(0);
    }
    if !resp.status().is_success() {
        warn!("GitHub events API returned {} for {username}", resp.status());
        return Ok(0);
    }

    let new_etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let events: Vec<GitHubEvent> = resp.json().await?;
    if let Some(tag) = new_etag.as_deref() {
        let _ = state
            .store
            .update_github_settings(profile_id, None, None, Some(tag));
    }

    let is_initial_seed = state.store.list_recent_commits(profile_id, 1)?.is_empty();
    let silent_seed = state
        .config
        .policy
        .global
        .github_seed_mode
        .eq_ignore_ascii_case("silent");

    let mut new_commits: Vec<(String, String, String, String, String, String)> = Vec::new();
    for ev in events.into_iter().rev() {
        if ev.event_type != "PushEvent" {
            continue;
        }
        let repo = ev.repo.name.clone();
        let repo_lc = repo.to_ascii_lowercase();
        if !allowed_repos.contains("*") && !allowed_repos.contains(&repo_lc) {
            continue;
        }
        let branch = ev
            .payload
            .get("ref")
            .and_then(|v| v.as_str())
            .unwrap_or("refs/heads/main")
            .strip_prefix("refs/heads/")
            .unwrap_or("main")
            .to_string();

        let commits_val = ev.payload.get("commits").cloned().unwrap_or_default();
        let commits: Vec<GitHubPushCommit> = serde_json::from_value(commits_val).unwrap_or_default();
        for c in commits {
            if state.store.has_seen_commit(profile_id, &repo, &c.sha)? {
                continue;
            }
            let author = c
                .author
                .and_then(|a| a.name)
                .or_else(|| ev.actor.as_ref().map(|a| a.login.clone()))
                .unwrap_or_else(|| username.to_string());
            let commit_url = format!("https://github.com/{repo}/commit/{}", c.sha);
            new_commits.push((repo.clone(), branch.clone(), c.sha, c.message, author, commit_url));
        }
    }

    let mut posted = 0usize;
    let total_new = new_commits.len();
    for (idx, (repo, branch, sha, message, author, url)) in new_commits.into_iter().enumerate() {
        state
            .store
            .mark_commit_seen(profile_id, &repo, &sha, &message, &author, &url)?;

        let should_suppress = is_initial_seed && (silent_seed || idx + 1 < total_new);
        if should_suppress {
            continue;
        }

        let short_sha: String = sha.chars().take(7).collect();
        let first_line = message.lines().next().unwrap_or("(no message)").trim();

        let rec = CommitRecord {
            profile_id: profile_id.to_string(),
            repo: repo.clone(),
            sha: sha.clone(),
            message: first_line.to_string(),
            author: author.clone(),
            url: url.clone(),
            posted_at: Utc::now().timestamp(),
        };
        state.emit(UiEvent::CommitPosted {
            commit: rec.clone(),
        });

        if let Some(http) = state.get_discord_http() {
            let color = state.config.policy.global.github_embed_color;
            let embed = CreateEmbed::new()
                .title(format!("[{repo}:{branch}] `{short_sha}`"))
                .url(&url)
                .description(first_line)
                .color(color)
                .footer(CreateEmbedFooter::new(format!(
                    "Profile: {profile_id} • Author: {author}"
                )));

            if let Err(err) = ChannelId::new(channel_id)
                .send_message(&http, CreateMessage::new().embed(embed))
                .await
            {
                warn!("Failed posting commit {short_sha} to Discord channel {channel_id}: {err}");
            } else {
                posted += 1;
            }
        }
    }

    if posted > 0 {
        info!("Posted {posted} new GitHub commit(s) for profile '{profile_id}'");
    }
    Ok(posted)
}
