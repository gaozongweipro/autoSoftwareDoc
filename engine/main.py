"""
软著自动生成 Python Engine - 二期主链路
协议参考：docs/protocols/二期协议/01_engine协议定义.md
"""
import argparse
import json
import sys
import os
import re
import time
import html
import shutil
import subprocess
from pathlib import Path
from datetime import datetime, timezone

# 统一 stdout/stderr 为 UTF-8，避免 Windows 管道输出时因本地代码页导致退出码 120
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
if hasattr(sys.stderr, "reconfigure"):
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")

# ──────────────────────────────────────────────
# 工具函数
# ──────────────────────────────────────────────

def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def emit_progress(stage: str, step: str, percent: int, message: str,
                  content: str | None = None,
                  artifact_label: str | None = None,
                  artifact_path: str | None = None):
    """向 stdout 输出进度 JSON（JSON Lines 格式，供 Tauri 后端解析）"""
    payload = {
        "type": "progress",
        "stage": stage,
        "step": step,
        "percent": percent,
        "message": message,
    }
    if content is not None:
        payload["content"] = content
    if artifact_label is not None:
        payload["artifact_label"] = artifact_label
    if artifact_path is not None:
        payload["artifact_path"] = artifact_path
    line = json.dumps(
        payload,
        ensure_ascii=True,
    )
    print(line, flush=True)


def emit_result(data: dict):
    """向 stdout 输出最终结果"""
    line = json.dumps({"type": "result", "data": data}, ensure_ascii=True)
    print(line, flush=True)


def err_result(task_id: str, started_at: str, code: str,
               message: str, stage: str, recoverable: bool = False,
               suggestion: str = "") -> dict:
    """构建失败结果"""
    return {
        "task_id": task_id,
        "status": "failed",
        "started_at": started_at,
        "finished_at": utc_now(),
        "duration_seconds": 0,
        "error": {
            "code": code,
            "message": message,
            "stage": stage,
            "recoverable": recoverable,
            "suggestion": suggestion,
        },
        "stages": {},
        "artifacts": [],
    }


# ──────────────────────────────────────────────
# Prompt 渲染
# ──────────────────────────────────────────────

def render_prompt(template: str, variables: dict) -> str:
    """渲染 Prompt 模板，支持 {{变量}} 和 {{#if 变量}}...{{/if}}"""
    # 处理条件块 {{#if var}}...{{/if}}
    def replace_if(m: re.Match) -> str:
        var_name = m.group(1).strip()
        content = m.group(2)
        val = variables.get(var_name, "")
        return content if val else ""

    result = re.sub(
        r"\{\{#if\s+(\w+)\}\}(.*?)\{\{/if\}\}",
        replace_if,
        template,
        flags=re.DOTALL,
    )
    # 处理普通变量 {{var}}
    for key, value in variables.items():
        result = result.replace("{{" + key + "}}", str(value or ""))
    return result


def load_prompt(prompts_dir: Path, filename: str, variables: dict) -> str:
    """加载并渲染 Prompt 文件"""
    path = prompts_dir / filename
    if not path.exists():
        raise FileNotFoundError(f"Prompt 文件不存在：{path}")
    template = path.read_text(encoding="utf-8")
    return render_prompt(template, variables)


# ──────────────────────────────────────────────
# LLM 调用
# ──────────────────────────────────────────────

def call_llm(llm_cfg: dict, system_prompt: str, user_prompt: str,
             retry_count: int = 3, retry_delay: int = 5,
             progress_callback=None) -> str:
    """调用 LLM API（支持 OpenAI 及兼容接口），带重试；传入 callback 时优先使用流式响应。"""
    try:
        import httpx
    except ImportError:
        raise RuntimeError("缺少依赖 httpx，请运行：pip install httpx")

    base_url = llm_cfg["base_url"].rstrip("/")
    api_key = llm_cfg["api_key"]
    model = llm_cfg["model"]
    temperature = llm_cfg.get("temperature", 0.7)
    max_tokens = llm_cfg.get("max_tokens", 4096)
    timeout = llm_cfg.get("timeout", 120)

    headers = {
        "Authorization": f"Bearer {api_key}",
        "Content-Type": "application/json",
    }
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt},
        ],
        "temperature": temperature,
        "max_tokens": max_tokens,
    }

    def parse_delta(data: dict) -> str:
        choices = data.get("choices") or []
        if not choices:
            return ""
        choice = choices[0]
        delta = choice.get("delta") or {}
        if isinstance(delta, dict) and delta.get("content"):
            return delta["content"]
        message = choice.get("message") or {}
        if isinstance(message, dict) and message.get("content"):
            return message["content"]
        return ""

    def request_non_stream(client) -> str:
        resp = client.post(
            f"{base_url}/chat/completions",
            headers=headers,
            json=payload,
        )
        resp.raise_for_status()
        data = resp.json()
        content = data["choices"][0]["message"]["content"]
        if progress_callback:
            progress_callback(content, True)
        return content

    def request_stream(client) -> str:
        stream_payload = {**payload, "stream": True}
        chunks: list[str] = []
        last_emit_at = 0.0
        with client.stream(
            "POST",
            f"{base_url}/chat/completions",
            headers=headers,
            json=stream_payload,
        ) as resp:
            resp.raise_for_status()
            for raw_line in resp.iter_lines():
                if not raw_line:
                    continue
                line = raw_line.strip()
                if line.startswith("data:"):
                    line = line[5:].strip()
                if not line or line == "[DONE]":
                    continue
                try:
                    delta = parse_delta(json.loads(line))
                except json.JSONDecodeError:
                    continue
                if not delta:
                    continue
                chunks.append(delta)
                now_ts = time.time()
                if progress_callback and now_ts - last_emit_at >= 0.8:
                    progress_callback("".join(chunks), False)
                    last_emit_at = now_ts

        content = "".join(chunks)
        if not content:
            raise RuntimeError("ERR_LLM_RESPONSE_INVALID|流式响应内容为空|True")
        if progress_callback:
            progress_callback(content, True)
        return content

    last_error = None
    for attempt in range(retry_count):
        try:
            with httpx.Client(timeout=timeout) as client:
                if progress_callback:
                    try:
                        return request_stream(client)
                    except httpx.HTTPStatusError as e:
                        # 部分 OpenAI 兼容服务不支持 stream，400 时回退非流式请求。
                        if e.response.status_code == 400:
                            return request_non_stream(client)
                        raise
                return request_non_stream(client)
        except httpx.TimeoutException as e:
            last_error = ("ERR_LLM_TIMEOUT", f"LLM 请求超时（第{attempt+1}次）：{e}", True)
        except httpx.HTTPStatusError as e:
            status = e.response.status_code
            if status in (401, 403):
                raise RuntimeError(f"ERR_LLM_AUTH|API Key 无效或权限不足：{e}|False")
            if status == 429:
                last_error = ("ERR_LLM_RATE_LIMIT", f"API 请求频率限制（第{attempt+1}次）", True)
            else:
                last_error = ("ERR_LLM_RESPONSE_INVALID", f"HTTP {status}：{e}", False)
        except Exception as e:
            last_error = ("ERR_UNKNOWN", str(e), False)

        if attempt < retry_count - 1:
            time.sleep(retry_delay)

    code, msg, recoverable = last_error
    raise RuntimeError(f"{code}|{msg}|{recoverable}")


