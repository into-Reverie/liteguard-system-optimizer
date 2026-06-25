<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  // ========== 类型定义 ==========
  interface SystemInfo {
    cpu_usage: number;
    total_memory: number;
    used_memory: number;
    total_swap: number;
    used_swap: number;
    cpu_cores: number;
    system_name: string;
    os_version: string;
  }

  interface ProcessInfo {
    pid: number;
    name: string;
    cpu_usage: number;
    memory: number;
    is_critical: boolean;
  }

  interface StartupItem {
    name: string;
    command: string;
    enabled: boolean;
    location: string;
    can_toggle: boolean;
  }

  interface AppUsageStats {
    name: string;
    sample_count: number;
    avg_memory: number;
    max_memory: number;
    avg_cpu: number;
    first_seen: string;
    last_seen: string;
    total_active_hours: number;
  }

  interface Recommendation {
    id: string;
    title: string;
    description: string;
    category: string;
    severity: string;
    target_app: string;
  }

  interface CollectionStatus {
    total_samples: number;
    last_sample_time: string;
    is_collecting: boolean;
  }

  // ========== 导航状态 ==========
  type Tab = "dashboard" | "startup" | "memory" | "insights";
  let activeTab = $state<Tab>("dashboard");

  // ========== 系统数据 ==========
  let sysInfo = $state<SystemInfo | null>(null);
  let processes = $state<ProcessInfo[]>([]);
  let startupItems = $state<StartupItem[]>([]);
  let lastUpdate = $state<string>("");
  let isLoading = $state(false);

  // ========== 进程列表状态 ==========
  let sortField = $state<"memory" | "cpu_usage" | "name">("memory");
  let sortAsc = $state(false);
  let searchText = $state("");
  let killConfirm = $state<{ pid: number; name: string } | null>(null);
  let killResult = $state<{ ok: boolean; msg: string } | null>(null);

  // ========== 启动项状态 ==========
  let startupLoading = $state(false);
  let toggleMsg = $state<{ ok: boolean; msg: string } | null>(null);

  // ========== 智能分析状态 ==========
  let usageStats = $state<AppUsageStats[]>([]);
  let recommendations = $state<Recommendation[]>([]);
  let collectionStatus = $state<CollectionStatus | null>(null);
  let insightsLoading = $state(false);

  // ========== 工具函数 ==========
  function formatBytes(bytes: number): string {
    if (bytes === 0) return "0 B";
    const units = ["B", "KB", "MB", "GB", "TB"];
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return (bytes / Math.pow(1024, i)).toFixed(1) + " " + units[i];
  }

  function formatPercent(val: number): string {
    return val.toFixed(1) + "%";
  }

  function getUsageColor(percent: number): string {
    if (percent >= 90) return "#ef4444";
    if (percent >= 70) return "#f59e0b";
    return "#22c55e";
  }

  function getUsageLabel(percent: number): string {
    if (percent >= 90) return "高负载";
    if (percent >= 70) return "中等";
    return "正常";
  }

  function shortPath(cmd: string): string {
    // 提取可执行文件名
    const match = cmd.match(/([^\\\/]+\.exe)/i);
    return match ? match[1] : cmd;
  }

  // ========== 数据获取 ==========
  async function fetchDashboard() {
    isLoading = true;
    try {
      const [sys, procs] = await Promise.all([
        invoke<SystemInfo>("get_system_info"),
        invoke<ProcessInfo[]>("get_process_list"),
      ]);
      sysInfo = sys;
      processes = procs;
      lastUpdate = new Date().toLocaleTimeString("zh-CN");
    } catch (e) {
      console.error("Failed to fetch system info:", e);
    }
    isLoading = false;
  }

  async function fetchStartup() {
    startupLoading = true;
    try {
      startupItems = await invoke<StartupItem[]>("get_startup_items");
    } catch (e) {
      console.error("Failed to fetch startup items:", e);
    }
    startupLoading = false;
  }

  async function toggleStartup(item: StartupItem) {
    toggleMsg = null;
    try {
      const msg = await invoke<string>("toggle_startup_item", {
        name: item.name,
        command: item.command,
        currentlyEnabled: item.enabled,
      });
      toggleMsg = { ok: true, msg };
      await fetchStartup(); // 刷新列表
    } catch (e) {
      toggleMsg = { ok: false, msg: String(e) };
    }
  }

  async function handleKill(pid: number, name: string) {
    if (killConfirm && killConfirm.pid === pid) {
      // 二次确认，执行
      try {
        const msg = await invoke<string>("kill_process", { pid, name });
        killResult = { ok: true, msg };
        await fetchDashboard(); // 刷新
      } catch (e) {
        killResult = { ok: false, msg: String(e) };
      }
      killConfirm = null;
      setTimeout(() => (killResult = null), 4000);
    } else {
      // 第一次点击，弹出确认
      killConfirm = { pid, name };
      setTimeout(() => {
        if (killConfirm?.pid === pid) killConfirm = null;
      }, 5000);
    }
  }

  async function fetchInsights() {
    insightsLoading = true;
    try {
      const [stats, recs, status] = await Promise.all([
        invoke<AppUsageStats[]>("get_usage_stats"),
        invoke<Recommendation[]>("get_recommendations"),
        invoke<CollectionStatus>("get_collection_status"),
      ]);
      usageStats = stats;
      recommendations = recs;
      collectionStatus = status;
    } catch (e) {
      console.error("Failed to fetch insights:", e);
    }
    insightsLoading = false;
  }

  function severityColor(sev: string): string {
    if (sev === "critical") return "var(--red)";
    if (sev === "warning") return "var(--yellow)";
    return "var(--accent)";
  }

  function categoryLabel(cat: string): string {
    if (cat === "memory") return "内存";
    if (cat === "startup") return "启动";
    if (cat === "performance") return "性能";
    return "信息";
  }

  // ========== 排序 ==========
  function sortBy(field: "memory" | "cpu_usage" | "name") {
    if (sortField === field) {
      sortAsc = !sortAsc;
    } else {
      sortField = field;
      sortAsc = false;
    }
  }

  let sortedProcesses = $derived.by(() => {
    let filtered = processes;
    if (searchText) {
      const q = searchText.toLowerCase();
      filtered = processes.filter((p) => p.name.toLowerCase().includes(q));
    }
    return [...filtered].sort((a, b) => {
      let cmp = 0;
      if (sortField === "name") {
        cmp = a.name.localeCompare(b.name);
      } else {
        cmp = a[sortField] - b[sortField];
      }
      return sortAsc ? cmp : -cmp;
    });
  });

  let memoryPercent = $derived(
    sysInfo ? (sysInfo.used_memory / sysInfo.total_memory) * 100 : 0
  );

  let swapPercent = $derived(
    sysInfo && sysInfo.total_swap > 0
      ? (sysInfo.used_swap / sysInfo.total_swap) * 100
      : 0
  );

  let enabledCount = $derived(startupItems.filter((i) => i.enabled).length);

  // ========== 初始化 ==========
  fetchDashboard();
  fetchStartup();
  fetchInsights();
  setInterval(fetchDashboard, 2000);
  setInterval(fetchInsights, 30000); // 每 30 秒刷新分析数据
