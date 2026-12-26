//! Calendar event API endpoints (`/api/users/{userID}/events`) mirroring all backend actions.

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

use super::{ApiClient, ApiError, encode_query_value};
use crate::model::{CalendarEvent, format_rfc3339, parse_rfc3339};

#[derive(Debug, Clone, Serialize)]
pub struct CreateEventRequest {
    pub title: String,
    pub category: String,
    pub start_time: String,
    pub end_time: String,
    pub priority: u8,
}

impl From<&CalendarEvent> for CreateEventRequest {
    fn from(e: &CalendarEvent) -> Self {
        Self {
            title: e.title.clone(),
            category: e.category.clone(),
            start_time: format_rfc3339(&e.start),
            end_time: format_rfc3339(&e.end),
            priority: e.priority.get(),
        }
    }
}

/// Partial update payload allowing any subset of a CalendarEvent's attributes to be edited.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EventPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EventDto {
    id: u64,
    user_id: u64,
    title: String,
    category: String,
    start_time: String,
    end_time: String,
    priority: u8,
}

impl TryFrom<EventDto> for CalendarEvent {
    type Error = ApiError;

    fn try_from(dto: EventDto) -> Result<Self, Self::Error> {
        let start = parse_rfc3339(&dto.start_time).map_err(ApiError::Decode)?;
        let end = parse_rfc3339(&dto.end_time).map_err(ApiError::Decode)?;
        CalendarEvent::for_user(
            dto.id,
            dto.user_id,
            dto.title,
            dto.category,
            start,
            end,
            dto.priority,
        )
        .map_err(|e| ApiError::InvalidDomain(e.to_string()))
    }
}

impl ApiClient {
    /// Fetches all calendar events belonging to `user_id`.
    pub fn get_user_events(&self, user_id: u64) -> Result<Vec<CalendarEvent>, ApiError> {
        let dtos: Vec<EventDto> = self.get_json(&format!("/api/users/{user_id}/events"))?;
        dtos.into_iter().map(CalendarEvent::try_from).collect()
    }

    /// Fetches calendar events belonging to `user_id` overlapping `[from, to]`.
    pub fn get_user_events_in_range(
        &self,
        user_id: u64,
        from: &DateTime<FixedOffset>,
        to: &DateTime<FixedOffset>,
    ) -> Result<Vec<CalendarEvent>, ApiError> {
        let path = format!("/api/users/{user_id}/events");
        let query = format!(
            "?from={}&to={}",
            encode_query_value(&format_rfc3339(from)),
            encode_query_value(&format_rfc3339(to))
        );
        let dtos: Vec<EventDto> = self.get_json(&format!("{path}{query}"))?;
        dtos.into_iter().map(CalendarEvent::try_from).collect()
    }

    /// Fetches a single calendar event owned by `user_id`.
    pub fn get_event(&self, user_id: u64, event_id: u64) -> Result<CalendarEvent, ApiError> {
        let dto: EventDto = self.get_json(&format!("/api/users/{user_id}/events/{event_id}"))?;
        CalendarEvent::try_from(dto)
    }

    /// Creates a new calendar event owned by `user_id`.
    pub fn add_event(
        &self,
        user_id: u64,
        req: &CreateEventRequest,
    ) -> Result<CalendarEvent, ApiError> {
        let dto: EventDto = self.post_json(&format!("/api/users/{user_id}/events"), req)?;
        CalendarEvent::try_from(dto)
    }

    /// Deletes a calendar event belonging to `user_id`.
    pub fn delete_event(&self, user_id: u64, event_id: u64) -> Result<(), ApiError> {
        self.delete_empty(&format!("/api/users/{user_id}/events/{event_id}"))
    }

    /// Edits any combination of attributes on a user's calendar event.
    pub fn update_event(
        &self,
        user_id: u64,
        event_id: u64,
        patch: &EventPatch,
    ) -> Result<CalendarEvent, ApiError> {
        let dto: EventDto =
            self.patch_json(&format!("/api/users/{user_id}/events/{event_id}"), patch)?;
        CalendarEvent::try_from(dto)
    }

    // Single-attribute DRY wrappers over `update_event`

    pub fn update_event_title(
        &self,
        user_id: u64,
        event_id: u64,
        title: impl Into<String>,
    ) -> Result<CalendarEvent, ApiError> {
        self.update_event(
            user_id,
            event_id,
            &EventPatch {
                title: Some(title.into()),
                ..Default::default()
            },
        )
    }

    pub fn update_event_category(
        &self,
        user_id: u64,
        event_id: u64,
        category: impl Into<String>,
    ) -> Result<CalendarEvent, ApiError> {
        self.update_event(
            user_id,
            event_id,
            &EventPatch {
                category: Some(category.into()),
                ..Default::default()
            },
        )
    }

    pub fn update_event_start(
        &self,
        user_id: u64,
        event_id: u64,
        start: &DateTime<FixedOffset>,
    ) -> Result<CalendarEvent, ApiError> {
        self.update_event(
            user_id,
            event_id,
            &EventPatch {
                start_time: Some(format_rfc3339(start)),
                ..Default::default()
            },
        )
    }

    pub fn update_event_end(
        &self,
        user_id: u64,
        event_id: u64,
        end: &DateTime<FixedOffset>,
    ) -> Result<CalendarEvent, ApiError> {
        self.update_event(
            user_id,
            event_id,
            &EventPatch {
                end_time: Some(format_rfc3339(end)),
                ..Default::default()
            },
        )
    }

    pub fn update_event_priority(
        &self,
        user_id: u64,
        event_id: u64,
        priority: u8,
    ) -> Result<CalendarEvent, ApiError> {
        self.update_event(
            user_id,
            event_id,
            &EventPatch {
                priority: Some(priority),
                ..Default::default()
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_dto_round_trips() {
        let raw = r#"{"id":11,"user_id":7,"title":"Standup","category":"work","start_time":"2024-05-01T09:00:00+02:00","end_time":"2024-05-01T10:00:00+02:00","priority":3}"#;
        let dto: EventDto = serde_json::from_str(raw).unwrap();
        let event = CalendarEvent::try_from(dto).unwrap();
        let req = CreateEventRequest::from(&event);
        assert_eq!(req.title, "Standup");
        assert_eq!(req.start_time, "2024-05-01T09:00:00+02:00");
        assert_eq!(req.end_time, "2024-05-01T10:00:00+02:00");
        assert_eq!(req.priority, 3);
        let patch = EventPatch {
            title: Some("Renamed".into()),
            ..Default::default()
        };
        assert_eq!(serde_json::to_string(&patch).unwrap(), r#"{"title":"Renamed"}"#);
    }
}
