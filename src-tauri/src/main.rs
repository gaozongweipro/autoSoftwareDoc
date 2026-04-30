use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    thread,
};

use chrono::Utc;
use reqwest;
use rfd::FileDialog;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    db_path: Arc<PathBuf>,
    data_dir: Arc<PathBuf>,
    engine_entry: Arc<PathBuf>,
    active_processes: Arc<std::sync::Mutex<std::collections::HashMap<String, u32>>>,
}

/// engine 进度事件（推送给前端）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EngineProgressEvent {
    task_id: String,
    stage: String,
    step: String,
    percent: u8,
    message: String,
    content: Option<String>,
    artifact_label: Option<String>,
    artifact_path: Option<String>,
}

/// engine 最终结果事件
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EngineResultEvent {
    task_id: String,
    success: bool,
    /// 原始 result JSON（前端自行解析）
    payload: Value,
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
struct PlaceholderDef {
    raw: String,
    key: String,
    #[serde(rename = "type")]
    r#type: String,
    source_field: Option<String>,
    description: Option<String>,
    required: bool,
    occurrence_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateIssue {
    level: String,
    message: String,
    placeholder: Option<String>,
    suggestion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateMeta {
    file_size_bytes: u64,
    parsed_at: String,
    placeholders: Vec<PlaceholderDef>,
    placeholder_count: u32,
    structure: Option<TemplateStructure>,
    validate_status: String,
    issues: Vec<TemplateIssue>,
    author: Option<String>,
    doc_created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateBlockRule {
    source: String,
    instruction: String,
    replace_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateStructureBlock {
    id: String,
    order: u32,
    #[serde(rename = "type")]
    r#type: String,
    level: u8,
    title: String,
    sample_text: String,
    rule: TemplateBlockRule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateStructure {
    schema_version: u8,
    block_count: u32,
    title: String,
    blocks: Vec<TemplateStructureBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateRecord {
    id: String,
    name: String,
    #[serde(default = "default_display_name")]
    display_name: String,
    #[serde(default)]
    path: String,
    #[serde(default = "default_template_type", skip_serializing)]
    template_type: String,
    #[serde(default)]
    remark: String,
    #[serde(default = "default_template_status")]
    status: String,
    #[serde(default)]
    placeholder_count: u32,
    #[serde(default)]
    meta: Option<TemplateMeta>,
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
struct TaskArtifact {
    #[serde(rename = "type")]
    r#type: String,
    label: String,
    path: String,
    stage: String,
    #[serde(default)]
    is_final: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskResult {
    preview_url: Option<String>,
    output_dir: Option<String>,
    archive_path: Option<String>,
    stats: TaskResultStats,
    #[serde(default)]
    artifacts: Vec<TaskArtifact>,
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
    python_dependencies_ok: bool,
    missing_python_modules: Vec<String>,
    install_command: Option<String>,
    requirements_path: Option<String>,
    engine_ready: bool,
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
struct SettingsBundleAppMeta {
    name: String,
    schema_version: u32,
    exported_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsBundle {
    app: SettingsBundleAppMeta,
    basic: BasicSettings,
    ai: AISettings,
    notes: String,
    system: SystemSettings,
    templates: Vec<TemplateRecord>,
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

fn default_display_name() -> String {
    String::new()
}

fn default_template_type() -> String {
    "other".into()
}

fn default_template_status() -> String {
    "imported".into()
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
        artifacts: vec![],
    }
}

fn required_python_modules() -> [(&'static str, &'static str); 2] {
    [("httpx", "httpx"), ("python-docx", "docx")]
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
                task_node("2.1", "界面生成", "html", "演示 HTML 页面"),
                task_node("2.2", "数据填充", "document", "模拟演示数据"),
            ],
        },
        PhaseRecord {
            id: "phase-3".into(),
            name: "阶段三：图片截取".into(),
            status: "pending".into(),
            tasks: vec![
                task_node("3.1", "架构图", "image", "系统架构图"),
                task_node("3.2", "流程图", "image", "业务流程图"),
                task_node("3.3", "界面截图", "image", "演示页面截图"),
            ],
        },
        PhaseRecord {
            id: "phase-4".into(),
            name: "阶段四：文档生成".into(),
            status: "pending".into(),
            tasks: vec![
                task_node("4.1", "模板填充", "document", "正式软著文档"),
                task_node("4.2", "文档编辑", "document", "文档编辑清单"),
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
        output_id: String::new(),
        status: "pending".into(),
        progress: 0,
        error: None,
    }
}

fn apply_artifact_to_node(task: &mut TaskRecord, phase_id: &str, task_index: usize, artifact: &TaskArtifact) {
    if let Some(phase) = task.phases.iter_mut().find(|item| item.id == phase_id) {
        if let Some(node) = phase.tasks.get_mut(task_index) {
            node.output_name = artifact.label.clone();
            node.output_id = artifact.path.clone();
        }
    }
}

fn sync_task_outputs_from_artifacts(task: &mut TaskRecord) {
    if task.result.artifacts.is_empty() {
        return;
    }

    let analysis_artifacts = task
        .result
        .artifacts
        .iter()
        .filter(|item| item.stage == "analysis")
        .cloned()
        .collect::<Vec<_>>();
    for (index, artifact) in analysis_artifacts.iter().take(3).enumerate() {
        apply_artifact_to_node(task, "phase-1", index, artifact);
    }

    let code_artifacts = task
        .result
        .artifacts
        .iter()
        .filter(|item| item.stage == "code")
        .cloned()
        .collect::<Vec<_>>();
    for (index, artifact) in code_artifacts.iter().take(2).enumerate() {
        apply_artifact_to_node(task, "phase-2", index, artifact);
    }

    let image_artifacts = task
        .result
        .artifacts
        .iter()
        .filter(|item| item.stage == "image")
        .cloned()
        .collect::<Vec<_>>();
    for (index, artifact) in image_artifacts.iter().take(3).enumerate() {
        apply_artifact_to_node(task, "phase-3", index, artifact);
    }

    let fill_artifacts = task
        .result
        .artifacts
        .iter()
        .filter(|item| item.stage == "fill" && item.is_final)
        .cloned()
        .collect::<Vec<_>>();
    let output_dir = task.result.output_dir.clone();
    if let Some(phase) = task.phases.iter_mut().find(|item| item.id == "phase-4") {
        if let Some(node) = phase.tasks.get_mut(0) {
            if let Some(first_artifact) = fill_artifacts.first() {
                node.output_name = if fill_artifacts.len() == 1 {
                    first_artifact.label.clone()
                } else {
                    format!("正式软著文档（{}份）", fill_artifacts.len())
                };
                node.output_id = if fill_artifacts.len() == 1 {
                    first_artifact.path.clone()
                } else {
                    output_dir.clone().unwrap_or_else(|| first_artifact.path.clone())
                };
            }
        }
    }

    if let Some(artifact) = task
        .result
        .artifacts
        .iter()
        .find(|item| item.stage == "export" && item.r#type == "document")
        .cloned()
    {
        apply_artifact_to_node(task, "phase-4", 1, &artifact);
    }
}

fn reset_task_for_execution(task: &mut TaskRecord, engine_mode: &str) {
    task.status = "pending".into();
    task.phases = initial_phases();
    task.result = default_task_result(engine_mode);
    task.updated_at = now();
    task.completed_at = None;
}

fn phase_index_for_stage(stage: &str) -> Option<usize> {
    match stage {
        "analysis" => Some(0),
        "code" => Some(1),
        "image" => Some(2),
        "fill" | "export" => Some(3),
        _ => None,
    }
}

fn task_index_for_stage_step(stage: &str, step: &str) -> Option<usize> {
    match stage {
        "analysis" => match step {
            "functional" => Some(0),
            "arch" => Some(1),
            "page" | "done" => Some(2),
            _ => None,
        },
        "code" => match step {
            "ui" => Some(0),
            "data" | "done" => Some(1),
            _ => None,
        },
        "image" => match step {
            "arch" => Some(0),
            "flow" => Some(1),
            "screens" | "done" => Some(2),
            _ => None,
        },
        "fill" => Some(0),
        "export" => Some(1),
        _ => None,
    }
}

fn apply_progress_to_task(task: &mut TaskRecord, event: &EngineProgressEvent) {
    task.status = "running".into();
    let stage = event.stage.as_str();
    let step = event.step.as_str();
    let percent = event.percent;
    let Some(phase_index) = phase_index_for_stage(stage) else {
        return;
    };
    let Some(phase) = task.phases.get_mut(phase_index) else {
        return;
    };

    if phase.status != "completed" {
        phase.status = "running".into();
    }

    let Some(task_index) = task_index_for_stage_step(stage, step) else {
        return;
    };
    if task_index >= phase.tasks.len() {
        return;
    }

    for node in phase.tasks.iter_mut().take(task_index) {
        if node.status != "completed" {
            node.status = "completed".into();
            node.progress = 100;
            node.error = None;
        }
    }

    let node = &mut phase.tasks[task_index];
    node.error = None;
    if let Some(label) = &event.artifact_label {
        node.output_name = label.clone();
    }
    if let Some(path) = &event.artifact_path {
        node.output_id = path.clone();
    }
    if step == "done" || percent >= 100 {
        node.status = "completed".into();
        node.progress = 100;
    } else {
        node.status = "running".into();
        node.progress = node.progress.max(percent);
    }

    if phase.tasks.iter().all(|item| item.status == "completed") {
        phase.status = "completed".into();
    }
}

fn mark_task_failed(task: &mut TaskRecord, stage: Option<&str>, error_message: Option<String>) {
    task.status = "failed".into();
    task.updated_at = now();

    let Some(stage) = stage else {
        return;
    };
    let Some(phase_index) = phase_index_for_stage(stage) else {
        return;
    };
    let Some(phase) = task.phases.get_mut(phase_index) else {
        return;
    };

    phase.status = "failed".into();

    let target_index = phase
        .tasks
        .iter()
        .enumerate()
        .rev()
        .find(|(_, node)| node.status == "running")
        .map(|(index, _)| index)
        .or_else(|| {
            phase
                .tasks
                .iter()
                .enumerate()
                .find(|(_, node)| node.status == "pending")
                .map(|(index, _)| index)
        })
        .unwrap_or_else(|| phase.tasks.len().saturating_sub(1));

    if let Some(node) = phase.tasks.get_mut(target_index) {
        node.status = "failed".into();
        node.error = error_message;
    }
}

fn mark_task_stopped(task: &mut TaskRecord) {
    task.status = "stopped".into();
    task.updated_at = now();

    if let Some(phase) = task.phases.iter_mut().find(|item| item.status == "running") {
        phase.status = "stopped".into();
        if let Some(node) = phase.tasks.iter_mut().find(|item| item.status == "running") {
            node.status = "stopped".into();
        }
    }
}

fn mark_task_interrupted(task: &mut TaskRecord, message: &str) {
    mark_task_stopped(task);
    if let Some(phase) = task
        .phases
        .iter_mut()
        .find(|item| item.status == "running" || item.status == "pending" || item.status == "stopped")
    {
        if phase.status == "pending" {
            phase.status = "stopped".into();
        }
        if let Some(node) = phase
            .tasks
            .iter_mut()
            .find(|item| item.status == "running" || item.status == "pending" || item.status == "stopped")
        {
            node.status = "stopped".into();
            node.error = Some(message.into());
        }
    }
}

fn normalize_template_record(template: &mut TemplateRecord) {
    if template.display_name.trim().is_empty() {
        template.display_name = template.name.clone();
    }
    if template.template_type.trim().is_empty() {
        template.template_type = default_template_type();
    }
    if template.status.trim().is_empty() {
        template.status = default_template_status();
    }
    template.placeholder_count = template
        .meta
        .as_ref()
        .map(|meta| meta.placeholder_count)
        .unwrap_or(template.placeholder_count);
}

fn map_placeholder_source_field(key: &str) -> Option<String> {
    if key.contains("功能") || key.to_ascii_lowercase().contains("functional") {
        Some("functional".into())
    } else if key.contains("架构") || key.to_ascii_lowercase().contains("arch") {
        Some("arch".into())
    } else if key.contains("页面") || key.to_ascii_lowercase().contains("page") {
        Some("page".into())
    } else {
        Some("custom".into())
    }
}

fn classify_placeholder_type(key: &str) -> String {
    if key.starts_with("TABLE:") {
        "table".into()
    } else if key.starts_with("IMAGE:") {
        "image".into()
    } else if key.starts_with("LIST:") {
        "list".into()
    } else if key.starts_with("BLOCK:") {
        "block".into()
    } else {
        "text".into()
    }
}

fn extract_xml_tag_text(xml: &str, tag_name: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag_name}"))?;
    let after_start = xml[start..].find('>').map(|index| start + index + 1)?;
    let end = xml[after_start..].find(&format!("</{tag_name}>"))?;
    Some(xml[after_start..after_start + end].to_string())
}

fn decode_xml_entities(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn strip_xml_tags(xml: &str) -> String {
    let mut result = String::with_capacity(xml.len());
    let mut in_tag = false;
    for ch in xml.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => result.push(ch),
            _ => {}
        }
    }
    decode_xml_entities(&result)
}

fn trim_sample(text: &str, limit: usize) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    compact.chars().take(limit).collect()
}

fn extract_attr_value(fragment: &str, attr_name: &str) -> Option<String> {
    let attr = format!("{attr_name}=\"");
    let start = fragment.find(&attr)? + attr.len();
    let end = fragment[start..].find('"')?;
    Some(fragment[start..start + end].to_string())
}

fn extract_heading_level(paragraph_xml: &str) -> u8 {
    let lower = paragraph_xml.to_ascii_lowercase();
    let Some(style_start) = lower.find("<w:pstyle") else {
        return 0;
    };
    let style_end = lower[style_start..]
        .find("/>")
        .or_else(|| lower[style_start..].find('>'))
        .map(|index| style_start + index)
        .unwrap_or(paragraph_xml.len());
    let style_fragment = &paragraph_xml[style_start..style_end];
    let value = extract_attr_value(style_fragment, "w:val")
        .or_else(|| extract_attr_value(style_fragment, "val"))
        .unwrap_or_default();
    let normalized = value.to_ascii_lowercase();
    if let Some(digit) = normalized.chars().find(|ch| ch.is_ascii_digit()) {
        return digit.to_digit(10).unwrap_or(1).min(9) as u8;
    }
    if normalized.contains("title") || normalized.contains("heading") || value.contains("标题") {
        return 1;
    }
    0
}

fn infer_block_source(text: &str, block_type: &str, level: u8) -> String {
    if block_type == "image" {
        return "image".into();
    }
    if block_type == "table" {
        return "auto".into();
    }
    if level > 0 {
        if text.contains("功能") || text.contains("模块") {
            return "functional".into();
        }
        if text.contains("架构") || text.contains("部署") || text.contains("技术") || text.contains("数据库") {
            return "arch".into();
        }
        if text.contains("页面") || text.contains("界面") || text.contains("流程") || text.contains("操作") {
            return "page".into();
        }
        if text.contains("软件") || text.contains("名称") || text.contains("版本") || text.contains("著作权") || text.contains("开发") {
            return "softwareInfo".into();
        }
    }
    "auto".into()
}

fn default_rule_for_block(block_type: &str, title: &str, level: u8) -> TemplateBlockRule {
    let source = infer_block_source(title, block_type, level);
    let instruction = match source.as_str() {
        "softwareInfo" => "根据任务基础信息生成或替换软件名称、版本、申请人、开发者、日期等内容",
        "functional" => "根据功能分析结果生成本章节正文，保留原模板标题和样式",
        "arch" => "根据架构分析结果生成本章节正文，保留原模板标题和样式",
        "page" => "根据页面/流程分析结果生成本章节正文，保留原模板标题和样式",
        "image" => "根据章节语义插入架构图、流程图或界面截图",
        "keep" => "保留模板原内容",
        _ => "由 Agent 根据标题语义和上下文自动判断生成内容",
    };
    TemplateBlockRule {
        source,
        instruction: instruction.into(),
        replace_mode: if block_type == "heading" || block_type == "title" {
            "keepStyle".into()
        } else {
            "replace".into()
        },
    }
}

fn collect_docx_structure(entries: &[(String, String)]) -> TemplateStructure {
    let mut blocks = Vec::new();
    let mut order = 0_u32;
    let mut document_title = String::new();

    for (entry_name, xml) in entries {
        if entry_name == "word/header1.xml" || entry_name.starts_with("word/header") {
            let text = trim_sample(&strip_xml_tags(xml), 160);
            if !text.is_empty() {
                order += 1;
                blocks.push(TemplateStructureBlock {
                    id: format!("block-{order}"),
                    order,
                    r#type: "header".into(),
                    level: 0,
                    title: "页眉".into(),
                    sample_text: text,
                    rule: default_rule_for_block("header", "页眉", 0),
                });
            }
            continue;
        }
        if entry_name == "word/footer1.xml" || entry_name.starts_with("word/footer") {
            let text = trim_sample(&strip_xml_tags(xml), 160);
            if !text.is_empty() {
                order += 1;
                blocks.push(TemplateStructureBlock {
                    id: format!("block-{order}"),
                    order,
                    r#type: "footer".into(),
                    level: 0,
                    title: "页脚".into(),
                    sample_text: text,
                    rule: default_rule_for_block("footer", "页脚", 0),
                });
            }
            continue;
        }
        if entry_name != "word/document.xml" {
            continue;
        }

        let mut cursor = 0;
        while cursor < xml.len() {
            let next_p = xml[cursor..].find("<w:p").map(|index| cursor + index);
            let next_tbl = xml[cursor..].find("<w:tbl").map(|index| cursor + index);
            let Some(next_index) = [next_p, next_tbl].into_iter().flatten().min() else {
                break;
            };

            if Some(next_index) == next_p {
                let Some(close_rel) = xml[next_index..].find("</w:p>") else {
                    break;
                };
                let end = next_index + close_rel + "</w:p>".len();
                let paragraph_xml = &xml[next_index..end];
                let text = trim_sample(&strip_xml_tags(paragraph_xml), 260);
                let has_image = paragraph_xml.contains("<w:drawing") || paragraph_xml.contains("<w:pict");
                if has_image {
                    order += 1;
                    blocks.push(TemplateStructureBlock {
                        id: format!("block-{order}"),
                        order,
                        r#type: "image".into(),
                        level: 0,
                        title: if text.is_empty() { "图片".into() } else { text.clone() },
                        sample_text: text,
                        rule: default_rule_for_block("image", "图片", 0),
                    });
                } else if !text.is_empty() {
                    let level = extract_heading_level(paragraph_xml);
                    let block_type = if level > 0 {
                        if document_title.is_empty() {
                            document_title = text.clone();
                            "title"
                        } else {
                            "heading"
                        }
                    } else {
                        "paragraph"
                    };
                    order += 1;
                    blocks.push(TemplateStructureBlock {
                        id: format!("block-{order}"),
                        order,
                        r#type: block_type.into(),
                        level,
                        title: text.clone(),
                        sample_text: text.clone(),
                        rule: default_rule_for_block(block_type, &text, level),
                    });
                }
                cursor = end;
            } else {
                let Some(close_rel) = xml[next_index..].find("</w:tbl>") else {
                    break;
                };
                let end = next_index + close_rel + "</w:tbl>".len();
                let table_xml = &xml[next_index..end];
                let text = trim_sample(&strip_xml_tags(table_xml), 220);
                order += 1;
                blocks.push(TemplateStructureBlock {
                    id: format!("block-{order}"),
                    order,
                    r#type: "table".into(),
                    level: 0,
                    title: if text.is_empty() { "表格".into() } else { text.clone() },
                    sample_text: text,
                    rule: default_rule_for_block("table", "表格", 0),
                });
                cursor = end;
            }
        }
    }

    if document_title.is_empty() {
        document_title = blocks
            .iter()
            .find(|item| item.r#type == "heading" || item.r#type == "paragraph")
            .map(|item| item.title.clone())
            .unwrap_or_else(|| "未命名模板结构".into());
    }

    TemplateStructure {
        schema_version: 1,
        block_count: blocks.len() as u32,
        title: document_title,
        blocks,
    }
}

fn extract_placeholders_from_text(text: &str) -> Vec<(String, u32)> {
    let mut counts: Vec<(String, u32)> = Vec::new();
    let mut start = 0;
    while let Some(open) = text[start..].find("{{") {
        let open_index = start + open;
        let search_from = open_index + 2;
        let Some(close) = text[search_from..].find("}}") else {
            break;
        };
        let close_index = search_from + close + 2;
        let raw = text[open_index..close_index].trim().to_string();
        if !raw.contains('\n') && raw.len() <= 120 {
            if let Some((_, count)) = counts.iter_mut().find(|(existing, _)| existing == &raw) {
                *count += 1;
            } else {
                counts.push((raw, 1));
            }
        }
        start = close_index;
    }
    counts
}

fn read_docx_xml_entries(path: &Path) -> Result<Vec<(String, String)>, String> {
    #[cfg(target_os = "windows")]
    {
        let script = r#"
$docxPath = $env:SOFT_COPYRIGHT_DOCX_PATH
$utf8 = New-Object System.Text.UTF8Encoding($false)
[Console]::OutputEncoding = $utf8
$OutputEncoding = $utf8
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = $null
try {
  $zip = [System.IO.Compression.ZipFile]::OpenRead($docxPath)
  foreach ($entry in $zip.Entries) {
    if ($entry.FullName -like 'word/*.xml' -or $entry.FullName -eq 'docProps/core.xml') {
      $stream = $entry.Open()
      $reader = New-Object System.IO.StreamReader($stream, $utf8, $true)
      try {
        [Console]::Out.WriteLine('__ENTRY__' + $entry.FullName)
        [Console]::Out.WriteLine($reader.ReadToEnd())
      } finally {
        $reader.Dispose()
        $stream.Dispose()
      }
    }
  }
} finally {
  if ($null -ne $zip) {
    $zip.Dispose()
  }
}
"#;

        let output = Command::new("powershell")
            .arg("-NoProfile")
            .arg("-Command")
            .arg(script)
            .env("SOFT_COPYRIGHT_DOCX_PATH", path.to_string_lossy().to_string())
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "模板解析失败".into()
            } else {
                stderr
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut entries = Vec::new();
        let mut current_name: Option<String> = None;
        let mut current_content = String::new();
        for line in stdout.lines() {
            if let Some(name) = line.strip_prefix("__ENTRY__") {
                if let Some(existing_name) = current_name.take() {
                    entries.push((existing_name, current_content.trim().to_string()));
                    current_content.clear();
                }
                current_name = Some(name.trim().to_string());
            } else {
                if !current_content.is_empty() {
                    current_content.push('\n');
                }
                current_content.push_str(line);
            }
        }
        if let Some(existing_name) = current_name.take() {
            entries.push((existing_name, current_content.trim().to_string()));
        }
        Ok(entries)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("当前平台暂未实现 DOCX 模板解析".into())
    }
}

fn parse_template_file(path: &Path) -> Result<TemplateMeta, String> {
    if !path.exists() {
        return Err(format!("模板文件不存在：{}", path.to_string_lossy()));
    }
    if path.extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_ascii_lowercase() != "docx" {
        return Err("当前仅支持解析 DOCX 模板".into());
    }

    let file_size_bytes = fs::metadata(path).map_err(|e| e.to_string())?.len();
    let entries = read_docx_xml_entries(path)?;
    let structure = collect_docx_structure(&entries);

    let mut placeholders = Vec::new();
    let mut issues = Vec::new();
    let mut author = None;
    let mut doc_created_at = None;

    for (entry_name, xml) in &entries {
        if entry_name == "docProps/core.xml" {
            author = extract_xml_tag_text(xml, "dc:creator").map(|s| decode_xml_entities(&s));
            doc_created_at = extract_xml_tag_text(xml, "dcterms:created").map(|s| decode_xml_entities(&s));
            continue;
        }

        let plain_text = strip_xml_tags(xml);
        for (raw, occurrence_count) in extract_placeholders_from_text(&plain_text) {
            let key = raw
                .trim_start_matches("{{")
                .trim_end_matches("}}")
                .trim()
                .to_string();
            if let Some(existing) = placeholders.iter_mut().find(|item: &&mut PlaceholderDef| item.raw == raw) {
                existing.occurrence_count += occurrence_count;
                continue;
            }
            let placeholder_type = classify_placeholder_type(&key);
            let source_field = map_placeholder_source_field(&key);
            placeholders.push(PlaceholderDef {
                raw: raw.clone(),
                key: key.clone(),
                r#type: placeholder_type,
                source_field,
                description: None,
                required: true,
                occurrence_count,
            });
        }
    }

    if structure.blocks.is_empty() {
        issues.push(TemplateIssue {
            level: "error".into(),
            message: "未解析到可用的文档结构".into(),
            placeholder: None,
            suggestion: Some("请确认模板是有效 DOCX，且正文中包含标题、段落、表格或图片内容".into()),
        });
    } else if placeholders.is_empty() {
        issues.push(TemplateIssue {
            level: "info".into(),
            message: "未检测到占位符，已按文档标题、正文、表格和图片结构生成动态模板".into(),
            placeholder: None,
            suggestion: Some("可在编辑中调整每个结构区块的内容来源和生成要求".into()),
        });
    }

    if file_size_bytes > 10 * 1024 * 1024 {
        issues.push(TemplateIssue {
            level: "warning".into(),
            message: "模板文件超过 10MB，可能影响解析性能".into(),
            placeholder: None,
            suggestion: Some("可考虑精简模板中的图片或冗余内容".into()),
        });
    }

    for placeholder in &placeholders {
        if placeholder.occurrence_count > 10 {
            issues.push(TemplateIssue {
                level: "info".into(),
                message: format!("占位符 {} 出现次数较多，建议确认是否符合预期", placeholder.raw),
                placeholder: Some(placeholder.raw.clone()),
                suggestion: None,
            });
        }
    }

    let validate_status = if issues.iter().any(|item| item.level == "error") {
        "invalid"
    } else if issues.iter().any(|item| item.level == "warning") {
        "warning"
    } else {
        "valid"
    };

    Ok(TemplateMeta {
        file_size_bytes,
        parsed_at: now(),
        placeholder_count: placeholders.len() as u32,
        placeholders,
        structure: Some(structure),
        validate_status: validate_status.into(),
        issues,
        author,
        doc_created_at,
    })
}

fn parse_template_record(path: &Path, existing: Option<&TemplateRecord>) -> TemplateRecord {
    let name = path
        .file_name()
        .map(|item| item.to_string_lossy().to_string())
        .unwrap_or_else(|| "未命名模板".into());

    let mut record = TemplateRecord {
        id: existing.map(|item| item.id.clone()).unwrap_or_else(|| Uuid::new_v4().to_string()),
        name: name.clone(),
        display_name: existing
            .map(|item| {
                if item.display_name.trim().is_empty() {
                    name.clone()
                } else {
                    item.display_name.clone()
                }
            })
            .unwrap_or_else(|| name.clone()),
        path: path.to_string_lossy().to_string(),
        template_type: existing
            .map(|item| {
                if item.template_type.trim().is_empty() {
                    default_template_type()
                } else {
                    item.template_type.clone()
                }
            })
            .unwrap_or_else(default_template_type),
        remark: existing.map(|item| item.remark.clone()).unwrap_or_default(),
        status: default_template_status(),
        placeholder_count: 0,
        meta: None,
        updated_at: now(),
    };

    match parse_template_file(path) {
        Ok(meta) => {
            record.status = "parsed".into();
            record.placeholder_count = meta.placeholder_count;
            record.meta = Some(meta);
        }
        Err(error) => {
            record.status = "failed".into();
            record.placeholder_count = 0;
            record.meta = Some(TemplateMeta {
                file_size_bytes: fs::metadata(path).map(|item| item.len()).unwrap_or(0),
                parsed_at: now(),
                placeholders: Vec::new(),
                placeholder_count: 0,
                structure: None,
                validate_status: "invalid".into(),
                issues: vec![TemplateIssue {
                    level: "error".into(),
                    message: error,
                    placeholder: None,
                    suggestion: Some("请检查模板文件是否为有效 DOCX，并确认文件未损坏".into()),
                }],
                author: None,
                doc_created_at: None,
            });
        }
    }

    normalize_template_record(&mut record);
    record
}

#[cfg(target_os = "windows")]
fn create_zip_archive(source_dir: &Path, archive_path: &Path) -> Result<(), String> {
    let script = r#"
$source = $args[0]
$archive = $args[1]
if (Test-Path -LiteralPath $archive) {
  Remove-Item -LiteralPath $archive -Force
}
$items = Get-ChildItem -LiteralPath $source | Where-Object { $_.Name -ne 'archives' }
if (-not $items -or $items.Count -eq 0) {
  throw '没有可打包的产物'
}
Compress-Archive -LiteralPath ($items | Select-Object -ExpandProperty FullName) -DestinationPath $archive -Force
"#;

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            script,
            &source_dir.to_string_lossy(),
            &archive_path.to_string_lossy(),
        ])
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            "压缩打包失败".into()
        });
    }

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn create_zip_archive(_source_dir: &Path, _archive_path: &Path) -> Result<(), String> {
    Err("当前平台暂未实现真实压缩打包".into())
}

fn sanitize_file_stem(input: &str) -> String {
    let invalid = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let cleaned = input
        .chars()
        .map(|ch| {
            if invalid.contains(&ch) || ch.is_control() {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_");
    let trimmed = cleaned.trim_matches(['.', '_', ' ']).to_string();
    if trimmed.is_empty() {
        "soft-copyright".into()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn relative_display_path(base_dir: &Path, target_path: &str) -> String {
    let path = PathBuf::from(target_path);
    path.strip_prefix(base_dir)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| target_path.replace('\\', "/"))
}

fn write_delivery_manifest(task: &TaskRecord, output_dir: &Path) -> Result<PathBuf, String> {
    let manifest_path = output_dir.join("交付清单.md");
    let generated_at = now();
    let mut lines = vec![
        format!("# {} 交付清单", task.title),
        String::new(),
        format!("- 任务编号：{}", task.id),
        format!("- 项目类型：{}", task.system_type),
        format!("- 任务状态：{}", task.status),
        format!("- 生成时间：{}", generated_at),
        format!("- 输出目录：{}", output_dir.to_string_lossy()),
        String::new(),
        "## 核心入口".into(),
        String::new(),
    ];

    lines.push(format!(
        "- 预览页面：{}",
        task.result
            .preview_url
            .as_ref()
            .map(|path| relative_display_path(output_dir, path))
            .unwrap_or_else(|| "未生成".into())
    ));

    let final_docs = task
        .result
        .artifacts
        .iter()
        .filter(|item| item.is_final)
        .collect::<Vec<_>>();
    lines.push(format!("- 正式文档数量：{}", final_docs.len()));
    lines.push(String::new());
    lines.push("## 产物列表".into());
    lines.push(String::new());
    lines.push("| 阶段 | 类型 | 名称 | 路径 |".into());
    lines.push("|---|---|---|---|".into());
    for artifact in &task.result.artifacts {
        lines.push(format!(
            "| {} | {} | {} | {} |",
            artifact.stage,
            artifact.r#type,
            artifact.label.replace('|', "\\|"),
            relative_display_path(output_dir, &artifact.path).replace('|', "\\|")
        ));
    }
    if task.result.artifacts.is_empty() {
        lines.push("| - | - | 暂无产物 | - |".into());
    }

    lines.extend([
        String::new(),
        "## 交付检查".into(),
        String::new(),
        "- [ ] 打开预览页面确认目录和链接可访问。".into(),
        "- [ ] 检查正式 DOCX 文档页眉、页脚、目录、表格边框和编号格式。".into(),
        "- [ ] 对照文档编辑清单完成必要的人工校对。".into(),
        "- [ ] 抽查压缩包内目录结构，确认未遗漏 `analysis`、`documents`、`images`、`preview`、`meta`。".into(),
        String::new(),
    ]);

    fs::write(&manifest_path, lines.join("\n")).map_err(|e| e.to_string())?;
    Ok(manifest_path)
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn first_existing_path(paths: Vec<PathBuf>) -> Option<PathBuf> {
    paths.into_iter().find(|path| path.exists())
}

fn resolve_engine_entry<R: tauri::Runtime>(app: &tauri::App<R>) -> PathBuf {
    let manifest_engine = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("engine")
        .join("main.py");
    let current_dir_engine = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("engine")
        .join("main.py");
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let up_engine = exe_dir
        .as_ref()
        .map(|dir| dir.join("_up_").join("engine").join("main.py"));
    let sibling_engine = exe_dir
        .as_ref()
        .map(|dir| dir.join("engine").join("main.py"));
    let resource_engine = app
        .path()
        .resolve("engine/main.py", tauri::path::BaseDirectory::Resource)
        .ok();

    first_existing_path(
        [Some(manifest_engine), up_engine, sibling_engine, Some(current_dir_engine), resource_engine]
            .into_iter()
            .flatten()
            .collect(),
    )
    .unwrap_or_else(|| PathBuf::from("engine/main.py"))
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
    let mut task = TaskRecord {
        id: row.id,
        title: row.title,
        system_type: row.system_type,
        status: row.status,
        phases: serde_json::from_str(&row.phases_json).map_err(|e| e.to_string())?,
        result: serde_json::from_str(&row.result_json).map_err(|e| e.to_string())?,
        created_at: row.created_at,
        updated_at: row.updated_at,
        completed_at: row.completed_at,
    };
    sync_task_outputs_from_artifacts(&mut task);
    Ok(task)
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

fn build_python_command(program: &str, args: &[&str]) -> Command {
    if program == "py -3" {
        let mut cmd = Command::new("py");
        cmd.arg("-3");
        cmd.args(args);
        cmd
    } else {
        let mut cmd = Command::new(program);
        cmd.args(args);
        cmd
    }
}

fn python_requirements_path(state: &AppState) -> PathBuf {
    state
        .engine_entry
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("requirements.txt")
}

fn build_install_command(python_command: &str, requirements_path: &Path) -> String {
    let command = if python_command.ends_with(".exe") || python_command.contains('\\') || python_command.contains('/') {
        format!("\"{}\"", python_command)
    } else {
        python_command.to_string()
    };
    format!(
        "{} -m pip install -r \"{}\"",
        command,
        requirements_path.to_string_lossy()
    )
}

fn inspect_python_dependencies(python_command: &str) -> Result<Vec<String>, String> {
    let modules: Vec<&str> = required_python_modules()
        .iter()
        .map(|(_, import_name)| *import_name)
        .collect();
    let script = format!(
        "import importlib.util, json; modules = {modules:?}; missing = [m for m in modules if importlib.util.find_spec(m) is None]; print(json.dumps(missing, ensure_ascii=False))"
    );
    let output = build_python_command(python_command, &["-c", &script])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Python 依赖检查失败".into()
        } else {
            stderr
        });
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    serde_json::from_str::<Vec<String>>(&stdout).map_err(|e| e.to_string())
}

fn default_runtime(state: &AppState) -> RuntimeStatus {
    let python_command = detect_python_command();
    let requirements_path = python_requirements_path(state);
    let (python_dependencies_ok, missing_python_modules, install_command) = match python_command.as_deref() {
        Some(command) => match inspect_python_dependencies(command) {
            Ok(missing) => (
                missing.is_empty(),
                missing,
                Some(build_install_command(command, &requirements_path)),
            ),
            Err(_) => (
                false,
                required_python_modules()
                    .iter()
                    .map(|(package_name, _)| (*package_name).to_string())
                    .collect(),
                Some(build_install_command(command, &requirements_path)),
            ),
        },
        None => (false, Vec::new(), None),
    };

    RuntimeStatus {
        python_available: python_command.is_some(),
        python_command,
        python_dependencies_ok,
        missing_python_modules,
        install_command,
        requirements_path: Some(requirements_path.to_string_lossy().to_string()),
        engine_ready: python_dependencies_ok,
        engine_entry: state.engine_entry.to_string_lossy().to_string(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        db_path: state.db_path.to_string_lossy().to_string(),
    }
}

fn load_settings_bundle(state: &AppState) -> Result<SettingsBundle, String> {
    let mut templates =
        load_setting::<Vec<TemplateRecord>>(&state.db_path, "templates")?.unwrap_or_default();
    for template in &mut templates {
        normalize_template_record(template);
    }

    Ok(SettingsBundle {
        app: SettingsBundleAppMeta {
            name: "soft-copyright-generator".into(),
            schema_version: 1,
            exported_at: now(),
        },
        basic: load_setting::<BasicSettings>(&state.db_path, "basic")?.unwrap_or_else(|| {
            default_basic_settings(state.data_dir.join("outputs").to_string_lossy().to_string())
        }),
        ai: load_setting::<AISettings>(&state.db_path, "ai")?.unwrap_or_else(default_ai_settings),
        notes: load_setting::<String>(&state.db_path, "notes")?.unwrap_or_default(),
        system: load_setting::<SystemSettings>(&state.db_path, "system")?
            .unwrap_or_else(default_system_settings),
        templates,
    })
}

fn build_bootstrap_payload(state: &AppState) -> Result<BootstrapPayload, String> {
    let runtime = default_runtime(state);
    let bundle = load_settings_bundle(state)?;
    let mut history = list_history_rows(&state.db_path)?;
    let active_ids = state
        .active_processes
        .lock()
        .map(|items| items.keys().cloned().collect::<std::collections::HashSet<_>>())
        .unwrap_or_default();
    for task in history.iter_mut() {
        if (task.status == "running" || task.status == "pending") && !active_ids.contains(&task.id) {
            mark_task_interrupted(
                task,
                "应用重启或引擎进程已丢失，任务已自动标记为已暂停，可点击重试继续生成。",
            );
            let _ = upsert_task(&state.db_path, task);
        }
    }
    let current_task = history.first().cloned();

    Ok(BootstrapPayload {
        basic: bundle.basic,
        ai: bundle.ai,
        notes: bundle.notes,
        system: bundle.system,
        templates: bundle.templates,
        history,
        current_task,
        runtime,
    })
}

fn detect_python_command() -> Option<String> {
    let mut portable_candidates = Vec::new();
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        portable_candidates.push(
            PathBuf::from(manifest_dir)
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(".runtime")
                .join("python312")
                .join("python.exe"),
        );
    }
    if let Ok(current_dir) = std::env::current_dir() {
        portable_candidates.push(current_dir.join(".runtime").join("python312").join("python.exe"));
        portable_candidates.push(
            current_dir
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(".runtime")
                .join("python312")
                .join("python.exe"),
        );
    }
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            portable_candidates.push(exe_dir.join(".runtime").join("python312").join("python.exe"));
            portable_candidates.push(exe_dir.join("_up_").join(".runtime").join("python312").join("python.exe"));
        }
    }

    for candidate in portable_candidates {
        if candidate.exists() {
            if let Ok(output) = Command::new(&candidate).arg("--version").output() {
                if output.status.success() {
                    return Some(candidate.to_string_lossy().to_string());
                }
            }
        }
    }

    let candidates: [(&str, &[&str]); 3] = [
        ("python", &["--version"]),
        ("py", &["-3", "--version"]),
        ("python3", &["--version"]),
    ];

    for (bin, args) in candidates {
        if let Ok(output) = Command::new(bin).args(args).output() {
            if output.status.success() {
                return Some(if args.first() == Some(&"-3") {
                    "py -3".into()
                } else {
                    bin.into()
                });
            }
        }
    }
    None
}

#[tauri::command]
fn bootstrap_app(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    build_bootstrap_payload(&state)
}

#[tauri::command]
fn refresh_runtime_status(state: State<'_, AppState>) -> Result<RuntimeStatus, String> {
    Ok(default_runtime(&state))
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
    let base = settings.base_url.trim_end_matches('/');
    let test_url = format!("{}/models", base);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    match client.get(&test_url)
        .header("Authorization", format!("Bearer {}", settings.api_key))
        .send().await {
        Ok(response) => {
            if response.status().is_success() {
                next.connection_status = "connected".into();
                next.connection_message = "连接成功，API Key 有效".into();
            } else {
                next.connection_status = "failed".into();
                next.connection_message = format!("请求失败：HTTP {}", response.status().as_u16());
            }
            next.last_tested_at = Some(tested_at);
        }
        Err(error) => {
            next.connection_status = "failed".into();
            next.connection_message = format!("网络异常：{}", error);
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
fn export_settings_bundle(state: State<'_, AppState>) -> Result<String, String> {
    let bundle = load_settings_bundle(&state)?;
    let suggested_name = format!(
        "soft-copyright-settings-{}.json",
        Utc::now().format("%Y%m%d_%H%M%S")
    );
    let save_path = FileDialog::new()
        .add_filter("JSON", &["json"])
        .set_file_name(&suggested_name)
        .save_file()
        .ok_or_else(|| "已取消导出".to_string())?;

    let json = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    fs::write(&save_path, json).map_err(|e| e.to_string())?;
    Ok(save_path.to_string_lossy().to_string())
}

#[tauri::command]
fn export_templates_config(state: State<'_, AppState>) -> Result<String, String> {
    let mut templates =
        load_setting::<Vec<TemplateRecord>>(&state.db_path, "templates")?.unwrap_or_default();
    for template in &mut templates {
        normalize_template_record(template);
    }
    let suggested_name = format!(
        "soft-copyright-templates-{}.json",
        Utc::now().format("%Y%m%d_%H%M%S")
    );
    let save_path = FileDialog::new()
        .add_filter("JSON", &["json"])
        .set_file_name(&suggested_name)
        .save_file()
        .ok_or_else(|| "已取消导出".to_string())?;

    let json = serde_json::to_string_pretty(&templates).map_err(|e| e.to_string())?;
    fs::write(&save_path, json).map_err(|e| e.to_string())?;
    Ok(save_path.to_string_lossy().to_string())
}

#[tauri::command]
fn import_settings_bundle(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let import_path = FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
        .ok_or_else(|| "已取消导入".to_string())?;

    let raw = fs::read_to_string(&import_path).map_err(|e| e.to_string())?;
    let mut bundle: SettingsBundle = serde_json::from_str(&raw).map_err(|e| e.to_string())?;

    if bundle.basic.output_dir.trim().is_empty() {
        bundle.basic.output_dir = state.data_dir.join("outputs").to_string_lossy().to_string();
    }
    fs::create_dir_all(&bundle.basic.output_dir).map_err(|e| e.to_string())?;

    for template in &mut bundle.templates {
        normalize_template_record(template);
    }

    save_setting(&state.db_path, "basic", &bundle.basic)?;
    save_setting(&state.db_path, "ai", &bundle.ai)?;
    save_setting(&state.db_path, "notes", &bundle.notes)?;
    save_setting(&state.db_path, "system", &bundle.system)?;
    save_setting(&state.db_path, "templates", &bundle.templates)?;

    build_bootstrap_payload(&state)
}

#[tauri::command]
fn import_templates_config(state: State<'_, AppState>) -> Result<Vec<TemplateRecord>, String> {
    let import_path = FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
        .ok_or_else(|| "已取消导入".to_string())?;

    let raw = fs::read_to_string(&import_path).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let mut templates: Vec<TemplateRecord> = if value.is_array() {
        serde_json::from_value(value).map_err(|e| e.to_string())?
    } else {
        serde_json::from_value::<SettingsBundle>(value)
            .map_err(|e| e.to_string())?
            .templates
    };
    for template in &mut templates {
        normalize_template_record(template);
    }
    save_setting(&state.db_path, "templates", &templates)?;
    Ok(templates)
}

#[tauri::command]
fn pick_template_files(state: State<'_, AppState>) -> Result<Vec<TemplateRecord>, String> {
    let files = FileDialog::new()
        .add_filter("Word Template", &["docx"])
        .pick_files()
        .unwrap_or_default();

    let existing_templates =
        load_setting::<Vec<TemplateRecord>>(&state.db_path, "templates")?.unwrap_or_default();

    let mut templates = existing_templates;
    for path in files {
        let existing = templates.iter().find(|item| item.path == path.to_string_lossy());
        let parsed = parse_template_record(&path, existing);
        templates.retain(|item| item.path != parsed.path);
        templates.insert(0, parsed);
    }

    save_setting(&state.db_path, "templates", &templates)?;
    Ok(templates)
}

#[tauri::command]
fn save_templates(
    state: State<'_, AppState>,
    mut templates: Vec<TemplateRecord>,
) -> Result<Vec<TemplateRecord>, String> {
    for template in &mut templates {
        normalize_template_record(template);
    }
    save_setting(&state.db_path, "templates", &templates)?;
    Ok(templates)
}

#[tauri::command]
fn reparse_templates(
    state: State<'_, AppState>,
    template_ids: Option<Vec<String>>,
) -> Result<Vec<TemplateRecord>, String> {
    let existing_templates =
        load_setting::<Vec<TemplateRecord>>(&state.db_path, "templates")?.unwrap_or_default();
    let target_ids = template_ids.unwrap_or_else(|| existing_templates.iter().map(|item| item.id.clone()).collect());

    let templates = existing_templates
        .iter()
        .map(|item| {
            if target_ids.iter().any(|target| target == &item.id) {
                parse_template_record(Path::new(&item.path), Some(item))
            } else {
                let mut preserved = item.clone();
                normalize_template_record(&mut preserved);
                preserved
            }
        })
        .collect::<Vec<_>>();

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
fn retry_task(state: State<'_, AppState>, task_id: String) -> Result<TaskRecord, String> {
    let mut task = get_task_by_id(&state.db_path, &task_id)?
        .ok_or_else(|| "Task not found".to_string())?;

    if task.status == "running" || task.status == "pending" {
        return Err("任务正在执行，不能重试".into());
    }

    reset_task_for_execution(&mut task, "retrying");
    upsert_task(&state.db_path, &task)?;
    Ok(task)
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
    let manifest_path = output_dir.join("交付清单.md");
    let manifest_path_str = manifest_path.to_string_lossy().to_string();
    if !task.result.artifacts.iter().any(|item| item.path == manifest_path_str) {
        task.result.artifacts.push(TaskArtifact {
            r#type: "document".into(),
            label: "交付清单".into(),
            path: manifest_path_str,
            stage: "package".into(),
            is_final: true,
        });
    }
    write_delivery_manifest(&task, &output_dir)?;

    let timestamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let archive_name = format!("{}_交付包_{}.zip", sanitize_file_stem(&task.title), timestamp);
    let archive_path = archive_dir.join(archive_name);
    create_zip_archive(&output_dir, &archive_path)?;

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

#[tauri::command]
fn read_text_file(target_path: String) -> Result<String, String> {
    if target_path.trim().is_empty() {
        return Err("target path is empty".into());
    }

    let path = PathBuf::from(&target_path);
    let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("target path is not a file".into());
    }
    if metadata.len() > 2 * 1024 * 1024 {
        return Err("文件超过 2MB，请使用系统默认程序打开编辑".into());
    }

    fs::read_to_string(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn write_text_file(target_path: String, content: String) -> Result<bool, String> {
    if target_path.trim().is_empty() {
        return Err("target path is empty".into());
    }

    let path = PathBuf::from(&target_path);
    if !path.exists() {
        return Err("target file does not exist".into());
    }
    let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("target path is not a file".into());
    }
    fs::write(path, content).map_err(|e| e.to_string())?;
    Ok(true)
}

// ─────────────────────────────────────────────
// 二期：run_engine 命令
// ─────────────────────────────────────────────

/// 构建启动 Python engine 的 Command
fn build_engine_command(
    state: &AppState,
    input_path: &str,
    output_dir: &str,
    dry_run: bool,
) -> Result<Command, String> {
    let python_cmd = detect_python_command().ok_or("未检测到 Python 环境".to_string())?;
    let engine = state.engine_entry.to_string_lossy().to_string();
    let mut cmd = build_python_command(&python_cmd, &[&engine, "run"]);

    cmd.args(["--input", input_path, "--output", output_dir]);
    if dry_run {
        cmd.arg("--dry-run");
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    Ok(cmd)
}

/// 写入 input.json 并返回路径
fn write_input_json(
    meta_dir: &PathBuf,
    task_id: &str,
    state: &AppState,
    title: &str,
    version: &str,
    brief: &str,
    applicant: &str,
    developer: &str,
    template_paths: &[Value],
    stages: &[String],
    existing_artifacts: &[TaskArtifact],
) -> Result<String, String> {
    let ai = load_setting::<AISettings>(&state.db_path, "ai")?
        .unwrap_or_else(default_ai_settings);
    let basic = load_setting::<BasicSettings>(&state.db_path, "basic")?
        .unwrap_or_else(|| default_basic_settings(state.data_dir.join("outputs").to_string_lossy().to_string()));

    let input = serde_json::json!({
        "task_id": task_id,
        "software_title": title,
        "software_version": version,
        "software_brief": brief,
        "applicant": if applicant.is_empty() { &basic.applicant_name } else { applicant },
        "developer": if developer.is_empty() { &basic.applicant_name } else { developer },
        "llm": {
            "provider": "openai_compatible",
            "base_url": ai.base_url,
            "api_key": ai.api_key,
            "model": ai.model,
            "temperature": 0.7,
            "max_tokens": 4096,
            "timeout": 120
        },
        "templates": template_paths,
        "stages": stages,
        "existing_artifacts": existing_artifacts,
        "options": { "retry_count": 3, "retry_delay": 5 }
    });

    fs::create_dir_all(meta_dir).map_err(|e| e.to_string())?;
    let input_path = meta_dir.join("input.json");
    fs::write(&input_path, serde_json::to_string_pretty(&input).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(input_path.to_string_lossy().to_string())
}

/// 运行 engine，逐行解析 stdout，通过事件推送进度给前端
#[tauri::command]
fn run_engine(
    state: State<'_, AppState>,
    app_handle: tauri::AppHandle,
    task_id: String,
    title: String,
    version: String,
    brief: String,
    applicant: String,
    developer: String,
    template_paths: Vec<Value>,
    stages: Vec<String>,
    dry_run: bool,
) -> Result<String, String> {
    let basic = load_setting::<BasicSettings>(&state.db_path, "basic")?
        .unwrap_or_else(|| default_basic_settings(state.data_dir.join("outputs").to_string_lossy().to_string()));
    let runtime = default_runtime(&state);

    if !runtime.python_available {
        if let Ok(Some(mut task)) = get_task_by_id(&state.db_path, &task_id) {
            mark_task_failed(&mut task, None, Some("未检测到可执行的 Python 3 环境".into()));
            let _ = upsert_task(&state.db_path, &task);
        }
        return Err("未检测到可执行的 Python 3 环境".into());
    }
    if !runtime.engine_ready {
        if let Ok(Some(mut task)) = get_task_by_id(&state.db_path, &task_id) {
            mark_task_failed(&mut task, None, Some(format!(
                "Python 依赖未安装完整：{}",
                runtime.missing_python_modules.join("、")
            )));
            let _ = upsert_task(&state.db_path, &task);
        }
        let install_hint = runtime
            .install_command
            .as_ref()
            .map(|cmd| format!("；请先执行：{}", cmd))
            .unwrap_or_default();
        return Err(format!(
            "Python 依赖未安装完整：{}{}",
            runtime.missing_python_modules.join("、"),
            install_hint
        ));
    }

    // 准备输出目录
    let output_dir = PathBuf::from(&basic.output_dir).join(&task_id);
    let meta_dir = output_dir.join("meta");
    for sub in &["analysis", "documents", "preview", "images", "meta"] {
        fs::create_dir_all(output_dir.join(sub)).map_err(|e| e.to_string())?;
    }

    let run_stages = if stages.is_empty() {
        vec!["analysis".into(), "code".into(), "image".into(), "fill".into(), "export".into()]
    } else {
        stages
    };
    let existing_artifacts = get_task_by_id(&state.db_path, &task_id)?
        .map(|task| task.result.artifacts)
        .unwrap_or_default();

    // 写 input.json
    let input_path = write_input_json(
        &meta_dir, &task_id, &state,
        &title, &version, &brief, &applicant, &developer, &template_paths,
        &run_stages,
        &existing_artifacts,
    )?;

    let output_str = output_dir.to_string_lossy().to_string();
    let mut cmd = match build_engine_command(&state, &input_path, &output_str, dry_run) {
        Ok(cmd) => cmd,
        Err(err) => {
            if let Ok(Some(mut task)) = get_task_by_id(&state.db_path, &task_id) {
                mark_task_failed(&mut task, None, Some(err.clone()));
                let _ = upsert_task(&state.db_path, &task);
            }
            return Err(err);
        }
    };

    // 在后台线程运行，逐行推送事件
    let bg_state = state.inner().clone();
    let bg_app = app_handle.clone();
    let bg_task_id = task_id.clone();

    thread::spawn(move || {
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                if let Ok(Some(mut task)) = get_task_by_id(&bg_state.db_path, &bg_task_id) {
                    mark_task_failed(&mut task, None, Some(e.to_string()));
                    let _ = upsert_task(&bg_state.db_path, &task);
                }
                let _ = bg_app.emit(
                    "engine:error",
                    EngineResultEvent {
                        task_id: bg_task_id.clone(),
                        success: false,
                        payload: serde_json::json!({ "error": e.to_string() }),
                    },
                );
                return;
            }
        };

        if let Ok(mut procs) = bg_state.active_processes.lock() {
            procs.insert(bg_task_id.clone(), child.id());
        }

        let stderr_output = Arc::new(std::sync::Mutex::new(String::new()));
        let stderr_handle = child.stderr.take().map(|stderr| {
            let stderr_output = Arc::clone(&stderr_output);
            thread::spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut buf = String::new();
                let _ = reader.read_to_string(&mut buf);
                if let Ok(mut output) = stderr_output.lock() {
                    *output = buf;
                }
            })
        });

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let line = match line {
                    Ok(l) => l,
                    Err(_) => break,
                };
                if line.trim().is_empty() {
                    continue;
                }
                // 解析 JSON Lines
                if let Ok(val) = serde_json::from_str::<Value>(&line) {
                    match val.get("type").and_then(|v| v.as_str()) {
                        Some("progress") => {
                            let event = EngineProgressEvent {
                                task_id: bg_task_id.clone(),
                                stage: val.get("stage").and_then(|v| v.as_str()).unwrap_or("").into(),
                                step: val.get("step").and_then(|v| v.as_str()).unwrap_or("").into(),
                                percent: val.get("percent").and_then(|v| v.as_u64()).unwrap_or(0) as u8,
                                message: val.get("message").and_then(|v| v.as_str()).unwrap_or("").into(),
                                content: val.get("content").and_then(|v| v.as_str()).map(|s| s.into()),
                                artifact_label: val.get("artifact_label").and_then(|v| v.as_str()).map(|s| s.into()),
                                artifact_path: val.get("artifact_path").and_then(|v| v.as_str()).map(|s| s.into()),
                            };
                            if let Ok(Some(mut task)) = get_task_by_id(&bg_state.db_path, &bg_task_id) {
                                apply_progress_to_task(&mut task, &event);
                                task.updated_at = now();
                                let _ = upsert_task(&bg_state.db_path, &task);
                            }
                            let _ = bg_app.emit("engine:progress", event);
                        }
                        Some("result") => {
                            let payload = val.get("data").cloned().unwrap_or(Value::Null);
                            let success = payload.get("status")
                                .and_then(|v| v.as_str())
                                .unwrap_or("") == "success";

                            // 更新数据库中的任务记录
                            if let Ok(Some(mut task)) = get_task_by_id(&bg_state.db_path, &bg_task_id) {
                                if success {
                                    task.status = "completed".into();
                                    task.completed_at = Some(now());
                                    task.result.output_dir = Some(output_str.clone());
                                    task.result.preview_url = payload
                                        .get("preview_url")
                                        .and_then(|v| v.as_str())
                                        .map(|s| s.to_string());
                                    task.result.artifacts = payload
                                        .get("artifacts")
                                        .cloned()
                                        .and_then(|value| serde_json::from_value::<Vec<TaskArtifact>>(value).ok())
                                        .unwrap_or_default();
                                    task.result.stats.duration_seconds = payload
                                        .get("duration_seconds").and_then(|v| v.as_u64()).unwrap_or(0);
                                    task.result.stats.ai_calls = task.result.artifacts.len() as u32;
                                    task.result.stats.engine_mode = "python-engine".into();
                                    sync_task_outputs_from_artifacts(&mut task);
                                } else {
                                    if task.status != "stopped" && task.status != "failed" {
                                        let stage = payload
                                            .get("error")
                                            .and_then(|v| v.get("stage"))
                                            .and_then(|v| v.as_str());
                                        let message = payload
                                            .get("error")
                                            .and_then(|v| v.get("message"))
                                            .and_then(|v| v.as_str())
                                            .map(|s| s.to_string());
                                        mark_task_failed(&mut task, stage, message);
                                    }
                                }
                                task.updated_at = now();
                                let _ = upsert_task(&bg_state.db_path, &task);
                            }

                            let _ = bg_app.emit(
                                "engine:result",
                                EngineResultEvent { task_id: bg_task_id.clone(), success, payload },
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
        let status = child.wait();
        if let Some(handle) = stderr_handle {
            let _ = handle.join();
        }

        if let Ok(mut procs) = bg_state.active_processes.lock() {
            procs.remove(&bg_task_id);
        }

        if let Ok(exit_status) = status {
            if !exit_status.success() {
                if let Ok(Some(mut task)) = get_task_by_id(&bg_state.db_path, &bg_task_id) {
                    if task.status == "pending" || task.status == "running" {
                        let stderr_message = stderr_output
                            .lock()
                            .ok()
                            .map(|s| s.replace(['\r', '\n'], " ").trim().to_string())
                            .filter(|s| !s.is_empty());
                        let error_message = match stderr_message {
                            Some(stderr) => format!("引擎退出码: {}；{}", exit_status, stderr),
                            None => format!("引擎退出码: {}", exit_status),
                        };
                        mark_task_failed(&mut task, None, Some(error_message.clone()));
                        let _ = upsert_task(&bg_state.db_path, &task);
                        
                        let _ = bg_app.emit(
                            "engine:error",
                            EngineResultEvent { 
                                task_id: bg_task_id.clone(), 
                                success: false, 
                                payload: serde_json::json!({ "error": error_message }) 
                            },
                        );
                    }
                }
            }
        }
    });


    Ok(output_dir.to_string_lossy().to_string())
}

#[tauri::command]
fn stop_engine(state: State<'_, AppState>, task_id: String) -> Result<bool, String> {
    if let Ok(mut procs) = state.active_processes.lock() {
        if let Some(pid) = procs.remove(&task_id) {
            #[cfg(target_os = "windows")]
            {
                let _ = Command::new("taskkill")
                    .args(["/F", "/T", "/PID", &pid.to_string()])
                    .spawn()
                    .and_then(|mut c| c.wait());
            }

            #[cfg(not(target_os = "windows"))]
            {
                let _ = Command::new("kill")
                    .args(["-9", &pid.to_string()])
                    .spawn()
                    .and_then(|mut c| c.wait());
            }

            // 更新任务状态为 stopped
            if let Ok(Some(mut task)) = get_task_by_id(&state.db_path, &task_id) {
                mark_task_stopped(&mut task);
                let _ = upsert_task(&state.db_path, &task);
            }

            return Ok(true);
        }
    }
    
    // 即使没找到进程，如果任务状态是 pending/running 也要标记为停止
    if let Ok(Some(mut task)) = get_task_by_id(&state.db_path, &task_id) {
        if task.status == "pending" || task.status == "running" {
            mark_task_stopped(&mut task);
            let _ = upsert_task(&state.db_path, &task);
        }
    }
    Ok(false)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;

            let engine_entry = resolve_engine_entry(app);
            let db_path = data_dir.join("phase1.sqlite3");
            init_db(&db_path)
                .map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))?;

            app.manage(AppState {
                db_path: Arc::new(db_path),
                data_dir: Arc::new(data_dir),
                engine_entry: Arc::new(engine_entry),
                active_processes: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap_app,
            refresh_runtime_status,
            save_basic_settings,
            pick_output_dir,
            save_ai_settings,
            test_ai_settings,
            save_notes,
            save_system_settings,
            export_templates_config,
            export_settings_bundle,
            import_settings_bundle,
            import_templates_config,
            pick_template_files,
            reparse_templates,
            save_templates,
            create_task,
            get_task,
            list_history,
            delete_task,
            retry_task,
            package_task,
            open_path,
            read_text_file,
            write_text_file,
            run_engine,
            stop_engine
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn main() {
    run();
}
