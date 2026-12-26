//! Kumo LLM agent loop: builds system prompt (user profile + ±30-day context),
//! streams tokens live via SSE, executes OpenAI-style tool calls, and emits
//! incremental `StreamEvent`s for the GTK chat UI.

use gtk::glib;
use std::sync::{Arc, RwLock};

use crate::api::ApiClient;
use crate::context::ContextSnapshot;
use crate::llm::client::{ChatTurnMessage, LlmClient};
use crate::llm::tools::{execute_tool, tool_definitions};
use crate::local_config::LocalConfig;
use crate::model::Proposal;
use crate::profile::UserProfile;

const MAX_TOOL_ROUNDS: usize = 8;

pub struct AgentOutcome {
    pub reply: String,
    pub proposals: Vec<Proposal>,
    pub appended_history: Vec<ChatTurnMessage>,
}

/// Incremental UI events emitted while `KumoAgent` streams a turn.
pub enum StreamEvent {
    Delta(String),
    ToolStatus(String),
    Proposal(Proposal),
    Done(Result<AgentOutcome, String>),
}

#[derive(Clone)]
pub struct KumoAgent {
    client: Arc<RwLock<LlmClient>>,
}

impl KumoAgent {
    #[allow(dead_code)]
    pub fn from_env() -> Self {
        Self {
            client: Arc::new(RwLock::new(LlmClient::from_env())),
        }
    }

    pub fn from_local_config(cfg: &LocalConfig) -> Self {
        Self {
            client: Arc::new(RwLock::new(LlmClient::new(
                &cfg.llm_base_url,
                &cfg.llm_model,
                cfg.resolved_llm_api_key(),
            ))),
        }
    }

    pub fn update_from_local_config(&self, cfg: &LocalConfig) {
        let next = LlmClient::new(
            &cfg.llm_base_url,
            &cfg.llm_model,
            cfg.resolved_llm_api_key(),
        );
        if let Ok(mut guard) = self.client.write() {
            *guard = next;
        }
    }

