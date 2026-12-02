//! Repeatable, opt-in in-game benchmark (diagnostics builds only).
//!
//! `VICTORY_BENCH_DIR` is an existing, empty directory outside the source
//! tree. `VICTORY_BENCH_ROUTE` names a UTF-8 route file. Creating `go` in the
//! directory arms the benchmark on the next successful present. The same
//! monotonic clock drives inputs and frame timing. This is not a deterministic
//! replay: game simulation, streaming and present scheduling can still vary.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Clone, Debug)]
struct Action {
    from: f64,
    to: f64,
    key: u8,
}

#[derive(Clone, Debug)]
struct Plan {
    warmup: f64,
    duration: f64,
    actions: Vec<Action>,
}

fn key(name: &str) -> Option<u8> {
    match name.trim().to_ascii_uppercase().as_str() {
        "UP" => Some(0x26),
        "DOWN" => Some(0x28),
        "LEFT" => Some(0x25),
        "RIGHT" => Some(0x27),
        "ENTER" => Some(0x0d),
        "SPACE" => Some(0x20),
        "SHIFT" => Some(0xa0),
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => Some(s.as_bytes()[0]),
        _ => None,
    }
}

fn parse_plan(text: &str) -> Result<Plan, String> {
    let mut warmup = None;
    let mut duration = None;
    let mut actions = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let fail = || format!("route: invalid line {}: {line}", i + 1);
        if let Some(value) = line.strip_prefix("warmup=") {
            if warmup.is_some() {
                return Err(fail());
            }
            warmup = Some(value.trim().parse::<f64>().map_err(|_| fail())?);
        } else if let Some(value) = line.strip_prefix("duration=") {
            if duration.is_some() {
                return Err(fail());
            }
            duration = Some(value.trim().parse::<f64>().map_err(|_| fail())?);
        } else {
            let parts: Vec<_> = line.split(',').map(str::trim).collect();
            if parts.len() != 3 || actions.len() >= 1024 {
                return Err(fail());
            }
            let from = parts[0].parse::<f64>().map_err(|_| fail())?;
            let to = parts[1].parse::<f64>().map_err(|_| fail())?;
            let key = key(parts[2]).ok_or_else(fail)?;
            if !from.is_finite() || !to.is_finite() || from < 0.0 || to <= from {
                return Err(fail());
            }
            actions.push(Action { from, to, key });
        }
    }
    let (warmup, duration) = (
        warmup.ok_or("route: warmup missing")?,
        duration.ok_or("route: duration missing")?,
    );
    if !warmup.is_finite()
        || !(0.0..=120.0).contains(&warmup)
        || !duration.is_finite()
        || !(1.0..=600.0).contains(&duration)
        || actions.iter().any(|a| a.to > duration)
    {
        return Err(
            "route: warmup must be 0..120 s, duration 1..600 s, and actions inside duration".into(),
        );
    }
    Ok(Plan {
        warmup,
        duration,
        actions,
    })
}

impl Plan {
    /// `None` after the deadline; an empty list during warmup or a pause.
    fn keys_at(&self, elapsed: f64) -> Option<Vec<u8>> {
        if elapsed >= self.warmup + self.duration {
            return None;
        }
        let t = elapsed - self.warmup;
        Some(
            self.actions
                .iter()
                .filter(|a| a.from <= t && t < a.to)
                .map(|a| a.key)
                .collect(),
        )
    }
}

#[derive(Default)]
struct Samples {
    frames_ms: Vec<f64>,
    peak_commit: Option<u64>,
    peak_working_set: Option<u64>,
    peak_vram: Option<u64>,
    last_memory_second: Option<u64>,
}

impl Samples {
    /// Intervals crossing either boundary are omitted, not attributed partly.
    fn frame(&mut self, previous: f64, now: f64, plan: &Plan) {
        if previous >= plan.warmup && now <= plan.warmup + plan.duration && now > previous {
            self.frames_ms.push((now - previous) * 1000.0);
        }
    }

