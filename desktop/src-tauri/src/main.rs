//! VidCraft desktop (Tauri v2).
//!
//! Starts the built-in VidCraft web server on 127.0.0.1:7765 in a background
//! thread, then opens a native window pointing at http://127.0.0.1:7765.
//! The UI is identical to `vidcraft serve` (single-page Web UI).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::TcpStream;
use std::time::Duration;

fn main() {
    let config = vidcraft_core::VidCraftConfig::load().unwrap_or_default();

    // Start the local web server in a background thread
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        rt.block_on(async {
            if let Err(e) = vidcraft_cli::web::serve(7765, config).await {
                eprintln!("vidcraft web server error: {}", e);
            }
        });
    });

    // Wait until the server accepts connections (max ~5s)
    for _ in 0..50 {
        if TcpStream::connect(("127.0.0.1", 7765)).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running VidCraft desktop");
}