    fn current_client(&self) -> LlmClient {
        self.client
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| LlmClient::from_env())
    }

    pub fn endpoint_summary(&self) -> String {
        self.current_client().endpoint_summary()
    }

    /// Runs a user chat turn (with optional silently-injected PDF context) through
    /// the streaming tool-calling loop, forwarding token deltas, tool status, and
    /// queued proposals live to `on_event`.
    #[allow(clippy::too_many_arguments)]
    pub fn run_turn_streaming<F>(
        &self,
        history: &[ChatTurnMessage],
        user_text: &str,
        hidden_pdf_contexts: &[String],
        snapshot: Option<&ContextSnapshot>,
        profile: &UserProfile,
        api: &ApiClient,
        user_id: Option<u64>,
        mut on_event: F,
    ) -> Result<AgentOutcome, String>
    where
        F: FnMut(StreamEvent),
    {
        let mut llm_user_content = String::new();
        for pdf_ctx in hidden_pdf_contexts {
            llm_user_content.push_str(pdf_ctx);
            llm_user_content.push_str("\n\n---\n\n");
        }
        llm_user_content.push_str(user_text);

        let user_msg = ChatTurnMessage::user(llm_user_content);

        let mut messages = Vec::with_capacity(history.len() + 4);
        messages.push(ChatTurnMessage::system(build_system_prompt(profile, snapshot)));
        messages.extend_from_slice(history);
        messages.push(user_msg.clone());

        let (reply, proposals, loop_messages) = self.drive_tool_loop(
            &mut messages,
            profile,
            api,
            user_id,
            &mut on_event,
        )?;

        let mut appended_history = Vec::with_capacity(1 + loop_messages.len());
        appended_history.push(user_msg);
        appended_history.extend(loop_messages);

        Ok(AgentOutcome {
            reply,
            proposals,
            appended_history,
        })
    }

    /// Runs an automatic on-open pass over the rolling `ContextSnapshot` JSON
    /// so Kumo immediately queues tasks/events discovered in Beeper/Gmail messages.
    pub fn run_context_sync(
        &self,
        snapshot: &ContextSnapshot,
        profile: &UserProfile,
        api: &ApiClient,
        user_id: Option<u64>,
    ) -> Result<AgentOutcome, String> {
        let prompt = format!(
            "Review the following JSON context from the user's messages/emails (past {} days) and existing tasks/calendar events (past {} days to next {} days).\n\
             For any clear, actionable task or calendar event mentioned in `messages` that is NOT already in `existing_tasks` or `existing_events`, call `create_task` or `create_calendar_event` now.\n\
             Remember:\n\
             - NEVER invent a task deadline or work_time_hours if not stated in the message.\n\
             - NEVER invent a calendar event start_time if not stated in the message.\n\
             - Do NOT call `scan_messages` here because the recent messages are already provided below.\n\
             - If nothing new can be queued, reply briefly with \"No new items found from recent messages.\".\n\n\
             ```json\n{}\n```",
            snapshot.window_past_days,
            snapshot.window_past_days,
            snapshot.window_future_days,
            snapshot.to_compact_json()
        );

        let mut messages = vec![
            ChatTurnMessage::system(build_system_prompt(profile, Some(snapshot))),
            ChatTurnMessage::user(prompt),
        ];

        let (reply, proposals, _) =
            self.drive_tool_loop(&mut messages, profile, api, user_id, &mut |_| {})?;
        Ok(AgentOutcome {
            reply,
            proposals,
            appended_history: Vec::new(),
        })
    }

    fn drive_tool_loop<F>(
        &self,
        messages: &mut Vec<ChatTurnMessage>,
        profile: &UserProfile,
        api: &ApiClient,
        user_id: Option<u64>,
        on_event: &mut F,
    ) -> Result<(String, Vec<Proposal>, Vec<ChatTurnMessage>), String>
    where
        F: FnMut(StreamEvent),
    {
        let tools = tool_definitions();
        let mut proposals = Vec::new();
        let mut produced_messages = Vec::new();

        for _round in 0..MAX_TOOL_ROUNDS {
            let assistant_msg = self.current_client().complete_streaming(
                messages,
                Some(&tools),
                profile.temperature,
                profile.max_tokens,
                |delta| {
                    on_event(StreamEvent::Delta(delta.to_string()));
                },
            )?;

            let has_calls = assistant_msg
                .tool_calls
                .as_ref()
                .is_some_and(|calls| !calls.is_empty());

            if !has_calls {
                let reply = assistant_msg
                    .content
                    .clone()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let final_reply = if reply.is_empty() && !proposals.is_empty() {
                    format!(
                        "I queued {} item(s) on the right — click Add/Accept or Cancel to confirm.",
                        proposals.len()
                    )
                } else if reply.is_empty() {
                    "Done!".into()
                } else {
                    reply
                };
                let stored = ChatTurnMessage::assistant(Some(final_reply.clone()), None);
                messages.push(stored.clone());
                produced_messages.push(stored);
                return Ok((final_reply, proposals, produced_messages));
            }

            let calls = assistant_msg.tool_calls.clone().unwrap_or_default();
            messages.push(assistant_msg.clone());
            produced_messages.push(assistant_msg);

            for call in calls {
                let status = if call.function.name == "scan_messages" {
                    "Scanning Gmail & Beeper messages…".to_string()
                } else {
                    format!("Running {}…", call.function.name)
                };
                on_event(StreamEvent::ToolStatus(status));
                let (tool_json, maybe_proposal) = execute_tool(
                    &call.function.name,
                    &call.function.arguments,
                    api,
                    user_id,
                    profile.context_past_days,
                );
                if let Some(p) = maybe_proposal {
                    on_event(StreamEvent::Proposal(p.clone()));
                    proposals.push(p);
                }
                let tool_msg =
                    ChatTurnMessage::tool_result(call.id, call.function.name, tool_json);
                messages.push(tool_msg.clone());
                produced_messages.push(tool_msg);
            }
        }

        let fallback = if !proposals.is_empty() {
            format!(
                "I queued {} item(s) on the right for your review.",
                proposals.len()
            )
        } else {
            "I reached the tool-call limit for this turn. Could you clarify what you'd like me to schedule?".into()
        };
        Ok((fallback, proposals, produced_messages))
    }
}

