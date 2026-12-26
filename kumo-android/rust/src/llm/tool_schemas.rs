use serde_json::{Value, json};

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "create_task",
                "description": "Queue a new task proposal in the user's Pending Queue. Only call when deadline and work_time_hours were explicitly provided by the user.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "description": { "type": "string" },
                        "category": { "type": "string" },
                        "deadline": { "type": "string", "description": "RFC3339 timestamp with timezone offset" },
                        "work_time_hours": { "type": "number", "description": "Positive estimated hours of work" },
                        "priority": { "type": "integer", "minimum": 1, "maximum": 10 },
                        "enjoyment": { "type": "integer", "minimum": 1, "maximum": 10 }
                    },
                    "required": ["title", "deadline", "work_time_hours", "priority", "enjoyment"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_calendar_event",
                "description": "Queue a new calendar event proposal in the user's Pending Queue. start_time must be explicitly specified by the user.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "category": { "type": "string" },
                        "start_time": { "type": "string", "description": "RFC3339 timestamp with timezone offset" },
                        "end_time": { "type": "string", "description": "RFC3339 timestamp >= start_time" },
                        "priority": { "type": "integer", "minimum": 1, "maximum": 3 }
                    },
                    "required": ["title", "start_time", "end_time", "priority"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_calendar_events",
                "description": "Read calendar events and unfinished task deadlines within an RFC3339 time window.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "start": { "type": "string", "description": "RFC3339 start timestamp" },
                        "end": { "type": "string", "description": "RFC3339 end timestamp" }
                    },
                    "required": ["start", "end"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "delete_calendar_event",
                "description": "Queue a proposal to delete an existing calendar event by its exact event_id (call list_calendar_events first).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "event_id": { "type": "integer" }
                    },
                    "required": ["event_id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "add_time",
                "description": "Exact calendar arithmetic helper. Always use this instead of mental date/time math.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "base_datetime": { "type": "string", "description": "Optional RFC3339 base timestamp (defaults to current local time)" },
                        "months": { "type": "integer" },
                        "days": { "type": "integer" },
                        "hours": { "type": "number" },
                        "minutes": { "type": "number" },
                        "seconds": { "type": "number" }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "scan_messages",
                "description": "Scan recent Gmail messages on demand for tasks or events.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "past_days": { "type": "integer", "minimum": 1, "maximum": 30 },
                        "sources": {
                            "type": "array",
                            "items": { "type": "string", "enum": ["gmail", "beeper"] }
                        }
                    }
                }
            }
        }),
    ]
}
