# Project Name: Lumina
### Version: 0.1.0 (using semantic versioning to indicate a polished, stable educational release) 
### Target OS: Pop!_OS 26.04 LTS (Ubuntu 26.04 base, default GNOME/Wayland or X11) 
### GUI Framework: libcosmic, 
### Features: Screen Capture, Remote control of presentation, searchable songs, searchable preachings, bible integration, ease of use, video playback

## Project Architecture
```
┌─────────────────────────────────────────────────────────────────────────┐
│                       libcosmic Application Core                        │
│  ┌─────────────────────────────────┐  ┌──────────────────────────────┐  │
│  │     Operator Control Window     │  │   Projector Output Window    │  │
│  │ (Search, Schedule, QR, Preview) │  │  (Fullscreen wgpu / Video /  │  │
│  └────────────────┬────────────────┘  │   Lyrics / Scripture Canvas) │  │
│                   │                   └──────────────▲───────────────┘  │
│                   ▼                                  │                  │
│          ┌───────────────────────────────────────────┴──────────┐       │
│          │        Central Elm State & Message Dispatcher        │       │
│          └─┬───────────────┬──────────────────┬───────────────┬─┘       │
└────────────┼───────────────┼──────────────────┼───────────────┼─────────┘
             │               │                  │               │
┌────────────▼───┐  ┌────────▼───────┐  ┌───────▼──────┐  ┌─────▼─────────┐
│ Search & Data  │  │ Media & Video  │  │Screen Capture│  │Remote Server  │
│ (SQLite FTS5 / │  │ (GStreamer /   │  │ (xcap 0.11 / │  │ (axum WS +    │
│  tantivy)      │  │  wgpu texture) │  │  tokio)      │  │  QR pairing)  │
└────────────────┘  └────────────────┘  └──────────────┘  └───────────────┘
```
## Project Structure
```
lumina/
├── Cargo.toml                  # Rust 1.101.0 + libcosmic + media/search crates
├── i18n/                       # Fluent (.ftl) localization files for UI labels
├── resources/                  # Desktop entry (.desktop), icons, bundled Bibles
└── src/
    ├── main.rs                 # Entry point, window settings, cosmic::app::run()
    ├── app.rs                  # LuminaApp state, multi-window routing, update loop
    ├── config.rs               # cosmic_config persistent settings (fonts, themes)
    ├── ui/                     # View components
    │   ├── mod.rs
    │   ├── operator.rs         # Main operator console (3-pane: Library, Live, Preview)
    │   ├── projector.rs        # Clean fullscreen output view for secondary display
    │   └── theme.rs            # Custom presentation text overlays & lower-thirds
    |   └── creator.rs          # use to create records for presentation
    ├── db/                     # Instant full-text search & storage
    │   ├── mod.rs
    │   ├── schema.rs           # SQLite FTS5 tables (songs, preachings, bible_verses)
    │   └── importer.rs         # Import OpenLyrics, USFX/OSIS Bibles, Markdown notes
    ├── media/                  # Video playback & live screen capture
    │   ├── mod.rs
    │   ├── video.rs            # GStreamer / FFmpeg frame sink -> wgpu image handle
    │   └── capture.rs          # xcap 0.11 + ashpd portal screen/window capture
    └── remote/                 # Mobile phone/tablet remote control
        ├── mod.rs
        └── server.rs           # Embedded axum WebSocket server + PIN auth
```
## When using the Application
Using BibleTime
```
Please install BibleTime, 
whatever Bible is available for the BibleTime application will become available in Lumina Application.
All required Bible for your congregation, add it via BibleTime.
```
