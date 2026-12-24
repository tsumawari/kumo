use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use gtk::glib;

use crate::api::{ApiClient, CreateEventRequest, CreateTaskRequest};
use crate::model::{CalendarEvent, Task};

fn spawn_mock_server(
    expected_requests: usize,
    handler: impl Fn(&str, &str, &str) -> (u16, String) + Send + 'static,
) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().expect("local addr");
    let handle = thread::spawn(move || {
        for _ in 0..expected_requests {
            let (mut stream, _) = listener.accept().expect("accept");
            let (method, path, body) = read_http_request(&mut stream);
            let (status, resp_body) = handler(&method, &path, &body);
            let reason = match status {
                200 => "OK",
                201 => "Created",
                204 => "No Content",
                400 => "Bad Request",
                404 => "Not Found",
                _ => "Error",
            };
            let resp = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                resp_body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    (format!("http://{addr}"), handle)
}

fn read_http_request(stream: &mut std::net::TcpStream) -> (String, String, String) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    let mut header_end = None;
    let mut content_len = 0usize;

    loop {
        let n = stream.read(&mut chunk).unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let headers = String::from_utf8_lossy(&buf[..pos]);
                for line in headers.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(end) = header_end {
            if buf.len() >= end + content_len {
                break;
            }
        }
    }

    let end = header_end.unwrap_or(buf.len());
    let header_str = String::from_utf8_lossy(&buf[..end]);
    let first_line = header_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let body = String::from_utf8_lossy(&buf[end..]).to_string();
    (method, path, body)
}

#[test]
fn api_client_round_trips_users_tasks_and_events() {
    let task_json = r#"{"id":10,"user_id":1,"title":"Ship API","category":"Work","deadline":"2026-12-25T18:00:00Z","enjoyment":8,"priority":9,"work_time_seconds":3600,"finished":false}"#;
    let task_done_json = r#"{"id":10,"user_id":1,"title":"Ship API","category":"Backend","deadline":"2026-12-25T18:00:00Z","enjoyment":9,"priority":10,"work_time_seconds":5400,"finished":true}"#;
    let event_json = r#"{"id":20,"user_id":1,"title":"Sync","category":"Work","start_time":"2026-12-24T14:00:00Z","end_time":"2026-12-24T15:30:00Z","priority":2}"#;
    let event_updated_json = r#"{"id":20,"user_id":1,"title":"Design Sync","category":"Product","start_time":"2026-12-24T14:00:00Z","end_time":"2026-12-24T16:00:00Z","priority":3}"#;
    let user_json = r#"{"id":1,"name":"Fabio","email":"fabio@kumo.dev"}"#;

    let (base_url, handle) = spawn_mock_server(12, move |method, path, body| match (method, path) {
        ("GET", "/health") => (200, r#"{"status":"ok"}"#.into()),
        ("POST", "/api/users") => {
            assert!(body.contains("fabio@kumo.dev"));
            (201, user_json.into())
        }
        ("GET", "/api/users") => (200, format!("[{user_json}]")),
        ("POST", "/api/users/1/tasks") => {
            assert!(body.contains("Ship API"));
            (201, task_json.into())
        }
        ("GET", "/api/users/1/tasks") => (200, format!("[{task_json}]")),
        ("PATCH", "/api/users/1/tasks/10") => (200, task_done_json.into()),
        ("DELETE", "/api/users/1/tasks/10") => (204, String::new()),
        ("POST", "/api/users/1/events") => {
            assert!(body.contains("Sync"));
            (201, event_json.into())
        }
        ("GET", "/api/users/1/events") => (200, format!("[{event_json}]")),
        ("PATCH", "/api/users/1/events/20") => (200, event_updated_json.into()),
        ("DELETE", "/api/users/1/events/20") => (204, String::new()),
        ("DELETE", "/api/users/1") => (204, String::new()),
        _ => (404, r#"{"error":"not found"}"#.into()),
    });

    let client = ApiClient::new(base_url);
    assert!(client.is_healthy());

    let user = client.create_user("Fabio", "fabio@kumo.dev").expect("create user");
    assert_eq!(user.id, 1);
    assert_eq!(client.list_users().expect("list users").len(), 1);

    let deadline = glib::DateTime::from_utc(2026, 12, 25, 18, 0, 0.0).unwrap();
    let sample_task = Task::new(0, "Ship API", "Work", deadline, 8, 9, Duration::from_secs(3600)).unwrap();
    let created_task = client
        .add_task(1, &CreateTaskRequest::from(&sample_task))
        .expect("add task");
    assert_eq!(created_task.id, 10);
    assert_eq!(created_task.user_id, 1);
    assert!(!created_task.finished);

    let tasks = client.get_user_tasks(1).expect("get user tasks");
    assert_eq!(tasks.len(), 1);

    let updated_task = client.update_task_finished(1, 10, true).expect("finish task");
    assert!(updated_task.finished);
    assert_eq!(updated_task.priority.get(), 10);

    client.delete_task(1, 10).expect("delete task");

    let start = glib::DateTime::from_utc(2026, 12, 24, 14, 0, 0.0).unwrap();
    let end = glib::DateTime::from_utc(2026, 12, 24, 15, 30, 0.0).unwrap();
    let sample_event = CalendarEvent::new(0, "Sync", "Work", start, end, 2).unwrap();
    let created_event = client
        .add_event(1, &CreateEventRequest::from(&sample_event))
        .expect("add event");
    assert_eq!(created_event.id, 20);
    assert_eq!(created_event.user_id, 1);

    let events = client.get_user_events(1).expect("get user events");
    assert_eq!(events.len(), 1);

    let updated_event = client.update_event_priority(1, 20, 3).expect("update event");
    assert_eq!(updated_event.priority.get(), 3);
    assert_eq!(updated_event.title, "Design Sync");

    client.delete_event(1, 20).expect("delete event");
    client.delete_user(1).expect("delete user");

    handle.join().expect("mock server exited cleanly");
}