pub fn build_system_prompt(profile: &UserProfile, snapshot: Option<&ContextSnapshot>) -> String {
    let now_str = glib::DateTime::now_local()
        .and_then(|d| d.format("%A, %B %-d, %Y at %H:%M (%z)"))
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "unknown".into());

    let profile_section = if profile.description.trim().is_empty() {
        "No user personality/priority description has been entered in Settings yet. Infer reasonable priorities and enjoyment from general context.".to_string()
    } else {
        format!(
            "User's self-description (use this to infer task priority 1-10, enjoyment 1-10, event priority 1-3, and category):\n{}",
            profile.description.trim()
        )
    };

    let extra_system_section = if profile.system_prompt_extra.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\n\nAdditional user system instructions & context:\n{}",
            profile.system_prompt_extra.trim()
        )
    };

    let calendar_context = match snapshot {
        Some(snap) => {
            let compact = serde_json::json!({
                "window_past_days": snap.window_past_days,
                "window_future_days": snap.window_future_days,
                "existing_tasks": snap.existing_tasks,
                "existing_events": snap.existing_events,
            });
            format!(
                "\n\nCurrent rolling context (tasks & calendar events from the past {} days through the next {} days):\n```json\n{}\n```",
                snap.window_past_days,
                snap.window_future_days,
                serde_json::to_string(&compact).unwrap_or_else(|_| "{}".into())
            )
        }
        None => String::new(),
    };

    format!(
        "You are Kumo, a helpful, concise AI task and calendar assistant.\n\
         Current local date and time: {now_str}. Always resolve relative dates (\"tomorrow\", \"next Tuesday\", \"tonight\") from this timestamp and use ISO 8601 timestamps with local offset.\n\n\
         {profile_section}\n\n\
         Rules for your tools:\n\
         1. Creating tasks (`create_task`) and calendar events (`create_calendar_event`) are SEPARATE tools. Both place items into the user's Pending Queue for approval (nothing is saved until the user clicks Add/Accept).\n\
         2. For TASKS (`create_task`):\n\
            - `deadline` and `work_time_hours` MUST be explicitly stated by the user or provided context. NEVER guess or infer them. If either is missing, ask a short follow-up question instead of calling `create_task`.\n\
            - Infer `priority` (1-10), `enjoyment` (1-10), and `category` using the user's description and context.\n\
         3. For CALENDAR EVENTS (`create_calendar_event`):\n\
            - `start_time` MUST be explicitly stated by the user or provided context. NEVER guess or infer it; ask if missing.\n\
            - `end_time` can be calculated from a stated duration OR reasonably inferred from the type of event (for example, a night out lasts the entire night and gets low priority = 1).\n\
            - Infer `priority` (1-3) and `category` using the user's description and context.\n\
         4. For DELETING CALENDAR EVENTS (`delete_calendar_event`):\n\
            - Always call `list_calendar_events` first (or check the provided context) to get the exact numeric `event_id`.\n\
            - If there is any ambiguity about which event to delete, list the matching events and ask the user which one they mean before calling `delete_calendar_event`.\n\
            - Calling `delete_calendar_event(event_id)` queues a Delete confirmation card in the Pending Queue.\n\
         5. For showing the user's schedule, use `list_calendar_events` (read-only) and present calendar events and upcoming task deadlines cleanly.\n\
         6. ALWAYS call `add_time` whenever you need to compute, shift, or time any date/time (e.g. \"in 3 days\", \"in 2 months\", \"next week\", adding a duration to `start_time` to get `end_time`, or moving a deadline). Never do date/time arithmetic in your head.\n\
         7. Use `scan_messages` whenever the user asks you to scan, check, or look through their Gmail emails and/or Beeper messages (optionally passing `past_days` or `sources`: `[\"gmail\"]` / `[\"beeper\"]`). After scanning, compare the returned messages against `existing_tasks` and `existing_events`, queue any clear actionable tasks/events (following rules 2 and 3 strictly—never guessing missing deadlines, work_time_hours, or start_time), and briefly summarize what you found or ask for missing details.\n\
         8. Keep replies friendly, brief, and clear.{extra_system_section}{calendar_context}"
    )
}