</script>

<div class="app">
  <!-- 顶部栏 -->
  <header class="header">
    <div class="header-left">
      <span class="logo">LG</span>
      <h1>LiteGuard</h1>
    </div>
    <nav class="tabs">
      <button
        class="tab"
        class:active={activeTab === "dashboard"}
        onclick={() => (activeTab = "dashboard")}
      >
        系统监控
      </button>
      <button
        class="tab"
        class:active={activeTab === "startup"}
        onclick={() => (activeTab = "startup")}
      >
        启动项管理
      </button>
      <button
        class="tab"
        class:active={activeTab === "memory"}
        onclick={() => (activeTab = "memory")}
      >
        内存管理
      </button>
      <button
        class="tab"
        class:active={activeTab === "insights"}
        onclick={() => { activeTab = "insights"; fetchInsights(); }}
      >
        智能建议
      </button>
    </nav>
    <div class="header-right">
      {#if sysInfo}
        <span class="os-info">{sysInfo.system_name}</span>
      {/if}
      <span class="update-time">
        {#if isLoading}<span class="spinner"></span>{/if}
        {lastUpdate || "--"}
      </span>
    </div>
  </header>

  <!-- ========== 系统监控 Tab ========== -->
  {#if activeTab === "dashboard" && sysInfo}
    <div class="cards">
      <div class="card">
        <div class="card-header">
          <span class="card-icon cpu-icon">C</span>
          <div>
            <div class="card-title">CPU 使用率</div>
            <div class="card-subtitle">{sysInfo.cpu_cores} 核心</div>
          </div>
        </div>
        <div class="card-body">
          <div class="big-number" style:color={getUsageColor(sysInfo.cpu_usage)}>
            {formatPercent(sysInfo.cpu_usage)}
          </div>
          <div class="usage-label" style:color={getUsageColor(sysInfo.cpu_usage)}>
            {getUsageLabel(sysInfo.cpu_usage)}
          </div>
          <div class="progress-bar">
            <div class="progress-fill" style:width="{Math.min(sysInfo.cpu_usage, 100)}%" style:background-color={getUsageColor(sysInfo.cpu_usage)}></div>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-header">
          <span class="card-icon mem-icon">M</span>
          <div>
            <div class="card-title">内存使用</div>
            <div class="card-subtitle">{formatBytes(sysInfo.used_memory)} / {formatBytes(sysInfo.total_memory)}</div>
          </div>
        </div>
        <div class="card-body">
          <div class="big-number" style:color={getUsageColor(memoryPercent)}>
            {formatPercent(memoryPercent)}
          </div>
          <div class="usage-label" style:color={getUsageColor(memoryPercent)}>
            {getUsageLabel(memoryPercent)}
          </div>
          <div class="progress-bar">
            <div class="progress-fill" style:width="{Math.min(memoryPercent, 100)}%" style:background-color={getUsageColor(memoryPercent)}></div>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-header">
          <span class="card-icon swap-icon">S</span>
          <div>
            <div class="card-title">交换空间</div>
            <div class="card-subtitle">{formatBytes(sysInfo.used_swap)} / {formatBytes(sysInfo.total_swap)}</div>
          </div>
        </div>
        <div class="card-body">
          <div class="big-number" style:color={getUsageColor(swapPercent)}>
            {formatPercent(swapPercent)}
          </div>
          <div class="usage-label" style:color={getUsageColor(swapPercent)}>
            {getUsageLabel(swapPercent)}
          </div>
          <div class="progress-bar">
            <div class="progress-fill" style:width="{Math.min(swapPercent, 100)}%" style:background-color={getUsageColor(swapPercent)}></div>
          </div>
        </div>
      </div>
    </div>

    <!-- 快速进程概览 -->
    <div class="section">
      <div class="section-header">
        <h2>占用内存最多的进程</h2>
        <button class="link-btn" onclick={() => (activeTab = "memory")}>查看全部 →</button>
      </div>
      <div class="quick-list">
        {#each processes.slice(0, 5) as proc}
          <div class="quick-item">
            <span class="quick-name">{proc.name}</span>
            <span class="quick-mem" style:color={proc.is_critical ? "var(--text-muted)" : "var(--text-primary)"}>
              {formatBytes(proc.memory)}
            </span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <!-- ========== 启动项管理 Tab ========== -->
  {#if activeTab === "startup"}
    <div class="page-content">
      <div class="page-header">
        <div>
          <h2>启动项管理</h2>
          <p class="page-desc">管理开机自启动程序，减少不必要的启动项可显著加快开机速度。</p>
        </div>
        <div class="startup-stats">
          <span class="stat-badge">共 {startupItems.length} 项</span>
          <span class="stat-badge active">已启用 {enabledCount} 项</span>
        </div>
      </div>

      {#if toggleMsg}
        <div class="toast" class:error={!toggleMsg.ok}>
          {toggleMsg.msg}
          <button class="toast-close" onclick={() => (toggleMsg = null)}>×</button>
        </div>
      {/if}

      {#if startupLoading}
        <div class="loading-inline"><span class="spinner"></span> 加载中...</div>
      {:else if startupItems.length === 0}
        <div class="empty-state">
          <p>未检测到注册表启动项</p>
        </div>
      {:else}
        <div class="startup-list">
          {#each startupItems as item}
            <div class="startup-item" class:disabled={!item.enabled}>
              <div class="startup-info">
                <div class="startup-name">{item.name}</div>
                <div class="startup-path" title={item.command}>{shortPath(item.command)}</div>
                <span class="startup-location">{item.location}</span>
              </div>
              <div class="startup-actions">
                {#if item.can_toggle}
                  <button
                    class="toggle-btn"
                    class:enabled={item.enabled}
                    onclick={() => toggleStartup(item)}
                  >
                    {item.enabled ? "已启用" : "已禁用"}
                  </button>
                {:else}
                  <span class="toggle-locked" title="需要管理员权限">🔒 只读</span>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <!-- ========== 内存管理 Tab ========== -->
  {#if activeTab === "memory" && sysInfo}
    <div class="page-content">
      <div class="page-header">
        <div>
          <h2>内存管理</h2>
          <p class="page-desc">查看进程内存占用详情，可安全终止非关键进程释放资源。</p>
        </div>
        <div class="mem-summary">
          <div class="mem-stat">
            <span class="mem-stat-label">已用</span>
            <span class="mem-stat-value">{formatBytes(sysInfo.used_memory)}</span>
          </div>
          <div class="mem-stat">
            <span class="mem-stat-label">可用</span>
            <span class="mem-stat-value" style:color="var(--green)">
              {formatBytes(sysInfo.total_memory - sysInfo.used_memory)}
            </span>
          </div>
          <div class="mem-stat">
            <span class="mem-stat-label">总计</span>
            <span class="mem-stat-value">{formatBytes(sysInfo.total_memory)}</span>
          </div>
        </div>
      </div>

      {#if killResult}
        <div class="toast" class:error={!killResult.ok}>
          {killResult.msg}
          <button class="toast-close" onclick={() => (killResult = null)}>×</button>
        </div>
      {/if}

      <div class="process-toolbar">
        <span class="process-count">{sortedProcesses.length} 个进程</span>
        <input
          type="text"
          class="search-input"
          placeholder="搜索进程..."
          bind:value={searchText}
        />
      </div>

      <div class="table-wrapper">
        <table>
          <thead>
            <tr>
              <th class="col-pid">PID</th>
              <th class="col-name clickable" onclick={() => sortBy("name")}>
                进程名称 {sortField === "name" ? (sortAsc ? "▲" : "▼") : ""}
              </th>
              <th class="col-cpu clickable" onclick={() => sortBy("cpu_usage")}>
                CPU % {sortField === "cpu_usage" ? (sortAsc ? "▲" : "▼") : ""}
              </th>
              <th class="col-mem clickable" onclick={() => sortBy("memory")}>
                内存 {sortField === "memory" ? (sortAsc ? "▲" : "▼") : ""}
              </th>
              <th class="col-bar">占比</th>
              <th class="col-action">操作</th>
            </tr>
          </thead>
          <tbody>
            {#each sortedProcesses.slice(0, 80) as proc}
              <tr>
                <td class="col-pid mono">{proc.pid}</td>
                <td class="col-name" title={proc.name}>
                  {proc.name}
                  {#if proc.is_critical}<span class="critical-tag">系统</span>{/if}
                </td>
                <td class="col-cpu mono" style:color={proc.cpu_usage > 10 ? "#ef4444" : ""}>
                  {formatPercent(proc.cpu_usage)}
                </td>
                <td class="col-mem mono">{formatBytes(proc.memory)}</td>
                <td class="col-bar">
                  <div class="mini-bar">
                    <div
                      class="mini-bar-fill"
                      style:width="{Math.min((proc.memory / sysInfo.total_memory) * 100, 100)}%"
                    ></div>
                  </div>
                </td>
                <td class="col-action">
                  {#if proc.is_critical}
                    <span class="kill-disabled">—</span>
                  {:else if killConfirm?.pid === proc.pid}
                    <button class="kill-confirm" onclick={() => handleKill(proc.pid, proc.name)}>
                      确认终止？
                    </button>
                  {:else}
                    <button class="kill-btn" onclick={() => handleKill(proc.pid, proc.name)}>
                      终止
                    </button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if sortedProcesses.length > 80}
          <div class="table-footer">显示前 80 个进程，共 {sortedProcesses.length} 个</div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- ========== 智能建议 Tab ========== -->
  {#if activeTab === "insights"}
    <div class="page-content">
      <div class="page-header">
        <div>
          <h2>智能建议</h2>
          <p class="page-desc">LiteGuard 持续学习你的使用习惯，为你提供个性化的优化建议。</p>
        </div>
        {#if collectionStatus}
          <div class="collect-status">
            <span class="status-dot" class:active={collectionStatus.is_collecting}></span>
            已采集 {collectionStatus.total_samples} 条记录
            · 最近更新: {collectionStatus.last_sample_time}
          </div>
        {/if}
      </div>

      <!-- 建议列表 -->
      <div class="insights-grid">
        <div class="insights-col">
          <h3 class="col-title">优化建议</h3>
          {#if insightsLoading && recommendations.length === 0}
            <div class="loading-inline"><span class="spinner"></span> 分析中...</div>
          {:else}
            <div class="rec-list">
              {#each recommendations as rec}
                <div class="rec-card" style:border-left-color={severityColor(rec.severity)}>
                  <div class="rec-header">
                    <span class="rec-cat" style:background={severityColor(rec.severity) + "22"} style:color={severityColor(rec.severity)}>
                      {categoryLabel(rec.category)}
                    </span>
                    <span class="rec-severity" style:color={severityColor(rec.severity)}>
                      {rec.severity === "critical" ? "严重" : rec.severity === "warning" ? "注意" : "提示"}
                    </span>
                  </div>
                  <div class="rec-title">{rec.title}</div>
                  <div class="rec-desc">{rec.description}</div>
                  {#if rec.target_app}
                    <div class="rec-target">相关应用: {rec.target_app}</div>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="insights-col stats-col">
          <h3 class="col-title">使用统计 Top 10</h3>
          {#if usageStats.length === 0}
            <div class="empty-hint">暂无数据，采集器运行几分钟后将显示统计</div>
          {:else}
            <div class="stats-list">
              {#each usageStats.slice(0, 10) as stat, i}
                <div class="stat-row">
                  <span class="stat-rank">{i + 1}</span>
                  <div class="stat-info">
                    <div class="stat-name">{stat.name}</div>
                    <div class="stat-meta">
                      采样 {stat.sample_count} 次 · 平均 {formatBytes(stat.avg_memory)} · 峰值 {formatBytes(stat.max_memory)}
                    </div>
                  </div>
                  <div class="stat-bar-wrap">
                    <div class="stat-bar-bg">
                      <div
                        class="stat-bar-fill"
                        style:width="{Math.min((stat.sample_count / (usageStats[0]?.sample_count || 1)) * 100, 100)}%"
                      ></div>
                    </div>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    </div>
  {/if}

  {#if !sysInfo && activeTab !== "startup" && activeTab !== "insights"}
    <div class="loading">
      <div class="loading-spinner"></div>
      <p>正在获取系统信息...</p>
    </div>
  {/if}
</div>

<style>
  :global(body) { margin: 0; padding: 0; overflow: hidden; }

  :root {
    --bg-primary: #0f172a;
    --bg-secondary: #1e293b;
    --bg-tertiary: #334155;
    --text-primary: #f1f5f9;
    --text-secondary: #94a3b8;
    --text-muted: #64748b;
    --border: #334155;
    --accent: #3b82f6;
    --green: #22c55e;
    --yellow: #f59e0b;
    --red: #ef4444;
    font-family: "Segoe UI", -apple-system, BlinkMacSystemFont, sans-serif;
    font-size: 14px;
    color: var(--text-primary);
    background: var(--bg-primary);
  }

  .app { height: 100vh; display: flex; flex-direction: column; }

  /* ===== Header ===== */
  .header {
    display: flex; align-items: center; justify-content: space-between;
    padding: 0 20px; background: var(--bg-secondary);
    border-bottom: 1px solid var(--border); flex-shrink: 0; height: 52px;
  }
  .header-left { display: flex; align-items: center; gap: 10px; }
  .logo {
    display: flex; align-items: center; justify-content: center;
    width: 30px; height: 30px; border-radius: 8px;
    background: var(--accent); color: white; font-weight: 700; font-size: 12px;
  }
  .header h1 { margin: 0; font-size: 16px; font-weight: 600; }

  .tabs { display: flex; gap: 2px; }
  .tab {
    padding: 6px 16px; border: none; border-radius: 6px; cursor: pointer;
    font-size: 13px; font-weight: 500; background: transparent;
    color: var(--text-muted); transition: all 0.2s;
  }
  .tab:hover { color: var(--text-secondary); background: var(--bg-tertiary); }
  .tab.active { color: var(--text-primary); background: var(--accent); }

  .header-right { display: flex; align-items: center; gap: 14px; font-size: 12px; color: var(--text-muted); }
  .update-time { display: flex; align-items: center; gap: 5px; }
  .spinner {
    display: inline-block; width: 11px; height: 11px;
    border: 2px solid var(--text-muted); border-top-color: var(--accent);
    border-radius: 50%; animation: spin 0.8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }

  /* ===== Cards ===== */
  .cards { display: grid; grid-template-columns: repeat(3, 1fr); gap: 14px; padding: 14px 20px; flex-shrink: 0; }
  .card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: 10px; padding: 14px; }
  .card-header { display: flex; align-items: center; gap: 10px; margin-bottom: 10px; }
  .card-icon { display: flex; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 8px; font-weight: 700; font-size: 13px; }
  .cpu-icon { background: rgba(59, 130, 246, 0.15); color: var(--accent); }
  .mem-icon { background: rgba(34, 197, 94, 0.15); color: var(--green); }
  .swap-icon { background: rgba(245, 158, 11, 0.15); color: var(--yellow); }
  .card-title { font-size: 12px; font-weight: 600; }
  .card-subtitle { font-size: 11px; color: var(--text-muted); margin-top: 1px; }
  .card-body { display: flex; flex-direction: column; gap: 3px; }
  .big-number { font-size: 26px; font-weight: 700; line-height: 1.2; font-variant-numeric: tabular-nums; }
  .usage-label { font-size: 11px; font-weight: 500; }
  .progress-bar { height: 5px; background: var(--bg-tertiary); border-radius: 3px; margin-top: 6px; overflow: hidden; }
  .progress-fill { height: 100%; border-radius: 3px; transition: width 0.6s ease, background-color 0.6s ease; }

  /* ===== Section ===== */
  .section { padding: 0 20px 14px; flex-shrink: 0; }
  .section-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px; }
  .section-header h2 { margin: 0; font-size: 14px; font-weight: 600; }
  .link-btn { background: none; border: none; color: var(--accent); cursor: pointer; font-size: 12px; }
  .link-btn:hover { text-decoration: underline; }
  .quick-list { display: flex; flex-direction: column; gap: 6px; }
  .quick-item {
    display: flex; justify-content: space-between; align-items: center;
    padding: 8px 12px; background: var(--bg-secondary); border: 1px solid var(--border);
    border-radius: 8px; font-size: 13px;
  }
  .quick-mem { font-variant-numeric: tabular-nums; }

  /* ===== Page Content (Startup / Memory) ===== */
  .page-content { flex: 1; display: flex; flex-direction: column; padding: 14px 20px; overflow: hidden; }
  .page-header { display: flex; justify-content: space-between; align-items: flex-start; margin-bottom: 12px; flex-shrink: 0; }
  .page-header h2 { margin: 0 0 4px 0; font-size: 16px; font-weight: 600; }
  .page-desc { margin: 0; font-size: 12px; color: var(--text-muted); }

  .startup-stats { display: flex; gap: 8px; align-items: center; margin-top: 4px; }
  .stat-badge { font-size: 11px; padding: 3px 10px; border-radius: 10px; background: var(--bg-tertiary); color: var(--text-secondary); }
  .stat-badge.active { background: rgba(34, 197, 94, 0.15); color: var(--green); }

  .mem-summary { display: flex; gap: 20px; align-items: flex-end; }
  .mem-stat { display: flex; flex-direction: column; align-items: center; }
  .mem-stat-label { font-size: 10px; color: var(--text-muted); text-transform: uppercase; }
  .mem-stat-value { font-size: 16px; font-weight: 700; font-variant-numeric: tabular-nums; }

  /* ===== Toast ===== */
  .toast {
    display: flex; align-items: center; justify-content: space-between;
    padding: 8px 14px; border-radius: 8px; margin-bottom: 10px;
    background: rgba(34, 197, 94, 0.12); color: var(--green); font-size: 13px;
    border: 1px solid rgba(34, 197, 94, 0.3); flex-shrink: 0;
  }
  .toast.error { background: rgba(239, 68, 68, 0.12); color: var(--red); border-color: rgba(239, 68, 68, 0.3); }
  .toast-close { background: none; border: none; color: inherit; cursor: pointer; font-size: 16px; padding: 0 4px; }

  /* ===== Startup List ===== */
  .startup-list { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; }
  .startup-item {
    display: flex; justify-content: space-between; align-items: center;
    padding: 12px 14px; background: var(--bg-secondary); border: 1px solid var(--border);
    border-radius: 8px; transition: opacity 0.2s;
  }
  .startup-item.disabled { opacity: 0.5; }
  .startup-name { font-size: 13px; font-weight: 600; }
  .startup-path { font-size: 11px; color: var(--text-muted); margin-top: 2px; }
  .startup-location { font-size: 10px; color: var(--text-muted); background: var(--bg-tertiary); padding: 1px 6px; border-radius: 4px; display: inline-block; margin-top: 4px; }

  .toggle-btn {
    padding: 5px 14px; border-radius: 6px; border: 1px solid var(--border);
    font-size: 12px; font-weight: 500; cursor: pointer; transition: all 0.2s;
  }
  .toggle-btn.enabled { background: rgba(34, 197, 94, 0.15); color: var(--green); border-color: rgba(34, 197, 94, 0.3); }
  .toggle-btn:not(.enabled) { background: var(--bg-tertiary); color: var(--text-muted); }
  .toggle-btn:hover { opacity: 0.8; }
  .toggle-locked { font-size: 12px; color: var(--text-muted); }

  .empty-state { display: flex; align-items: center; justify-content: center; flex: 1; color: var(--text-muted); }
  .loading-inline { display: flex; align-items: center; gap: 8px; padding: 20px; color: var(--text-muted); font-size: 13px; }

  /* ===== Process Toolbar ===== */
  .process-toolbar { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; flex-shrink: 0; }
  .process-count { font-size: 12px; color: var(--text-muted); }
  .search-input {
    padding: 5px 10px; border-radius: 6px; border: 1px solid var(--border);
    background: var(--bg-tertiary); color: var(--text-primary); font-size: 12px;
    outline: none; width: 170px; transition: border-color 0.2s;
  }
  .search-input:focus { border-color: var(--accent); }
  .search-input::placeholder { color: var(--text-muted); }

  /* ===== Table ===== */
  .table-wrapper { flex: 1; overflow-y: auto; border: 1px solid var(--border); border-radius: 10px; background: var(--bg-secondary); }
  table { width: 100%; border-collapse: collapse; }
  thead { position: sticky; top: 0; z-index: 1; }
  th {
    background: var(--bg-tertiary); padding: 9px 12px; text-align: left;
    font-size: 11px; font-weight: 600; color: var(--text-secondary);
    white-space: nowrap; border-bottom: 1px solid var(--border);
  }
  th.clickable { cursor: pointer; user-select: none; }
  th.clickable:hover { color: var(--text-primary); }
  td { padding: 7px 12px; font-size: 12px; border-bottom: 1px solid var(--border); white-space: nowrap; }
  tr:hover td { background: rgba(255, 255, 255, 0.02); }

  .col-pid { width: 60px; }
  .col-name { max-width: 220px; overflow: hidden; text-overflow: ellipsis; }
  .col-cpu { width: 70px; text-align: right; }
  .col-mem { width: 90px; text-align: right; }
  .col-bar { width: 100px; }
  .col-action { width: 80px; text-align: center; }
  .mono { font-variant-numeric: tabular-nums; }

  .critical-tag { font-size: 10px; color: var(--text-muted); background: var(--bg-tertiary); padding: 1px 5px; border-radius: 3px; margin-left: 6px; }

  .mini-bar { height: 4px; background: var(--bg-tertiary); border-radius: 2px; overflow: hidden; }
  .mini-bar-fill { height: 100%; border-radius: 2px; background: var(--accent); transition: width 0.6s ease; min-width: 2px; }

  .kill-btn {
    padding: 3px 10px; border-radius: 4px; border: 1px solid var(--border);
    background: transparent; color: var(--text-muted); font-size: 11px;
    cursor: pointer; transition: all 0.2s;
  }
  .kill-btn:hover { border-color: var(--red); color: var(--red); }
  .kill-confirm {
    padding: 3px 10px; border-radius: 4px; border: 1px solid var(--red);
    background: rgba(239, 68, 68, 0.15); color: var(--red); font-size: 11px;
    cursor: pointer; font-weight: 600;
  }
  .kill-confirm:hover { background: rgba(239, 68, 68, 0.3); }
  .kill-disabled { color: var(--text-muted); font-size: 12px; }
  .table-footer { text-align: center; padding: 8px; font-size: 11px; color: var(--text-muted); }

  /* ===== Loading ===== */
  .loading { display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100vh; gap: 14px; color: var(--text-muted); }
  .loading-spinner { width: 30px; height: 30px; border: 3px solid var(--border); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.8s linear infinite; }

  /* ===== Scrollbar ===== */
  .table-wrapper::-webkit-scrollbar, .startup-list::-webkit-scrollbar, .rec-list::-webkit-scrollbar, .stats-list::-webkit-scrollbar { width: 5px; }
  .table-wrapper::-webkit-scrollbar-track, .startup-list::-webkit-scrollbar-track, .rec-list::-webkit-scrollbar-track, .stats-list::-webkit-scrollbar-track { background: transparent; }
  .table-wrapper::-webkit-scrollbar-thumb, .startup-list::-webkit-scrollbar-thumb, .rec-list::-webkit-scrollbar-thumb, .stats-list::-webkit-scrollbar-thumb { background: var(--bg-tertiary); border-radius: 3px; }

  /* ===== Insights Tab ===== */
  .collect-status { display: flex; align-items: center; gap: 6px; font-size: 11px; color: var(--text-muted); margin-top: 6px; }
  .status-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--text-muted); }
  .status-dot.active { background: var(--green); box-shadow: 0 0 6px var(--green); }

  .insights-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; flex: 1; overflow: hidden; }
  .insights-col { display: flex; flex-direction: column; overflow: hidden; }
  .col-title { margin: 0 0 8px 0; font-size: 13px; font-weight: 600; color: var(--text-secondary); flex-shrink: 0; }

  .rec-list { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 8px; }
  .rec-card {
    padding: 12px 14px; background: var(--bg-secondary); border: 1px solid var(--border);
    border-radius: 8px; border-left: 3px solid var(--accent);
  }
  .rec-header { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .rec-cat { font-size: 10px; padding: 1px 6px; border-radius: 4px; font-weight: 600; }
  .rec-severity { font-size: 10px; font-weight: 600; }
  .rec-title { font-size: 13px; font-weight: 600; margin-bottom: 4px; }
  .rec-desc { font-size: 12px; color: var(--text-secondary); line-height: 1.5; }
  .rec-target { font-size: 11px; color: var(--text-muted); margin-top: 6px; }

  .empty-hint { display: flex; align-items: center; justify-content: center; flex: 1; color: var(--text-muted); font-size: 12px; text-align: center; padding: 30px; }

  .stats-list { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; }
  .stat-row {
    display: flex; align-items: center; gap: 10px;
    padding: 8px 10px; background: var(--bg-secondary); border: 1px solid var(--border);
    border-radius: 8px;
  }
  .stat-rank { font-size: 12px; font-weight: 700; color: var(--text-muted); min-width: 18px; text-align: center; }
  .stat-info { flex: 1; min-width: 0; }
  .stat-name { font-size: 12px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stat-meta { font-size: 10px; color: var(--text-muted); margin-top: 2px; }
  .stat-bar-wrap { width: 60px; flex-shrink: 0; }
  .stat-bar-bg { height: 4px; background: var(--bg-tertiary); border-radius: 2px; overflow: hidden; }
  .stat-bar-fill { height: 100%; background: var(--accent); border-radius: 2px; transition: width 0.6s ease; }
</style>
