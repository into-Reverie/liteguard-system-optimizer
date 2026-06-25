use crate::database::{AppUsageStats, Database};
use serde::Serialize;

// ========== 数据结构 ==========

#[derive(Serialize, Clone)]
pub struct Recommendation {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,   // "memory" | "startup" | "performance"
    pub severity: String,   // "info" | "warning" | "critical"
    pub target_app: String,
}

// ========== 分析引擎 ==========

/// 根据采集到的使用数据生成智能建议
pub fn generate_recommendations(db: &Database) -> Vec<Recommendation> {
    let stats = match db.get_usage_stats() {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let total_samples = db.get_sample_count().unwrap_or(0);
    if total_samples < 3 {
        return vec![Recommendation {
            id: "collecting".to_string(),
            title: "数据采集中".to_string(),
            description: "LiteGuard 正在收集你的使用习惯数据，请稍等几分钟后再来查看智能建议。数据越多，建议越准确。".to_string(),
            category: "info".to_string(),
            severity: "info".to_string(),
            target_app: "".to_string(),
        }];
    }

    let mut recs = Vec::new();

    // 规则 1：内存占用大户
    for app in &stats {
        let max_mem_mb = app.max_memory as f64 / (1024.0 * 1024.0);
        let avg_mem_mb = app.avg_memory / (1024.0 * 1024.0);

        if max_mem_mb > 1024.0 {
            // 峰值超过 1GB
            recs.push(Recommendation {
                id: format!("mem_hog_{}", app.name),
                title: format!("「{}」内存占用较高", app.name),
                description: format!(
                    "峰值内存 {:.0}MB，平均 {:.0}MB。如果不常用，可以考虑在「内存管理」中终止它，或在「启动项管理」中禁用其自启动。",
                    max_mem_mb, avg_mem_mb
                ),
                category: "memory".to_string(),
                severity: if max_mem_mb > 2048.0 { "critical" } else { "warning" }.to_string(),
                target_app: app.name.clone(),
            });
        }
    }

    // 规则 2：持续运行但 CPU 占用低的进程（可能是后台服务）
    for app in &stats {
        let appearance_ratio = app.sample_count as f64 / total_samples.max(1) as f64;
        if appearance_ratio > 0.8 && app.avg_cpu < 0.5 && app.sample_count > 10 {
            let mem_mb = app.avg_memory / (1024.0 * 1024.0);
            if mem_mb > 50.0 {
                recs.push(Recommendation {
                    id: format!("idle_bg_{}", app.name),
                    title: format!("「{}」长期后台运行", app.name),
                    description: format!(
                        "几乎每次采样都能看到它，但 CPU 占用仅 {:.1}%，平均内存 {:.0}MB。如果不需要常驻后台，可以考虑关闭或禁用自启动。",
                        app.avg_cpu, mem_mb
                    ),
                    category: "performance".to_string(),
                    severity: "info".to_string(),
                    target_app: app.name.clone(),
                });
            }
        }
    }

    // 规则 3：采样总数足够时给出总体评估
    if total_samples > 20 {
        let high_mem_apps: Vec<&AppUsageStats> = stats
            .iter()
            .filter(|s| s.avg_memory / (1024.0 * 1024.0) > 200.0)
            .take(5)
            .collect();

        if high_mem_apps.len() >= 3 {
            let names: Vec<&str> = high_mem_apps.iter().map(|a| a.name.as_str()).collect();
            recs.push(Recommendation {
                id: "multi_heavy".to_string(),
                title: "多个重量级应用同时运行".to_string(),
                description: format!(
                    "检测到 {} 个应用平均内存占用超过 200MB：{}。建议不同时使用时关闭部分应用以释放内存。",
                    high_mem_apps.len(),
                    names.join("、")
                ),
                category: "memory".to_string(),
                severity: "warning".to_string(),
                target_app: "".to_string(),
            });
        }
    }

    // 如果没有产生任何建议，给一个正面反馈
    if recs.is_empty() {
        recs.push(Recommendation {
            id: "all_good".to_string(),
            title: "系统状态良好".to_string(),
            description: "目前没有发现需要优化的项目。LiteGuard 会持续监控并学习你的使用习惯，有新建议时会通知你。".to_string(),
            category: "info".to_string(),
            severity: "info".to_string(),
            target_app: "".to_string(),
        });
    }

    recs
}
