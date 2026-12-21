mod app;
mod engine;
mod io;
mod mcp;
mod model;
mod ui;

#[cfg(test)]
mod tests;

use app::RustcalidrawApp;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let mut run_mcp_stdio = false;
    let mut port_override: Option<u16> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--mcp" => run_mcp_stdio = true,
            "--mcp-port" => {
                if let Some(p) = args.get(i + 1).and_then(|s| s.parse::<u16>().ok()) {
                    port_override = Some(p);
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    if run_mcp_stdio {
        let settings = io::project_json::load_app_settings();
        let port = port_override.unwrap_or(settings.mcp_port);
        if let Err(err) = mcp::stdio_server::run_stdio_server(port) {
            eprintln!("Rustcalidraw MCP stdio server error: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rustcalidraw")
            .with_inner_size([1520.0, 940.0])
            .with_min_inner_size([840.0, 560.0]),
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        "Rustcalidraw",
        options,
        Box::new(move |cc| Ok(Box::new(RustcalidrawApp::new(cc, port_override)))),
    )
}
