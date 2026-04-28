import argparse
import json
from pathlib import Path
from datetime import datetime, timezone


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def command_ping() -> int:
    print(
        json.dumps(
            {
                "ok": True,
                "engine": "python",
                "version": "0.1.0",
                "timestamp": utc_now(),
            },
            ensure_ascii=False,
        )
    )
    return 0


def command_run_phase1_demo(title: str, system_type: str, output_dir: str) -> int:
    root = Path(output_dir)
    (root / "analysis").mkdir(parents=True, exist_ok=True)
    (root / "meta").mkdir(parents=True, exist_ok=True)

    (root / "analysis" / "function_design.md").write_text(
        f"# 功能设计\n\n项目：{title}\n系统类型：{system_type}\n\n这是 Python engine 生成的一期占位文档。\n",
        encoding="utf-8",
    )
    (root / "meta" / "engine.json").write_text(
        json.dumps(
            {
                "title": title,
                "systemType": system_type,
                "generatedAt": utc_now(),
                "mode": "phase1-demo",
            },
            ensure_ascii=False,
            indent=2,
        ),
        encoding="utf-8",
    )
    print(
        json.dumps(
            {
                "ok": True,
                "outputDir": str(root),
                "generatedAt": utc_now(),
            },
            ensure_ascii=False,
        )
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Phase 1 Python engine entrypoint")
    subparsers = parser.add_subparsers(dest="command", required=True)

    subparsers.add_parser("ping")

    run_demo = subparsers.add_parser("run-phase1-demo")
    run_demo.add_argument("--title", required=True)
    run_demo.add_argument("--system-type", required=True)
    run_demo.add_argument("--output-dir", required=True)

    args = parser.parse_args()

    if args.command == "ping":
        return command_ping()
    if args.command == "run-phase1-demo":
        return command_run_phase1_demo(args.title, args.system_type, args.output_dir)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
