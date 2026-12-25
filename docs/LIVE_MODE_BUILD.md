# Concat Live Mode & 92-Tool MCP Patch

This repository includes two major upgrades over upstream Concat `0.2.14`:

## 1. Full 92-Tool MCP Coverage (`src/crates/concat-mcp/src/tools.rs`)
Added **42 missing first-class MCP tools** so any AI agent can control the entire application without raw `edit_apply` boilerplate:
- **TTS & Speech:** `speech_speak`, `speech_cancel`
- **Auto-Captions & Whisper:** `captions_transcribe`, `captions_place`, `captions_list`, `captions_styles`, `captions_edit`, `captions_import`, `captions_cancel`
- **AI Models:** `models_list`, `models_download`, `models_delete`
- **Shapes & Transitions:** `shape_add`, `transition_add`
- **Advanced Editing & Audio:** `clip_freeze`, `clip_reverse`, `clip_use_reversed`, `reverse_cancel`, `clip_replace`, `clips_duplicate`, `clips_merge`, `clip_detach_audio`, `clip_reattach_audio`, `clip_voice_isolation`, `clip_cutout`, `clip_speed_curve`, `clip_enhanced`
- **Tracks & Multi-Timeline:** `track_remove`, `track_set_flag`, `timeline_add`, `timeline_remove`, `timeline_select`, `timeline_rename`, `timeline_move`
- **Media, Fonts, Templates & Cover:** `media_remove`, `media_peaks`, `media_filmstrip`, `media_set_beats`, `font_add`, `font_remove`, `template_save`, `cover_set`

## 2. Live Mode Bridge (#337)
Lets MCP / JSON-RPC agents edit the project **while its tab stays open on screen**, routing every edit onto the Slint UI thread so the user sees changes live:
- **`src/crates/concat-api/src/lib.rs`:** Added `pub trait LiveBridge: Send + Sync`, `Api::share_live_bridge(...)`, `"live-mode"` capability flag, and live routing in `open`, `save`, `apply`, `ProjectGet`, `EditUndo`, and `EditRedo`.
- **`src/crates/concat/src/live.rs`:** Thread-safe `Hub` + `WindowLiveBridge` using `mpsc` request/reply channels with a 10 s timeout so mutations always run on the UI thread.
- **`src/crates/concat/src/host.rs` & `src/crates/concat/src/panes/settings.rs`:** Shared `studio.host.live.bridge()` with `concat_server::Server::start(...)`.

### Final UI-Thread Hookup Needed Before Building
In `src/crates/concat/src/lib.rs`, wire a `slint::Timer` (e.g., 30 ms repeating) on the main window loop that:
1. Calls `studio.host.live.set_active(studio.project_path())` whenever a project opens/closes.
2. Drains `studio.host.live.drain()` and handles each `LiveCall`:
   - `LiveCall::View` -> reply with `concat_api::view_of` for the active `Session`
   - `LiveCall::Apply` -> convert `concat_api::wire::to_doc`, call `studio.apply(...)`, refresh Slint models, reply with updated `EditorView`
   - `LiveCall::Undo` / `LiveCall::Redo` -> call `studio.undo()` / `studio.redo()`, refresh Slint models, reply
   - `LiveCall::Save` -> call `studio.save(...)`, reply

## How to Build `concat.exe`
### Option 1: GitHub Actions (Recommended — zero local toolchain needed)
1. Push this repo (`f:\Claude\proxy\concat`) to a GitHub fork.
2. Run the existing `.github/workflows/build-app.yml` workflow (Windows x86_64).
3. Download the built `Concat-*-windows-x86_64-setup.exe` artifact from GitHub Actions.

### Option 2: Local Windows Build
Requires:
- Rust 1.93+
- Visual Studio Build Tools (C++ workload)
- CMake + LLVM/libclang
- FFmpeg 7+ `win64-gpl-shared` dev libraries (`FFMPEG_DIR`)
- ONNX Runtime shared build

Then run:
```powershell
cd src
cargo build --profile app -p concat
```
