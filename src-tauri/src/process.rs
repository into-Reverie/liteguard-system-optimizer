/// 关键系统进程名单 — 这些进程绝不能被终止
const CRITICAL_PROCESSES: &[&str] = &[
    "csrss.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "smss.exe",
    "wininit.exe",
    "svchost.exe",
    "explorer.exe",
    "System",
    "Idle",
    "dwm.exe",
    "conhost.exe",
    "runtimebroker.exe",
    "sihost.exe",
    "taskhostw.exe",
    "ctfmon.exe",
    "fontdrvhost.exe",
    "lsaiso.exe",
    "SecurityHealthService.exe",
    "WmiPrvSE.exe",
    "SearchIndexer.exe",
    "spoolsv.exe",
    "liteguard.exe", // 不能杀自己
];

/// 检查进程是否是关键系统进程
pub fn is_critical_process(name: &str) -> bool {
    let name_lower = name.to_lowercase();
    CRITICAL_PROCESSES
        .iter()
        .any(|&critical| name_lower == critical.to_lowercase())
}

/// 安全终止进程
/// - 拒绝终止关键进程
/// - 使用 taskkill 命令（Windows 内置工具）
pub fn safe_kill_process(pid: u32, name: &str) -> Result<String, String> {
    // 安全检查
    if is_critical_process(name) {
        return Err(format!(
            "「{}」是系统关键进程，终止它可能导致系统不稳定，已拒绝操作。",
            name
        ));
    }

    // 使用 taskkill 终止进程
    let output = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/F"])
        .output()
        .map_err(|e| format!("执行 taskkill 失败: {}", e))?;

    if output.status.success() {
        Ok(format!("已成功终止进程 {}（PID: {}）", name, pid))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let msg = format!("{}{}", stdout, stderr);
        // taskkill 权限不足时返回 exit code 1
        if msg.contains("拒绝访问") || msg.contains("Access is denied") {
            Err(format!(
                "权限不足，无法终止「{}」。可能需要以管理员身份运行 LiteGuard。",
                name
            ))
        } else {
            Err(format!("终止进程失败: {}", msg.trim()))
        }
    }
}
