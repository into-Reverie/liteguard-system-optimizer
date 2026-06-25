use serde::Serialize;
use winreg::enums::*;
use winreg::RegKey;

// ========== 数据结构 ==========

#[derive(Serialize, Clone)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub enabled: bool,
    pub location: String, // "用户启动项" 或 "系统启动项"
    pub can_toggle: bool, // HKCU 可修改，HKLM 需要管理员权限
}

// ========== 注册表路径常量 ==========

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

// ========== 公开接口 ==========

/// 获取所有启动项（HKCU + HKLM）
pub fn get_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    // 读取用户启动项 (HKCU)
    if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY) {
        for result in hkcu.enum_values() {
            if let Ok((name, value)) = result {
                if let Some(command) = reg_value_to_string(&value) {
                    items.push(StartupItem {
                        name,
                        command,
                        enabled: true,
                        location: "用户启动项".to_string(),
                        can_toggle: true,
                    });
                }
            }
        }
    }

    // 读取系统启动项 (HKLM) — 只读展示
    if let Ok(hklm) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(RUN_KEY) {
        for result in hklm.enum_values() {
            if let Ok((name, value)) = result {
                if let Some(command) = reg_value_to_string(&value) {
                    items.push(StartupItem {
                        name,
                        command,
                        enabled: true,
                        location: "系统启动项".to_string(),
                        can_toggle: false, // 需要管理员权限
                    });
                }
            }
        }
    }

    // 按名称排序
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

/// 禁用启动项（仅支持 HKCU）
pub fn disable_startup_item(name: &str) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_key = hkcu
        .open_subkey_with_flags(RUN_KEY, KEY_WRITE)
        .map_err(|e| format!("无法打开注册表: {}", e))?;

    run_key
        .delete_value(name)
        .map_err(|e| format!("无法删除启动项: {}", e))?;

    Ok(())
}

/// 启用启动项（写入 HKCU Run 键）
pub fn enable_startup_item(name: &str, command: &str) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_key = hkcu
        .open_subkey_with_flags(RUN_KEY, KEY_WRITE)
        .map_err(|e| format!("无法打开注册表: {}", e))?;

    run_key
        .set_value(name, &command.to_string())
        .map_err(|e| format!("无法写入启动项: {}", e))?;

    Ok(())
}

// ========== 内部工具 ==========

fn reg_value_to_string(value: &winreg::RegValue) -> Option<String> {
    match value.vtype {
        REG_SZ | REG_EXPAND_SZ => {
            // RegValue 的 bytes 是 UTF-16 编码
            let words: Vec<u16> = value
                .bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            // 去掉末尾的 null 终止符
            let trimmed = words.iter().copied().take_while(|&w| w != 0).collect::<Vec<_>>();
            Some(String::from_utf16_lossy(&trimmed))
        }
        _ => None,
    }
}
