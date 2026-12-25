//! Tool definitions and local execution for Kumo's LLM function-calling loop.
//!
//! Exposed tools (intentionally NO priority work/slack list tools):
//! 1. `create_task`           -> queues a `Proposal::Task` (session-only until Accept)
//! 2. `create_calendar_event` -> queues a `Proposal::Event` (session-only until Accept)
//! 3. `list_calendar_events`  -> read-only calendar/deadline lookup so Kumo can show
//!                               the schedule and obtain exact `event_id`s
//! 4. `delete_calendar_event` -> looks up the event by `event_id` and queues a
//!                               `Proposal::DeleteEvent` (session-only until Accept)
//! 5. `add_time`              -> deterministic date/time arithmetic (months, days,
//!                               hours, minutes, seconds) so the LLM never does mental date math
//! 6. `scan_messages`         -> on-demand scan of Gmail emails and Beeper messages
//!                               via the shared `ContextFeed`

use gtk::glib;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::ApiClient;
use crate::context::ContextFeed;
use crate::model::{CalendarEvent, Proposal, Task, time};

/// OpenAI-compatible function schemas sent to Basalt (`gemma4-26b`).
pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "create_task",
                "description": "Queue a new task for user approval in the Pending Queue. NEVER call this if deadline or work_time_hours was not explicitly provided in the user's message or context—ask the user first. Infer priority, enjoyment, and category from the user's profile and context.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": {
                            "type": "string",
                            "description": "Concise task title"
                        },
                        "description": {
                            "type": "string",
                            "description": "Optional brief description/details of what needs to be done"
                        },
                        "category": {
                            "type": "string",
                            "description": "Inferred grouping label such as Work, School, Health, Personal, Errands"
                        },
                        "deadline": {
                            "type": "string",
                            "description": "Explicit deadline as ISO 8601 / RFC 3339 timestamp (e.g. 2026-12-27T23:59:00-05:00). Must be stated by user/context, NEVER guessed."
                        },
                        "work_time_hours": {
                            "type": "number",
                            "description": "Explicit estimated hours of work (> 0, e.g. 1.5 for 1h30m). Must be stated by user/context, NEVER guessed."
                        },
                        "priority": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 10,
                            "description": "Importance from 1 (lowest) to 10 (highest), inferred from the user's profile and context."
                        },
                        "enjoyment": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 10,
                            "description": "Predicted enjoyment from 1 (dislike) to 10 (love), inferred from the user's personality description."
                        }
                    },
                    "required": ["title", "deadline", "work_time_hours", "priority", "enjoyment"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_calendar_event",
                "description": "Queue a new calendar event for user approval in the Pending Queue. NEVER infer start_time—if missing, ask the user. end_time may be computed from duration or inferred from the type of event (e.g., a night out lasts the night with low priority). Infer priority (1-3) and category from the user's profile and context.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": {
                            "type": "string",
                            "description": "Concise event title"
                        },
                        "category": {
                            "type": "string",
                            "description": "Inferred category such as Work, School, Social, Health, Personal"
                        },
                        "start_time": {
                            "type": "string",
                            "description": "Explicit start date/time as ISO 8601 / RFC 3339 (e.g. 2026-12-26T14:00:00-05:00). Must NOT be guessed."
                        },
                        "end_time": {
                            "type": "string",
                            "description": "End date/time as ISO 8601 / RFC 3339 (>= start_time). May be computed from duration or inferred from event type."
                        },
                        "priority": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 3,
                            "description": "Event priority from 1 (low, e.g. casual hangout/night out) to 3 (high/critical)."
                        }
                    },
                    "required": ["title", "start_time", "end_time", "priority"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_calendar_events",
                "description": "Read-only lookup of calendar events and task deadlines overlapping a time range. Always call this before deleting an event so you have the exact event_id, or when the user asks what is on their calendar.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "start": {
                            "type": "string",
                            "description": "Range start as ISO 8601 / RFC 3339 timestamp"
                        },
                        "end": {
                            "type": "string",
                            "description": "Range end as ISO 8601 / RFC 3339 timestamp"
                        }
                    },
                    "required": ["start", "end"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "delete_calendar_event",
                "description": "Queue deletion of an existing calendar event by its exact numeric event_id (obtained from list_calendar_events or context). The deletion goes to the Pending Queue so the user can Accept or Cancel it.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "event_id": {
                            "type": "integer",
                            "description": "Exact numeric ID of the calendar event to delete"
                        }
                    },
                    "required": ["event_id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "add_time",
                "description": "Add (or subtract with negative values) months, days, hours, minutes, and/or seconds to a base date/time. ALWAYS call this tool whenever computing relative dates, shifting deadlines, or calculating end_time from a start_time and duration instead of doing mental date math.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "base_datetime": {
                            "type": "string",
                            "description": "Starting ISO 8601 / RFC 3339 date/time. Omit to use the current local date and time."
                        },
                        "months": {
                            "type": "integer",
                            "description": "Number of months to add (negative to subtract), default 0"
                        },
                        "days": {
                            "type": "integer",
                            "description": "Number of days to add (negative to subtract), default 0"
                        },
                        "hours": {
                            "type": "integer",
                            "description": "Number of hours to add (negative to subtract), default 0"
                        },
                        "minutes": {
                            "type": "integer",
                            "description": "Number of minutes to add (negative to subtract), default 0"
                        },
                        "seconds": {
                            "type": "number",
                            "description": "Number of seconds to add (negative to subtract), default 0"
                        }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "scan_messages",
                "description": "Scan the user's recent Gmail emails and Beeper messages on demand so you can read them and propose any actionable tasks or calendar events. Call this whenever the user asks you to scan, check, or look through their emails, Gmail, Beeper, or messages.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "past_days": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 30,
                            "description": "Optional number of past days to scan (1-30). Omit to use the user's configured default window."
                        },
                        "sources": {
                            "type": "array",
                            "items": {
                                "type": "string",
                                "enum": ["gmail", "beeper"]
                            },
                            "description": "Optional list of sources to scan (e.g. [\"gmail\"], [\"beeper\"], or both). Omit to scan both Gmail and Beeper."
                        }
                    }
                }
            }
        }),
    ]
}

