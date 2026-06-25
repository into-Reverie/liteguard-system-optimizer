use crate::database::{Database, ProcessSample};
use std::sync::Arc;
use sysinfo::System;

/// 从当前系统状态采集进程样本
pub fn collect_samples(sys: &mut System) -> Vec<ProcessSample> {
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    sys.processes()
        .iter()
        .filter(|(_, proc)| proc.memory() > 1024 * 1024) // 只记录内存 > 1MB 的进程
        .map(|(pid, proc)| ProcessSample {
            process_name: proc.name().to_string_lossy().to_string(),
            pid: pid.as_u32(),
            memory_bytes: proc.memory(),
            cpu_percent: proc.cpu_usage(),
        })
        .collect()
}

/// 启动后台采集线程
/// - interval_secs: 采样间隔（秒），原型阶段建议 60 秒
pub fn spawn_collector(db: Arc<std::sync::Mutex<Database>>, mut sys: System, interval_secs: u64) {
    std::thread::spawn(move || loop {
        let samples = collect_samples(&mut sys);
        if let Ok(database) = db.lock() {
            let _ = database.insert_samples(&samples);
        }
        std::thread::sleep(std::time::Duration::from_secs(interval_secs));
    });
}
