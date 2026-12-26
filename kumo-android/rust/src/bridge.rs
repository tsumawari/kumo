//! Host-testable JSON bridge backing Android JNI calls (`jni_bridge.rs`).
//! Every function returns a JSON envelope: `{"ok": true, "data": ...}` or `{"ok": false, "error": "..."}`.

use crate::api::events::CreateEventRequest;
use crate::api::tasks::CreateTaskRequest;
use crate::api::ApiClient;
use crate::context::GmailCredentials;
use crate::llm::agent::{build_system_prompt, parse_inline_tool_calls, run_remote_turn};
use crate::llm::gguf_engine::{self, GgufConfig, run_gguf_turn};
use crate::llm::openai_client::{ChatTurnMessage, RemoteLlmClient};
use crate::llm::tools::{execute_tool, tool_definitions};
use crate::llm::MobileLlmBackend;
use crate::model::{
    CalendarEvent, PeriodCursor, Proposal, ScheduleView, SettingsPatch, Task, User, UserProfile,
    UserWeights, project_schedule,
};
use crate::pdf::ParsedPdf;
use serde::{Deserialize, Serialize};
use serde_json::json;

fn ok_json<T: Serialize>(data: T) -> String {
    json!({ "ok": true, "data": data }).to_string()
}

fn err_json(msg: impl Into<String>) -> String {
    json!({ "ok": false, "error": msg.into() }).to_string()
}

#[derive(Serialize)]
struct WorkspaceSnapshot {
    healthy: bool,
    user: User,
    tasks: Vec<Task>,
    events: Vec<CalendarEvent>,
    weights: UserWeights,
    profile: UserProfile,
}

pub fn check_health_json(backend_url: &str) -> String {
    let api = ApiClient::new(backend_url);
    ok_json(json!({ "healthy": api.is_healthy() }))
}

pub fn load_workspace_json(backend_url: &str) -> String {
    let api = ApiClient::new(backend_url);
    if !api.is_healthy() {
        return err_json(format!("Backend unreachable at {}", api.base_url()));
    }
    let user = match api.ensure_default_user() {
        Ok(u) => u,
        Err(e) => return err_json(e.to_string()),
    };
    let tasks = match api.get_user_tasks(user.id) {
        Ok(t) => t,
        Err(e) => return err_json(e.to_string()),
    };
    let events = match api.get_user_events(user.id) {
        Ok(ev) => ev,
        Err(e) => return err_json(e.to_string()),
    };
    let (weights, profile) = match api.get_user_settings(user.id) {
        Ok(s) => (s.to_weights(), s.to_profile()),
        Err(_) => (
            api.get_user_weights(user.id).unwrap_or_default(),
            UserProfile::default(),
        ),
    };

    ok_json(WorkspaceSnapshot {
        healthy: true,
        user,
        tasks,
        events,
        weights,
        profile,
    })
}

#[derive(Deserialize)]
struct ProjectScheduleReq {
    events: Vec<CalendarEvent>,
    tasks: Vec<Task>,
    view: ScheduleView,
    offset: i32,
}

pub fn project_schedule_json(req_json: &str) -> String {
    let req: ProjectScheduleReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid schedule projection request: {e}")),
    };
    let spec = project_schedule(
        &req.events,
        &req.tasks,
        req.view,
        PeriodCursor { offset: req.offset },
    );
    ok_json(spec)
}

#[derive(Deserialize)]
struct AcceptProposalReq {
    backend_url: String,
    user_id: u64,
    proposal: Proposal,
}

