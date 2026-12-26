pub use super::tool_schemas::tool_definitions;

use crate::api::ApiClient;
use crate::context::{GmailCredentials, scan_gmail};
use crate::model::{
    CalendarEvent, Enjoyment, EventPriority, Proposal, Task, TaskPriority, format_rfc3339,
    now_local, parse_rfc3339,
};
use chrono::{Datelike, Duration, Months};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct ToolOutcome {
    pub output_json: String,
    pub proposal: Option<Proposal>,
}

impl ToolOutcome {
    fn ok(value: Value, proposal: Option<Proposal>) -> Self {
        Self {
            output_json: value.to_string(),
            proposal,
        }
    }

    fn err(msg: impl Into<String>) -> Self {
        Self {
            output_json: json!({ "error": msg.into() }).to_string(),
            proposal: None,
        }
    }
}

pub fn execute_tool(
    name: &str,
    raw_args: &str,
    api: &ApiClient,
    user_id: u64,
    gmail: &GmailCredentials,
) -> ToolOutcome {
    let args: Value = match serde_json::from_str(raw_args) {
        Ok(v) => v,
        Err(e) => return ToolOutcome::err(format!("invalid JSON arguments for '{name}': {e}")),
    };

    match name {
        "create_task" => exec_create_task(&args, user_id),
        "create_calendar_event" => exec_create_event(&args, user_id),
        "list_calendar_events" => exec_list_events(&args, api, user_id),
        "delete_calendar_event" => exec_delete_event(&args, api, user_id),
        "add_time" => exec_add_time(&args),
        "scan_messages" => exec_scan_messages(&args, gmail),
        other => ToolOutcome::err(format!("unknown tool '{other}'")),
    }
}

fn exec_create_task(args: &Value, user_id: u64) -> ToolOutcome {
    let Some(title) = req_str(args, "title") else {
        return ToolOutcome::err("missing required string 'title'");
    };
    let Some(deadline_raw) = req_str(args, "deadline") else {
        return ToolOutcome::err("missing required RFC3339 'deadline'");
    };
    let deadline = match parse_rfc3339(deadline_raw) {
        Ok(dt) => dt,
        Err(e) => return ToolOutcome::err(e),
    };
    let Some(work_time_hours) = args.get("work_time_hours").and_then(Value::as_f64) else {
        return ToolOutcome::err("missing required positive number 'work_time_hours'");
    };
    let Some(priority_raw) = args.get("priority").and_then(Value::as_u64) else {
        return ToolOutcome::err("missing required integer 'priority' (1-10)");
    };
    let Some(enjoyment_raw) = args.get("enjoyment").and_then(Value::as_u64) else {
        return ToolOutcome::err("missing required integer 'enjoyment' (1-10)");
    };

    let priority = match TaskPriority::new(priority_raw.min(255) as u8) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(e.to_string()),
    };
    let enjoyment = match Enjoyment::new(enjoyment_raw.min(255) as u8) {
        Ok(e) => e,
        Err(e) => return ToolOutcome::err(e.to_string()),
    };
    let description = args
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let category = args
        .get("category")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("General")
        .to_string();

    match Task::for_user(
        0,
        user_id,
        title,
        category,
        deadline,
        enjoyment.get(),
        priority.get(),
        work_time_hours,
        false,
    ) {
        Ok(task) => {
            let task = task.with_description(description);
            let out = json!({
                "status": "queued",
                "proposal_kind": "task",
                "title": task.title,
                "deadline": format_rfc3339(&task.deadline),
                "work_time_hours": task.work_time_hours,
            });
            ToolOutcome::ok(out, Some(Proposal::Task { proposal_id: 0, task }))
        }
        Err(e) => ToolOutcome::err(e.to_string()),
    }
}

fn exec_create_event(args: &Value, user_id: u64) -> ToolOutcome {
    let Some(title) = req_str(args, "title") else {
        return ToolOutcome::err("missing required string 'title'");
    };
    let Some(start_raw) = req_str(args, "start_time") else {
        return ToolOutcome::err("missing required RFC3339 'start_time'");
    };
    let Some(end_raw) = req_str(args, "end_time") else {
        return ToolOutcome::err("missing required RFC3339 'end_time'");
    };
    let start = match parse_rfc3339(start_raw) {
        Ok(dt) => dt,
        Err(e) => return ToolOutcome::err(e),
    };
    let end = match parse_rfc3339(end_raw) {
        Ok(dt) => dt,
        Err(e) => return ToolOutcome::err(e),
    };
    let Some(priority_raw) = args.get("priority").and_then(Value::as_u64) else {
        return ToolOutcome::err("missing required integer 'priority' (1-3)");
    };
    let priority = match EventPriority::new(priority_raw.min(255) as u8) {
        Ok(p) => p,
        Err(e) => return ToolOutcome::err(e.to_string()),
    };
    let category = args
        .get("category")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("General")
        .to_string();

    match CalendarEvent::for_user(0, user_id, title, category, start, end, priority.get()) {
        Ok(event) => {
            let out = json!({
                "status": "queued",
                "proposal_kind": "event",
                "title": event.title,
                "start_time": format_rfc3339(&event.start),
                "end_time": format_rfc3339(&event.end),
            });
            ToolOutcome::ok(out, Some(Proposal::Event { proposal_id: 0, event }))
        }
        Err(e) => ToolOutcome::err(e.to_string()),
    }
}

