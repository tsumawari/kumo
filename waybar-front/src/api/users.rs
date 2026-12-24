//! User API endpoints (`/api/users`).

use serde::{Deserialize, Serialize};

use crate::api::client::{ApiClient, ApiError};
use crate::model::User;

#[derive(Debug, Clone, Serialize)]
pub struct CreateUserRequest {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
struct UserDto {
    id: u64,
    name: String,
    email: String,
}

impl From<UserDto> for User {
    fn from(dto: UserDto) -> Self {
        Self {
            id: dto.id,
            name: dto.name,
            email: dto.email,
        }
    }
}

impl ApiClient {
    pub fn create_user(&self, name: &str, email: &str) -> Result<User, ApiError> {
        let req = CreateUserRequest {
            name: name.to_string(),
            email: email.to_string(),
        };
        let dto: UserDto = self.post_json("/api/users", &req)?;
        Ok(dto.into())
    }

    pub fn get_user(&self, user_id: u64) -> Result<User, ApiError> {
        let dto: UserDto = self.get_json(&format!("/api/users/{user_id}"))?;
        Ok(dto.into())
    }

    pub fn list_users(&self) -> Result<Vec<User>, ApiError> {
        let dtos: Vec<UserDto> = self.get_json("/api/users")?;
        Ok(dtos.into_iter().map(Into::into).collect())
    }

    #[allow(dead_code)]
    pub fn delete_user(&self, user_id: u64) -> Result<(), ApiError> {
        self.delete_empty(&format!("/api/users/{user_id}"))
    }

    /// Resolves the active local user: uses `KUMO_USER_ID` if set, otherwise
    /// returns the first existing user or creates a default local Kumo user.
    pub fn ensure_default_user(&self) -> Result<User, ApiError> {
        if let Ok(raw) = std::env::var("KUMO_USER_ID") {
            if let Ok(id) = raw.trim().parse::<u64>() {
                return self.get_user(id);
            }
        }
        let users = self.list_users()?;
        if let Some(first) = users.into_iter().next() {
            return Ok(first);
        }
        let name = std::env::var("USER").unwrap_or_else(|_| "Kumo User".to_string());
        let email = format!("{name}@kumo.local");
        self.create_user(&name, &email)
    }
}
