//! Runs real child processes through the whole server lifecycle.
//!
//! The test executable doubles as the "Java runtime": when EmberHost starts it
//! with `-version` or `-jar` it behaves like Java running a Minecraft server.
//! That keeps the test honest about processes, pipes and files on every
//! platform without downloading anything.

use emberhost_lib::{
    backups,
    core::Core,
    diagnostics::{self, ExitKind},
    events::EventSink,
    servers::{
        import::{self, ImportRequest},
        install, lifecycle,
        model::Status,
        properties, registry, worlds,
    },
};
use serde_json::Value;
use std::{
    io::{BufRead, Write},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

fn fake_java(args: &[String]) -> bool {
    if args.iter().any(|a| a == "-version") {
        eprintln!("    java.home = /nonexistent\n    java.vendor = Fake\n    java.version = 21.0.1\n    os.arch = amd64");
        return true;
    }
    if !args.iter().any(|a| a == "-jar") {
        return false;
    }
    assert!(args.iter().any(|a| a.starts_with("-Xmx")), "memory limit missing: {args:?}");
    let say = |m: &str| {
        println!("[12:00:00] [Server thread/INFO]: {m}");
        std::io::stdout().flush().unwrap();
    };
    let mode = std::fs::read_to_string("mode.txt").unwrap_or_default();
    if mode == "nomemory" {
        eprintln!("Error occurred during initialization of VM\nCould not reserve enough space for object heap");
        std::process::exit(1);
    }
    let props = std::fs::read_to_string("server.properties").unwrap();
    let port: u16 = props.lines().find_map(|l| l.strip_prefix("server-port=")).unwrap().parse().unwrap();
    let _listener = std::net::TcpListener::bind(("0.0.0.0", port)).unwrap();
    std::fs::create_dir_all("world").unwrap();
    std::fs::write("world/level.dat", "original").unwrap();
    std::fs::write("world/session.lock", "x").unwrap();
    say("Done (0.100s)! For help, type \"help\"");
    for line in std::io::stdin().lock().lines() {
        match line.unwrap().as_str() {
            "stop" if mode == "hang" => say("Refusing"),
            "stop" => {
                say("Stopping server");
                std::process::exit(0);
            }
            "save-all flush" => say("Saved the game"),
            "crash" => {
                println!("[12:00:01] [Server thread/ERROR]: Encountered an unexpected exception");
                println!("java.lang.OutOfMemoryError: Java heap space");
                say("Stopping server");
                std::process::exit(1);
            }
            "quit-in-game" => {
                say("Stopping server");
                std::process::exit(0);
            }
            "join" => {
                say("UUID of player Alex is 069a79f4-44e9-4726-a5be-fca90e38aaf5");
                say("Alex joined the game");
            }
            "flood" => (0..20_000).for_each(|i| println!("[12:00:02] [Server thread/INFO]: line {i}")),
            other => say(&format!("ran: {other}")),
        }
    }
    std::process::exit(0);
}

#[derive(Default)]
struct Recorder(Mutex<Vec<(String, Value)>>);
impl EventSink for Recorder {
    fn emit(&self, name: &str, payload: Value) {
        self.0.lock().unwrap().push((name.into(), payload));
    }
}

struct Env {
    core: Arc<Core>,
    events: Arc<Recorder>,
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("EMBERHOST_DATA_DIR", dir.path());
        let events = Arc::new(Recorder::default());
        let core = Core::new(dir.path(), events.clone()).unwrap();
        Self { core, events, dir }
    }

    fn server(&self, name: &str, mode: &str) -> String {
        let src = self.dir.path().join(format!("src-{name}"));
        std::fs::create_dir_all(&src).unwrap();
        jar(&src.join("server.jar"));
        std::fs::write(src.join("mode.txt"), mode).unwrap();
        let id = import::run(&self.core, ImportRequest { path: src.display().to_string(), name: name.into(), in_place: false, max_ram_mb: 512 }).unwrap();
        let port = install::next_port(&self.core).unwrap();
        registry::update(&self.core, &id, |c| {
            c.java_path = Some(std::env::current_exe().unwrap().display().to_string());
            registry::set_port(c, port)
        })
        .unwrap();
        install::accept_eula(&registry::get(&self.core, &id).unwrap().dir).unwrap();
        id
    }

    async fn until(&self, id: &str, want: Status) {
        let t = Instant::now();
        loop {
            let s = registry::runtime(&self.core, id).unwrap().status();
            if s == want {
                return;
            }
            assert!(t.elapsed() < Duration::from_secs(30), "waited for {want:?}, still {s:?}: {:?}", self.tail(id));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn log_has(&self, id: &str, text: &str) {
        let t = Instant::now();
        while !self.tail(id).iter().any(|l| l.contains(text)) {
            assert!(t.elapsed() < Duration::from_secs(20), "console never showed {text:?}: {:?}", self.tail(id));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn tail(&self, id: &str) -> Vec<String> {
        registry::runtime(&self.core, id).unwrap().console.lock().unwrap().tail(5000)
    }

    async fn up(&self, id: &str) {
        lifecycle::start(&self.core, id).await.unwrap();
        self.until(id, Status::Running).await;
    }
}

fn jar(path: &Path) {
    let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    w.start_file("META-INF/MANIFEST.MF", o).unwrap();
    w.write_all(b"Main-Class: net.minecraft.bundler.Main\n").unwrap();
    w.start_file("version.json", o).unwrap();
    w.write_all(br#"{"id":"1.21.4","java_version":21}"#).unwrap();
    w.finish().unwrap();
}

async fn runs_commands_stops_and_restarts(e: &Env) {
    let id = e.server("Basic", "");
    e.up(&id).await;
    let again = lifecycle::start(&e.core, &id).await.unwrap_err();
    assert_eq!(again.code, "state", "a second process must be refused");
    lifecycle::send(&e.core, &id, "/say hello").unwrap();
    e.log_has(&id, "ran: say hello").await;
    assert!(lifecycle::send(&e.core, &id, "a\nstop").is_err());
    lifecycle::send(&e.core, &id, "join").unwrap();
    e.log_has(&id, "Alex joined the game").await;
    let players = emberhost_lib::servers::players::list(&e.core, &id).unwrap();
    assert!(players[0].online && players[0].uuid.as_deref() == Some("069a79f4-44e9-4726-a5be-fca90e38aaf5"));

    let pid = registry::runtime(&e.core, &id).unwrap().state.lock().unwrap().pid;
    lifecycle::restart(&e.core, &id).await.unwrap();
    e.until(&id, Status::Running).await;
    assert_ne!(pid, registry::runtime(&e.core, &id).unwrap().state.lock().unwrap().pid);

    lifecycle::stop(&e.core, &id).await.unwrap();
    e.until(&id, Status::Stopped).await;
    assert!(diagnostics::list(&e.core, Some(&id), false).unwrap().is_empty(), "a requested stop is not a crash");
    e.up(&id).await;
    lifecycle::send(&e.core, &id, "quit-in-game").unwrap();
    e.until(&id, Status::Stopped).await;
    assert!(diagnostics::list(&e.core, Some(&id), false).unwrap().is_empty(), "stopping in game is not a crash");
}

async fn simultaneous_starts_make_one_process(e: &Env) {
    let id = e.server("Race", "");
    let r = futures_util::future::join_all((0..8).map(|_| lifecycle::start(&e.core, &id))).await;
    assert_eq!(r.iter().filter(|r| r.is_ok()).count(), 1);
    e.until(&id, Status::Running).await;
    lifecycle::stop(&e.core, &id).await.unwrap();
    e.until(&id, Status::Stopped).await;
}

async fn explains_crashes(e: &Env) {
    let id = e.server("Crash", "");
    e.up(&id).await;
    lifecycle::send(&e.core, &id, "crash").unwrap();
    e.until(&id, Status::Crashed).await;
    let r = &diagnostics::list(&e.core, Some(&id), true).unwrap()[0];
    assert_eq!((r.kind, r.exit_code, r.findings[0].id.as_str()), (ExitKind::Crash, Some(1), "memory"));
    diagnostics::dismiss(&e.core, &id).unwrap();
    assert!(diagnostics::list(&e.core, Some(&id), true).unwrap().is_empty());

    let id = e.server("NoStart", "nomemory");
    lifecycle::start(&e.core, &id).await.unwrap();
    e.until(&id, Status::Failed).await;
    let r = &diagnostics::list(&e.core, Some(&id), true).unwrap()[0];
    assert_eq!((r.kind, r.findings[0].id.as_str()), (ExitKind::FailedStart, "memory"));
}

async fn refuses_bad_starts(e: &Env) {
    let id = e.server("Checks", "");
    let cfg = registry::get(&e.core, &id).unwrap();
    std::fs::write(cfg.dir.join("eula.txt"), "eula=false").unwrap();
    assert_eq!(lifecycle::start(&e.core, &id).await.unwrap_err().code, "eula");
    assert_eq!(registry::runtime(&e.core, &id).unwrap().status(), Status::Stopped);
    install::accept_eula(&cfg.dir).unwrap();

    let taken = std::net::TcpListener::bind(("0.0.0.0", cfg.port)).unwrap();
    assert_eq!(lifecycle::start(&e.core, &id).await.unwrap_err().code, "port");
    e.until(&id, Status::Failed).await;
    drop(taken);
    e.up(&id).await;
    lifecycle::stop(&e.core, &id).await.unwrap();
    e.until(&id, Status::Stopped).await;
}

async fn force_only_when_asked(e: &Env) {
    let id = e.server("Hang", "hang");
    {
        let mut p = e.core.prefs();
        p.stop_timeout_secs = 1;
        *e.core.prefs.write().unwrap() = p;
    }
    e.up(&id).await;
    lifecycle::stop(&e.core, &id).await.unwrap();
    let t = Instant::now();
    while !e.events.0.lock().unwrap().iter().any(|(n, _)| n == "stop-timeout") {
        assert!(t.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(registry::runtime(&e.core, &id).unwrap().status(), Status::Stopping, "must not be killed without consent");
    lifecycle::kill(&e.core, &id).unwrap();
    e.until(&id, Status::Stopped).await;
}

async fn large_output_stays_bounded(e: &Env) {
    let id = e.server("Flood", "");
    e.up(&id).await;
    lifecycle::send(&e.core, &id, "flood").unwrap();
    e.log_has(&id, "line 19999").await;
    assert!(e.tail(&id).len() <= 5000);
    lifecycle::stop(&e.core, &id).await.unwrap();
    e.until(&id, Status::Stopped).await;
}

async fn backs_up_live_and_restores(e: &Env) {
    let id = e.server("Backup", "");
    e.up(&id).await;
    let b = backups::create(&e.core, &id, false, "manual").await.unwrap();
    e.log_has(&id, "ran: save-on").await;
    assert_eq!(backups::restore(&e.core, &b.id).await.unwrap_err().code, "state", "never restore under a live server");
    lifecycle::stop(&e.core, &id).await.unwrap();
    e.until(&id, Status::Stopped).await;

    let dir = registry::get(&e.core, &id).unwrap().dir;
    std::fs::write(dir.join("world/level.dat"), "ruined").unwrap();
    std::fs::write(dir.join("later.txt"), "x").unwrap();
    backups::restore(&e.core, &b.id).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("world/level.dat")).unwrap(), "original");
    assert!(!dir.join("later.txt").exists());
    let all = backups::list(&e.core, Some(&id)).unwrap();
    assert!(all.iter().any(|b| b.backup.trigger == "pre_restore"), "a recovery copy must exist");

    let copy = backups::restore_as_new(&e.core, &b.id, "Copy").await.unwrap();
    assert_ne!(registry::get(&e.core, &copy).unwrap().port, registry::get(&e.core, &id).unwrap().port);
    e.up(&copy).await;
    lifecycle::stop(&e.core, &copy).await.unwrap();
    e.until(&copy, Status::Stopped).await;

    std::fs::OpenOptions::new().append(true).open(&b.path).unwrap().write_all(b"x").unwrap();
    assert_eq!(backups::verify(&e.core, &b.id).await.unwrap_err().code, "damaged");
}

async fn world_changes_are_backed_up(e: &Env) {
    let id = e.server("Worlds", "");
    e.up(&id).await;
    assert_eq!(worlds::remove(&e.core, &id, "world", Some("7".into())).await.unwrap_err().code, "state");
    lifecycle::stop(&e.core, &id).await.unwrap();
    e.until(&id, Status::Stopped).await;
    let dir = registry::get(&e.core, &id).unwrap().dir;
    worlds::remove(&e.core, &id, "world", Some("7".into())).await.unwrap();
    assert!(!dir.join("world").exists());
    assert_eq!(properties::read(&dir)["level-seed"], "7");
    assert!(backups::list(&e.core, Some(&id)).unwrap().iter().any(|b| b.backup.trigger == "pre_reset"));
}

async fn survives_reopening(e: &Env) {
    let id = e.server("Persist", "");
    e.up(&id).await;
    // A second session over the same data, as after EmberHost itself crashed.
    let again = Core::new(e.dir.path(), Arc::new(Recorder::default())).unwrap();
    let v = registry::views(&again).unwrap().into_iter().find(|v| v.config.id == id).unwrap();
    assert!(v.orphaned && v.config.name == "Persist");
    assert_eq!(lifecycle::start(&again, &id).await.unwrap_err().code, "orphan");
    lifecycle::kill(&again, &id).unwrap();
    e.until(&id, Status::Crashed).await;
    let third = Core::new(e.dir.path(), Arc::new(Recorder::default())).unwrap();
    assert!(!registry::views(&third).unwrap().into_iter().find(|v| v.config.id == id).unwrap().orphaned);
}

async fn removing_deletes_only_on_request(e: &Env) {
    let id = e.server("Remove", "");
    let dir = registry::get(&e.core, &id).unwrap().dir;
    registry::remove(&e.core, &id, false).unwrap();
    assert!(dir.is_dir());
    let id = e.server("Remove2", "");
    let dir = registry::get(&e.core, &id).unwrap().dir;
    registry::remove(&e.core, &id, true).unwrap();
    assert!(!dir.exists());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if fake_java(&args) {
        return;
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        macro_rules! run {
            ($($t:ident),*) => {$(
                let t = Instant::now();
                let env = Env::new();
                $t(&env).await;
                println!("ok  {} ({} ms)", stringify!($t), t.elapsed().as_millis());
            )*};
        }
        run!(
            runs_commands_stops_and_restarts,
            simultaneous_starts_make_one_process,
            explains_crashes,
            refuses_bad_starts,
            force_only_when_asked,
            large_output_stays_bounded,
            backs_up_live_and_restores,
            world_changes_are_backed_up,
            survives_reopening,
            removing_deletes_only_on_request
        );
    });
    println!("lifecycle: all passed");
}
