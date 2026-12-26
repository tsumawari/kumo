# AGENTS.md — Kumo Guide for AI Agents

Kumo is a Waybar-integrated AI task & calendar assistant composed of:
- `waybar-front/` — Native Rust + GTK4 + `gtk4-layer-shell` popup UI.
- `kumo-android/` — Native Android (Kotlin + Jetpack Compose UI + Rust `kumo-core` JNI library with Google LiteRT-LM for Gemma 4 E2B/E4B, embedded `llama-cpp-2` Vulkan GGUF engine, and remote Basalt toggle).
- `backend/` — Go REST API backend + PostgreSQL persistence (`pgx/v5`), containerized via `backend/Dockerfile` and root `docker-compose.yml`.
- `tools/basalt-mcp/` — Local Rust stdio MCP server (`basalt-qwen`) bridging Antigravity to Qwen4-35B-A3B on Basalt (`http://127.0.0.1:28474/v1`, reasoning enabled).
- `sketch/` — Gitignored throwaway prototype (do **not** add production code here).

---

## Core Engineering Rules

1. **Follow DRY (Don't Repeat Yourself).**
   - Structure code cleanly with dedicated structs/objects, traits, and focused files.
   - Share UI chrome, widgets, styling tokens, and domain types instead of copying code across pages or modules.
2. **Search & check before writing new code.**
   - Before writing any new function, widget, or type—especially if you suspect something similar might already exist—check this map and search the codebase first.
   - Prefer reusing or generalizing an existing component (for example, `SegmentedToggle<T>`, `BoundedRating<MIN, MAX>`, `CalendarGrid`) over creating a second copy.
3. **Keep `AGENTS.md` up to date on every change.**
   - Whenever you add, rename, move, or remove a module, reusable component, domain object, or build/run workflow, update this file in the same change.
4. **Keep domain models decoupled from GTK widgets.**
   - Put pure domain types and validation in `waybar-front/src/model/`. UI modules in `waybar-front/src/ui/` consume those types directly from the live backend API and WebSockets (no mock/demo fallback data).
5. **Respect system config boundaries.**
   - `~/.config/waybar`, `~/.config/hypr`, and `~/.config/eww` are Home Manager symlinks into `/nix/store`. Do not overwrite them directly without explicit user approval.

---

## Repository & Module Map

### `waybar-front/` (Rust + GTK4 + `gtk4-layer-shell`)

| Path | Responsibility / Reusable Building Blocks |
| --- | --- |
| `Cargo.toml` | Crate `kumo-front` (`gtk4` 0.11.5 `v4_12`, `gtk4-layer-shell` 0.9.0, `serde`, `serde_json`, `ureq` 3.6.0 `json`+`rustls`, `base64`, `pdf-extract`). |
| `flake.nix` / `dev.sh` | Nix devShell (`cargo`, `rustc`, `gtk4`, `gtk4-layer-shell`) and background runner. |
| `toggle.sh` | Waybar date-pill click script (closes other menus, toggles `kumo-front`). |
| `style.css` | Sky-blue / cloud-white frosted-glass theme (`rgba(163, 202, 235, 0.50)` + `backdrop-filter: blur(20px)`). Hot-reloaded on every popup open. |
| `assets/kumo-logo.png` | Trimmed pixel-art cloud logo embedded via `include_bytes!`. |
| `src/main.rs` | Single-instance `gtk::Application` (`dev.kumo.Front`), `hide` D-Bus action, `bar-daemon` headless WebSocket mode, sets default `GSK_RENDERER=cairo`. |
| `src/bar_socket.rs` | Reusable RFC 6455 WebSocket client (`spawn_ws_stream` + `kumo-front bar-daemon`) powering Waybar `/ws/top-tasks` pills and live desktop `/ws/events` schedule updates. |
| `src/api/client.rs` | Shared DRY `ApiClient` (`KUMO_API_URL`, default `http://127.0.0.1:47821`), `ApiError`, `is_healthy()`, and JSON/HTTP helpers. |
| `src/api/users.rs` | User API calls: `create_user`, `get_user`, `list_users`, `delete_user`, `ensure_default_user`. |
| `src/api/tasks.rs` | Task API calls: `get_user_tasks`, `get_user_tasks_in_range`, `get_task`, `add_task`, `delete_task`, `update_task` + DRY single-attribute wrappers (`update_task_{title,category,deadline,enjoyment,priority,work_time,finished}`). |
| `src/api/events.rs` | Event API calls: `get_user_events`, `get_user_events_in_range`, `get_event`, `add_event`, `delete_event`, `update_event` + DRY single-attribute wrappers (`update_event_{title,category,start,end,priority}`). |
| `src/api/weights.rs` & `settings.rs` | Per-user unified settings & weights API calls (`UserSettings`, `SettingsPatch`, `UserWeights`, `get/update/patch/reset_user_settings`). |
| `src/profile.rs` & `local_config.rs` | DB-synced `UserProfile` (`~/.config/kumo/profile.json` cache) and device-local `LocalConfig` (`~/.config/kumo/local_config.json`, `0600`) for Backend URL, LLM API presets/model/key, Gmail token, and Beeper URL/token. |
| `src/secrets.rs` | Plain `KEY=value` secrets loader (`~/.config/kumo/secrets`) called at startup before GTK init so Waybar-launched instances pick up Beeper/Gmail/LLM tokens. |
| `src/pdf.rs` | `ParsedPdf` PDF-to-text extractor (`pdf-extract`) formatting imported PDFs for silent injection into Kumo's LLM context. |
| `src/context/mod.rs` | Unified JSON `ContextItem`, `ContextSnapshot` (compact JSON), `ContextSource` trait, and stateless rolling `-3d / +14d` `ContextFeed`. |
| `src/context/beeper.rs` | `BeeperSource` querying Beeper Desktop local REST API (`http://127.0.0.1:23373`, Bearer token) for past-3d messages. |
| `src/context/gmail.rs` | `GmailSource` querying Gmail REST API v1 (`newer_than:3d`, OAuth2 access or refresh token) into the same `ContextItem` schema. |
| `src/llm/client.rs` | OpenAI-compatible `LlmClient` targeting local Basalt (`http://127.0.0.1:28477/v1`, model `gemma4-26b`, `reasoning_effort: "none"`) with SSE token & tool-call streaming (`complete_streaming`). |
| `src/llm/tools.rs` | Kumo's 6 tools (`create_task`, `create_calendar_event`, read-only `list_calendar_events`, `delete_calendar_event`, `add_time` date/time calculator, `scan_messages` on-demand Gmail/Beeper scanner) producing session `Proposal`s (no priority-list tools). |
| `src/llm/agent.rs` | `KumoAgent` system prompt (user profile + `-3d / +14d` compact JSON context + strict non-inference rules for deadlines/work_time/start_time) and streaming multi-round tool-calling loop (`StreamEvent`). |
| `src/model/mod.rs` | Shared models: `Page`, `Sender`, `ChatMessage`, `Proposal` (`Task` \| `Event` \| `DeleteEvent`), `ProposalKind`, `ScheduleView`, `EventTone`, `CalendarBlock`, `DeadlineMarker`, `CalendarColumn`, `CalendarSpec`, `PeriodCursor`. |
| `src/model/user.rs` & `time.rs` | `User` domain model and shared `glib::DateTime` ↔ RFC 3339 conversion helpers. |
| `src/model/rating.rs` | Reusable `BoundedRating<MIN, MAX>` + aliases `Enjoyment` (1–10), `TaskPriority` (1–10), `EventPriority` (1–3). |
| `src/model/task.rs` | `Task` object: `id`, `user_id`, `title`, `description`, `category`, `deadline`, `enjoyment` (1–10), `priority` (1–10), `work_time_hours` (`f64 > 0`), `finished` (always initializes to `false`). |
| `src/model/calendar_event.rs` | `CalendarEvent` object: `id`, `user_id`, `title`, `category`, `start`, `end` (`end >= start`), `priority` (1–3). |
| `src/model/calendar_projection.rs` | Projects real backend `&[CalendarEvent]` blocks and unfinished `&[Task]` deadline lines (`DeadlineMarker`) onto `CalendarSpec` for Daily, Weekly, and Monthly views. |
| `src/ui/window.rs` | `AppWindow`: fullscreen transparent `Layer::Overlay` backdrop with `KeyboardMode::Exclusive` + `980×640` card (namespace `"kumo"`), dismisses only on click outside / Escape / Waybar toggle (ignores hover), single shared `TopBar` + `gtk::Stack`, background `ApiClient` + on-open `ContextFeed` sync, CSS hot-reload. |
| `src/ui/segmented_toggle.rs` | Reusable pill-shaped `SegmentedToggle<T>` — used for **both** `Chat \| Schedule` and `Daily \| Weekly \| Monthly`. |
| `src/ui/top_bar.rs` | Single shared top bar (`Chat \| Schedule` toggle on left, `Settings` toggle button on right) mounted once across all pages. |
| `src/ui/settings_page.rs` & `connections_card.rs` | Full 2-column Settings view: synced prompts/persona/context/LLM controls, device-local `APIs, Models & Tokens` card (Backend URL, LLM preset switcher, API key, Gmail & Beeper tokens applied live), `Scan Now` + `Clear Chat`, and all 10 live backend gate/priority weights (`Save & Recalculate` / `Reset Defaults`). |
| `src/ui/logo.rs` | `KumoLogo`: fixed-size `DrawingArea` rendering `kumo-logo.png` with Cairo `Filter::Nearest` so pixel art stays sharp without inflating parent grids. |
| `src/ui/proposal_card.rs` | Reusable `ProposalCard` supporting Task, Schedule Event, and Delete Event cards with Accept/Add and Cancel buttons. |
| `src/ui/proposal_queue.rs` | Scrollable session-only `ProposalQueue` (`push`, `set_busy`, `remove`) managing `ProposalCard` items and count badge. |
| `src/ui/pdf_picker.rs` | In-app frosted-glass `PdfPicker` overlay (folder navigation, Downloads/Documents/Desktop/Home shortcuts, live filter, newest-first PDF listing) so `+ PDF` keeps Kumo open and focused. |
| `src/ui/chat_page.rs` | 2/3 left chat column (live `KumoAgent` chat + inline `+ PDF` picker & silent context injection + compact `96px` multiline `TextView`) + 1/3 right sidebar (`KumoLogo` + `ProposalQueue`). |
| `src/ui/calendar_grid.rs` | Reusable subdivided vertical-column `CalendarGrid` renderer for all 3 views (event blocks + thin task deadline lines): Daily (7d × 24h), Weekly (4w × 7d), Monthly (12m × 4w). |
| `src/ui/schedule_page.rs` | Centered `Daily \| Weekly \| Monthly` `SegmentedToggle`, period navigation (`<`, label, `>`, `Today`), and `CalendarGrid` displaying both events and task deadlines. |

### `backend/` (Go + PostgreSQL + Docker)

| Path | Responsibility |
| --- | --- |
| `../docker-compose.yml` / `../.env.example` | Runs PostgreSQL 17 (`postgres:17-alpine`) + `kumo-backend` container with healthchecks and persistent `postgres_data` volume. |
| `Dockerfile` / `.dockerignore` | Multi-stage `golang:1.26-alpine` -> `alpine:3.21` non-root container build for `./cmd/server`. |
| `flake.nix` / `dev.sh` | Nix devShell (`go_1_26`, `gopls`, `gotools`) and background runner for `./cmd/server`. |
| `go.mod` / `go.sum` | Module `github.com/tsumawari/kumo/backend` (`pgx/v5`). |
| `cmd/server/main.go` | Entrypoint: loads env config, connects to PostgreSQL with retries, runs embedded SQL migrations, serves HTTP API with graceful shutdown. |
| `internal/config/config.go` | Environment config (`PORT` default `47821`, `DATABASE_URL`). |
| `internal/model/validation.go` | Shared DRY validation (`ValidationError`, `ValidateRange`, `ValidateNonEmpty`). |
| `internal/model/user.go` | `User` and `CreateUserInput`. |
| `internal/model/task.go` | `Task` (`user_id`, `title`, `description`, `category`, `deadline`, `enjoyment` 1–10, `priority` 1–10, `work_time_hours` `> 0`, `finished` initialized `false`), `CreateTaskInput`, `UpdateTaskInput`. |
| `internal/model/calendar_event.go` | `CalendarEvent` (`user_id`, `title`, `category`, `start_time`, `end_time`, `priority` 1–3), `CreateEventInput`, `UpdateEventInput`. |
| `internal/model/weights.go` & `settings.go` | `UserWeights` (all 10 gate/priority weights) and unified `UserSettings` / `UpdateSettingsInput` (prompts/persona, context window, daily auto-sync date, temperature/max_tokens, and all 10 weights) with validation. |
| `internal/db/db.go` & `internal/db/migrations/` | `pgxpool` connection helper + embedded PostgreSQL schema (`001_init.sql`, `002_work_time_hours.sql`, `003_task_description.sql`, `004_user_weights.sql`, `005_user_settings.sql`). |
| `internal/store/store.go` | `PostgresStore`, sentinel errors (`ErrNotFound`, `ErrConflict`), pgx error mapping. |
| `internal/store/user_store.go` | `CreateUser`, `GetUser`, `ListUsers`, `DeleteUser`. |
| `internal/store/task_store.go` | `GetUserTasks`, `GetUserTasksInRange`, `GetTask`, `AddTask`, `DeleteTask`, `UpdateTask` + single-attribute DRY wrappers (`UpdateTaskTitle`, `UpdateTaskCategory`, `UpdateTaskDeadline`, `UpdateTaskEnjoyment`, `UpdateTaskPriority`, `UpdateTaskWorkTime`, `UpdateTaskFinished`). |
| `internal/store/event_store.go` | `GetUserEvents`, `GetUserEventsInRange`, `GetEvent`, `AddEvent`, `DeleteEvent`, `UpdateEvent` + single-attribute DRY wrappers (`UpdateEventTitle`, `UpdateEventCategory`, `UpdateEventStart`, `UpdateEventEnd`, `UpdateEventPriority`). |
| `internal/store/weights_store.go` & `settings_store.go` | `Get/Upsert/Patch/ResetUserSettings` and backwards-compatible `Get/Upsert/ResetUserWeights` backed by the unified `user_settings` table. |
| `internal/tasklist/constants.go` | Gate & priority constants (`ImportanceWeight`, `TimeOfWorkWeight`, `DeadlineWeight`, `ThreshWork`, `ImportanceExponent`, `PressureComponent`, `DeadlineBuffer`, `EnjoymentWeight`, `SlackDeadlineWeight`, `DeadlineCap`) and `GateWeights` / `PriorityWeights`. |
| `internal/tasklist/router.go` | `Router`, `GateScore`, `WorkPriorityScore`, `SlackPriorityScore`, `Classify`, `Route`, `TopTasks` (top 3: work first, slack backfill), `ScoredTask`, `TaskLists`, `TopTasksPayload`, and optional `PriorityFunc` overrides. |
| `internal/tasklist/manager.go` | Thread-safe per-user `Manager` (`Refresh`, `Get`, `Invalidate`) keeping each user's work & slack lists synchronized whenever tasks change. |
| `internal/tasklist/scheduler.go` | Hourly (`:00`) recalculation loop (`StartHourlyRecalculation`, `RecalculateAllUsers`) refreshing all users and pushing updates to WebSocket clients. |
| `internal/ws/conn.go` & `hub.go` | Zero-dependency RFC 6455 WebSocket server & multiplexed per-topic/per-user `Hub` broadcasting live `TopTasksPayload` (`/ws/top-tasks`) and `EventsPayload` (`/ws/events`) frames. |
| `internal/httpapi/respond.go` & `router.go` | Shared DRY JSON/error/path-ID helpers, `Store` interface, and stdlib `http.ServeMux` REST & WS router (`/health`, `/api/users/...`, `/api/users/{userID}/task-lists/{work,slack,top}`, `/api/users/{userID}/settings`, `/api/users/{userID}/weights`, `/ws/{top-tasks,events}`, `/ws/users/{userID}/{top-tasks,events}`). |
| `internal/httpapi/{user,task,task_list,event,settings,weights,ws}_handler.go` | REST handlers (auto-refreshing + WS broadcasting on task, event, settings, and weight mutations) and shared WebSocket upgrade handlers. |

### `kumo-android/` (Native Android: Kotlin/Compose + Rust `kumo-core` JNI)

| Path | Responsibility / Reusable Building Blocks |
| --- | --- |
| `flake.nix` / `build.sh` | Reproducible Nix Android toolchain (SDK 35, NDK 27, JDK 21, Gradle 8.14, Rustup, `cargo-ndk`, `shaderc`, Vulkan & SPIR-V headers) and one-command test + `.so` + APK builder. |
| `rust/Cargo.toml` | Crate `kumo-core` (`rlib` + `cdylib` -> `libkumo_core.so`) with optional features `embedded-gguf` (`llama-cpp-2`) and `gguf-vulkan` (Android Vulkan GPU offloading). |
| `rust/src/model/` | Pure `chrono`-based domain models (`BoundedRating`, `User`, `Task`, `CalendarEvent`, `UserWeights`, `UserProfile`, `Proposal`, `project_schedule` Daily/Weekly/Monthly). |
| `rust/src/api/` | Go backend REST client (`ApiClient`, users, tasks, events, weights) with configurable LAN/Tailscale/WireGuard URL. |
| `rust/src/ws.rs` & `pdf.rs` & `context.rs` | Reconnecting RFC 6455 WebSocket stream client (`/ws/events`), `ParsedPdf` (`pdf-extract`), and Gmail REST API v1 scanner. |
| `rust/src/llm/` | Shared 6 Kumo tools (`tool_schemas.rs`, `tools.rs`), `KumoAgent` system prompt & multi-round tool loop (`agent.rs`), remote Basalt/OpenAI SSE client (`openai_client.rs`), and embedded `llama-cpp-2` GGUF engine (`gguf_engine.rs`). |
| `rust/src/bridge.rs` & `jni_bridge.rs` | Host-testable JSON dispatch layer (`bridge.rs`) and thin Android JNI exports (`KumoCoreNative` + live `/ws/events` callback). |
| `app/src/main/res/` | Crisp nearest-neighbor Android adaptive & legacy cloud launcher icons generated from `waybar-front/assets/kumo-logo.png` + Kumo sky-blue color palette. |
| `app/src/main/java/dev/kumo/mobile/core/` | `KumoCoreNative.kt` JNI bindings, `Models.kt`, `SettingsStore.kt`, and coroutine `KumoRepository.kt`. |
| `app/src/main/java/dev/kumo/mobile/llm/` | `LiteRtLmEngine.kt` (`litertlm-android` GPU/CPU delegate for Gemma 4 E2B/E4B `.litertlm`), `MobileLlmOrchestrator.kt`, and `ModelDownloader.kt` (Gemma 4 catalog downloader + Android SAF file importer). |
| `app/src/main/java/dev/kumo/mobile/ui/` | Sky-blue frosted-glass `KumoTheme.kt`, reusable `SegmentedToggle.kt` / `GlassCard` / `KumoLogo` / `KumoTopBar`, `ProposalCard.kt`, `CalendarGrid.kt`, `ChatScreen.kt`, `ScheduleScreen.kt`, portrait-optimized high-contrast `SettingsScreen.kt` / `ModelSettingsCard.kt` / `WeightsSettingsCard.kt`, and `KumoViewModel.kt`. |

---

## Build, Test & Run

Run commands from the repo root so `flake.nix`'s `shellHook` doesn't spawn a competing `dev.sh` instance:

```sh
# Frontend unit tests (Task, CalendarEvent, BoundedRating)
nix develop ./waybar-front --command cargo test --manifest-path ./waybar-front/Cargo.toml

# Frontend release build (used by toggle.sh)
nix develop ./waybar-front --command cargo build --release --manifest-path ./waybar-front/Cargo.toml

# Android full build & test (Rust kumo-core tests + Vulkan arm64-v8a .so + JUnit + debug APK)
./kumo-android/build.sh debug

# Backend unit tests (model + HTTP API)
nix develop ./backend --command sh -c 'cd backend && go test ./...'

# Run PostgreSQL + Go backend via Docker Compose
docker compose up --build -d
```

---

## Environment & Platform Notes

- **Hybrid GPU (`eDP-1` + `HDMI-A-1`):** Keep `GSK_RENDERER=cairo` as the default in `waybar-front/src/main.rs`. GTK4's default `GskVulkanRenderer` can render solid black surfaces on `HDMI-A-1` due to cross-GPU dmabuf sharing.
- **Blur on GTK 4.24 + Hyprland:** Use native CSS `backdrop-filter: blur(...)` on `.kumo-card` (GTK 4.24 sends the exact rounded blur region via `ext-background-effect-v1`, requiring no extra Hyprland layer rule).
- **Network namespace awareness:** Terminal sessions may run inside a `wg-proton` VPN network namespace where `wlp3s0` does not exist. Always launch desktop processes like Waybar via Hyprland (`hyprctl dispatch 'function() hl.exec_cmd("...") end'`) so they inherit the host network namespace.