#[derive(Deserialize)]
struct CreateTaskArgs {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    deadline: String,
    work_time_hours: f64,
    priority: u8,
    enjoyment: u8,
}

#[derive(Deserialize)]
struct CreateEventArgs {
    title: String,
    #[serde(default)]
    category: String,
    start_time: String,
    end_time: String,
    priority: u8,
}

#[derive(Deserialize)]
struct ListEventsArgs {
    start: String,
    end: String,
}

#[derive(Deserialize)]
struct DeleteEventArgs {
    event_id: u64,
}

#[derive(Deserialize)]
struct AddTimeArgs {
    #[serde(default)]
    base_datetime: Option<String>,
    #[serde(default)]
    months: i32,
    #[serde(default)]
    days: i32,
    #[serde(default)]
    hours: i32,
    #[serde(default)]
    minutes: i32,
    #[serde(default)]
    seconds: f64,
}

#[derive(Default, Deserialize)]
struct ScanMessagesArgs {
    #[serde(default)]
    past_days: Option<i32>,
    #[serde(default)]
    sources: Option<Vec<String>>,
}

/// Executes a single tool call requested by the LLM.
/// Returns `(tool_result_json, Option<Proposal>)`.
pub fn execute_tool(
    name: &str,
    raw_args: &str,
    api: &ApiClient,
    user_id: Option<u64>,
    default_past_days: i32,
) -> (String, Option<Proposal>) {
    match name {
        "create_task" => exec_create_task(raw_args),
        "create_calendar_event" => exec_create_event(raw_args),
        "list_calendar_events" => (exec_list_events(raw_args, api, user_id), None),
        "delete_calendar_event" => exec_delete_event(raw_args, api, user_id),
        "add_time" => (exec_add_time(raw_args), None),
        "scan_messages" => {
            let feed = ContextFeed::from_env();
            (exec_scan_messages(raw_args, default_past_days, &feed), None)
        }
        other => (
            json!({ "error": format!("unknown tool '{other}'") }).to_string(),
            None,
        ),
    }
}

