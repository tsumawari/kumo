# AGENTS.md — Kumo Guide for AI Agents

Kumo is a Waybar-integrated AI task & calendar assistant composed of:
- `waybar-front/` — Native Rust + GTK4 + `gtk4-layer-shell` popup UI.
- `backend/` — Go backend server (planned next iteration; Nix dev shell ready).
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
   - Put pure domain types and validation in `waybar-front/src/model/`. UI modules in `waybar-front/src/ui/` consume those types; placeholder generators stay isolated in `src/demo_data.rs` so they can be swapped for backend API calls cleanly.
5. **Respect system config boundaries.**
   - `~/.config/waybar`, `~/.config/hypr`, and `~/.config/eww` are Home Manager symlinks into `/nix/store`. Do not overwrite them directly without explicit user approval.

---

## Repository & Module Map

### `waybar-front/` (Rust + GTK4 + `gtk4-layer-shell`)

| Path | Responsibility / Reusable Building Blocks |
| --- | --- |
| `Cargo.toml` | Crate `kumo-front` (`gtk4` 0.11.5 `v4_12`, `gtk4-layer-shell` 0.9.0). |
| `flake.nix` / `dev.sh` | Nix devShell (`cargo`, `rustc`, `gtk4`, `gtk4-layer-shell`) and background runner. |
| `toggle.sh` | Waybar date-pill click script (closes other menus, toggles `kumo-front`). |
| `style.css` | Sky-blue / cloud-white frosted-glass theme (`rgba(163, 202, 235, 0.50)` + `backdrop-filter: blur(20px)`). Hot-reloaded on every popup open. |
| `assets/kumo-logo.png` | Trimmed pixel-art cloud logo embedded via `include_bytes!`. |
| `src/main.rs` | Single-instance `gtk::Application` (`dev.kumo.Front`), `hide` D-Bus action, sets default `GSK_RENDERER=cairo`. |
| `src/demo_data.rs` | Placeholder chat messages, queued `Proposal`s, and Daily/Weekly/Monthly calendar projections. |
| `src/model/mod.rs` | Shared models: `Page`, `Sender`, `ChatMessage`, `Proposal` (`Task` \| `Event`), `ProposalKind`, `ScheduleView`, `EventTone`, `CalendarBlock`, `CalendarColumn`, `CalendarSpec`, `PeriodCursor`. |
| `src/model/rating.rs` | Reusable `BoundedRating<MIN, MAX>` + aliases `Enjoyment` (1–10), `TaskPriority` (1–10), `EventPriority` (1–3). |
| `src/model/task.rs` | `Task` object: `id`, `title`, `category`, `deadline`, `enjoyment` (1–10), `priority` (1–10), `work_time`, `finished` (always initializes to `false`). |
| `src/model/calendar_event.rs` | `CalendarEvent` object: `id`, `title`, `category`, `start`, `end` (`end >= start`), `priority` (1–3). |
| `src/ui/window.rs` | `AppWindow`: layer-shell overlay (`980×640`, namespace `"kumo"`), single shared `TopBar` + `gtk::Stack` (`ChatPage` / `SchedulePage`), Esc & focus-loss auto-hide, CSS hot-reload. |
| `src/ui/segmented_toggle.rs` | Reusable pill-shaped `SegmentedToggle<T>` — used for **both** `Chat \| Schedule` and `Daily \| Weekly \| Monthly`. |
| `src/ui/top_bar.rs` | Single shared top bar (`Chat \| Schedule` toggle on left, placeholder Settings popover on right) mounted once across both pages. |
| `src/ui/logo.rs` | `KumoLogo`: fixed-size `DrawingArea` rendering `kumo-logo.png` with Cairo `Filter::Nearest` so pixel art stays sharp without inflating parent grids. |
| `src/ui/proposal_card.rs` | Reusable `ProposalCard` with white `Add` button (white text) and black `Cancel` button. |
| `src/ui/proposal_queue.rs` | Scrollable `ProposalQueue` managing `ProposalCard` items and count badge. |
| `src/ui/chat_page.rs` | 2/3 left chat column (scrollable message history + compact `96px` multiline `TextView` with `vexpand(false)`) + 1/3 right sidebar (`KumoLogo` + `ProposalQueue`). |
| `src/ui/calendar_grid.rs` | Reusable subdivided vertical-column `CalendarGrid` renderer for all 3 views: Daily (7 days × 24 hours), Weekly (4 weeks × 7 days), Monthly (12 months × 4 weeks). |
| `src/ui/schedule_page.rs` | Centered `Daily \| Weekly \| Monthly` `SegmentedToggle`, period navigation (`<`, label, `>`, `Today`), and `CalendarGrid`. |

### `backend/` (Go)

| Path | Responsibility |
| --- | --- |
| `flake.nix` / `dev.sh` | Nix devShell (`go_1_26`, `gopls`, `gotools`) and background runner for `./cmd/server` or `./main.go`. |

---

## Build, Test & Run

Run commands from the repo root so `waybar-front/flake.nix`'s `shellHook` doesn't spawn a competing `dev.sh` instance:

```sh
# Unit tests (Task, CalendarEvent, BoundedRating)
nix develop ./waybar-front --command cargo test --manifest-path ./waybar-front/Cargo.toml

# Release build (used by toggle.sh)
nix develop ./waybar-front --command cargo build --release --manifest-path ./waybar-front/Cargo.toml
```

---

## Environment & Platform Notes

- **Hybrid GPU (`eDP-1` + `HDMI-A-1`):** Keep `GSK_RENDERER=cairo` as the default in `waybar-front/src/main.rs`. GTK4's default `GskVulkanRenderer` can render solid black surfaces on `HDMI-A-1` due to cross-GPU dmabuf sharing.
- **Blur on GTK 4.24 + Hyprland:** Use native CSS `backdrop-filter: blur(...)` on `.kumo-card` (GTK 4.24 sends the exact rounded blur region via `ext-background-effect-v1`, requiring no extra Hyprland layer rule).
- **Network namespace awareness:** Terminal sessions may run inside a `wg-proton` VPN network namespace where `wlp3s0` does not exist. Always launch desktop processes like Waybar via Hyprland (`hyprctl dispatch 'function() hl.exec_cmd("...") end'`) so they inherit the host network namespace.
