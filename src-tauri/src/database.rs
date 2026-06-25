use rusqlite::{params, Connection, Result};
use serde::Serialize;
use std::sync::Mutex;

// ========== 数据结构 ==========

/// 进程使用采样记录
#[derive(Debug)]
pub struct ProcessSample {
    pub process_name: String,
    pub pid: u32,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
}

/// 聚合后的应用使用概况
#[derive(Serialize, Clone, Debug)]
pub struct AppUsageStats {
    pub name: String,
    pub sample_count: i64,
    pub avg_memory: f64,
    pub max_memory: i64,
    pub avg_cpu: f64,
    pub first_seen: String,
    pub last_seen: String,
    pub total_active_hours: f64, // sample_count * 采样间隔(分钟) / 60
}

// ========== 数据库管理 ==========

pub struct Database {
    conn: Connection,
}

impl Database {
    /// 创建数据库并初始化表结构
    pub fn new(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS process_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                process_name TEXT NOT NULL,
                pid INTEGER NOT NULL,
                memory_bytes INTEGER NOT NULL,
                cpu_percent REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_samples_time ON process_samples(timestamp);
            CREATE INDEX IF NOT EXISTS idx_samples_name ON process_samples(process_name);",
        )?;
        Ok(Database { conn })
    }

    /// 插入一批进程采样
    pub fn insert_samples(&self, samples: &[ProcessSample]) -> Result<()> {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let mut stmt = self.conn.prepare_cached(
            "INSERT INTO process_samples (timestamp, process_name, pid, memory_bytes, cpu_percent)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for sample in samples {
            stmt.execute(params![now, sample.process_name, sample.pid, sample.memory_bytes, sample.cpu_percent])?;
        }
        Ok(())
    }

    /// 获取应用使用统计（聚合查询）
    pub fn get_usage_stats(&self) -> Result<Vec<AppUsageStats>> {
        let mut stmt = self.conn.prepare(
            "SELECT
                process_name,
                COUNT(*) as sample_count,
                AVG(memory_bytes) as avg_mem,
                MAX(memory_bytes) as max_mem,
                AVG(cpu_percent) as avg_cpu,
                MIN(timestamp) as first_seen,
                MAX(timestamp) as last_seen
             FROM process_samples
             GROUP BY process_name
             ORDER BY sample_count DESC
             LIMIT 30",
        )?;

        let rows = stmt.query_map([], |row| {
            let count: i64 = row.get(1)?;
            // 假设每 60 秒采样一次
            let hours = count as f64 * 1.0 / 60.0;
            Ok(AppUsageStats {
                name: row.get(0)?,
                sample_count: count,
                avg_memory: row.get(2)?,
                max_memory: row.get(3)?,
                avg_cpu: row.get(4)?,
                first_seen: row.get(5)?,
                last_seen: row.get(6)?,
                total_active_hours: hours,
            })
        })?;

        rows.collect()
    }

    /// 获取采样总数
    pub fn get_sample_count(&self) -> Result<i64> {
        self.conn.query_row("SELECT COUNT(*) FROM process_samples", [], |row| row.get(0))
    }

    /// 清理 7 天前的旧数据
    pub fn cleanup_old_data(&self) -> Result<usize> {
        self.conn.execute(
            "DELETE FROM process_samples WHERE timestamp < datetime('now', '-7 days')",
            [],
        )
    }

    /// 获取最近的采样时间
    pub fn get_last_sample_time(&self) -> Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT MAX(timestamp) FROM process_samples")?;
        let result: Option<String> = stmt.query_row([], |row| row.get(0))?;
        Ok(result)
    }
}

// 线程安全的包装器
pub type SharedDatabase = Mutex<Database>;
