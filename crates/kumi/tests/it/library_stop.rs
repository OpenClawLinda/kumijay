//! Stopping a learner mid-measurement. Its own binary: the measuring worker is named by an environment variable.
#[path = "../support/library.rs"]
mod fixture;
use fixture::Studio;
use kumi_common::abort::Signal;
use kumi_library::learn::{learn, LearnOptions, LearnPhase};
use std::{
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[tokio::test]
async fn a_stop_doesnt_wait_for_the_measurement_under_way() {
    use std::os::unix::fs::PermissionsExt;
    let studio = Studio::new();
    let worker = studio.dir.join("hanging-worker");
    let said = studio.dir.join("worker-pid");
    std::fs::create_dir_all(&studio.dir).unwrap();
    std::fs::write(&worker, format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n", said.display())).unwrap();
    std::fs::set_permissions(&worker, std::fs::Permissions::from_mode(0o700)).unwrap();
    // This binary's only test reads it, after it's set.
    std::env::set_var("KUMI_LIBRARY_MEASURE_BIN", &worker);
    let signal = Signal::new();
    let stop = signal.clone();
    let mut options = LearnOptions::new(studio.plan(1), signal);
    // The stop waits for the worker, not for a clock: the worker says it's running by writing its pid, and a stop
    // given before it has is one that leaves nothing to end (and nothing to read at the end of this test).
    let stopped: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    let given = stopped.clone();
    let waiting = Arc::new(AtomicBool::new(false));
    let pid_file = said.clone();
    options.on_progress = Some(Rc::new(move |progress| {
        if progress.phase != LearnPhase::Sounds || waiting.swap(true, Ordering::SeqCst) {
            return;
        }
        let (stop, pid_file, given) = (stop.clone(), pid_file.clone(), given.clone());
        std::thread::spawn(move || {
            // Its pid, not just its file: the shell makes the file a moment before it writes into it, and a stop
            // landing in between would leave nothing for the end of this test to read.
            let until = Instant::now() + Duration::from_secs(60);
            let said_pid = |file: &std::path::Path| std::fs::read_to_string(file).is_ok_and(|said| !said.trim().is_empty());
            while !said_pid(&pid_file) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            *given.lock().unwrap() = Some(Instant::now());
            stop.cancel();
        });
    }));
    assert!(learn(options).await.unwrap_err().is_aborted());
    let given = stopped.lock().unwrap().expect("the worker started, and the stop was given once it had");
    // Not the pool's 90 s timeout: from the stop, the measurement is left, and its worker ended.
    assert!(given.elapsed() < Duration::from_secs(10), "{:?}", given.elapsed());
    let pid: libc::pid_t = std::fs::read_to_string(&said).unwrap().trim().parse().unwrap();
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "the worker is gone");
}