fn exec_list_events(args: &Value, api: &ApiClient, user_id: u64) -> ToolOutcome {
    let Some(start_raw) = req_str(args, "start") else {
        return ToolOutcome::err("missing required RFC3339 'start'");
    };
    let Some(end_raw) = req_str(args, "end") else {
        return ToolOutcome::err("missing required RFC3339 'end'");
    };
    let start = match parse_rfc3339(start_raw) {
        Ok(dt) => dt,
        Err(e) => return ToolOutcome::err(e),
    };
    let end = match parse_rfc3339(end_raw) {
        Ok(dt) => dt,
        Err(e) => return ToolOutcome::err(e),
    };

    let events = match api.get_user_events_in_range(user_id, &start, &end) {
        Ok(e) => e,
        Err(e) => return ToolOutcome::err(format!("failed loading events: {e}")),
    };
    let tasks = match api.get_user_tasks_in_range(user_id, &start, &end) {
        Ok(t) => t,
        Err(e) => return ToolOutcome::err(format!("failed loading tasks: {e}")),
    };

    let ev_json: Vec<Value> = events
        .iter()
        .map(|ev| {
            json!({
                "id": ev.id,
                "title": ev.title,
                "category": ev.category,
                "start_time": format_rfc3339(&ev.start),
                "end_time": format_rfc3339(&ev.end),
                "priority": ev.priority.get(),
            })
        })
        .collect();
    let task_json: Vec<Value> = tasks
        .iter()
        .filter(|t| !t.finished)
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

    ToolOutcome::ok(
        json!({
            "calendar_events": ev_json,
            "task_deadlines": task_json,
        }),
        None,
    )
}

fn exec_delete_event(args: &Value, api: &ApiClient, user_id: u64) -> ToolOutcome {
    let Some(event_id) = args.get("event_id").and_then(Value::as_u64) else {
        return ToolOutcome::err("missing required integer 'event_id'");
    };
    match api.get_event(user_id, event_id) {
        Ok(event) => {
            let out = json!({
                "status": "queued",
                "proposal_kind": "delete_event",
                "event_id": event.id(),
                "title": event.title(),
            });
            ToolOutcome::ok(
                out,
                Some(Proposal::DeleteEvent {
                    proposal_id: 0,
                    event,
                }),
            )
        }
        Err(e) => ToolOutcome::err(format!("event {event_id} not found: {e}")),
    }
}

fn exec_add_time(args: &Value) -> ToolOutcome {
    let base = match args.get("base_datetime").and_then(Value::as_str) {
        Some(raw) if !raw.trim().is_empty() => match parse_rfc3339(raw) {
            Ok(dt) => dt,
            Err(e) => return ToolOutcome::err(e),
        },
        _ => now_local(),
    };

    let months = args.get("months").and_then(Value::as_i64).unwrap_or(0);
    let days = args.get("days").and_then(Value::as_i64).unwrap_or(0);
    let hours = args.get("hours").and_then(Value::as_f64).unwrap_or(0.0);
    let minutes = args.get("minutes").and_then(Value::as_f64).unwrap_or(0.0);
    let seconds = args.get("seconds").and_then(Value::as_f64).unwrap_or(0.0);

    let shifted_months = if months > 0 {
        base.checked_add_months(Months::new(months as u32))
            .unwrap_or(base)
    } else if months < 0 {
        base.checked_sub_months(Months::new(months.unsigned_abs() as u32))
            .unwrap_or(base)
    } else {
        base
    };

    let total_secs = (days as f64) * 86_400.0 + hours * 3_600.0 + minutes * 60.0 + seconds;
    let result = shifted_months + Duration::seconds(total_secs.round() as i64);

    ToolOutcome::ok(
        json!({
            "base": format_rfc3339(&base),
            "result": format_rfc3339(&result),
            "weekday": result.weekday().to_string(),
            "readable": result.format("%A, %Y-%m-%d %H:%M %:z").to_string(),
        }),
        None,
    )
}

fn exec_scan_messages(args: &Value, gmail: &GmailCredentials) -> ToolOutcome {
    let past_days = args
        .get("past_days")
        .and_then(Value::as_i64)
        .unwrap_or(3)
        .clamp(1, 30) as i32;
    let sources: Vec<String> = args
        .get("sources")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_else(|| vec!["gmail".into()]);

    let mut messages = Vec::new();
    let mut warnings = Vec::new();

    if sources.iter().any(|s| s == "gmail") {
        match scan_gmail(gmail, past_days) {
            Ok(items) => messages.extend(items),
            Err(w) => warnings.push(w),
        }
    }
    if sources.iter().any(|s| s == "beeper") {
        warnings.push("Beeper local desktop API is unavailable on mobile.".into());
    }

    ToolOutcome::ok(
        json!({
            "messages": messages,
            "warnings": warnings,
        }),
        None,
    )
}

fn req_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_time_computes_exact_offset() {
        let api = ApiClient::new("http://127.0.0.1:47821");
        let res = execute_tool(
            "add_time",
            r#"{"base_datetime":"2026-12-26T10:00:00-05:00","days":2,"hours":3.5}"#,
            &api,
            1,
            &GmailCredentials::default(),
        );
        let parsed: Value = serde_json::from_str(&res.output_json).unwrap();
        assert_eq!(parsed["result"], "2026-12-28T13:30:00-05:00");
        assert!(res.proposal.is_none());
    }

    #[test]
    fn create_task_returns_valid_proposal() {
        let api = ApiClient::new("http://127.0.0.1:47821");
        let res = execute_tool(
            "create_task",
            r#"{"title":"Finish mobile port","deadline":"2026-12-28T18:00:00-05:00","work_time_hours":2.5,"priority":9,"enjoyment":7,"category":"Dev"}"#,
            &api,
            1,
            &GmailCredentials::default(),
        );
        match res.proposal {
            Some(Proposal::Task { task, .. }) => {
                assert_eq!(task.title, "Finish mobile port");
                assert!(!task.finished);
            }
            other => panic!("expected Task proposal, got {other:?}"),
        }
    }
}