    fn metrics(&self) -> Option<(f64, f64, f64)> {
        if self.frames_ms.is_empty() {
            return None;
        }
        let sum: f64 = self.frames_ms.iter().sum();
        let mut sorted = self.frames_ms.clone();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len().div_ceil(100);
        let slow = &sorted[sorted.len() - n..];
        Some((
            1000.0 * sorted.len() as f64 / sum,
            1000.0 * n as f64 / slow.iter().sum::<f64>(),
            *sorted.last()?,
        ))
    }
}

struct Bench {
    dir: PathBuf,
    plan: Plan,
    start: Option<Instant>,
    previous: Option<f64>,
    done: bool,
    samples: Samples,
}

fn configured() -> Result<Option<Bench>, String> {
    let Some(dir) = std::env::var_os("VICTORY_BENCH_DIR").filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let dir = PathBuf::from(dir);
    victory_core::ensure_outside_repo(&dir).map_err(|e| e.to_string())?;
    if !dir.is_dir() {
        return Err("benchmark directory must already exist".into());
    }
    let mut entries =
        std::fs::read_dir(&dir).map_err(|e| format!("cannot read benchmark directory: {e}"))?;
    if entries.next().is_some() {
        return Err("benchmark directory must be empty; use a new directory for each run".into());
    }
    let route = std::env::var_os("VICTORY_BENCH_ROUTE").ok_or("VICTORY_BENCH_ROUTE is missing")?;
    let text =
        std::fs::read_to_string(route).map_err(|e| format!("cannot read benchmark route: {e}"))?;
    let plan = parse_plan(&text)?;
    std::fs::write(dir.join("route.txt"), &text)
        .map_err(|e| format!("cannot copy benchmark route: {e}"))?;
    let mut config = String::from(
        "Record game version, driver, GPU, scene, save, bindings and cache state separately. This file may contain local paths.\n",
    );
    let mut variables: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| {
            let name = name.to_string_lossy();
            name.starts_with("VICTORY_")
                && name != "VICTORY_BENCH_DIR"
                && name != "VICTORY_BENCH_ROUTE"
        })
        .collect();
    variables.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, value) in variables {
        config.push_str(&format!(
            "{}={}\n",
            name.to_string_lossy(),
            value.to_string_lossy()
        ));
    }
    if let Some(file) = std::env::var_os("VICTORY_SKIP_FILE") {
        match std::fs::read(file) {
            Ok(bytes) => config.push_str(&format!(
                "skip_file_blake3={}\n",
                blake3::hash(&bytes).to_hex()
            )),
            Err(e) => config.push_str(&format!("skip_file_unreadable={e}\n")),
        }
    }
    std::fs::write(dir.join("settings.txt"), config)
        .map_err(|e| format!("cannot write benchmark settings: {e}"))?;
    tracing::info!(path = %dir.display(), "benchmark ready: create go in the benchmark directory after preparing the scene");
    Ok(Some(Bench {
        dir,
        plan,
        start: None,
        previous: None,
        done: false,
        samples: Samples::default(),
    }))
}

static BENCH: OnceLock<Mutex<Option<Bench>>> = OnceLock::new();

fn bench() -> &'static Mutex<Option<Bench>> {
    BENCH.get_or_init(|| {
        Mutex::new(match configured() {
            Ok(value) => value,
            Err(error) => {
                tracing::error!(%error, "benchmark disabled");
                None
            }
        })
    })
}

/// `Some` while the benchmark owns input, including warmup (an empty list).
/// A monotonic deadline releases keys even if presents stop.
pub fn keys() -> Option<Vec<u8>> {
    let guard = bench().lock().unwrap_or_else(|e| e.into_inner());
    let b = guard.as_ref()?;
    if b.done {
        return None;
    }
    b.plan.keys_at(b.start?.elapsed().as_secs_f64())
}

#[cfg(windows)]
fn process_memory() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: current process handle and a properly sized writable structure.
    (unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) } != 0)
        .then_some((c.PagefileUsage as u64, c.WorkingSetSize as u64))
}

