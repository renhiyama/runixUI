use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use notify::{Watcher, RecursiveMode, Config};
use runix_hmr::HmrHost;

#[cfg(not(feature = "dynamic"))]
use hmr_logic::{get_message, get_color};

// In dev mode, we use VERSION to avoid OS file locking/caching
#[cfg(feature = "dynamic")]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(feature = "dynamic")]
static VERSION: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "dynamic")]
fn load_logic_dynamic() -> (String, HmrHost) {
    let src_path = "target/debug/libhmr_logic.so";
    let v = VERSION.fetch_add(1, Ordering::SeqCst);
    let temp_path = format!("target/debug/hmr_logic_v{}.tmp", v);
    
    std::fs::copy(src_path, &temp_path).expect("Failed to copy HMR logic library");
    (temp_path.clone(), HmrHost::load(&temp_path))
}

fn main() {
    println!("=== Runix STABLE HMR Host ===");

    #[cfg(feature = "dynamic")]
    {
        // Cleanup any stale files from previous runs
        if let Ok(entries) = std::fs::read_dir("target/debug") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with("hmr_logic_v") && name_str.ends_with(".tmp") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }

        println!("Mode: DYNAMIC (HMR Enabled)");
        let (mut current_path, host) = load_logic_dynamic();
        let host = Arc::new(Mutex::new(host));
        let mut last_reload = std::time::Instant::now();
        let cooldown = Duration::from_secs(1);

        // Setup watcher
        let (tx, rx) = std::sync::mpsc::channel();
        let mut watcher = notify::RecommendedWatcher::new(tx, Config::default()).unwrap();
        watcher.watch(Path::new("examples/hmr_logic/src/lib.rs"), RecursiveMode::NonRecursive).unwrap();

        println!("Watching for changes in examples/hmr_logic/src/lib.rs (1s cooldown)...");

        loop {
            if let Ok(Ok(event)) = rx.try_recv() {
                if event.kind.is_modify() && last_reload.elapsed() > cooldown {
                    last_reload = std::time::Instant::now();
                    thread::sleep(Duration::from_millis(50));
                    println!("\n[HMR] Change detected! Rebuilding...");
                    
                    let status = std::process::Command::new("cargo")
                        .args(["build", "-p", "hmr_logic"])
                        .status()
                        .expect("Failed to run cargo build");
                    
                    if status.success() {
                        println!("[HMR] Rebuild successful. Reloading...");
                        let (next_path, next_host) = load_logic_dynamic();
                        
                        let old_path = {
                            let mut host_guard = host.lock().unwrap();
                            *host_guard = next_host; // Old host dropped here
                            std::mem::replace(&mut current_path, next_path)
                        };

                        // Now it's safe to delete the old file
                        let _ = std::fs::remove_file(&old_path);
                        
                        let host_guard = host.lock().unwrap();
                        println!("[HMR] New Message: {}", host_guard.get_message());
                        println!("[HMR] New Color: {:08x}", host_guard.get_color());
                        println!("[HMR] Cleaned up: {}", old_path);
                    }
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[cfg(not(feature = "dynamic"))]
    {
        println!("Mode: STATIC (Release)");
        println!("Message: STABLE STATIC LOADED");
    }
}
