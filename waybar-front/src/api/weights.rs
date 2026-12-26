//! Per-user routing & priority weights API (`/api/users/{userID}/weights`).

use serde::{Deserialize, Serialize};

use crate::api::client::{ApiClient, ApiError};

/// Mirrors `backend/internal/model/weights.go` (`model.UserWeights`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserWeights {
    #[allow(dead_code)]
    #[serde(default, skip_serializing)]
    pub user_id: u64,
    pub importance_weight: f64,
    pub time_of_work_weight: f64,
    pub deadline_weight: f64,
    pub thresh_work: f64,
    pub importance_exponent: f64,
    pub pressure_component: f64,
    pub deadline_buffer: f64,
    pub enjoyment_weight: f64,
    pub slack_deadline_weight: f64,
    pub deadline_cap: f64,
}

impl Default for UserWeights {
    fn default() -> Self {
        Self {
            user_id: 0,
            importance_weight: 1.0,
            time_of_work_weight: 1.0,
            deadline_weight: 0.25,
            thresh_work: 0.0,
            importance_exponent: 1.5,
            pressure_component: 1.2,
            deadline_buffer: 1.0,
            enjoyment_weight: 1.2,
            slack_deadline_weight: 3.0,
            deadline_cap: 168.0,
        }
    }
}

impl ApiClient {
    #[allow(dead_code)]
    pub fn get_user_weights(&self, user_id: u64) -> Result<UserWeights, ApiError> {
        self.get_json(&format!("/api/users/{user_id}/weights"))
    }

    pub fn update_user_weights(
        &self,
        user_id: u64,
        weights: &UserWeights,
    ) -> Result<UserWeights, ApiError> {
        self.put_json(&format!("/api/users/{user_id}/weights"), weights)
    }

    pub fn reset_user_weights(&self, user_id: u64) -> Result<UserWeights, ApiError> {
        self.delete_json(&format!("/api/users/{user_id}/weights"))
    }
}
