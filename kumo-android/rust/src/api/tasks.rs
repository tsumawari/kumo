//! Task API endpoints (`/api/users/{userID}/tasks`) mirroring all backend actions.

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

use super::{ApiClient, ApiError, encode_query_value};
use crate::model::{Task, format_rfc3339, parse_rfc3339};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CreateTaskRequest {
    pub title: String,
    pub description: String,
    pub category: String,
    pub deadline: String,
    pub enjoyment: u8,
    pub priority: u8,
    pub work_time_hours: f64,
}

impl From<&Task> for CreateTaskRequest {
    fn from(t: &Task) -> Self {
        Self {
            title: t.title.clone(),
            description: t.description.clone(),
            category: t.category.clone(),
            deadline: format_rfc3339(&t.deadline),
            enjoyment: t.enjoyment.get(),
            priority: t.priority.get(),
            work_time_hours: t.work_time_hours,
        }
    }
}

/// Partial update payload allowing any subset of a Task's attributes to be edited.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TaskPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enjoyment: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_time_hours: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct TaskDto {
    id: u64,
    user_id: u64,
    title: String,
    #[serde(default)]
    description: String,
    category: String,
    deadline: String,
    enjoyment: u8,
    priority: u8,
    work_time_hours: f64,
    finished: bool,
}

impl TryFrom<TaskDto> for Task {
    type Error = ApiError;

    fn try_from(dto: TaskDto) -> Result<Self, Self::Error> {
        let deadline = parse_rfc3339(&dto.deadline).map_err(ApiError::Decode)?;
        Task::for_user(
            dto.id,
            dto.user_id,
            dto.title,
            dto.category,
            deadline,
            dto.enjoyment,
            dto.priority,
            dto.work_time_hours,
            dto.finished,
        )
        .map(|t| t.with_description(dto.description))
        .map_err(|e| ApiError::InvalidDomain(e.to_string()))
    }
}

#[allow(dead_code)]
impl ApiClient {
    /// Fetches all tasks belonging to `user_id`.
    pub fn get_user_tasks(&self, user_id: u64) -> Result<Vec<Task>, ApiError> {
        let dtos: Vec<TaskDto> = self.get_json(&format!("/api/users/{user_id}/tasks"))?;
        dtos.into_iter().map(Task::try_from).collect()
    }

    /// Fetches tasks belonging to `user_id` whose deadline or creation falls within `[from, to]`.
    pub fn get_user_tasks_in_range(
        &self,
        user_id: u64,
        from: &DateTime<FixedOffset>,
        to: &DateTime<FixedOffset>,
    ) -> Result<Vec<Task>, ApiError> {
        let from_s = format_rfc3339(from);
        let to_s = format_rfc3339(to);
        let query = format!(
            "from={}&to={}",
            encode_query_value(&from_s),
            encode_query_value(&to_s)
        );
        let dtos: Vec<TaskDto> =
            self.get_json(&format!("/api/users/{user_id}/tasks?{query}"))?;
        dtos.into_iter().map(Task::try_from).collect()
    }

    /// Fetches a single task owned by `user_id`.
    pub fn get_task(&self, user_id: u64, task_id: u64) -> Result<Task, ApiError> {
        let dto: TaskDto = self.get_json(&format!("/api/users/{user_id}/tasks/{task_id}"))?;
        Task::try_from(dto)
    }

    /// Creates a new unfinished task (`finished = false`) for `user_id`.
    pub fn add_task(&self, user_id: u64, req: &CreateTaskRequest) -> Result<Task, ApiError> {
        let dto: TaskDto = self.post_json(&format!("/api/users/{user_id}/tasks"), req)?;
        Task::try_from(dto)
    }

    /// Deletes a task belonging to `user_id`.
    pub fn delete_task(&self, user_id: u64, task_id: u64) -> Result<(), ApiError> {
        self.delete_empty(&format!("/api/users/{user_id}/tasks/{task_id}"))
    }

    /// Edits any combination of attributes on a user's task.
    pub fn update_task(
        &self,
        user_id: u64,
        task_id: u64,
        patch: &TaskPatch,
    ) -> Result<Task, ApiError> {
        let dto: TaskDto =
            self.patch_json(&format!("/api/users/{user_id}/tasks/{task_id}"), patch)?;
        Task::try_from(dto)
    }

    // Single-attribute DRY wrappers over `update_task`

    pub fn update_task_title(
        &self,
        user_id: u64,
        task_id: u64,
        title: impl Into<String>,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                title: Some(title.into()),
                ..Default::default()
            },
        )
    }

    pub fn update_task_category(
        &self,
        user_id: u64,
        task_id: u64,
        category: impl Into<String>,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                category: Some(category.into()),
                ..Default::default()
            },
        )
    }

    pub fn update_task_deadline(
        &self,
        user_id: u64,
        task_id: u64,
        deadline: &DateTime<FixedOffset>,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                deadline: Some(format_rfc3339(deadline)),
                ..Default::default()
            },
        )
    }

    pub fn update_task_enjoyment(
        &self,
        user_id: u64,
        task_id: u64,
        enjoyment: u8,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                enjoyment: Some(enjoyment),
                ..Default::default()
            },
        )
    }

    pub fn update_task_priority(
        &self,
        user_id: u64,
        task_id: u64,
        priority: u8,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                priority: Some(priority),
                ..Default::default()
            },
        )
    }

    pub fn update_task_work_time(
        &self,
        user_id: u64,
        task_id: u64,
        work_time_hours: f64,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                work_time_hours: Some(work_time_hours),
                ..Default::default()
            },
        )
    }

    pub fn update_task_finished(
        &self,
        user_id: u64,
        task_id: u64,
        finished: bool,
    ) -> Result<Task, ApiError> {
        self.update_task(
            user_id,
            task_id,
            &TaskPatch {
                finished: Some(finished),
                ..Default::default()
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn task_dto_round_trip() {
        let deadline = chrono::FixedOffset::east_opt(0)
            .unwrap()
            .with_ymd_and_hms(2024, 5, 1, 12, 0, 0)
            .unwrap();
        let raw = serde_json::json!({
            "id": 7u64,
            "user_id": 3u64,
            "title": "Ship it",
            "description": "notes",
            "category": "Work",
            "deadline": format_rfc3339(&deadline),
            "enjoyment": 4u8,
            "priority": 5u8,
            "work_time_hours": 2.5f64,
            "finished": false,
        });
        let task = Task::try_from(serde_json::from_value::<TaskDto>(raw).unwrap()).unwrap();
        let req = serde_json::to_value(CreateTaskRequest::from(&task)).unwrap();
        assert_eq!(req["title"], "Ship it");
        assert_eq!(req["deadline"], format_rfc3339(&deadline));
        assert_eq!(req["work_time_hours"], 2.5);

        let patch = serde_json::to_value(TaskPatch {
            title: Some("Renamed".into()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(patch.as_object().unwrap().len(), 1);
        assert_eq!(patch["title"], "Renamed");
    }
}
