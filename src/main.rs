use deno_core::v8;
use deno_core::{JsRuntime, RuntimeOptions};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};
mod extentions;
mod internals;

const HEAP_SIZE: usize = 64 * 1024 * 1024; // 64MB
const TIMEOUT: u64 = 10000; // 10 seconds in milliseconds

#[cfg(target_os = "macos")]
fn get_footprint(pid: u32) -> Option<String> {
  std::process::Command::new("footprint")
    .args(["-p", &pid.to_string()])
    .output()
    .ok()
    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
}

#[cfg(not(target_os = "macos"))]
fn get_footprint(_pid: u32) -> Option<String> {
  None
}

fn main() {
    let file_path = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: {} <file_path>", std::env::args().next().unwrap());
        std::process::exit(1);
    });

    let path = std::path::Path::new(&file_path);

    if !path.exists() {
        eprintln!("Error: file not found: {file_path}");
        std::process::exit(1);
    }

    let js_code = match std::fs::read_to_string(path) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error reading {file_path}: {e}");
            std::process::exit(1);
        }
    };

    let blob_store = std::sync::Arc::new(
        deno_web::BlobStore::default(), // internals::LoggedBlobStore::new()
    );

    let mut runtime = JsRuntime::new(RuntimeOptions {
        module_loader: Some(Rc::new(internals::ExtModuleLoader)),
        create_params: Some(v8::CreateParams::default().heap_limits(0, HEAP_SIZE)),
        extensions: vec![
            deno_webidl::deno_webidl::init(),
            deno_web::deno_web::init(
                blob_store,
                None,
                deno_web::InMemoryBroadcastChannel::default(),
            ),
            extentions::bootstrap::init(),
        ],
        ..Default::default()
    });

    let handle = runtime.v8_isolate().thread_safe_handle();
    let handle_ptr = Box::into_raw(Box::new(handle)) as *mut std::ffi::c_void;
    runtime
        .v8_isolate()
        .add_near_heap_limit_callback(near_heap_limit_callback, handle_ptr);

    let timeout_handle = runtime.v8_isolate().thread_safe_handle();
    thread::spawn(move || {
        let start = Instant::now();
        let timeout = Duration::from_millis(TIMEOUT);
        loop {
            thread::sleep(Duration::from_millis(200));
            if start.elapsed() >= timeout {
                eprintln!("Timeout ({TIMEOUT}ms) reached, terminating script");
                timeout_handle.terminate_execution();
                break;
            } else {
                if let Some(footprint) = get_footprint(std::process::id()) {
                    eprintln!("Footprint:\n{footprint}");
                }
            }
        }
    });

    let result = runtime.execute_script("index.js", js_code);
    println!("Result: {:?}", result);

    std::process::exit(0);
}

extern "C" fn near_heap_limit_callback(
    data: *mut std::ffi::c_void,
    current_heap_limit: usize,
    _initial_heap_limit: usize,
) -> usize {
    eprintln!(
        "Heap limit reached ({} MB), terminating script",
        current_heap_limit / (1024 * 1024),
    );
    let handle = unsafe { &*(data as *const v8::IsolateHandle) };
    handle.terminate_execution();
    current_heap_limit * 2
}
