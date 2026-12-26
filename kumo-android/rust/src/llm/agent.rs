//! Kumo AI Agent: builds the exact system prompt + rolling context JSON,
//! runs multi-round tool calling for remote Basalt / embedded GGUF backends,
//! and exposes shared prompt + tool-call helpers for Kotlin LiteRT-LM!

use super::openai_client::{ChatTurnMessage, RemoteLlmClient, ToolCall, ToolCallFunction};
use super::tools::{execute_tool, tool_definitions};
use crate::api::ApiClient;
use crate::context::GmailCredentials;
use crate::model::{
    CalendarEvent, Proposal, Task, UserProfile, format_rfc3339, now_local,
};
use chrono::Duration;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_TOOL_ROUNDS: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentTurnResponse {
    pub reply: String,
    pub proposals: Vec<Proposal>,
    pub tool_trace: Vec<String>,
}

/// Builds Kumo's system prompt identically across LiteRT-LM, Embedded GGUF, and Remote Basalt.
pub fn build_system_prompt(
    profile: &UserProfile,
    existing_tasks: &[Task],
    existing_events: &[CalendarEvent],
    attached_pdfs: &[String],
    include_text_tool_instructions: bool,
) -> String {
    let now = now_local();
    let past_cutoff = now - Duration::days(i64::from(profile.context_past_days.max(1)));
    let future_cutoff = now + Duration::days(i64::from(profile.context_future_days.max(1)));

    let tasks_ctx: Vec<Value> = existing_tasks
        .iter()
        .filter(|t| !t.finished && t.deadline >= past_cutoff && t.deadline <= future_cutoff)
        .take(30)
        .map(|t| {
            json!({
                "id": t.id,
                "title": t.title,
                "category": t.category,
                "deadline": format_rfc3339(&t.deadline),
                "priority": t.priority.get(),
                "work_time_hours": t.work_time_hours,
            })
        })
        .collect();

    let events_ctx: Vec<Value> = existing_events
        .iter()
        .filter(|e| e.end >= past_cutoff && e.start <= future_cutoff)
        .take(30)
        .map(|e| {
            json!({
                "id": e.id,
                "title": e.title,
                "category": e.category,
                "start_time": format_rfc3339(&e.start),
                "end_time": format_rfc3339(&e.end),
                "priority": e.priority.get(),
            })
        })
        .collect();

    let context_json = json!({
        "now_local": format_rfc3339(&now),
        "weekday": now.format("%A").to_string(),
        "existing_tasks": tasks_ctx,
        "existing_events": events_ctx,
    });

    let mut prompt = format!(
        "You are Kumo, a friendly, concise personal AI task & calendar assistant.\n\
         Current local time: {} ({}).\n\n\
         STRICT RULES:\n\
         1. `create_task` and `create_calendar_event` are separate tools; both ONLY queue proposals into the Pending Queue for user approval.\n\
         2. For tasks: `deadline` AND `work_time_hours` MUST be explicitly provided by the user — NEVER guess or invent them; ask instead. You may infer `priority` (1-10), `enjoyment` (1-10), and `category`.\n\
         3. For calendar events: `start_time` MUST be explicitly provided by the user. You may infer `end_time` (if duration is obvious), `priority` (1-3), and `category`.\n\
         4. Before calling `delete_calendar_event`, ALWAYS call `list_calendar_events` first to obtain the exact `event_id`; ask if ambiguous.\n\
         5. Use `list_calendar_events` when asked to inspect the schedule.\n\
         6. ALWAYS use `add_time` for any date/time arithmetic — never do mental calendar math.\n\
         7. Use `scan_messages` when asked to scan emails/messages, diffing against `existing_tasks` and `existing_events` while obeying rules 2 and 3.\n\
         8. Keep replies brief, clear, and friendly.\n",
        format_rfc3339(&now),
        now.format("%A")
    );

    if !profile.description.trim().is_empty() {
        prompt.push_str("\nUser profile & preferences:\n");
        prompt.push_str(profile.description.trim());
        prompt.push('\n');
    }
    if !profile.system_prompt_extra.trim().is_empty() {
        prompt.push_str("\nExtra instructions:\n");
        prompt.push_str(profile.system_prompt_extra.trim());
        prompt.push('\n');
    }

    prompt.push_str("\nRolling schedule context JSON:\n");
    prompt.push_str(&context_json.to_string());
    prompt.push('\n');

    if !attached_pdfs.is_empty() {
        prompt.push_str("\nAttached PDF context:\n");
        for pdf in attached_pdfs {
            prompt.push_str(pdf);
            prompt.push_str("\n\n");
        }
    }

    if include_text_tool_instructions {
        prompt.push_str(
            "\nTOOL CALLING PROTOCOL (for local on-device models):\n\
             Available tools JSON schemas:\n",
        );
        prompt.push_str(&serde_json::to_string(&tool_definitions()).unwrap_or_default());
        prompt.push_str(
            "\nTo call a tool, output a block formatted EXACTLY as:\n\
             <tool_call>{\"name\":\"tool_name\",\"arguments\":{...}}</tool_call>\n\
             Wait for the tool result before giving your final reply to the user.\n",
        );
    }

    prompt
}

