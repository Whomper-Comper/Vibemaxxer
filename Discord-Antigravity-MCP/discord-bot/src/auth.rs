use crate::config::{AppConfig, ProjectPolicy};
use crate::db::{AccessGrantRecord, ProfileRecord, Store, UsageSummary, hash_token};
use anyhow::Result;
use chrono::Utc;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub enum ActorRole {
    Owner,
    Guest(AccessGrantRecord),
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthenticatedActor {
    pub profile: ProfileRecord,
    pub discord_id: u64,
    pub role: ActorRole,
    pub usage: Option<UsageSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthRejection {
    Unauthorized(String),
    Forbidden(String),
    QuotaExceeded(String),
}

impl AuthenticatedActor {
    pub fn is_owner(&self) -> bool {
        matches!(self.role, ActorRole::Owner)
    }

    pub fn grant_id(&self) -> Option<&str> {
        match &self.role {
            ActorRole::Owner => None,
            ActorRole::Guest(g) => Some(&g.grant_id),
        }
    }

    pub fn allowed_projects<'a>(&self, config: &'a AppConfig) -> Vec<&'a ProjectPolicy> {
        let Some(policy) = config.profile_by_id(&self.profile.profile_id) else {
            return Vec::new();
        };
        match &self.role {
            ActorRole::Owner => policy.projects.iter().collect(),
            ActorRole::Guest(grant) => {
                // Intersect DB grant allowlist with immutable policy guest ceiling (if present in policy)
                let policy_ceiling = policy
                    .guests
                    .iter()
                    .find(|g| g.discord_id == self.discord_id);
                policy
                    .projects
                    .iter()
                    .filter(|p| {
                        let grant_ok = grant.allowed_projects.is_empty()
                            || grant
                                .allowed_projects
                                .iter()
                                .any(|id| id == "*" || id == &p.id);
                        let ceiling_ok = policy_ceiling.is_none_or(|c| {
                            c.allowed_projects.is_empty()
                                || c.allowed_projects
                                    .iter()
                                    .any(|id| id == "*" || id == &p.id)
                        });
                        grant_ok && ceiling_ok
                    })
                    .collect()
            }
        }
    }

    pub fn check_project_allowed(&self, config: &AppConfig, project_id: &str) -> Result<(), AuthRejection> {
        let allowed = self.allowed_projects(config);
        if allowed.iter().any(|p| p.id == project_id) {
            Ok(())
        } else {
            Err(AuthRejection::Forbidden(format!(
                "Project '{project_id}' is not allowed for your profile/grant."
            )))
        }
    }

    pub fn check_tool_and_quota(
        &self,
        config: &AppConfig,
        store: &Store,
        tool_name: &str,
        action_kind: ActionKind,
    ) -> Result<(), AuthRejection> {
        let ActorRole::Guest(grant) = &self.role else {
            return Ok(());
        };

        if !grant.enabled {
            return Err(AuthRejection::Forbidden("Guest grant is disabled.".into()));
        }
        let now = Utc::now().timestamp();
        if let Some(exp) = grant.expires_at {
            if exp > 0 && now >= exp {
                return Err(AuthRejection::Forbidden("Guest grant has expired.".into()));
            }
        }

        // Check policy ceiling if configured in immutable access-policy.toml
        let policy_ceiling = config
            .profile_by_id(&self.profile.profile_id)
            .and_then(|p| p.guests.iter().find(|g| g.discord_id == self.discord_id));

        if let Some(c) = policy_ceiling {
            if let Some(exp) = c.expires_at_unix {
                if exp > 0 && now >= exp {
                    return Err(AuthRejection::Forbidden(
                        "Policy guest expiration reached.".into(),
                    ));
                }
            }
        }

        // Permission check
        match action_kind {
            ActionKind::Read => {
                if !grant.can_read_context {
                    return Err(AuthRejection::Forbidden(
                        "Guest grant does not permit reading context.".into(),
                    ));
                }
            }
            ActionKind::QueueAction => {
                let ceiling_ok = policy_ceiling.is_none_or(|c| c.can_queue_actions);
                if !grant.can_queue_actions || !ceiling_ok {
                    return Err(AuthRejection::Forbidden(
                        "Guest grant does not permit queuing actions.".into(),
                    ));
                }
            }
            ActionKind::SendMessage => {
                let ceiling_ok = policy_ceiling.is_none_or(|c| c.can_send_messages);
                if !grant.can_send_messages || !ceiling_ok {
                    return Err(AuthRejection::Forbidden(
                        "Guest grant does not permit sending Discord notifications.".into(),
                    ));
                }
            }
        }

        // Tool allowlist check
        let tool_allowed_grant = grant
            .allowed_tools
            .iter()
            .any(|t| t == "*" || t == tool_name);
        let tool_allowed_ceiling = policy_ceiling.is_none_or(|c| {
            c.allowed_tools.is_empty() || c.allowed_tools.iter().any(|t| t == "*" || t == tool_name)
        });
        if !tool_allowed_grant || !tool_allowed_ceiling {
            return Err(AuthRejection::Forbidden(format!(
                "Tool '{tool_name}' is not in your allowed guest tools."
            )));
        }

        // Quota checks (enforce stricter of DB grant and policy ceiling)
        let usage = store
            .get_grant_usage(&grant.grant_id)
            .map_err(|e| AuthRejection::Forbidden(e.to_string()))?;

        let max_hr = policy_ceiling
            .map(|c| grant.max_per_hour.min(c.max_per_hour))
            .unwrap_or(grant.max_per_hour);
        let max_day = policy_ceiling
            .map(|c| grant.max_per_day.min(c.max_per_day))
            .unwrap_or(grant.max_per_day);
        let max_tot = match (grant.max_total, policy_ceiling.and_then(|c| c.max_total)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        if max_hr >= 0 && usage.used_hour >= max_hr {
            return Err(AuthRejection::QuotaExceeded(format!(
                "Hourly guest limit reached ({}/{max_hr}).",
                usage.used_hour
            )));
        }
        if max_day >= 0 && usage.used_day >= max_day {
            return Err(AuthRejection::QuotaExceeded(format!(
                "Daily guest limit reached ({}/{max_day}).",
                usage.used_day
            )));
        }
        if let Some(tot) = max_tot {
            if tot >= 0 && usage.used_total >= tot {
                return Err(AuthRejection::QuotaExceeded(format!(
                    "Lifetime guest limit reached ({}/{tot}).",
                    usage.used_total
                )));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ActionKind {
    Read,
    QueueAction,
    SendMessage,
}

pub fn authenticate_bearer(store: &Store, token: &str) -> Result<AuthenticatedActor, AuthRejection> {
    let clean = token.trim();
    if clean.is_empty() {
        return Err(AuthRejection::Unauthorized("Missing bearer token".into()));
    }
    let token_hash = hash_token(clean);

    if let Ok(Some(profile)) = store.find_profile_by_token_hash(&token_hash) {
        return Ok(AuthenticatedActor {
            discord_id: profile.owner_discord_id,
            profile,
            role: ActorRole::Owner,
            usage: None,
        });
    }

    if let Ok(Some(grant)) = store.find_grant_by_token_hash(&token_hash) {
        let profile = store
            .get_profile(&grant.profile_id)
            .map_err(|e| AuthRejection::Unauthorized(e.to_string()))?
            .ok_or_else(|| AuthRejection::Unauthorized("Profile not found".into()))?;
        let usage = store.get_grant_usage(&grant.grant_id).ok();
        return Ok(AuthenticatedActor {
            discord_id: grant.grantee_discord_id,
            profile,
            role: ActorRole::Guest(grant),
            usage,
        });
    }

    Err(AuthRejection::Unauthorized("Invalid MCP token".into()))
}

/// Resolves a Discord user into an actor (Owner takes precedence, otherwise active Guest grant).
pub fn resolve_discord_actor(
    config: &AppConfig,
    store: &Store,
    discord_id: u64,
    preferred_profile_id: Option<&str>,
) -> Result<AuthenticatedActor, AuthRejection> {
    if let Ok(Some(profile)) = store.get_profile_by_owner(discord_id) {
        if preferred_profile_id.is_none_or(|p| p == profile.profile_id) {
            return Ok(AuthenticatedActor {
                discord_id,
                profile,
                role: ActorRole::Owner,
                usage: None,
            });
        }
    }

    if config.owner_discord_ids.contains(&discord_id) {
        if let Some(pid) = preferred_profile_id {
            if let Ok(Some(profile)) = store.get_profile(pid) {
                if profile.owner_discord_id == discord_id {
                    return Ok(AuthenticatedActor {
                        discord_id,
                        profile,
                        role: ActorRole::Owner,
                        usage: None,
                    });
                }
            }
        }
    }

    let grants = store
        .find_active_grants_for_discord_user(discord_id)
        .map_err(|e| AuthRejection::Forbidden(e.to_string()))?;

    let chosen = if let Some(pid) = preferred_profile_id {
        grants.into_iter().find(|g| g.profile_id == pid)
    } else {
        grants.into_iter().next()
    };

    if let Some(grant) = chosen {
        let profile = store
            .get_profile(&grant.profile_id)
            .map_err(|e| AuthRejection::Forbidden(e.to_string()))?
            .ok_or_else(|| AuthRejection::Forbidden("Target profile not found".into()))?;
        let usage = store.get_grant_usage(&grant.grant_id).ok();
        return Ok(AuthenticatedActor {
            discord_id,
            profile,
            role: ActorRole::Guest(grant),
            usage,
        });
    }

    Err(AuthRejection::Forbidden(
        "You are not configured as an owner or granted guest in this bot.".into(),
    ))
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