fn exec_create_task(raw_args: &str) -> (String, Option<Proposal>) {
    let args: CreateTaskArgs = match serde_json::from_str(raw_args) {
        Ok(a) => a,
        Err(err) => {
            return (
                json!({ "error": format!("invalid create_task arguments: {err}") }).to_string(),
                None,
            );
        }
    };

    let deadline = match parse_llm_datetime(&args.deadline) {
        Ok(dt) => dt,
        Err(err) => return (json!({ "error": err }).to_string(), None),
    };

    let category = if args.category.trim().is_empty() {
        "General".to_string()
    } else {
        args.category.trim().to_string()
    };

    match Task::new(
        0,
        args.title.trim(),
        category,
        deadline,
        args.enjoyment,
        args.priority,
        args.work_time_hours,
    ) {
        Ok(task) => {
            let task = task.with_description(args.description.trim());
            let reply = json!({
                "status": "queued_for_approval",
                "kind": "task",
                "title": task.title,
                "category": task.category,
                "deadline": time::to_rfc3339(&task.deadline),
                "work_time_hours": task.work_time_hours,
                "priority": task.priority.get(),
                "enjoyment": task.enjoyment.get(),
            })
            .to_string();
            (reply, Some(Proposal::Task(task)))
        }
        Err(err) => (
            json!({ "error": format!("task validation failed: {err}") }).to_string(),
            None,
        ),
    }
}

fn exec_create_event(raw_args: &str) -> (String, Option<Proposal>) {
    let args: CreateEventArgs = match serde_json::from_str(raw_args) {
        Ok(a) => a,
        Err(err) => {
            return (
                json!({ "error": format!("invalid create_calendar_event arguments: {err}") })
                    .to_string(),
                None,
            );
        }
    };

    let start = match parse_llm_datetime(&args.start_time) {
        Ok(dt) => dt,
        Err(err) => return (json!({ "error": format!("start_time: {err}") }).to_string(), None),
    };
    let end = match parse_llm_datetime(&args.end_time) {
        Ok(dt) => dt,
        Err(err) => return (json!({ "error": format!("end_time: {err}") }).to_string(), None),
    };

    let category = if args.category.trim().is_empty() {
        "General".to_string()
    } else {
        args.category.trim().to_string()
    };

    match CalendarEvent::new(0, args.title.trim(), category, start, end, args.priority) {
        Ok(ev) => {
            let reply = json!({
                "status": "queued_for_approval",
                "kind": "calendar_event",
                "title": ev.title,
                "category": ev.category,
                "start_time": time::to_rfc3339(&ev.start),
                "end_time": time::to_rfc3339(&ev.end),
                "priority": ev.priority.get(),
            })
            .to_string();
            (reply, Some(Proposal::Event(ev)))
        }
        Err(err) => (
            json!({ "error": format!("event validation failed: {err}") }).to_string(),
            None,
        ),
    }
}

