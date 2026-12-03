// Prevents console window on Windows
#![windows_subsystem = "windows"]

fn main() {
    // Configured compact tokio runtime (2 worker threads) to prevent resource bloat
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .thread_name("noctilun-worker")
        .enable_all()
        .build()
        .expect("Failed to initialize lightweight Tokio runtime");

    let _guard = runtime.enter();
    noctilun::run();
}
