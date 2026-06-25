mod analyzer;
mod collector;
mod database;
mod process;
mod startup;

use database::{AppUsageStats, Database};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use sysinfo::System;

// ========== 数据结构 ==========

#[derive(Serialize, Clone)]
pub struct SystemInfo {
    pub cpu_usage: f32,
    pub total_memory: u64,
    pub used_memory: u64,
    pub total_swap: u64,
    pub used_swap: u64,
    pub cpu_cores: usize,
    pub system_name: String,
    pub os_version: String,
}

#[derive(Serialize, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory: u64,
    pub is_critical: bool,
}

// ========== 应用状态 ==========

pub struct AppState {
    pub system: Mutex<System>,
    pub db: Arc<Mutex<Database>>,
}

// ========== 系统信息命令 ==========

#[tauri::command]
fn get_system_info(state: tauri::State<AppState>) -> SystemInfo {
    let mut sys = state.system.lock().unwrap();
    sys.refresh_cpu_all();
    sys.refresh_memory();
    SystemInfo {
        cpu_usage: sys.global_cpu_usage(),
        total_memory: sys.total_memory(),
        used_memory: sys.used_memory(),
        total_swap: sys.total_swap(),
        used_swap: sys.used_swap(),
        cpu_cores: sys.cpus().len(),
        system_name: System::long_os_version().unwrap_or_else(|| "Unknown".to_string()),
        os_version: System::os_version().unwrap_or_else(|| "Unknown".to_string()),
    }
}

#[tauri::command]
fn get_process_list(state: tauri::State<AppState>) -> Vec<ProcessInfo> {
    let mut sys = state.system.lock().unwrap();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut processes: Vec<ProcessInfo> = sys
        .processes()
        .iter()
        .map(|(pid, proc)| ProcessInfo {
            pid: pid.as_u32(),
            name: proc.name().to_string_lossy().to_string(),
            cpu_usage: proc.cpu_usage(),
            memory: proc.memory(),
            is_critical: process::is_critical_process(&proc.name().to_string_lossy()),
        })
        .collect();
    processes.sort_by(|a, b| b.memory.cmp(&a.memory));
    processes
}

// ========== 启动项管理命令 ==========

#[tauri::command]
fn get_startup_items() -> Vec<startup::StartupItem> {
    startup::get_startup_items()
}

#[tauri::command]
fn toggle_startup_item(name: String, command: String, currently_enabled: bool) -> Result<String, String> {
    if currently_enabled {
        startup::disable_startup_item(&name)?;
        Ok(format!("已禁用启动项: {}", name))
    } else {
        startup::enable_startup_item(&name, &command)?;
        Ok(format!("已启用启动项: {}", name))
    }
}

// ========== 进程管理命令 ==========

#[tauri::command]
fn kill_process(pid: u32, name: String) -> Result<String, String> {
    process::safe_kill_process(pid, &name)
}

// ========== 智能分析命令 ==========

#[tauri::command]
fn get_usage_stats(state: tauri::State<AppState>) -> Vec<AppUsageStats> {
    let db = state.db.lock().unwrap();
    db.get_usage_stats().unwrap_or_default()
}

#[tauri::command]
fn get_recommendations(state: tauri::State<AppState>) -> Vec<analyzer::Recommendation> {
    let db = state.db.lock().unwrap();
    analyzer::generate_recommendations(&db)
}

#[tauri::command]
fn get_collection_status(state: tauri::State<AppState>) -> CollectionStatus {
    let db = state.db.lock().unwrap();
    let sample_count = db.get_sample_count().unwrap_or(0);
    let last_sample = db.get_last_sample_time().unwrap_or(None);
    CollectionStatus {
        total_samples: sample_count,
        last_sample_time: last_sample.unwrap_or_else(|| "暂无数据".to_string()),
        is_collecting: sample_count > 0 || true, // 采集器始终在运行
    }
}

#[derive(Serialize)]
struct CollectionStatus {
    total_samples: i64,
    last_sample_time: String,
    is_collecting: bool,
}

// ========== 入口 ==========

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 初始化系统信息
    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();

    // 初始化数据库（存放在用户文档目录）
    let db_path = {
        let mut path = std::env::var("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("."));
        path.push("LiteGuard");
        std::fs::create_dir_all(&path).ok();
        path.push("liteguard.db");
        path.to_string_lossy().to_string()
    };

    let db = Database::new(&db_path).expect("无法初始化数据库");
    let db = Arc::new(Mutex::new(db));

    // 启动后台采集线程（每 60 秒采样一次）
    let collector_sys = System::new_all();
    collector::spawn_collector(Arc::clone(&db), collector_sys, 60);

    // 启动 Tauri 应用
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            system: Mutex::new(sys),
            db,
        })
        .invoke_handler(tauri::generate_handler![
            get_system_info,
            get_process_list,
            get_startup_items,
            toggle_startup_item,
            kill_process,
            get_usage_stats,
            get_recommendations,
            get_collection_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