# ──────────────────────────────────────────────
# 分析阶段
# ──────────────────────────────────────────────

def run_analysis(params: dict, output_dir: Path, prompts_dir: Path,
                 dry_run: bool = False) -> list:
    """执行分析阶段，生成三份分析文档，返回产物列表"""
    llm_cfg = params["llm"]
    variables = {
        "software_title": params["software_title"],
        "software_version": params.get("software_version", "V1.0"),
        "applicant": params.get("applicant", ""),
        "developer": params.get("developer", ""),
        "software_brief": params.get("software_brief", ""),
    }

    system_prompt = load_prompt(prompts_dir, "system.md", {})
    context_prompt = load_prompt(prompts_dir, "context.md", variables)
    analysis_dir = output_dir / "analysis"
    analysis_dir.mkdir(parents=True, exist_ok=True)

    steps = [
        ("functional", "functional_analysis.md", "functional_analysis.md", "正在生成功能设计分析...", 20),
        ("arch", "arch_analysis.md", "arch_analysis.md", "正在生成架构设计分析...", 40),
        ("page", "page_analysis.md", "page_analysis.md", "正在生成页面设计分析...", 60),
    ]

    artifacts = []
    for step_key, prompt_file, out_file, msg, percent in steps:
        artifact_label = out_file.replace("_analysis.md", "") + " 分析文档"
        emit_progress("analysis", step_key, percent, msg)

        if dry_run:
            # dry-run 模式：写占位内容
            content = f"# {out_file}\n\n[dry-run 模式，未调用 LLM]\n"
        else:
            task_prompt = load_prompt(prompts_dir, prompt_file, variables)
            user_prompt = context_prompt + "\n\n" + task_prompt

            def on_agent_content(partial: str, done: bool = False,
                                 stage_key: str = step_key,
                                 base_percent: int = percent,
                                 label: str = artifact_label):
                emit_progress(
                    "analysis",
                    stage_key,
                    min(99, base_percent + 6),
                    f"{label} Agent 返回{'完成' if done else '中'}",
                    content=partial,
                )

            content = call_llm(llm_cfg, system_prompt, user_prompt,
                               params.get("options", {}).get("retry_count", 3),
                               params.get("options", {}).get("retry_delay", 5),
                               on_agent_content)

        out_path = analysis_dir / out_file
        out_path.write_text(content, encoding="utf-8")
        artifact = {
            "type": "analysis_doc",
            "label": artifact_label,
            "path": str(out_path),
            "stage": "analysis",
            "isFinal": False,
        }
        artifacts.append(artifact)
        emit_progress(
            "analysis",
            step_key,
            min(100, percent + 8),
            f"{artifact['label']} 已生成",
            content=content,
            artifact_label=artifact["label"],
            artifact_path=artifact["path"],
        )

    return artifacts


# ──────────────────────────────────────────────
# 填充阶段（DOCX 模板填充）
# ──────────────────────────────────────────────