/// Called only for successful title presents. `vram` is queried at most once
/// per second; these samples include benchmark instrumentation overhead.
#[cfg(windows)]
pub(crate) fn presented(vram: impl FnOnce() -> Option<u64>) {
    let mut guard = bench().lock().unwrap_or_else(|e| e.into_inner());
    let Some(b) = guard.as_mut() else {
        return;
    };
    if b.done {
        return;
    }
    let now = Instant::now();
    if b.start.is_none() {
        if !b.dir.join("go").is_file() {
            return;
        }
        b.start = Some(now);
        b.previous = Some(0.0);
        tracing::info!("benchmark started");
        return;
    }
    let elapsed = now.duration_since(b.start.unwrap()).as_secs_f64();
    if let Some(previous) = b.previous {
        b.samples.frame(previous, elapsed, &b.plan);
    }
    b.previous = Some(elapsed);
    if elapsed >= b.plan.warmup && elapsed <= b.plan.warmup + b.plan.duration {
        let second = (elapsed - b.plan.warmup) as u64;
        if b.samples.last_memory_second != Some(second) {
            b.samples.last_memory_second = Some(second);
            if let Some((commit, working_set)) = process_memory() {
                b.samples.peak_commit = Some(b.samples.peak_commit.unwrap_or(0).max(commit));
                b.samples.peak_working_set =
                    Some(b.samples.peak_working_set.unwrap_or(0).max(working_set));
            }
            if let Some(bytes) = vram() {
                b.samples.peak_vram = Some(b.samples.peak_vram.unwrap_or(0).max(bytes));
            }
        }
    }
    if elapsed >= b.plan.warmup + b.plan.duration {
        b.done = true;
        let samples = std::mem::take(&mut b.samples);
        let dir = b.dir.clone();
        let plan = b.plan.clone();
        // No disk I/O or sorting on the present thread.
        std::thread::spawn(move || {
            if let Err(e) = write_report(&dir, &plan, &samples) {
                tracing::error!(error = %e, "benchmark report failed");
            } else {
                tracing::info!(path = %dir.display(), "benchmark report complete");
            }
        });
    }
}