/// Extracts `<tool_call>{...}</tool_call>` blocks emitted by local GGUF / Gemma / Qwen models.
pub fn parse_inline_tool_calls(text: &str) -> (String, Vec<ToolCall>) {
    let mut calls = Vec::new();
    let mut visible = String::new();
    let mut rest = text;
    let mut idx = 0usize;

    while let Some(start) = rest.find("<tool_call>") {
        visible.push_str(&rest[..start]);
        let after_open = &rest[start + "<tool_call>".len()..];
        let Some(end) = after_open.find("</tool_call>") else {
            visible.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let inner = after_open[..end].trim();
        if let Ok(v) = serde_json::from_str::<Value>(inner) {
            if let Some(name) = v.get("name").and_then(Value::as_str) {
                let args_val = v.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let args_str = if let Some(s) = args_val.as_str() {
                    s.to_string()
                } else {
                    args_val.to_string()
                };
                calls.push(ToolCall {
                    id: format!("local_call_{idx}"),
                    kind: "function".into(),
                    function: ToolCallFunction {
                        name: name.to_string(),
                        arguments: args_str,
                    },
                });
                idx += 1;
            }
        }
        rest = &after_open[end + "</tool_call>".len()..];
    }
    visible.push_str(rest);
    (visible.trim().to_string(), calls)
}

/// Runs a multi-round tool-calling chat turn against a remote OpenAI/Basalt endpoint.
pub fn run_remote_turn<F>(
    llm: &RemoteLlmClient,
    api: &ApiClient,
    user_id: u64,
    gmail: &GmailCredentials,
    profile: &UserProfile,
    history: &[ChatTurnMessage],
    existing_tasks: &[Task],
    existing_events: &[CalendarEvent],
    attached_pdfs: &[String],
    mut on_delta: F,
) -> Result<AgentTurnResponse, String>
where
    F: FnMut(&str),
{
    let sys = build_system_prompt(profile, existing_tasks, existing_events, attached_pdfs, false);
    let mut messages = Vec::with_capacity(history.len() + 1);
    messages.push(ChatTurnMessage::system(sys));
    messages.extend(history.iter().cloned());

    let tools = tool_definitions();
    let mut proposals = Vec::new();
    let mut tool_trace = Vec::new();
    let mut final_reply = String::new();

    for _round in 0..MAX_TOOL_ROUNDS {
        let msg = llm.complete_streaming(
            &messages,
            Some(&tools),
            profile.temperature,
            profile.max_tokens,
            &mut on_delta,
        )?;
        let content = msg.content.clone().unwrap_or_default();
        let tool_calls = msg.tool_calls.clone().unwrap_or_default();
        messages.push(msg);

        if tool_calls.is_empty() {
            final_reply = content;
            break;
        }

        for tc in tool_calls {
            tool_trace.push(tc.function.name.clone());
            let outcome = execute_tool(
                &tc.function.name,
                &tc.function.arguments,
                api,
                user_id,
                gmail,
            );
            if let Some(p) = outcome.proposal {
                proposals.push(p);
            }
            messages.push(ChatTurnMessage::tool_result(
                tc.id,
                tc.function.name,
                outcome.output_json,
            ));
        }
    }

    Ok(AgentTurnResponse {
        reply: final_reply,
        proposals,
        tool_trace,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_inline_tool_calls() {
        let raw = "Let me check that.\n<tool_call>{\"name\":\"add_time\",\"arguments\":{\"days\":2}}</tool_call>";
        let (visible, calls) = parse_inline_tool_calls(raw);
        assert_eq!(visible, "Let me check that.");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function.name, "add_time");
    }
}