def fill_template(template_path: Path, output_path: Path,
                  analysis_dir: Path, params: dict):
    """将分析内容填入 DOCX 模板（使用 python-docx）"""
    try:
        from docx import Document
    except ImportError:
        raise RuntimeError("缺少依赖 python-docx，请运行：pip install python-docx")

    # 读取分析文档内容
    def read_analysis(filename: str) -> str:
        path = analysis_dir / filename
        return path.read_text(encoding="utf-8") if path.exists() else ""

    replacements = {
        "{{软件名称}}": params.get("software_title", ""),
        "{{software_title}}": params.get("software_title", ""),
        "{{softwareName}}": params.get("software_title", ""),
        "{{软件版本}}": params.get("software_version", "V1.0"),
        "{{version}}": params.get("software_version", "V1.0"),
        "{{著作权人}}": params.get("applicant", ""),
        "{{author}}": params.get("applicant", ""),
        "{{开发者}}": params.get("developer", ""),
        "{{developmentDate}}": params.get("development_date", ""),
        "{{BLOCK:功能设计内容}}": read_analysis("functional_analysis.md"),
        "{{BLOCK:架构设计内容}}": read_analysis("arch_analysis.md"),
        "{{BLOCK:页面设计内容}}": read_analysis("page_analysis.md"),
    }

    doc = Document(str(template_path))

    def is_heading(para) -> bool:
        style_name = (para.style.name if para.style else "").lower()
        return "heading" in style_name or "标题" in style_name or style_name == "title"

    def clear_paragraph(para):
        for run in para.runs:
            run.text = ""

    def insert_paragraph_after(para, text: str):
        from docx.oxml import OxmlElement
        from docx.text.paragraph import Paragraph

        new_p = OxmlElement("w:p")
        para._p.addnext(new_p)
        new_para = Paragraph(new_p, para._parent)
        new_para.add_run(text)
        return new_para

    def content_for_heading(heading: str) -> str:
        if any(key in heading for key in ("功能", "模块", "业务")):
            return read_analysis("functional_analysis.md")
        if any(key in heading for key in ("架构", "技术", "部署", "数据库", "接口")):
            return read_analysis("arch_analysis.md")
        if any(key in heading for key in ("页面", "界面", "流程", "操作", "用户")):
            return read_analysis("page_analysis.md")
        if any(key in heading for key in ("软件", "概述", "简介", "说明")):
            return params.get("software_brief", "") or read_analysis("functional_analysis.md")
        return ""

    # 替换段落中的占位符
    replaced_placeholder = False
    for para in doc.paragraphs:
        for key, value in replacements.items():
            if key in para.text:
                # 保留第一个 run 的样式，替换整段文本
                for run in para.runs:
                    run.text = run.text.replace(key, "")
                if para.runs:
                    para.runs[0].text = value
                replaced_placeholder = True
                break

    # 替换表格中的占位符
    for table in doc.tables:
        for row in table.rows:
            for cell in row.cells:
                for para in cell.paragraphs:
                    for key, value in replacements.items():
                        if key in para.text:
                            for run in para.runs:
                                run.text = run.text.replace(key, "")
                            if para.runs:
                                para.runs[0].text = value
                            replaced_placeholder = True
                            break

    # 真实模板通常没有占位符：按标题结构动态替换/补写章节正文。
    if not replaced_placeholder:
        paragraphs = list(doc.paragraphs)
        for index, para in enumerate(paragraphs):
            heading = para.text.strip()
            if not heading or not is_heading(para):
                continue
            content = content_for_heading(heading)
            if not content:
                continue

            next_para = None
            for candidate in paragraphs[index + 1:]:
                if is_heading(candidate):
                    break
                if candidate.text.strip():
                    next_para = candidate
                    break

            if next_para is not None:
                clear_paragraph(next_para)
                if next_para.runs:
                    next_para.runs[0].text = content
                else:
                    next_para.add_run(content)
            else:
                insert_paragraph_after(para, content)

    doc.save(str(output_path))


def run_fill(params: dict, output_dir: Path) -> list:
    """执行填充阶段，返回产物列表"""
    analysis_dir = output_dir / "analysis"
    documents_dir = output_dir / "documents"
    documents_dir.mkdir(parents=True, exist_ok=True)

    templates = params.get("templates", [])
    artifacts = []

    for idx, tpl in enumerate(templates):
        emit_progress("fill", f"template_{idx}", min(95, 92 + idx * 2),
                      f"正在填充模板：{tpl.get('output_filename', '未命名')}...")

        tpl_path = Path(tpl["template_path"])
        if not tpl_path.exists():
            raise FileNotFoundError(f"模板文件不存在：{tpl_path}")

        base_name = tpl.get("output_filename", tpl_path.stem)
        filled_path = documents_dir / f"{base_name}_filled.docx"
        final_path = documents_dir / f"{base_name}_final.docx"

        fill_template(tpl_path, filled_path, analysis_dir, params)

        # 目前 filled == final（后续可加后处理步骤）
        import shutil
        shutil.copy2(str(filled_path), str(final_path))

        artifact = {
            "type": "docx",
            "label": f"{base_name}（正式版）",
            "path": str(final_path),
            "stage": "fill",
            "isFinal": True,
        }
        artifacts.append(artifact)
        emit_progress(
            "fill",
            f"template_{idx}",
            min(98, 94 + idx * 2),
            f"{artifact['label']} 已生成",
            artifact_label=artifact["label"],
            artifact_path=artifact["path"],
        )

    return artifacts


