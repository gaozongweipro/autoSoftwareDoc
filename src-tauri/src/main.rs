use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    thread,
    time::Duration,
};

use chrono::Utc;
use reqwest::Client;
use rfd::FileDialog;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    db_path: Arc<PathBuf>,
    data_dir: Arc<PathBuf>,
    engine_entry: Arc<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BasicSettings {
    output_dir: String,
    copyright_owner: String,
    address: String,
    postal_code: String,
    contact_person: String,
    phone: String,
    email: String,
    mobile: String,
    fax: String,
    bank_name: String,
    bank_account: String,
    applicant_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AISettings {
    base_url: String,
    api_key: String,
    model: String,
    last_tested_at: Option<String>,
    connection_status: String,
    connection_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateRecord {
    id: String,
    name: String,
    path: String,
    status: String,
    placeholder_count: u32,
    updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SystemSettings {
    theme: String,
    auto_open_output_dir: bool,
    log_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskNode {
    id: String,
    name: String,
    output_type: String,
    output_name: String,
    output_id: String,
    status: String,
    progress: u8,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhaseRecord {
    id: String,
    name: String,
    status: String,
    tasks: Vec<TaskNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskResultStats {
    duration_seconds: u64,
    token_usage: u64,
    ai_calls: u32,
    engine_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskResult {
    preview_url: Option<String>,
    output_dir: Option<String>,
    archive_path: Option<String>,
    stats: TaskResultStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskRecord {
    id: String,
    title: String,
    system_type: String,
    status: String,
    phases: Vec<PhaseRecord>,
    result: TaskResult,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeStatus {
    python_available: bool,
    python_command: Option<String>,
    engine_entry: String,
    data_dir: String,
    db_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapPayload {
    basic: BasicSettings,
    ai: AISettings,
    notes: String,
    system: SystemSettings,
    templates: Vec<TemplateRecord>,
    history: Vec<TaskRecord>,
    current_task: Option<TaskRecord>,
    runtime: RuntimeStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskRow {
    id: String,
    title: String,
    system_type: String,
    status: String,
    phases_json: String,
    result_json: String,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
}

fn default_basic_settings(output_dir: String) -> BasicSettings {
    BasicSettings {
        output_dir,
        copyright_owner: String::new(),
        address: String::new(),
        postal_code: String::new(),
        contact_person: String::new(),
        phone: String::new(),
        email: String::new(),
        mobile: String::new(),
        fax: String::new(),
        bank_name: String::new(),
        bank_account: String::new(),
        applicant_name: String::new(),
    }
}

fn default_ai_settings() -> AISettings {
    AISettings {
        base_url: "https://api.openai.com/v1".into(),
        api_key: String::new(),
        model: "gpt-4.1".into(),
        last_tested_at: None,
        connection_status: "untested".into(),
        connection_message: "尚未测试连接".into(),
    }
}

fn default_system_settings() -> SystemSettings {
    SystemSettings {
        theme: "light".into(),
        auto_open_output_dir: false,
        log_level: "info".into(),
    }
}

fn default_task_result(engine_mode: &str) -> TaskResult {
    TaskResult {
        preview_url: None,
        output_dir: None,
        archive_path: None,
        stats: TaskResultStats {
            duration_seconds: 0,
            token_usage: 0,
            ai_calls: 0,
            engine_mode: engine_mode.into(),
        },
    }
}

fn initial_phases() -> Vec<PhaseRecord> {
    vec![
        PhaseRecord {
            id: "phase-1".into(),
            name: "阶段一：项目分析".into(),
            status: "pending".into(),
            tasks: vec![
                task_node("1.1", "功能设计", "document", "项目功能设计文档"),
                task_node("1.2", "架构设计", "document", "架构设计及技术选型文档"),
                task_node("1.3", "页面设计", "document", "页面流程设计文档"),
            ],
        },
        PhaseRecord {
            id: "phase-2".into(),
            name: "阶段二：项目编码".into(),
            status: "pending".into(),
            tasks: vec![
                task_node("2.1", "界面生成", "html", "可演示 HTML 界面"),
                task_node("2.2", "数据填充", "document", "模拟演示数据"),
            ],
        },
        PhaseRecord {
            id: "phase-3".into(),
            name: "阶段三：图片截取".into(),
            status: "pending".into(),
            tasks: vec![
                task_node("3.1", "架构图", "image", "架构图占位图"),
                task_node("3.2", "流程图", "image", "流程图占位图"),
                task_node("3.3", "界面截图", "image", "页面截图占位图"),
            ],
        },
        PhaseRecord {
            id: "phase-4".into(),
            name: "阶段四：文档生成".into(),
            status: "pending".into(),
            tasks: vec![
                task_node("4.1", "模板填充", "document", "一期模拟文档"),
                task_node("4.2", "文档编辑", "document", "可编辑文档占位"),
            ],
        },
    ]
}

fn task_node(id: &str, name: &str, output_type: &str, output_name: &str) -> TaskNode {
    TaskNode {
        id: id.into(),
        name: name.into(),
        output_type: output_type.into(),
        output_name: output_name.into(),
        output_id: id.into(),
        status: "pending".into(),
        progress: 0,
        error: None,
    }
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn open_db(path: &Path) -> Result<Connection, String> {
    Connection::open(path).map_err(|e| e.to_string())
}

fn init_db(path: &Path) -> Result<(), String> {
    let conn = open_db(path)?;
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS generation_tasks (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            system_type TEXT NOT NULL,
            status TEXT NOT NULL,
            phases_json TEXT NOT NULL,
            result_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            completed_at TEXT
        );
        "#,
    )
    .map_err(|e| e.to_string())
}

fn save_setting<T: Serialize>(db_path: &Path, key: &str, value: &T) -> Result<(), String> {
    let conn = open_db(db_path)?;
    let json = serde_json::to_string(value).map_err(|e| e.to_string())?;
    conn.execute(
        r#"
        INSERT INTO app_settings (key, value, updated_at)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
        "#,
        params![key, json, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn load_setting<T: for<'de> Deserialize<'de>>(
    db_path: &Path,
    key: &str,
) -> Result<Option<T>, String> {
    let conn = open_db(db_path)?;
    let mut stmt = conn
        .prepare("SELECT value FROM app_settings WHERE key = ?1")
        .map_err(|e| e.to_string())?;
    let value = stmt.query_row(params![key], |row| row.get::<_, String>(0));
    match value {
        Ok(json) => serde_json::from_str(&json)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

fn upsert_task(db_path: &Path, task: &TaskRecord) -> Result<(), String> {
    let conn = open_db(db_path)?;
    conn.execute(
        r#"
        INSERT INTO generation_tasks
        (id, title, system_type, status, phases_json, result_json, created_at, updated_at, completed_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(id) DO UPDATE SET
          title = excluded.title,
          system_type = excluded.system_type,
          status = excluded.status,
          phases_json = excluded.phases_json,
          result_json = excluded.result_json,
          updated_at = excluded.updated_at,
          completed_at = excluded.completed_at
        "#,
        params![
            task.id,
            task.title,
            task.system_type,
            task.status,
            serde_json::to_string(&task.phases).map_err(|e| e.to_string())?,
            serde_json::to_string(&task.result).map_err(|e| e.to_string())?,
            task.created_at,
            task.updated_at,
            task.completed_at,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn task_from_row(row: TaskRow) -> Result<TaskRecord, String> {
    Ok(TaskRecord {
        id: row.id,
        title: row.title,
        system_type: row.system_type,
        status: row.status,
        phases: serde_json::from_str(&row.phases_json).map_err(|e| e.to_string())?,
        result: serde_json::from_str(&row.result_json).map_err(|e| e.to_string())?,
        created_at: row.created_at,
        updated_at: row.updated_at,
        completed_at: row.completed_at,
    })
}

fn get_task_by_id(db_path: &Path, task_id: &str) -> Result<Option<TaskRecord>, String> {
    let conn = open_db(db_path)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, title, system_type, status, phases_json, result_json, created_at, updated_at, completed_at
             FROM generation_tasks WHERE id = ?1",
        )
        .map_err(|e| e.to_string())?;
    let row = stmt.query_row(params![task_id], |row| {
        Ok(TaskRow {
            id: row.get(0)?,
            title: row.get(1)?,
            system_type: row.get(2)?,
            status: row.get(3)?,
            phases_json: row.get(4)?,
            result_json: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
            completed_at: row.get(8)?,
        })
    });
    match row {
        Ok(row) => Ok(Some(task_from_row(row)?)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

fn list_history_rows(db_path: &Path) -> Result<Vec<TaskRecord>, String> {
    let conn = open_db(db_path)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, title, system_type, status, phases_json, result_json, created_at, updated_at, completed_at
             FROM generation_tasks ORDER BY updated_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let mapped = stmt
        .query_map([], |row| {
            Ok(TaskRow {
                id: row.get(0)?,
                title: row.get(1)?,
                system_type: row.get(2)?,
                status: row.get(3)?,
                phases_json: row.get(4)?,
                result_json: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
                completed_at: row.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut tasks = Vec::new();
    for item in mapped {
        tasks.push(task_from_row(item.map_err(|e| e.to_string())?)?);
    }
    Ok(tasks)
}

fn delete_task_by_id(db_path: &Path, task_id: &str) -> Result<bool, String> {
    let conn = open_db(db_path)?;
    let affected = conn
        .execute("DELETE FROM generation_tasks WHERE id = ?1", params![task_id])
        .map_err(|e| e.to_string())?;
    Ok(affected > 0)
}

fn default_runtime(state: &AppState) -> RuntimeStatus {
    let python_command = detect_python_command();
    RuntimeStatus {
        python_available: python_command.is_some(),
        python_command,
        engine_entry: state.engine_entry.to_string_lossy().to_string(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        db_path: state.db_path.to_string_lossy().to_string(),
    }
}

fn detect_python_command() -> Option<String> {
    let candidates: [(&str, &[&str]); 3] = [
        ("python", &["--version"]),
        ("py", &["-3", "--version"]),
        ("python3", &["--version"]),
    ];

    for (bin, args) in candidates {
        if Command::new(bin).args(args).output().is_ok() {
            return Some(if args.first() == Some(&"-3") {
                "py -3".into()
            } else {
                bin.into()
            });
        }
    }
    None
}

fn run_python_ping(state: &AppState) -> Option<String> {
    let command = detect_python_command()?;
    let output = if command == "py -3" {
        Command::new("py")
            .args(["-3", state.engine_entry.to_string_lossy().as_ref(), "ping"])
            .output()
            .ok()?
    } else {
        Command::new(&command)
            .args([state.engine_entry.to_string_lossy().as_ref(), "ping"])
            .output()
            .ok()?
    };

    if output.status.success() {
        Some("python-engine".into())
    } else {
        None
    }
}

fn write_phase1_outputs(
    state: &AppState,
    task: &TaskRecord,
    engine_mode: &str,
) -> Result<TaskResult, String> {
    let basic = load_setting::<BasicSettings>(&state.db_path, "basic")?
        .unwrap_or_else(|| default_basic_settings(state.data_dir.join("outputs").to_string_lossy().to_string()));
    let task_root = PathBuf::from(&basic.output_dir).join(&task.id);
    let analysis_dir = task_root.join("analysis");
    let preview_dir = task_root.join("preview");
    let meta_dir = task_root.join("meta");

    fs::create_dir_all(&analysis_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&preview_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&meta_dir).map_err(|e| e.to_string())?;

    fs::write(
        analysis_dir.join("function_design.md"),
        format!("# 功能设计\n\n项目：{}\n\n一期输出为模拟分析文档。\n", task.title),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        analysis_dir.join("architecture_design.md"),
        format!("# 架构设计\n\n系统类型：{}\n\n一期输出为模拟架构说明。\n", task.system_type),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        analysis_dir.join("page_design.md"),
        "# 页面设计\n\n主控制台、设置中心、历史记录已在一期桌面壳中落地。\n",
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        preview_dir.join("index.html"),
        format!(
            "<!doctype html><html><body><h1>{}</h1><p>一期预览占位页面</p></body></html>",
            task.title
        ),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        meta_dir.join("task.json"),
        serde_json::to_string_pretty(task).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(TaskResult {
        preview_url: Some(preview_dir.join("index.html").to_string_lossy().to_string()),
        output_dir: Some(task_root.to_string_lossy().to_string()),
        archive_path: None,
        stats: TaskResultStats {
            duration_seconds: 9,
            token_usage: 0,
            ai_calls: 0,
            engine_mode: engine_mode.into(),
        },
    })
}

fn update_task_progress(task: &mut TaskRecord, phase_index: usize, node_index: usize, status: &str, progress: u8) {
    if let Some(phase) = task.phases.get_mut(phase_index) {
        phase.status = "running".into();
        if let Some(node) = phase.tasks.get_mut(node_index) {
            node.status = status.into();
            node.progress = progress;
        }
    }
    task.status = if status == "failed" { "failed".into() } else { "running".into() };
    task.updated_at = now();
}

fn finalize_phase_statuses(task: &mut TaskRecord) {
    for phase in &mut task.phases {
        if phase.tasks.iter().all(|node| node.status == "completed") {
            phase.status = "completed".into();
        } else if phase.tasks.iter().any(|node| node.status == "running") {
            phase.status = "running".into();
        } else if phase.tasks.iter().any(|node| node.status == "failed") {
            phase.status = "failed".into();
        } else {
            phase.status = "pending".into();
        }
    }
}

fn simulate_task_run(state: AppState, task_id: String) {
    let mut task = match get_task_by_id(&state.db_path, &task_id) {
        Ok(Some(task)) => task,
        _ => return,
    };

    let engine_mode = run_python_ping(&state).unwrap_or_else(|| "mock-fallback".into());

    for phase_index in 0..task.phases.len() {
        let task_count = task.phases[phase_index].tasks.len();
        for node_index in 0..task_count {
            update_task_progress(&mut task, phase_index, node_index, "running", 30);
            let _ = upsert_task(&state.db_path, &task);
            thread::sleep(Duration::from_millis(600));

            update_task_progress(&mut task, phase_index, node_index, "running", 75);
            let _ = upsert_task(&state.db_path, &task);
            thread::sleep(Duration::from_millis(500));

            update_task_progress(&mut task, phase_index, node_index, "completed", 100);
            finalize_phase_statuses(&mut task);
            let _ = upsert_task(&state.db_path, &task);
            thread::sleep(Duration::from_millis(350));
        }
    }

    if let Ok(result) = write_phase1_outputs(&state, &task, &engine_mode) {
        task.result = result;
    }
    task.status = "completed".into();
    task.updated_at = now();
    task.completed_at = Some(now());
    finalize_phase_statuses(&mut task);
    let _ = upsert_task(&state.db_path, &task);
}

#[tauri::command]
fn bootstrap_app(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let runtime = default_runtime(&state);
    let basic = load_setting::<BasicSettings>(&state.db_path, "basic")?.unwrap_or_else(|| {
        default_basic_settings(state.data_dir.join("outputs").to_string_lossy().to_string())
    });
    let ai = load_setting::<AISettings>(&state.db_path, "ai")?.unwrap_or_else(default_ai_settings);
    let notes = load_setting::<String>(&state.db_path, "notes")?.unwrap_or_default();
    let system =
        load_setting::<SystemSettings>(&state.db_path, "system")?.unwrap_or_else(default_system_settings);
    let templates =
        load_setting::<Vec<TemplateRecord>>(&state.db_path, "templates")?.unwrap_or_default();
    let history = list_history_rows(&state.db_path)?;
    let current_task = history.first().cloned();

    Ok(BootstrapPayload {
        basic,
        ai,
        notes,
        system,
        templates,
        history,
        current_task,
        runtime,
    })
}

#[tauri::command]
fn save_basic_settings(state: State<'_, AppState>, settings: BasicSettings) -> Result<BasicSettings, String> {
    if settings.output_dir.trim().is_empty() {
        return Err("产出目录不能为空".into());
    }
    fs::create_dir_all(&settings.output_dir).map_err(|e| e.to_string())?;
    save_setting(&state.db_path, "basic", &settings)?;
    Ok(settings)
}

#[tauri::command]
fn pick_output_dir() -> Option<String> {
    FileDialog::new()
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string())
}

#[tauri::command]
fn save_ai_settings(state: State<'_, AppState>, settings: AISettings) -> Result<AISettings, String> {
    save_setting(&state.db_path, "ai", &settings)?;
    Ok(settings)
}

#[tauri::command]
async fn test_ai_settings(settings: AISettings) -> Result<AISettings, String> {
    let tested_at = now();
    let mut next = settings.clone();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())?;

    match client.get(&settings.base_url).send().await {
        Ok(response) => {
            next.connection_status = "connected".into();
            next.connection_message = format!("服务可达，HTTP {}", response.status().as_u16());
            next.last_tested_at = Some(tested_at);
        }
        Err(error) => {
            next.connection_status = "failed".into();
            next.connection_message = format!("连接失败：{}", error);
            next.last_tested_at = Some(tested_at);
        }
    }

    Ok(next)
}

#[tauri::command]
fn save_notes(state: State<'_, AppState>, notes: String) -> Result<String, String> {
    save_setting(&state.db_path, "notes", &notes)?;
    Ok(notes)
}

#[tauri::command]
fn save_system_settings(
    state: State<'_, AppState>,
    settings: SystemSettings,
) -> Result<SystemSettings, String> {
    save_setting(&state.db_path, "system", &settings)?;
    Ok(settings)
}

#[tauri::command]
fn pick_template_files(state: State<'_, AppState>) -> Result<Vec<TemplateRecord>, String> {
    let files = FileDialog::new()
        .add_filter("Word Template", &["docx"])
        .pick_files()
        .unwrap_or_default();

    let templates: Vec<TemplateRecord> = files
        .iter()
        .map(|path| TemplateRecord {
            id: Uuid::new_v4().to_string(),
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "未命名模板".into()),
            path: path.to_string_lossy().to_string(),
            status: "imported".into(),
            placeholder_count: 0,
            updated_at: now(),
        })
        .collect();

    save_setting(&state.db_path, "templates", &templates)?;
    Ok(templates)
}

#[tauri::command]
fn save_templates(
    state: State<'_, AppState>,
    templates: Vec<TemplateRecord>,
) -> Result<Vec<TemplateRecord>, String> {
    save_setting(&state.db_path, "templates", &templates)?;
    Ok(templates)
}

#[tauri::command]
fn create_task(
    state: State<'_, AppState>,
    title: String,
    system_type: String,
) -> Result<TaskRecord, String> {
    let task = TaskRecord {
        id: Uuid::new_v4().to_string(),
        title,
        system_type,
        status: "pending".into(),
        phases: initial_phases(),
        result: default_task_result("bootstrapping"),
        created_at: now(),
        updated_at: now(),
        completed_at: None,
    };

    upsert_task(&state.db_path, &task)?;

    let background_state = state.inner().clone();
    let task_id = task.id.clone();
    thread::spawn(move || simulate_task_run(background_state, task_id));

    Ok(task)
}

#[tauri::command]
fn get_task(state: State<'_, AppState>, task_id: String) -> Result<Option<TaskRecord>, String> {
    get_task_by_id(&state.db_path, &task_id)
}

#[tauri::command]
fn list_history(state: State<'_, AppState>) -> Result<Vec<TaskRecord>, String> {
    list_history_rows(&state.db_path)
}

#[tauri::command]
fn delete_task(state: State<'_, AppState>, task_id: String) -> Result<bool, String> {
    delete_task_by_id(&state.db_path, &task_id)
}

#[tauri::command]
fn package_task(state: State<'_, AppState>, task_id: String) -> Result<TaskRecord, String> {
    let mut task = get_task_by_id(&state.db_path, &task_id)?
        .ok_or_else(|| "Task not found".to_string())?;

    let output_dir = task
        .result
        .output_dir
        .clone()
        .map(PathBuf::from)
        .unwrap_or_else(|| state.data_dir.join("outputs").join(&task.id));
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;

    let archive_dir = output_dir.join("archives");
    fs::create_dir_all(&archive_dir).map_err(|e| e.to_string())?;
    let archive_path = archive_dir.join(format!("{}.zip", task.id));

    let manifest = format!(
        "Phase 1 package placeholder\nTask: {}\nGeneratedAt: {}\n",
        task.title,
        now()
    );
    fs::write(&archive_path, manifest).map_err(|e| e.to_string())?;

    task.result.archive_path = Some(archive_path.to_string_lossy().to_string());
    task.updated_at = now();
    upsert_task(&state.db_path, &task)?;
    Ok(task)
}

#[tauri::command]
fn open_path(target_path: String) -> Result<bool, String> {
    if target_path.trim().is_empty() {
        return Err("target path is empty".into());
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(target_path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(true);
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(target_path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(true);
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(target_path)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(true);
    }

    #[allow(unreachable_code)]
    Ok(false)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;

            let dev_engine = std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("engine")
                .join("main.py");
            let engine_entry = if dev_engine.exists() {
                dev_engine
            } else {
                app.path()
                    .resolve("engine/main.py", tauri::path::BaseDirectory::Resource)
                    .unwrap_or_else(|_| PathBuf::from("engine/main.py"))
            };
            let db_path = data_dir.join("phase1.sqlite3");
            init_db(&db_path)
                .map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))?;

            app.manage(AppState {
                db_path: Arc::new(db_path),
                data_dir: Arc::new(data_dir),
                engine_entry: Arc::new(engine_entry),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap_app,
            save_basic_settings,
            pick_output_dir,
            save_ai_settings,
            test_ai_settings,
            save_notes,
            save_system_settings,
            pick_template_files,
            save_templates,
            create_task,
            get_task,
            list_history,
            delete_task,
            package_task,
            open_path
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn main() {
    run();
}
