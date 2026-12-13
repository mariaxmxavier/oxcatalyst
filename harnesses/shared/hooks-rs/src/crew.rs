//! Resolves a crew Role's Duty and Profile into agent launch flags.
//!
//! The config is herdr-crew's `.herdr/crew.toml`. Duties follow herdr-crew's
//! naming rules and the tier table comes from the tracked herdr-crew snapshot
//! (see `herdr_crew`). The `default` Profile is Oxcatalyst's own.

use crate::herdr_crew::{Tiers, parse_snapshot};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const DEFAULT_CONFIG: &str = ".herdr/crew.toml";
const USAGE: &str = "usage: oxcatalyst crew flags <role> --agent <claude|codex> [--config <path>]";

#[derive(Debug, Deserialize)]
struct CrewFile {
    profile: Option<String>,
    #[serde(default)]
    roles: Vec<RoleFile>,
}

#[derive(Debug, Deserialize)]
struct RoleFile {
    name: String,
    kind: Option<String>,
    #[serde(default)]
    claude: AgentOverride,
    #[serde(default)]
    codex: AgentOverride,
}

/// Explicit per-agent settings on a Role. They win over the Profile key by key.
#[derive(Debug, Default, Deserialize)]
struct AgentOverride {
    model: Option<String>,
    effort: Option<String>,
    reasoning_effort: Option<String>,
    fallback_model: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Duty {
    Solo,
    Lead,
    Developer,
    Reviewer,
    Researcher,
}

impl Duty {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "solo" => Some(Self::Solo),
            "lead" => Some(Self::Lead),
            "developer" => Some(Self::Developer),
            "reviewer" => Some(Self::Reviewer),
            "researcher" => Some(Self::Researcher),
            _ => None,
        }
    }

    /// herdr-crew's naming rules, used when a Role has no `kind`.
    fn guess(role_name: &str) -> Self {
        let lower = role_name.to_ascii_lowercase();
        if lower.contains("review") {
            Self::Reviewer
        } else if lower.contains("research") {
            Self::Researcher
        } else if lower.contains("lead") {
            Self::Lead
        } else if lower.contains("solo") {
            Self::Solo
        } else {
            Self::Developer
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Tier {
    Frontier,
    Strong,
    Standard,
    Light,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Profile {
    Default,
    Inherit,
    Economy,
    Balanced,
    Quality,
}

impl Profile {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "default" => Some(Self::Default),
            "inherit" => Some(Self::Inherit),
            "economy" => Some(Self::Economy),
            "balanced" => Some(Self::Balanced),
            "quality" => Some(Self::Quality),
            _ => None,
        }
    }

    /// Tier and effort for a Duty, or `None` when the Role inherits.
    fn cell(self, duty: Duty) -> Option<(Tier, &'static str)> {
        use Duty::*;
        use Tier::*;
        match self {
            Self::Inherit => None,
            Self::Default => match duty {
                Developer | Reviewer | Researcher => Some((Light, "medium")),
                Solo | Lead => None,
            },
            Self::Economy => match duty {
                Solo | Lead => Some((Standard, "high")),
                Developer => Some((Standard, "medium")),
                Reviewer => Some((Strong, "medium")),
                Researcher => Some((Light, "medium")),
            },
            Self::Balanced => match duty {
                Solo | Lead | Reviewer => Some((Strong, "high")),
                Developer => Some((Standard, "high")),
                Researcher => Some((Standard, "medium")),
            },
            Self::Quality => match duty {
                Solo | Lead | Reviewer => Some((Frontier, "high")),
                Developer => Some((Strong, "xhigh")),
                Researcher => Some((Strong, "high")),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Agent {
    Claude,
    Codex,
}

impl Agent {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    /// The model this agent uses for a tier, from the tracked herdr-crew snapshot.
    fn tier_model(self, tier: Tier, tiers: &Tiers) -> String {
        let models = match tier {
            Tier::Frontier => &tiers.frontier,
            Tier::Strong => &tiers.strong,
            Tier::Standard => &tiers.standard,
            Tier::Light => &tiers.light,
        };
        match self {
            Self::Claude => models.claude.clone(),
            Self::Codex => models.codex.clone(),
        }
    }
}

/// Resolves a Role's flags for one agent. The result is the text after `--`.
fn resolve_flags(
    profile: Profile,
    duty: Duty,
    agent: Agent,
    role: &RoleFile,
    tiers: &Tiers,
) -> Vec<String> {
    let cell = profile.cell(duty);
    let overrides = match agent {
        Agent::Claude => &role.claude,
        Agent::Codex => &role.codex,
    };
    let model = overrides
        .model
        .clone()
        .or_else(|| cell.map(|(tier, _)| agent.tier_model(tier, tiers)));
    let effort = match agent {
        Agent::Claude => overrides.effort.clone(),
        Agent::Codex => overrides.reasoning_effort.clone(),
    }
    .or_else(|| cell.map(|(_, effort)| effort.to_string()));

    let mut flags = Vec::new();
    match agent {
        Agent::Claude => {
            if let Some(model) = model {
                flags.extend(["--model".to_string(), model]);
            }
            if let Some(effort) = effort {
                flags.extend(["--effort".to_string(), effort]);
            }
            if let Some(fallback) = &overrides.fallback_model {
                flags.extend(["--fallback-model".to_string(), fallback.clone()]);
            }
        }
        Agent::Codex => {
            if let Some(model) = model {
                flags.extend(["-c".to_string(), format!("model={model}")]);
            }
            if let Some(effort) = effort {
                flags.extend(["-c".to_string(), format!("model_reasoning_effort={effort}")]);
            }
        }
    }
    flags
}

/// Runs `oxcatalyst crew flags ...` and returns the line to print.
///
/// `snapshot` is the tracked herdr-crew snapshot that supplies the tier table.
pub fn run(args: &[String], snapshot: &Path) -> Result<String, String> {
    if args.first().map(String::as_str) != Some("flags") {
        return Err(USAGE.to_string());
    }
    let mut role_name = None;
    let mut agent = None;
    let mut config = None;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--agent" => agent = rest.next().cloned(),
            "--config" => config = rest.next().map(PathBuf::from),
            other if other.starts_with('-') => {
                return Err(format!("unknown option '{other}'"));
            }
            other if role_name.is_none() => role_name = Some(other.to_string()),
            _ => return Err(USAGE.to_string()),
        }
    }
    let role_name = role_name.ok_or_else(|| USAGE.to_string())?;
    let agent_text = agent.ok_or_else(|| "--agent is required (claude or codex)".to_string())?;
    let agent = Agent::parse(&agent_text)
        .ok_or_else(|| format!("unknown agent '{agent_text}' (use claude or codex)"))?;
    let path = config.unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG));

    let snapshot_text = fs::read_to_string(snapshot)
        .map_err(|error| format!("cannot read {}: {error}", snapshot.display()))?;
    let tiers = parse_snapshot(&snapshot_text)?.tiers;

    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let crew: CrewFile = toml::from_str(&text)
        .map_err(|error| format!("invalid crew config {}: {error}", path.display()))?;

    let profile_name = crew
        .profile
        .clone()
        .unwrap_or_else(|| "default".to_string());
    let profile =
        Profile::parse(&profile_name).ok_or_else(|| format!("unknown profile '{profile_name}'"))?;
    let role = crew
        .roles
        .iter()
        .find(|role| role.name == role_name)
        .ok_or_else(|| format!("unknown role '{role_name}' in {}", path.display()))?;
    let duty = match &role.kind {
        Some(kind) => Duty::parse(kind).ok_or_else(|| format!("unknown duty '{kind}'"))?,
        None => Duty::guess(&role.name),
    };

    Ok(resolve_flags(profile, duty, agent, role, &tiers).join(" "))
}