def run_code(params: dict, output_dir: Path) -> list:
    """执行 phase-2，生成演示 HTML 与模拟数据"""
    preview_dir = output_dir / "preview"
    preview_dir.mkdir(parents=True, exist_ok=True)
    analysis_dir = output_dir / "analysis"

    def read_excerpt(filename: str, limit: int = 220) -> str:
        path = analysis_dir / filename
        if not path.exists():
            return "暂无分析内容"
        content = re.sub(r"\s+", " ", path.read_text(encoding="utf-8")).strip()
        return content[:limit] + ("..." if len(content) > limit else "")

    emit_progress("code", "ui", 68, "正在生成可演示 HTML 页面...")
    demo_html = f"""<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{html.escape(params.get('software_title', '演示页面'))}</title>
  <style>
    body {{ margin: 0; font-family: "Microsoft YaHei", sans-serif; background: #eef2ff; color: #1e293b; }}
    .page {{ max-width: 1180px; margin: 0 auto; padding: 32px 24px 56px; }}
    .hero {{ padding: 28px; border-radius: 24px; background: linear-gradient(135deg, #0f172a, #2563eb); color: #fff; }}
    .hero h1 {{ margin: 0 0 10px; font-size: 32px; }}
    .hero p {{ margin: 0; line-height: 1.8; max-width: 780px; }}
    .grid {{ display: grid; grid-template-columns: 1.2fr 0.8fr; gap: 18px; margin-top: 22px; }}
    .panel {{ padding: 22px; border-radius: 20px; background: rgba(255,255,255,0.9); border: 1px solid #dbeafe; box-shadow: 0 10px 28px rgba(37,99,235,0.08); }}
    .card-list {{ display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; margin-top: 14px; }}
    .mini-card {{ padding: 16px; border-radius: 16px; background: #fff; border: 1px solid #dbeafe; }}
    .label {{ color: #64748b; font-size: 13px; }}
    .value {{ margin-top: 6px; font-size: 18px; font-weight: 700; }}
    ul {{ margin: 14px 0 0; padding-left: 18px; color: #475569; line-height: 1.8; }}
    @media (max-width: 900px) {{ .grid {{ grid-template-columns: 1fr; }} .card-list {{ grid-template-columns: 1fr; }} }}
  </style>
</head>
<body>
  <main class="page">
    <section class="hero">
      <h1>{html.escape(params.get('software_title', '演示页面'))}</h1>
      <p>{html.escape(params.get('software_brief', '') or '基于二期主链路自动生成的演示页面，用于预览软件核心信息、主要分析摘要和模拟业务数据。')}</p>
    </section>
    <section class="grid">
      <article class="panel">
        <div class="label">功能设计摘要</div>
        <div class="value">核心业务模块</div>
        <p>{html.escape(read_excerpt('functional_analysis.md'))}</p>
        <div class="card-list">
          <div class="mini-card">
            <div class="label">架构设计摘要</div>
            <div class="value">分层与集成</div>
            <p>{html.escape(read_excerpt('arch_analysis.md', 120))}</p>
          </div>
          <div class="mini-card">
            <div class="label">页面设计摘要</div>
            <div class="value">页面与流程</div>
            <p>{html.escape(read_excerpt('page_analysis.md', 120))}</p>
          </div>
        </div>
      </article>
      <aside class="panel">
        <div class="label">系统信息</div>
        <div class="value">{html.escape(params.get('software_version', 'V1.0'))}</div>
        <ul>
          <li>申请人：{html.escape(params.get('applicant', '') or '未填写')}</li>
          <li>开发者：{html.escape(params.get('developer', '') or '未填写')}</li>
          <li>模板数量：{len(params.get('templates', []))}</li>
          <li>当前阶段：二期基础演示页</li>
        </ul>
      </aside>
    </section>
  </main>
</body>
</html>
"""
    demo_path = preview_dir / "demo.html"
    demo_path.write_text(demo_html, encoding="utf-8")
    emit_progress(
        "code",
        "ui",
        72,
        "演示页面已生成",
        content=read_excerpt("functional_analysis.md", 360),
        artifact_label="演示页面",
        artifact_path=str(demo_path),
    )

    emit_progress("code", "data", 74, "正在生成模拟业务数据...")
    mock_data = {
        "project": params.get("software_title", ""),
        "version": params.get("software_version", "V1.0"),
        "generated_at": utc_now(),
        "records": [
            {"id": "R001", "name": "用户管理", "status": "ready", "owner": params.get("developer", "") or "系统管理员"},
            {"id": "R002", "name": "权限配置", "status": "processing", "owner": params.get("applicant", "") or "实施人员"},
            {"id": "R003", "name": "统计看板", "status": "done", "owner": "数据专员"},
        ],
    }
    mock_data_path = preview_dir / "mock-data.json"
    mock_data_path.write_text(json.dumps(mock_data, ensure_ascii=False, indent=2), encoding="utf-8")
    emit_progress(
        "code",
        "data",
        76,
        "模拟数据已生成",
        content=json.dumps(mock_data, ensure_ascii=False, indent=2),
        artifact_label="模拟数据",
        artifact_path=str(mock_data_path),
    )

    return [
        {"type": "html", "label": "演示页面", "path": str(demo_path), "stage": "code", "isFinal": False},
        {"type": "document", "label": "模拟数据", "path": str(mock_data_path), "stage": "code", "isFinal": False},
    ]


