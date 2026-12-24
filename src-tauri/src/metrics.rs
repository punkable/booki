//! Live system metrics for the System and Battery widgets.

use super::*;

/// Live system metrics for the dock widgets (CPU %, memory, network throughput).
pub(crate) static SYS: Mutex<Option<sysinfo::System>> = Mutex::new(None);

pub(crate) static NETS: Mutex<Option<(sysinfo::Networks, std::time::Instant)>> = Mutex::new(None);

/// The disks, and when they were last measured.
pub(crate) static DISKS: Mutex<Option<(sysinfo::Disks, std::time::Instant)>> = Mutex::new(None);

/// Free space changes slowly, and measuring it opens every volume.
const DISKS_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

pub(crate) static OWN_PROCS: Mutex<Option<sysinfo::System>> = Mutex::new(None);

/// What Booki itself costs right now: the app process plus every process it
/// started (the WebView2 browser, renderer and GPU processes), so the figure
/// matches what Task Manager shows grouped under Booki.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppUsage {
    /// The dock: Booki's own process, in megabytes.
    pub(crate) dock_mb: u64,
    /// The web views that are open, Settings itself among them.
    pub(crate) window_mb: u64,
    /// Share of the whole machine's CPU (0–100), averaged since the last call.
    pub(crate) cpu: f32,
    processes: usize,
}

#[tauri::command]
pub(crate) async fn app_usage() -> Result<AppUsage, String> {
    tauri::async_runtime::spawn_blocking(collect_app_usage)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) fn collect_app_usage() -> AppUsage {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate};
    let mut guard = OWN_PROCS.lock().unwrap();
    let sys = guard.get_or_insert_with(sysinfo::System::new);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let own = Pid::from_u32(std::process::id());
    let procs = sys.processes();
    let mut family = std::collections::HashSet::from([own]);
    // Parents can be listed after their children, so repeat until stable.
    loop {
        let before = family.len();
        for (pid, proc_) in procs {
            if proc_
                .parent()
                .is_some_and(|parent| family.contains(&parent))
            {
                family.insert(*pid);
            }
        }
        if family.len() == before {
            break;
        }
    }
    let (mut dock, mut window, mut cpu, mut count) = (0u64, 0u64, 0f32, 0usize);
    for pid in &family {
        if let Some(proc_) = procs.get(pid) {
            // What only it uses, as Task Manager counts: what programs share
            // would be counted once for each of them.
            let memory = win::private_memory(pid.as_u32()).unwrap_or_else(|| proc_.memory());
            if *pid == own {
                dock = memory;
            } else {
                window += memory;
            }
            cpu += proc_.cpu_usage();
            count += 1;
        }
    }
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    AppUsage {
        dock_mb: dock / 1024 / 1024,
        window_mb: window / 1024 / 1024,
        cpu: (cpu / cores).clamp(0.0, 100.0),
        processes: count,
    }
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct SystemStats {
    pub(crate) cpu: f32,
    pub(crate) mem: f32,
    pub(crate) mem_used_mb: u64,
    pub(crate) mem_total_mb: u64,
    pub(crate) net_down_kbps: u64,
    pub(crate) net_up_kbps: u64,
    pub(crate) disk: f32,
    pub(crate) disk_used_gb: u64,
    pub(crate) disk_total_gb: u64,
    pub(crate) uptime_secs: u64,
    pub(crate) battery: i32,
    pub(crate) charging: bool,
}

/// The last sample, with when it was taken.
static LAST: Mutex<Option<(SystemStats, std::time::Instant)>> = Mutex::new(None);

/// CPU and network are measured between two samples; two in the same instant
/// would show a load that never was.
const APART: std::time::Duration = std::time::Duration::from_secs(1);

/// The load now, for a card or panel that just opened. While one is on the
/// screen, `on_screen` keeps sending it.
#[tauri::command]
pub(crate) async fn system_stats() -> Result<SystemStats, String> {
    tauri::async_runtime::spawn_blocking(system_stats_now)
        .await
        .map_err(|error| error.to_string())
}

/// A new sample, or the last one if it was taken just now.
pub(crate) fn system_stats_now() -> SystemStats {
    let mut last = LAST.lock().unwrap();
    if let Some((stats, _)) = last.as_ref().filter(|(_, at)| at.elapsed() < APART) {
        return stats.clone();
    }
    let stats = collect_system_stats();
    *last = Some((stats.clone(), std::time::Instant::now()));
    stats
}

/// Keeps its handles, so CPU and network are measured since the last call.
fn collect_system_stats() -> SystemStats {
    let mut guard = SYS.lock().unwrap();
    let sys = guard.get_or_insert_with(sysinfo::System::new);
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let cpu = sys.global_cpu_usage();
    let total = sys.total_memory().max(1);
    let used = sys.used_memory();
    let mem = (used as f64 / total as f64 * 100.0) as f32;

    let mut nguard = NETS.lock().unwrap();
    let entry = nguard.get_or_insert_with(|| {
        (
            sysinfo::Networks::new_with_refreshed_list(),
            std::time::Instant::now(),
        )
    });
    entry.0.refresh(true);
    let secs = entry.1.elapsed().as_secs_f64().max(0.001);
    entry.1 = std::time::Instant::now();
    let (mut down, mut up) = (0u64, 0u64);
    for data in entry.0.values() {
        down += data.received();
        up += data.transmitted();
    }
    // Disk usage (aggregate across mounted disks) + system uptime. Keep the disk
    // list cached and just refresh its figures each poll — re-enumerating every
    // volume (opening handles) on every tick was needless work.
    let mut dguard = DISKS.lock().unwrap();
    let (disks, measured) = dguard.get_or_insert_with(|| {
        (
            sysinfo::Disks::new_with_refreshed_list(),
            std::time::Instant::now(),
        )
    });
    if measured.elapsed() > DISKS_EVERY {
        // The list too: a USB drive may have come or gone.
        disks.refresh(true);
        *measured = std::time::Instant::now();
    }
    let (mut dtotal, mut davail) = (0u64, 0u64);
    for d in disks.iter() {
        dtotal += d.total_space();
        davail += d.available_space();
    }
    let dused = dtotal.saturating_sub(davail);
    let disk = if dtotal > 0 {
        (dused as f64 / dtotal as f64 * 100.0) as f32
    } else {
        0.0
    };
    let gb = 1024 * 1024 * 1024;

    let (battery, charging) = battery_status();

    SystemStats {
        cpu,
        mem,
        mem_used_mb: used / 1024 / 1024,
        mem_total_mb: total / 1024 / 1024,
        net_down_kbps: (down as f64 / secs / 1024.0) as u64,
        net_up_kbps: (up as f64 / secs / 1024.0) as u64,
        disk,
        disk_used_gb: dused / gb,
        disk_total_gb: dtotal / gb,
        uptime_secs: sysinfo::System::uptime(),
        battery,
        charging,
    }
}

/// Fullscreen alerts should not wake CPU, network and disk collectors.
#[tauri::command]
pub(crate) fn battery_status() -> (i32, bool) {
    // Battery (Windows only). -1 = no battery (e.g. a desktop).
    #[cfg(windows)]
    let (battery, charging) = unsafe {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut s).is_ok()
            && s.BatteryFlag & 128 == 0
            && s.BatteryLifePercent != 255
        {
            (s.BatteryLifePercent as i32, s.ACLineStatus == 1)
        } else {
            (-1, false)
        }
    };
    #[cfg(not(windows))]
    let (battery, charging) = (-1i32, false);

    (battery, charging)
}