pub fn accept_proposal_json(req_json: &str) -> String {
    let req: AcceptProposalReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid proposal payload: {e}")),
    };
    let api = ApiClient::new(&req.backend_url);
    match req.proposal {
        Proposal::Task { task, .. } => {
            let create = CreateTaskRequest::from(&task);
            match api.add_task(req.user_id, &create) {
                Ok(saved) => ok_json(json!({ "kind": "task", "task": saved })),
                Err(e) => err_json(e.to_string()),
            }
        }
        Proposal::Event { event, .. } => {
            let create = CreateEventRequest::from(&event);
            match api.add_event(req.user_id, &create) {
                Ok(saved) => ok_json(json!({ "kind": "event", "event": saved })),
                Err(e) => err_json(e.to_string()),
            }
        }
        Proposal::DeleteEvent { event, .. } => match api.delete_event(req.user_id, event.id()) {
            Ok(()) => ok_json(json!({ "kind": "delete_event", "event_id": event.id() })),
            Err(e) => err_json(e.to_string()),
        },
    }
}

#[derive(Deserialize)]
struct WeightsReq {
    backend_url: String,
    user_id: u64,
    weights: Option<UserWeights>,
}

pub fn update_weights_json(req_json: &str) -> String {
    let req: WeightsReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid weights request: {e}")),
    };
    let Some(weights) = req.weights else {
        return err_json("missing weights object");
    };
    let api = ApiClient::new(&req.backend_url);
    match api.update_user_weights(req.user_id, &weights) {
        Ok(saved) => ok_json(saved),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn reset_weights_json(req_json: &str) -> String {
    let req: WeightsReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid reset weights request: {e}")),
    };
    let api = ApiClient::new(&req.backend_url);
    match api.reset_user_weights(req.user_id) {
        Ok(saved) => ok_json(saved),
        Err(e) => err_json(e.to_string()),
    }
}

#[derive(Deserialize)]
struct SaveProfileReq {
    backend_url: String,
    user_id: u64,
    profile: UserProfile,
}

pub fn save_profile_settings_json(req_json: &str) -> String {
    let req: SaveProfileReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid save profile request: {e}")),
    };
    let api = ApiClient::new(&req.backend_url);
    let patch = SettingsPatch::from(&req.profile);
    match api.patch_user_settings(req.user_id, &patch) {
        Ok(saved) => ok_json(saved.to_profile()),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn extract_pdf_bytes_json(file_name: &str, bytes: &[u8]) -> String {
    match ParsedPdf::from_bytes(file_name, bytes) {
        Ok(pdf) => ok_json(json!({
            "file_name": pdf.file_name,
            "text": pdf.text,
            "truncated": pdf.truncated,
            "llm_context": pdf.to_llm_context(),
        })),
        Err(e) => err_json(e),
    }
}

#[derive(Deserialize)]
struct PromptReq {
    profile: UserProfile,
    existing_tasks: Vec<Task>,
    existing_events: Vec<CalendarEvent>,
    #[serde(default)]
    attached_pdfs: Vec<String>,
    #[serde(default)]
    include_text_tool_instructions: bool,
}

pub fn build_system_prompt_json(req_json: &str) -> String {
    let req: PromptReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid system prompt request: {e}")),
    };
    let prompt = build_system_prompt(
        &req.profile,
        &req.existing_tasks,
        &req.existing_events,
        &req.attached_pdfs,
        req.include_text_tool_instructions,
    );
    ok_json(json!({
        "system_prompt": prompt,
        "tool_schemas": tool_definitions(),
    }))
}

#[derive(Deserialize, Default)]
struct GmailDto {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    client_secret: String,
}

impl From<GmailDto> for GmailCredentials {
    fn from(d: GmailDto) -> Self {
        Self {
            access_token: d.access_token,
            refresh_token: d.refresh_token,
            client_id: d.client_id,
            client_secret: d.client_secret,
        }
    }
}

#[derive(Deserialize)]
struct ExecToolReq {
    backend_url: String,
    user_id: u64,
    tool_name: String,
    arguments_json: String,
    #[serde(default)]
    gmail: GmailDto,
}

pub fn execute_tool_json(req_json: &str) -> String {
    let req: ExecToolReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid execute_tool request: {e}")),
    };
    let api = ApiClient::new(&req.backend_url);
    let gmail: GmailCredentials = req.gmail.into();
    let outcome = execute_tool(&req.tool_name, &req.arguments_json, &api, req.user_id, &gmail);
    ok_json(json!({
        "output_json": outcome.output_json,
        "proposal": outcome.proposal,
    }))
}