def run_images(params: dict, output_dir: Path) -> list:
    """执行 phase-3，生成图示产物，并优先捕获演示页面真实截图"""
    images_dir = output_dir / "images"
    images_dir.mkdir(parents=True, exist_ok=True)
    title = html.escape(params.get("software_title", "系统"))

    def find_headless_browser() -> str | None:
        candidates = [
            "msedge",
            "microsoft-edge",
            "chrome",
            "google-chrome",
            "chromium",
            "chromium-browser",
        ]
        for candidate in candidates:
            resolved = shutil.which(candidate)
            if resolved:
                return resolved

        windows_candidates = [
            Path(os.environ.get("PROGRAMFILES", "")) / "Microsoft" / "Edge" / "Application" / "msedge.exe",
            Path(os.environ.get("PROGRAMFILES(X86)", "")) / "Microsoft" / "Edge" / "Application" / "msedge.exe",
            Path(os.environ.get("PROGRAMFILES", "")) / "Google" / "Chrome" / "Application" / "chrome.exe",
            Path(os.environ.get("PROGRAMFILES(X86)", "")) / "Google" / "Chrome" / "Application" / "chrome.exe",
            Path(os.environ.get("LOCALAPPDATA", "")) / "Google" / "Chrome" / "Application" / "chrome.exe",
        ]
        for candidate in windows_candidates:
            if candidate.exists():
                return str(candidate)
        return None

    def capture_html_screenshot(source_html: Path, target_png: Path) -> tuple[bool, str]:
        if not source_html.exists():
            return False, f"演示页面不存在：{source_html}"
        browser = find_headless_browser()
        if not browser:
            return False, "未检测到可用的 Edge/Chrome 浏览器，已降级生成 SVG 界面示意图"
        try:
            target_png.parent.mkdir(parents=True, exist_ok=True)
            result = subprocess.run(
                [
                    browser,
                    "--headless=new",
                    "--disable-gpu",
                    "--hide-scrollbars",
                    "--allow-file-access-from-files",
                    "--window-size=1400,900",
                    f"--screenshot={str(target_png)}",
                    source_html.resolve().as_uri(),
                ],
                capture_output=True,
                text=True,
                timeout=35,
            )
            if result.returncode != 0 or not target_png.exists():
                detail = (result.stderr or result.stdout or "浏览器截图命令未生成文件").strip()
                return False, detail
            return True, str(target_png)
        except Exception as exc:
            return False, str(exc)

    def write_svg(filename: str, heading: str, lines: list[str]) -> str:
        line_svg = "".join(
            f'<text x="44" y="{110 + index * 44}" font-size="22" fill="#334155">{html.escape(line)}</text>'
            for index, line in enumerate(lines)
        )
        svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="900" viewBox="0 0 1400 900">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#eff6ff"/>
      <stop offset="100%" stop-color="#dbeafe"/>
    </linearGradient>
  </defs>
  <rect width="1400" height="900" rx="36" fill="url(#bg)"/>
  <rect x="36" y="36" width="1328" height="828" rx="30" fill="#ffffff" stroke="#bfdbfe" stroke-width="2"/>
  <text x="44" y="78" font-size="34" font-weight="700" fill="#1d4ed8">{html.escape(heading)}</text>
  <text x="44" y="118" font-size="20" fill="#64748b">{title}</text>
  {line_svg}
