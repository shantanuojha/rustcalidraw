# Rustcalidraw

A native desktop Excalidraw-inspired infinite-canvas whiteboard and system-architecture diagramming app built in Rust (`eframe` / `egui`), featuring AutoCAD-style precision workflows, left-hand keyboard shortcuts, and full Model Context Protocol (MCP) support for AI-driven diagramming.

## Highlights

- **Infinite Pan & Zoom Canvas**: Smooth hardware-accelerated rendering, 4× MSAA HiDPI polish, anti-aliased dot / line / off grid options, and clean vector strokes.
- **System Architecture & Flowchart Stencil Library**: 30 built-in stencils (Database, Cache, Load Balancer, API Gateway, Microservice, Message Queue, Kubernetes, Cloud, Users, Flowchart symbols, etc.) plus a persistent custom **My Library** and quick-explainer cards in the sidebar.
- **Dark Mode**: `Light`, `Dark`, and `System` modes persisted across launches with perceptual Excalidraw-style color adaptation and near-black `#0a0a0c` canvas.
- **AutoCAD-Style Precision Workflow**:
  - Chained line/arrow placement with OSNAP endpoint indicators (`Space` / `Enter` / `Right-Click` / `Esc` to end a chain).
  - `Space` Command Palette (`CMD ›`) for quick keyword tool & stencil selection.
  - Directional two-click/drag selection: **Blue Window** (left-to-right, enclosed) vs. **Green Crossing** (right-to-left, touching).
  - AutoCAD square pickbox Eraser with confirm/cancel.
- **Left-Hand Keyboard Navigation & Draw.io Quick-Connect**:
  - All shortcuts live strictly on the left-hand side of the keyboard (`Q W E R T`, `A S D F G`, `Z X C V B`, `Space`, `Tab`, `Ctrl`, `Shift`, `Esc`).
  - Tap or hold `Ctrl` to activate the glowing keycap picker and reveal quick-connect port arrows on boxes/circles to bind persistent arrows between shapes.
- **Full MCP Integration (AI-Controllable)**:
  - **27 MCP tools**, **3 resources** (`scene/json`, `scene/svg`, `stencils/catalog`), and **3 prompts**.
  - **Live GUI mode**: Embedded localhost server (`http://127.0.0.1:27182/mcp`) lets AI agents draw directly onto your open canvas in real time and visually inspect via `render_canvas_image`.
  - **Headless / Proxy stdio mode**: Run `rustcalidraw --mcp` to proxy to the open GUI window or run headlessly when the GUI is closed (with `launch_gui` to pop open the window and sync the scene).
- **Import & Export**: `.excalidraw`-compatible JSON save/load, SVG export, and 2× HD PNG export.

## Running Locally

```powershell
# Launch the desktop GUI
cargo run

# Run all unit tests
cargo test

# Run as an MCP stdio server (proxies to live GUI if open, otherwise headless)
cargo run -- --mcp
```

## License

**Proprietary — All Rights Reserved.**  
See [LICENSE](./LICENSE) for full terms. Public availability on GitHub is for viewing only and does not grant permission to copy, modify, distribute, or use this software without explicit written permission from the copyright holder.