fn exec_list_events(raw_args: &str, api: &ApiClient, user_id: Option<u64>) -> String {
    let Some(uid) = user_id else {
        return json!({ "error": "backend is offline; cannot read calendar events" }).to_string();
    };
    let args: ListEventsArgs = match serde_json::from_str(raw_args) {
        Ok(a) => a,
        Err(err) => {
            return json!({ "error": format!("invalid list_calendar_events arguments: {err}") })
                .to_string();
        }
    };

    let start = match parse_llm_datetime(&args.start) {
        Ok(dt) => dt,
        Err(err) => return json!({ "error": format!("start: {err}") }).to_string(),
    };
    let end = match parse_llm_datetime(&args.end) {
        Ok(dt) => dt,
        Err(err) => return json!({ "error": format!("end: {err}") }).to_string(),
    };

    let events = match api.get_user_events_in_range(uid, &start, &end) {
        Ok(evs) => evs,
        Err(err) => return json!({ "error": format!("failed to load events: {err}") }).to_string(),
    };
    let tasks = api
        .get_user_tasks_in_range(uid, &start, &end)
        .unwrap_or_default();

    let events_json: Vec<Value> = events
        .iter()
        .map(|e| {
            json!({
                "event_id": e.id,
                "title": e.title,
                "category": e.category,
                "start_time": time::to_rfc3339(&e.start),
                "end_time": time::to_rfc3339(&e.end),
                "priority": e.priority.get(),
            })
        })
        .collect();

    let deadlines_json: Vec<Value> = tasks
        .iter()
        .filter(|t| !t.finished)
        .map(|t| {
            json!({
                "task_id": t.id,
                "title": t.title,
                "category": t.category,
                "deadline": time::to_rfc3339(&t.deadline),
                "work_time_hours": t.work_time_hours,
            })
        })
        .collect();

    json!({
        "calendar_events": events_json,
        "task_deadlines": deadlines_json,
    })
    .to_string()
}

fn exec_delete_event(
    raw_args: &str,
    api: &ApiClient,
    user_id: Option<u64>,
) -> (String, Option<Proposal>) {
    let Some(uid) = user_id else {
        return (
            json!({ "error": "backend is offline; cannot look up event to delete" }).to_string(),
            None,
        );
    };
    let args: DeleteEventArgs = match serde_json::from_str(raw_args) {
        Ok(a) => a,
        Err(err) => {
            return (
                json!({ "error": format!("invalid delete_calendar_event arguments: {err}") })
                    .to_string(),
                None,
            );
        }
    };

    match api.get_event(uid, args.event_id) {
        Ok(event) => {
            let reply = json!({
                "status": "queued_for_approval",
                "kind": "delete_calendar_event",
                "event_id": event.id,
                "title": event.title,
                "start_time": time::to_rfc3339(&event.start),
                "end_time": time::to_rfc3339(&event.end),
            })
            .to_string();
            (
                reply,
                Some(Proposal::DeleteEvent {
                    proposal_id: 0,
                    event,
                }),
            )
        }
        Err(err) => (
            json!({ "error": format!("could not find event {}: {err}", args.event_id) })
                .to_string(),
            None,
        ),
    }
}

fn exec_add_time(raw_args: &str) -> String {
    let args: AddTimeArgs = match serde_json::from_str(raw_args) {
        Ok(a) => a,
        Err(err) => {
            return json!({ "error": format!("invalid add_time arguments: {err}") }).to_string();
        }
    };

    if !args.seconds.is_finite() {
        return json!({ "error": "seconds must be a finite number" }).to_string();
    }

    let base = match args
        .base_datetime
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => match parse_llm_datetime(raw) {
            Ok(dt) => dt,
            Err(err) => return json!({ "error": format!("base_datetime: {err}") }).to_string(),
        },
        None => match glib::DateTime::now_local() {
            Ok(dt) => dt,
            Err(err) => return json!({ "error": format!("system clock error: {err}") }).to_string(),
        },
    };

    let result = match base.add_full(0, args.months, args.days, args.hours, args.minutes, args.seconds)
    {
        Ok(dt) => dt,
        Err(err) => {
            return json!({ "error": format!("date calculation overflow/error: {err}") })
                .to_string();
        }
    };

    let weekday = result
        .format("%A")
        .map(|s| s.to_string())
        .unwrap_or_default();
    let readable = result
        .format("%A, %B %-d, %Y at %H:%M:%S (%z)")
        .map(|s| s.to_string())
        .unwrap_or_default();

    json!({
        "base_datetime": time::to_rfc3339(&base),
        "result_datetime": time::to_rfc3339(&result),
        "weekday": weekday,
        "readable": readable,
    })
    .to_string()
}