</svg>"""
        path = images_dir / filename
        path.write_text(svg, encoding="utf-8")
        return str(path)

    emit_progress("image", "arch", 78, "正在生成架构图...")
    arch_path = write_svg("architecture.svg", "系统架构图", [
        "接入层：桌面端 / 模板管理 / 历史记录",
        "业务层：任务编排 / 模板解析 / 文档输出",
        "执行层：Python Engine / LLM 调用 / 文件产物归档",
    ])
    emit_progress(
        "image",
        "arch",
        82,
        "系统架构图已生成",
        artifact_label="架构图",
        artifact_path=arch_path,
    )

    emit_progress("image", "flow", 84, "正在生成流程图...")
    flow_path = write_svg("flow.svg", "业务流程图", [
        "输入软件标题与基础配置",
        "生成功能 / 架构 / 页面分析",
        "填充模板 -> 生成预览 -> 打包归档",
    ])
    emit_progress(
        "image",
        "flow",
        87,
        "业务流程图已生成",
        artifact_label="流程图",
        artifact_path=flow_path,
    )

    emit_progress("image", "screens", 90, "正在捕获演示页面截图...")
    demo_html_path = output_dir / "preview" / "demo.html"
    screenshot_path = images_dir / "demo_page_001.png"
    captured, capture_result = capture_html_screenshot(demo_html_path, screenshot_path)
    if captured:
        screen_label = "演示页面截图"
        screen_path = capture_result
        emit_progress(
            "image",
            "screens",
            92,
            "演示页面截图已生成",
            artifact_label=screen_label,
            artifact_path=screen_path,
        )
    else:
        screen_label = "界面示意图"
        emit_progress("image", "screens", 91, capture_result)
        screen_path = write_svg("ui-wireframe.svg", "界面示意图", [
            "左侧：配置与模板状态",
            "中部：任务阶段进度与执行日志",
            "底部：预览页、文档目录、压缩包产物",
        ])
        emit_progress(
            "image",
            "screens",
            92,
            "界面示意图已生成",
            artifact_label=screen_label,
            artifact_path=screen_path,
        )

    return [
        {"type": "image", "label": "架构图", "path": arch_path, "stage": "image", "isFinal": False},
        {"type": "image", "label": "流程图", "path": flow_path, "stage": "image", "isFinal": False},
        {"type": "image", "label": screen_label, "path": screen_path, "stage": "image", "isFinal": False},
    ]


def generate_preview_html(params: dict, output_dir: Path, artifacts: list) -> str:
    """生成基础 HTML 预览页"""
    preview_dir = output_dir / "preview"
    preview_dir.mkdir(parents=True, exist_ok=True)
    analysis_dir = output_dir / "analysis"

    def read_analysis(filename: str) -> str:
        path = analysis_dir / filename
        if not path.exists():
            return "暂无内容"
        return path.read_text(encoding="utf-8").strip() or "暂无内容"

    def excerpt(text: str, limit: int = 480) -> str:
        normalized = re.sub(r"\s+", " ", text).strip()
        if len(normalized) <= limit:
            return normalized
        return normalized[:limit].rstrip() + "..."

    def relative_link(target_path: str) -> str:
        try:
            return Path(os.path.relpath(target_path, preview_dir)).as_posix()
        except Exception:
            return target_path

    def artifact_link(artifact: dict) -> str:
        label = html.escape(artifact.get("label", "产物"))
        path = str(artifact.get("path", ""))
        href = html.escape(relative_link(path))
        display = html.escape(path)
        return f'<li><a href="{href}"><strong>{label}</strong></a><br><code>{display}</code></li>'

    doc_items = []
    image_items = []
    support_items = []
    for artifact in artifacts:
        if artifact.get("type") == "docx" and artifact.get("isFinal"):
            doc_items.append(artifact_link(artifact))
        elif artifact.get("type") == "image":
            path = str(artifact.get("path", ""))
            src = html.escape(relative_link(path))
            label = html.escape(artifact.get("label", "图示产物"))
            image_items.append(
                f'<figure><a href="{src}"><img src="{src}" alt="{label}" /></a><figcaption>{label}</figcaption></figure>'
            )
        elif artifact.get("type") in ("html", "document", "report", "preview", "analysis_doc"):
            support_items.append(artifact_link(artifact))

    sections = [
        ("功能设计分析", excerpt(read_analysis("functional_analysis.md"))),
        ("架构设计分析", excerpt(read_analysis("arch_analysis.md"))),
        ("页面设计分析", excerpt(read_analysis("page_analysis.md"))),
    ]

    section_html = "\n".join(
        f"""
        <section class=\"preview-card\">
          <h2>{html.escape(title)}</h2>
          <p>{html.escape(content)}</p>
        </section>
        """
        for title, content in sections
    )

    docs_html = "\n".join(doc_items) if doc_items else "<li>暂无正式文档产物</li>"
    images_html = "\n".join(image_items) if image_items else "<p>暂无截图或图示产物</p>"
    support_html = "\n".join(support_items) if support_items else "<li>暂无辅助产物</li>"
    preview_html = f"""<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{html.escape(params.get('software_title', '软著任务预览'))}</title>
  <style>
    :root {{
      --bg: #f4f6fb;
      --panel: #ffffff;
      --text: #172033;
      --muted: #5b6577;
      --line: #dbe2f0;
      --brand: #2558d9;
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      font-family: "Microsoft YaHei", "PingFang SC", sans-serif;
      background: linear-gradient(180deg, #eef3ff 0%, var(--bg) 220px);
      color: var(--text);
    }}
    .page {{
      max-width: 1100px;
      margin: 0 auto;
      padding: 40px 24px 56px;
    }}
    .hero {{
      padding: 28px 30px;
      border-radius: 24px;
      background: linear-gradient(135deg, #1d4ed8 0%, #3b82f6 55%, #93c5fd 100%);
      color: #fff;
      box-shadow: 0 18px 40px rgba(37, 88, 217, 0.18);
    }}
    .hero h1 {{ margin: 0 0 10px; font-size: 30px; }}
    .hero p {{ margin: 0; line-height: 1.7; max-width: 720px; }}
    .meta-grid {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
      gap: 16px;
      margin-top: 22px;
    }}
    .preview-card {{
      margin-top: 20px;
      padding: 22px 24px;
      border-radius: 20px;
      background: var(--panel);
      border: 1px solid var(--line);
      box-shadow: 0 10px 24px rgba(15, 23, 42, 0.05);
    }}
    .preview-card h2 {{
      margin: 0 0 12px;
      font-size: 20px;
    }}
    .preview-card p,
    .preview-card li {{
      margin: 0;
      color: var(--muted);
      line-height: 1.8;
    }}
    .asset-grid {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
      gap: 16px;
    }}
    figure {{
      margin: 0;
      padding: 12px;
      border: 1px solid var(--line);
      border-radius: 14px;
      background: #f8fbff;
    }}
    figure img {{
      display: block;
      width: 100%;
      max-height: 260px;
      object-fit: contain;
      border-radius: 10px;
      background: #fff;
    }}
    figcaption {{
      margin-top: 10px;
      color: var(--muted);
      font-weight: 700;
    }}
    a {{
      color: var(--brand);
      text-decoration: none;
    }}
    ul {{ padding-left: 20px; }}
    code {{
      display: inline-block;
      margin-top: 6px;
      color: var(--brand);
      word-break: break-all;
    }}
  </style>
</head>
<body>
  <main class="page">
    <section class="hero">
      <h1>{html.escape(params.get('software_title', '软著任务预览'))}</h1>
      <p>版本：{html.escape(params.get('software_version', 'V1.0'))}。该预览页聚合了本次任务生成的分析内容摘要和正式文档产物，便于在桌面端快速核对输出结果。</p>
      <div class="meta-grid">
        <div>申请人：{html.escape(params.get('applicant', '') or '未填写')}</div>
        <div>开发者：{html.escape(params.get('developer', '') or '未填写')}</div>
        <div>模板数量：{len(params.get('templates', []))}</div>
        <div>生成时间：{html.escape(utc_now())}</div>
      </div>
    </section>
    {section_html}
    <section class="preview-card">
      <h2>正式文档产物</h2>
      <ul>
        {docs_html}
      </ul>
    </section>
    <section class="preview-card">
      <h2>截图与图示产物</h2>
      <div class="asset-grid">
        {images_html}
      </div>
    </section>
    <section class="preview-card">
      <h2>辅助产物与报告</h2>
      <ul>
        {support_html}
      </ul>
    </section>
  </main>
</body>
</html>
"""

    preview_path = preview_dir / "index.html"
    preview_path.write_text(preview_html, encoding="utf-8")
    return str(preview_path)


def generate_edit_notes(params: dict, output_dir: Path, artifacts: list) -> str:
    """生成文档编辑清单，作为 phase-4.2 的真实产物"""
    documents_dir = output_dir / "documents"
    documents_dir.mkdir(parents=True, exist_ok=True)

    final_docs = [
        artifact for artifact in artifacts
        if artifact.get("type") == "docx" and artifact.get("isFinal")
    ]

    doc_lines = "\n".join(
        f"- {artifact.get('label', '正式文档')}：{artifact.get('path', '')}"
        for artifact in final_docs
    ) or "- 暂无正式文档产物"

    content = f"""# 文档编辑清单