pub fn parse_inline_tools_json(raw_text: &str) -> String {
    let (visible, calls) = parse_inline_tool_calls(raw_text);
    ok_json(json!({
        "visible_text": visible,
        "tool_calls": calls,
    }))
}

#[derive(Deserialize)]
struct ChatTurnReq {
    mode: MobileLlmBackend,
    backend_url: String,
    user_id: u64,
    #[serde(default)]
    remote_base_url: String,
    #[serde(default)]
    remote_model: String,
    #[serde(default)]
    remote_api_key: Option<String>,
    profile: UserProfile,
    history: Vec<ChatTurnMessage>,
    existing_tasks: Vec<Task>,
    existing_events: Vec<CalendarEvent>,
    #[serde(default)]
    attached_pdfs: Vec<String>,
    #[serde(default)]
    gmail: GmailDto,
}

pub fn run_chat_turn_json<F: FnMut(&str)>(req_json: &str, on_delta: F) -> String {
    let req: ChatTurnReq = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("invalid chat request: {e}")),
    };
    let api = ApiClient::new(&req.backend_url);
    let gmail: GmailCredentials = req.gmail.into();

    let result = match req.mode {
        MobileLlmBackend::RemoteOpenAi => {
            let llm = RemoteLlmClient::new(
                &req.remote_base_url,
                &req.remote_model,
                req.remote_api_key.clone(),
            );
            run_remote_turn(
                &llm,
                &api,
                req.user_id,
                &gmail,
                &req.profile,
                &req.history,
                &req.existing_tasks,
                &req.existing_events,
                &req.attached_pdfs,
                on_delta,
            )
        }
        MobileLlmBackend::EmbeddedGguf => run_gguf_turn(
            &api,
            req.user_id,
            &gmail,
            &req.profile,
            &req.history,
            &req.existing_tasks,
            &req.existing_events,
            &req.attached_pdfs,
            on_delta,
        ),
        MobileLlmBackend::LiteRtLm => Err(
            "LiteRtLm mode is executed on Kotlin via litertlm-android using build_system_prompt + execute_tool.".into(),
        ),
    };

    match result {
        Ok(resp) => ok_json(resp),
        Err(e) => err_json(e),
    }
}

pub fn gguf_status_json() -> String {
    ok_json(gguf_engine::status())
}

pub fn gguf_load_json(cfg_json: &str) -> String {
    let cfg: GgufConfig = match serde_json::from_str(cfg_json) {
        Ok(c) => c,
        Err(e) => return err_json(format!("invalid GGUF config: {e}")),
    };
    match gguf_engine::load_model(cfg) {
        Ok(status) => ok_json(status),
        Err(e) => err_json(e),
    }
}

pub fn gguf_unload_json() -> String {
    ok_json(gguf_engine::unload_model())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn builds_prompt_and_executes_add_time_via_json_bridge() {
        let prompt_resp: Value = serde_json::from_str(&build_system_prompt_json(
            &json!({
                "profile": UserProfile::default(),
                "existing_tasks": [],
                "existing_events": [],
                "attached_pdfs": [],
                "include_text_tool_instructions": true
            })
            .to_string(),
        ))
        .unwrap();
        assert_eq!(prompt_resp["ok"], true);
        assert!(prompt_resp["data"]["system_prompt"]
            .as_str()
            .unwrap()
            .contains("<tool_call>"));

        let tool_resp: Value = serde_json::from_str(&execute_tool_json(
            &json!({
                "backend_url": "http://127.0.0.1:47821",
                "user_id": 1,
                "tool_name": "add_time",
                "arguments_json": r#"{"base_datetime":"2026-12-26T12:00:00-05:00","days":1}"#
            })
            .to_string(),
        ))
        .unwrap();
        assert_eq!(tool_resp["ok"], true);
        assert!(tool_resp["data"]["output_json"]
            .as_str()
            .unwrap()
            .contains("2026-12-27T12:00:00-05:00"));
    }
}
