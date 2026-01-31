use tauri::{Emitter, WebviewUrl, WebviewWindowBuilder};
use tokio::io::AsyncReadExt;
use tokio::net::windows::named_pipe::ServerOptions;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet])
        .setup(|app| {
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let pipe_name = r"\\.\\pipe\\TarkovCrashPipe";
                loop {
                    // Create the named pipe server
                    // We attempt to create it. If it fails (e.g., already exists), we wait and retry.
                    let server = ServerOptions::new()
                        .first_pipe_instance(true)
                        .create(pipe_name);

                    match server {
                        Ok(mut server) => {
                            // Wait for a client to connect
                            if server.connect().await.is_ok() {
                                // Read data
                                let mut buffer = [0u8; 4096];
                                match server.read(&mut buffer).await {
                                    Ok(n) if n > 0 => {
                                        // The data is likely UTF-16LE bytes as per the C++ snippet (wchar_t)
                                        let u16_vec: Vec<u16> = buffer[..n]
                                            .chunks_exact(2)
                                            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
                                            .collect();

                                        if let Ok(msg) = String::from_utf16(&u16_vec) {
                                            println!("Received crash info: {}", msg);
                                            
                                            // Create a unique label for the window
                                            let timestamp = SystemTime::now()
                                                .duration_since(UNIX_EPOCH)
                                                .unwrap()
                                                .as_millis();
                                            let label = format!("crash_window_{}", timestamp);
                                            
                                            let encoded_msg = urlencoding::encode(&msg);
                                            let url = format!("index.html?crash_msg={}", encoded_msg);

                                            let _ = WebviewWindowBuilder::new(
                                                &app_handle,
                                                &label,
                                                WebviewUrl::App(url.into())
                                            )
                                            .title("Crash Detected")
                                            .inner_size(600.0, 400.0)
                                            .build();
                                        }
                                    }
                                    Ok(_) => {
                                        // EOF
                                    }
                                    Err(e) => {
                                        eprintln!("Error reading from pipe: {}", e);
                                    }
                                }
                            }
                            // The server instance is dropped here, closing the pipe instance.
                        }
                        Err(e) => {
                            eprintln!("Failed to create named pipe: {}", e);
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                    }
                    // Small delay to prevent tight loop in case of errors
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}