## 任务信息

- 软件名称：{params.get('software_title', '')}
- 软件版本：{params.get('software_version', 'V1.0')}
- 申请人：{params.get('applicant', '') or '未填写'}
- 开发者：{params.get('developer', '') or '未填写'}

## 本次正式文档

{doc_lines}

## 建议人工复核项

1. 检查模板中的软件名称、版本号、申请人和开发者字段是否全部替换成功。
2. 检查“功能设计 / 架构设计 / 页面设计”大段内容是否出现截断、样式错位或换页异常。
3. 检查目录、页眉页脚、表格边框、编号格式是否符合交付要求。
4. 如需对外提交，请统一确认最终交付文件名、封面日期和责任主体信息。

## 建议交付顺序

1. 先打开 `_final.docx` 版本进行人工校对。
2. 校对通过后再执行压缩打包。
3. 打包完成后抽查压缩包内目录结构与文件完整性。
"""

    edit_notes_path = documents_dir / "document_edit_notes.md"
    edit_notes_path.write_text(content, encoding="utf-8")
    return str(edit_notes_path)


def generate_generation_report(params: dict, output_dir: Path, artifacts: list,
                               duration_seconds: int, stages_result: dict) -> str:
    """生成本次任务的统计报表，便于验收和归档。"""
    documents_dir = output_dir / "documents"
    documents_dir.mkdir(parents=True, exist_ok=True)

    stage_names = {
        "analysis": "项目分析",
        "code": "项目编码",
        "image": "图片截取",
        "fill": "文档生成",
        "export": "文档导出",
        "package": "交付打包",
    }
    type_names = {
        "analysis_doc": "分析文档",
        "document": "文档",
        "docx": "DOCX",
        "html": "HTML",
        "image": "图片/图示",
        "preview": "预览页",
        "report": "统计报表",
    }

    grouped: dict[str, list[dict]] = {}
    for artifact in artifacts:
        grouped.setdefault(artifact.get("stage", "unknown"), []).append(artifact)

    stage_rows = "\n".join(
        f"| {stage_names.get(stage, stage)} | {result.get('status', '-')} | {len(result.get('files', []))} |"
        for stage, result in stages_result.items()
    ) or "| - | - | 0 |"

    artifact_rows = []
    for stage, items in grouped.items():
        for artifact in items:
            artifact_rows.append(
                "| {stage} | {atype} | {label} | {path} |".format(
                    stage=stage_names.get(stage, stage),
                    atype=type_names.get(artifact.get("type", ""), artifact.get("type", "")),
                    label=str(artifact.get("label", "")).replace("|", "\\|"),
                    path=str(artifact.get("path", "")).replace("\\", "/").replace("|", "\\|"),
                )
            )
    artifact_table = "\n".join(artifact_rows) or "| - | - | 暂无产物 | - |"

    final_docs_count = sum(1 for item in artifacts if item.get("isFinal"))
    image_count = sum(1 for item in artifacts if item.get("type") == "image")
    analysis_count = sum(1 for item in artifacts if item.get("type") == "analysis_doc")

    content = f"""# 生成统计报告

## 任务概览

- 软件名称：{params.get('software_title', '')}
- 软件版本：{params.get('software_version', 'V1.0')}
- 申请人：{params.get('applicant', '') or '未填写'}
- 开发者：{params.get('developer', '') or '未填写'}
- 输出目录：{output_dir}
- 任务耗时：{duration_seconds} 秒
- 产物总数：{len(artifacts)}
- 最终产物数：{final_docs_count}
- 分析文档数：{analysis_count}
- 图片/图示产物数：{image_count}

## 阶段执行统计

| 阶段 | 状态 | 文件数 |
|---|---|---:|
{stage_rows}

## 产物明细

| 阶段 | 类型 | 名称 | 路径 |
|---|---|---|---|
{artifact_table}

## 验收建议

