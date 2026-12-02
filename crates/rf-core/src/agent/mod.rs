//! Agents: something that takes a prompt and a working directory, does work
//! there (reading the paper, running Python on the data, editing files) and
//! streams progress back.

mod api;
mod cli;
mod parse;

use crate::config::{AgentKind, AgentSpec};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Reviewer,
    Author,
    Editor,
}

impl Role {
    pub fn label_zh(self) -> &'static str {
        match self {
            Role::Reviewer => "审稿人",
            Role::Author => "作者",
            Role::Editor => "编辑",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// Assistant prose.
    Text,
    /// Reasoning summary.
    Thinking,
    /// A tool call (command, file edit, search, ...).
    Tool,
    /// Output of a tool call.
    ToolResult,
    /// Harness information (start, usage, ...).
    Info,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentEvent {
    pub kind: EventKind,
    pub text: String,
}

impl AgentEvent {
    pub fn new(kind: EventKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }
}

/// One unit of work for an agent.
#[derive(Debug, Clone)]
pub struct AgentTask {
    pub role: Role,
    /// The agent's working directory; it may write anywhere inside.
    pub workdir: PathBuf,
    /// Extra directories the agent may read (the data folder).
    pub read_dirs: Vec<PathBuf>,
    /// Role instructions (system prompt where the backend supports one).
    pub system: String,
    /// The task itself.
    pub prompt: String,
    pub allow_web: bool,
    pub timeout: Duration,
    /// Raw backend output is appended here for debugging.
    pub log_path: PathBuf,
    /// Let the agent CLI save this run in its own history (`claude --resume`,
    /// `codex resume`, ...). Off by default: the session folder keeps a full log.
    pub keep_history: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentOutcome {
    /// The agent's final message.
    pub final_text: String,
    pub cost_usd: Option<f64>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

/// Cooperative cancellation shared between the UI and running agents.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub type Sink<'a> = &'a mut dyn FnMut(AgentEvent);

/// Run `task` with the agent described by `spec`.
pub fn run(
    spec: &AgentSpec,
    task: &AgentTask,
    cancel: &CancelToken,
    sink: Sink<'_>,
) -> Result<AgentOutcome> {
    std::fs::create_dir_all(&task.workdir)?;
    match spec.kind {
        AgentKind::Api => api::run(spec, task, cancel, sink),
        _ => cli::run(spec, task, cancel, sink),
    }
}

/// The exact command line a CLI agent would be started with (for display / debugging).
pub fn describe_command(spec: &AgentSpec, task: &AgentTask) -> String {
    match spec.kind {
        AgentKind::Api => format!(
            "API {}",
            spec.api.as_ref().map(|a| a.model.as_str()).unwrap_or("?")
        ),
        _ => cli::describe(spec, task),
    }
}

pub use api::list_models as list_api_models;

/// Configuration problems that would stop `spec` from starting (e.g. a missing sandbox).
pub fn check(spec: &AgentSpec) -> Result<()> {
    match spec.kind {
        AgentKind::Api => Ok(()),
        _ => cli::check(spec),
    }
}