#[cfg(windows)]
fn write_report(dir: &std::path::Path, plan: &Plan, samples: &Samples) -> std::io::Result<()> {
    use std::fmt::Write as _;
    let mut csv = String::from("frame,interval_ms\n");
    for (i, ms) in samples.frames_ms.iter().enumerate() {
        let _ = writeln!(csv, "{},{ms:.4}", i + 1);
    }
    std::fs::write(dir.join("frames.csv"), csv)?;
    let mut result = format!(
        "Victory benchmark v1\nstatus=complete\nwarmup_seconds={}\nduration_seconds={}\nframe_intervals={}\n",
        plan.warmup,
        plan.duration,
        samples.frames_ms.len()
    );
    match samples.metrics() {
        Some((fps, low, max)) => {
            let _ = writeln!(
                result,
                "fps_mean={fps:.3}\nfps_1_percent_low={low:.3}\nframe_max_ms={max:.3}"
            );
        }
        None => result.push_str("metrics=unavailable (no complete frame intervals)\n"),
    }
    if let Some(n) = samples.peak_commit {
        let _ = writeln!(result, "peak_process_commit_bytes={n}");
    }
    if let Some(n) = samples.peak_working_set {
        let _ = writeln!(result, "peak_process_working_set_bytes={n}");
    }
    if let Some(n) = samples.peak_vram {
        let _ = writeln!(result, "peak_local_vram_bytes={n}");
    }
    result.push_str("FPS uses intervals between successful title present calls, not displayed/generated frames. Memory peaks are sampled about once per second.\nNot a deterministic scene replay; compare only runs with the same scene and settings.\n");
    // Publish the result only after both files are fully written.
    let temporary = dir.join("result.tmp");
    std::fs::write(&temporary, result)?;
    std::fs::rename(temporary, dir.join("result.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_parsing_and_validation() {
        let p = parse_plan("# test\nwarmup=2\nduration=10\n0, 2, W\n2, 4, Left\n").unwrap();
        assert_eq!(p.actions[0].key, b'W');
        assert_eq!(p.actions[1].key, 0x25);
        for bad in [
            "warmup=0\nduration=nan",
            "warmup=0\nduration=4\n0,5,W",
            "warmup=0\nduration=4\n2,1,W",
            "warmup=0\nduration=4\n0,1,BOGUS",
            "warmup=0\nwarmup=1\nduration=4",
        ] {
            assert!(parse_plan(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn keys_follow_warmup_overlap_and_deadline() {
        let p = parse_plan("warmup=2\nduration=4\n0,2,W\n1,3,L").unwrap();
        assert_eq!(p.keys_at(1.9), Some(vec![]));
        assert_eq!(p.keys_at(2.0), Some(vec![b'W']));
        assert_eq!(p.keys_at(3.0), Some(vec![b'W', b'L']));
        assert_eq!(p.keys_at(4.0), Some(vec![b'L']));
        assert_eq!(p.keys_at(5.0), Some(vec![]));
        assert_eq!(p.keys_at(6.0), None);
    }
    #[cfg(windows)]
    #[test]
    fn trigger_starts_input_and_finishes_report() {
        let dir = tempfile::tempdir().unwrap();
        let plan = parse_plan("warmup=0\nduration=1\n0,0.9,W").unwrap();
        // Do not inspect or write any benchmark paths from the test runner's environment.
        BENCH.get_or_init(|| Mutex::new(None));
        {
            let mut state = bench().lock().unwrap_or_else(|e| e.into_inner());
            *state = Some(Bench {
                dir: dir.path().to_path_buf(),
                plan,
                start: None,
                previous: None,
                done: false,
                samples: Samples::default(),
            });
        }
        assert!(keys().is_none());
        presented(|| Some(34));
        assert!(keys().is_none());
        std::fs::write(dir.path().join("go"), "").unwrap();
        presented(|| Some(34));
        assert_eq!(keys(), Some(vec![b'W']));
        {
            let mut state = bench().lock().unwrap();
            let b = state.as_mut().unwrap();
            b.start = Some(Instant::now() - std::time::Duration::from_millis(500));
            b.previous = Some(0.4);
        }
        presented(|| Some(34));
        {
            let mut state = bench().lock().unwrap();
            state.as_mut().unwrap().start =
                Some(Instant::now() - std::time::Duration::from_millis(1100));
        }
        assert!(keys().is_none());
        presented(|| Some(34));
        for _ in 0..200 {
            if dir.path().join("result.txt").is_file() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let report = std::fs::read_to_string(dir.path().join("result.txt")).unwrap();
        assert!(report.contains("status=complete"));
        assert!(report.contains("frame_intervals=1"));
        assert!(report.contains("peak_local_vram_bytes=34"));
        *bench().lock().unwrap() = None;
    }
    #[cfg(windows)]
    #[test]
    fn writes_report_with_real_frames_and_memory() {
        let dir = tempfile::tempdir().unwrap();
        let plan = parse_plan("warmup=0\nduration=3").unwrap();
        let samples = Samples {
            frames_ms: vec![10.0, 20.0],
            peak_commit: Some(12),
            peak_vram: Some(34),
            ..Default::default()
        };
        write_report(dir.path(), &plan, &samples).unwrap();
        let report = std::fs::read_to_string(dir.path().join("result.txt")).unwrap();
        assert!(report.contains("fps_mean=66.667"));
        assert!(report.contains("fps_1_percent_low=50.000"));
        assert!(report.contains("peak_local_vram_bytes=34"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("frames.csv")).unwrap(),
            "frame,interval_ms\n1,10.0000\n2,20.0000\n"
        );
    }
    #[test]
    fn excludes_boundary_intervals_and_uses_slowest_one_percent() {
        let p = parse_plan("warmup=2\nduration=10").unwrap();
        let mut s = Samples::default();
        s.frame(1.9, 2.1, &p);
        s.frame(2.1, 2.2, &p);
        s.frame(2.2, 2.4, &p);
        s.frame(11.9, 12.1, &p);
        assert_eq!(s.frames_ms.len(), 2);
        let (mean, low, max) = s.metrics().unwrap();
        assert!((mean - 6.6666667).abs() < 1e-5);
        assert!((low - 5.0).abs() < 1e-5);
        assert!((max - 200.0).abs() < 1e-5);
        assert!(Samples::default().metrics().is_none());
    }
}