1. 先查看任务预览页，确认项目标题、版本、申请人与主要产物链接正确。
2. 打开正式 DOCX 文档，检查模板字段替换、目录、页眉页脚和表格样式。
3. 查看演示页面截图或降级 SVG，确认图示产物可用于交付说明。
4. 最后执行一键打包，并对照交付清单抽查压缩包内容。
"""
    report_path = documents_dir / "generation_report.md"
    report_path.write_text(content, encoding="utf-8")
    return str(report_path)


# ──────────────────────────────────────────────
# 主命令：run
# ──────────────────────────────────────────────

def command_run(input_file: str, output_root: str, dry_run: bool = False) -> int:
    started_at = utc_now()
    start_time = time.time()

    # 读取并校验输入参数
    try:
        input_path = Path(input_file)
        if not input_path.exists():
            raise FileNotFoundError(f"输入文件不存在：{input_path}")
        params = json.loads(input_path.read_text(encoding="utf-8"))
    except Exception as e:
        result = err_result("unknown", started_at, "ERR_INPUT_INVALID",
                            str(e), "init", False, "请检查 input.json 格式")
        emit_result(result)
        return 1

    task_id = params.get("task_id", "unknown")
    output_dir = Path(output_root)

    # 确定 Prompt 目录（支持打包后的 resource 路径）
    script_dir = Path(__file__).parent
    prompts_dir = script_dir / "prompts"
    if not prompts_dir.exists():
        prompts_dir = Path(os.environ.get("ENGINE_PROMPTS_DIR", "engine/prompts"))

    stages_result = {}
    stages = params.get("stages", ["analysis", "fill", "export"])
    existing_artifacts = params.get("existing_artifacts", [])
    all_artifacts = [
        artifact for artifact in existing_artifacts
        if artifact.get("stage") not in stages
    ]

    try:
        # ── 分析阶段 ──
        if "analysis" in stages:
            emit_progress("analysis", "start", 10, "开始分析阶段...")
            arts = run_analysis(params, output_dir, prompts_dir, dry_run)
            all_artifacts.extend(arts)
            stages_result["analysis"] = {
                "status": "success",
                "files": [a["path"] for a in arts],
            }
            emit_progress("analysis", "done", 62, "分析阶段完成")

        if "code" in stages:
            arts = run_code(params, output_dir)
            all_artifacts.extend(arts)
            stages_result["code"] = {
                "status": "success",
                "files": [a["path"] for a in arts],
            }

        if "image" in stages:
            arts = run_images(params, output_dir)
            all_artifacts.extend(arts)
            stages_result["image"] = {
                "status": "success",
                "files": [a["path"] for a in arts],
            }

        # ── 填充阶段 ──
        if "fill" in stages and params.get("templates"):
            emit_progress("fill", "start", 91, "开始模板填充阶段...")
            arts = run_fill(params, output_dir)
            all_artifacts.extend(arts)
            stages_result["fill"] = {
                "status": "success",
                "files": [a["path"] for a in arts],
            }
            emit_progress("fill", "done", 96, "模板填充完成")
        else:
            stages_result["fill"] = {"status": "skipped", "files": []}

        # ── 导出阶段（写入 meta/result.json）──
        emit_progress("export", "finalize", 97, "正在写入结果文件...")
        duration = round(time.time() - start_time)
        edit_notes_path = generate_edit_notes(params, output_dir, all_artifacts)
        all_artifacts.append({
            "type": "document",
            "label": "文档编辑清单",
            "path": edit_notes_path,
            "stage": "export",
            "isFinal": False,
        })
        report_path = generate_generation_report(params, output_dir, all_artifacts, duration, stages_result)
        all_artifacts.append({
            "type": "report",
            "label": "生成统计报告",
            "path": report_path,
            "stage": "export",
            "isFinal": False,
        })
        emit_progress(
            "export",
            "finalize",
            98,
            f"生成统计报告已写入：{report_path}",
        )
        preview_path = generate_preview_html(params, output_dir, all_artifacts)
        all_artifacts.append({
            "type": "preview",
            "label": "任务预览页",
            "path": preview_path,
            "stage": "export",
            "isFinal": True,
        })
        result = {
            "task_id": task_id,
            "status": "success",
            "started_at": started_at,
            "finished_at": utc_now(),
            "duration_seconds": duration,
            "preview_url": preview_path,
            "stages": stages_result,
            "artifacts": all_artifacts,
        }
        meta_dir = output_dir / "meta"
        meta_dir.mkdir(parents=True, exist_ok=True)
        (meta_dir / "result.json").write_text(
            json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8"
        )
        stages_result["export"] = {
            "status": "success",
            "files": [str(meta_dir / "result.json")],
        }
        result["stages"] = stages_result
        emit_progress("export", "done", 100, "全部完成")
        emit_result(result)
        return 0

    except RuntimeError as e:
        # 解析自定义错误格式 "CODE|message|recoverable"
        parts = str(e).split("|")
        code = parts[0] if len(parts) > 0 else "ERR_UNKNOWN"
        msg = parts[1] if len(parts) > 1 else str(e)
        recoverable = parts[2].lower() == "true" if len(parts) > 2 else False
        stage = "analysis" if "analysis" not in stages_result else "fill"
        result = err_result(task_id, started_at, code, msg, stage,
                            recoverable, "请检查 LLM 配置或网络连接")
        emit_result(result)
        return 1
    except Exception as e:
        result = err_result(task_id, started_at, "ERR_UNKNOWN", str(e),
                            "unknown", False, "")
        emit_result(result)
        return 1


# ──────────────────────────────────────────────
# 主命令：ping
# ──────────────────────────────────────────────

def command_ping() -> int:
    print(json.dumps(
        {"ok": True, "engine": "python", "version": "0.2.0",
         "timestamp": utc_now()},
        ensure_ascii=True,
    ))
    return 0


# ──────────────────────────────────────────────
# CLI 入口
# ──────────────────────────────────────────────

def main() -> int:
    parser = argparse.ArgumentParser(description="软著自动生成 Python Engine v0.2")
    subparsers = parser.add_subparsers(dest="command", required=True)

    # ping 子命令
    subparsers.add_parser("ping")

    # run 子命令（二期主链路）
    run_cmd = subparsers.add_parser("run")
    run_cmd.add_argument("--input", required=True, help="输入参数 JSON 文件路径")
    run_cmd.add_argument("--output", required=True, help="输出根目录路径")
    run_cmd.add_argument("--dry-run", action="store_true",
                         help="空运行模式，不调用 LLM")

    # 兼容一期的旧子命令
    demo = subparsers.add_parser("run-phase1-demo")
    demo.add_argument("--title", required=True)
    demo.add_argument("--system-type", required=True)
    demo.add_argument("--output-dir", required=True)

    args = parser.parse_args()

    if args.command == "ping":
        return command_ping()
    if args.command == "run":
        return command_run(args.input, args.output, args.dry_run)
    if args.command == "run-phase1-demo":
        # 兼容一期调用，直接返回成功
        root = Path(args.output_dir)
        (root / "analysis").mkdir(parents=True, exist_ok=True)
        print(json.dumps({"ok": True, "outputDir": str(root),
                          "generatedAt": utc_now()}, ensure_ascii=True))
        return 0
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