fn exec_scan_messages(raw_args: &str, default_past_days: i32, feed: &ContextFeed) -> String {
    let args: ScanMessagesArgs = if raw_args.trim().is_empty() {
        ScanMessagesArgs::default()
    } else {
        match serde_json::from_str(raw_args) {
            Ok(a) => a,
            Err(err) => {
                return json!({ "error": format!("invalid scan_messages arguments: {err}") })
                    .to_string();
            }
        }
    };

    let past_days = args.past_days.unwrap_or(default_past_days).clamp(1, 30);
    let scan = feed.fetch_messages(past_days, args.sources.as_deref());

    json!({
        "past_days": scan.past_days,
        "scanned_sources": scan.scanned_sources,
        "unconfigured_sources": scan.unconfigured_sources,
        "warnings": scan.warnings,
        "message_count": scan.messages.len(),
        "messages": scan.messages,
    })
    .to_string()
}

/// Parses an RFC 3339 timestamp OR a timezone-less ISO 8601 local timestamp
/// (e.g. `2026-12-26T14:30:00`) using the system's local timezone.
pub fn parse_llm_datetime(raw: &str) -> Result<glib::DateTime, String> {
    let trimmed = raw.trim();
    if let Ok(dt) = time::from_rfc3339(trimmed) {
        return Ok(dt);
    }
    let local_tz = glib::TimeZone::local();
    if let Ok(dt) = glib::DateTime::from_iso8601(trimmed, Some(&local_tz)) {
        return Ok(dt);
    }
    // Handle date-only strings like "2026-12-26" -> 23:59 local
    if trimmed.len() == 10 && trimmed.chars().filter(|&c| c == '-').count() == 2 {
        let with_time = format!("{trimmed}T23:59:00");
        if let Ok(dt) = glib::DateTime::from_iso8601(&with_time, Some(&local_tz)) {
            return Ok(dt);
        }
    }
    Err(format!("invalid ISO 8601 / RFC 3339 datetime '{trimmed}'"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{ContextItem, ContextSource, ContextSourceKind};

    struct FakeSource {
        name: &'static str,
        configured: bool,
        items: Vec<ContextItem>,
    }

    impl ContextSource for FakeSource {
        fn name(&self) -> &'static str {
            self.name
        }

        fn is_configured(&self) -> bool {
            self.configured
        }

        fn fetch_since(&self, _since_unix: i64) -> Result<Vec<ContextItem>, String> {
            Ok(self.items.clone())
        }
    }

    #[test]
    fn create_task_tool_validates_and_builds_proposal() {
        let args = json!({
            "title": "Write report",
            "category": "School",
            "deadline": "2026-12-28T23:59:00Z",
            "work_time_hours": 2.5,
            "priority": 9,
            "enjoyment": 4
        })
        .to_string();

        let (res, proposal) = execute_tool(
            "create_task",
            &args,
            &ApiClient::new("http://127.0.0.1:1"),
            None,
            3,
        );
        assert!(res.contains("queued_for_approval"));
        match proposal.expect("proposal produced") {
            Proposal::Task(t) => {
                assert_eq!(t.title, "Write report");
                assert_eq!(t.work_time_hours, 2.5);
                assert_eq!(t.priority.get(), 9);
                assert_eq!(t.enjoyment.get(), 4);
            }
            _ => panic!("expected Proposal::Task"),
        }
    }

    #[test]
    fn create_event_tool_accepts_local_iso8601() {
        let args = json!({
            "title": "Night out with friends",
            "category": "Social",
            "start_time": "2026-12-26T21:00:00",
            "end_time": "2026-12-27T02:00:00",
            "priority": 1
        })
        .to_string();

        let (res, proposal) = execute_tool(
            "create_calendar_event",
            &args,
            &ApiClient::new("http://127.0.0.1:1"),
            None,
            3,
        );
        assert!(res.contains("queued_for_approval"));
        match proposal.expect("proposal produced") {
            Proposal::Event(ev) => {
                assert_eq!(ev.title, "Night out with friends");
                assert_eq!(ev.priority.get(), 1);
            }
            _ => panic!("expected Proposal::Event"),
        }
    }

    #[test]
    fn add_time_tool_handles_months_days_hours_minutes_seconds() {
        let args = json!({
            "base_datetime": "2026-12-24T21:52:00Z",
            "months": 1,
            "days": 10,
            "hours": 3,
            "minutes": 15,
            "seconds": 30
        })
        .to_string();

        let (res, proposal) = execute_tool(
            "add_time",
            &args,
            &ApiClient::new("http://127.0.0.1:1"),
            None,
            3,
        );
        assert!(proposal.is_none());
        let val: Value = serde_json::from_str(&res).expect("valid json");
        let result_str = val["result_datetime"].as_str().expect("result_datetime");
        let parsed = time::from_rfc3339(result_str).expect("valid RFC3339");
        let expected = time::from_rfc3339("2027-02-04T01:07:30Z").expect("expected");
        assert_eq!(parsed.to_unix(), expected.to_unix());
        // Strict RFC 3339 offset (either Z or ±HH:MM, never bare ±HH)
        assert!(
            result_str.ends_with('Z') || result_str.len() >= 25 && result_str.as_bytes()[result_str.len() - 3] == b':',
            "expected strict RFC3339 offset in {result_str}"
        );
    }

    #[test]
    fn add_time_tool_defaults_to_now_and_supports_negative_offsets() {
        let (res, proposal) = execute_tool(
            "add_time",
            r#"{"days": -2, "hours": 4}"#,
            &ApiClient::new("http://127.0.0.1:1"),
            None,
            3,
        );
        assert!(proposal.is_none());
        let val: Value = serde_json::from_str(&res).expect("valid json");
        assert!(val["result_datetime"].as_str().is_some());
        assert!(val["base_datetime"].as_str().is_some());
    }

    #[test]
    fn scan_messages_tool_filters_sources_and_defaults_window() {
        let feed = ContextFeed::with_sources(vec![
            Box::new(FakeSource {
                name: "Beeper",
                configured: true,
                items: vec![ContextItem {
                    id: "b1".into(),
                    source: ContextSourceKind::Beeper,
                    channel: "WhatsApp · Alice".into(),
                    sender: "Alice".into(),
                    timestamp: "2026-12-25T10:00:00Z".into(),
                    subject: None,
                    body: "Dinner tomorrow at 7pm?".into(),
                    metadata: None,
                }],
            }),
            Box::new(FakeSource {
                name: "Gmail",
                configured: true,
                items: vec![ContextItem {
                    id: "g1".into(),
                    source: ContextSourceKind::Gmail,
                    channel: "Gmail".into(),
                    sender: "Prof".into(),
                    timestamp: "2026-12-25T12:00:00Z".into(),
                    subject: Some("Lab 4 due Friday".into()),
                    body: "Submit by Friday 23:59, expect ~2 hours.".into(),
                    metadata: None,
                }],
            }),
        ]);

        // Empty args -> scans both sources using default_past_days = 3
        let all_res: Value =
            serde_json::from_str(&exec_scan_messages("{}", 3, &feed)).expect("valid json");
        assert_eq!(all_res["past_days"], 3);
        assert_eq!(all_res["message_count"], 2);
        assert_eq!(all_res["scanned_sources"], json!(["Beeper", "Gmail"]));

        // Filtered to gmail only + custom past_days = 7
        let gmail_res: Value = serde_json::from_str(&exec_scan_messages(
            r#"{"past_days": 7, "sources": ["gmail"]}"#,
            3,
            &feed,
        ))
        .expect("valid json");
        assert_eq!(gmail_res["past_days"], 7);
        assert_eq!(gmail_res["message_count"], 1);
        assert_eq!(gmail_res["scanned_sources"], json!(["Gmail"]));
        assert_eq!(gmail_res["messages"][0]["id"], "g1");
    }
}
