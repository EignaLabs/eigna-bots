#!/usr/bin/env python3
"""Local gradual Telegram full-history scanner sidecar for Eigna Secretary Bot.

Zero server upload: the Telethon session is sealed locally (chmod 0600) and
progress + extracted contacts are streamed as NDJSON lines on stdout so Desktop
GPUI can render a live progress bar from day 1.
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import re
import sys
from pathlib import Path
from typing import Any

COMMITMENT_PATTERNS = (
    "i'll send",
    "i will send",
    "i'll share",
    "i will share",
    "i'll follow up",
    "let's follow up",
    "follow up with",
    "remind me",
    "need to send",
    "action item",
    "te mando",
    "te envío",
    "te envio",
    "recuérdame",
    "recuerdame",
    "quedamos en",
)


def emit(payload: dict[str, Any]) -> None:
    print(json.dumps(payload, ensure_ascii=False), flush=True)


def extract_commitments(texts: list[str], max_items: int = 5) -> list[str]:
    seen: set[str] = set()
    found: list[str] = []
    for raw in texts:
        for seg in re.split(r"[\n.!?;]+", raw):
            cleaned = seg.strip(" -*•\t")
            if len(cleaned) < 8 or len(cleaned) > 220:
                continue
            low = cleaned.lower()
            if any(p in low for p in COMMITMENT_PATTERNS) and low not in seen:
                seen.add(low)
                found.append(cleaned)
                if len(found) >= max_items:
                    return found
    return found


def seal_session_file(session_path: Path) -> None:
    session_path.parent.mkdir(parents=True, exist_ok=True)
    for candidate in (session_path, Path(f"{session_path}.session")):
        if candidate.exists():
            try:
                os.chmod(candidate, 0o600)
            except OSError:
                pass


async def run_scan(args: argparse.Namespace) -> int:
    try:
        from telethon import TelegramClient  # type: ignore
    except ImportError:
        emit(
            {
                "type": "error",
                "message": "Install telethon locally (pip install telethon) to run full-history Telegram scanning.",
            }
        )
        return 1

    api_id = args.api_id or os.environ.get("EIGNA_TELEGRAM_API_ID")
    api_hash = args.api_hash or os.environ.get("EIGNA_TELEGRAM_API_HASH")
    if not api_id or not api_hash:
        emit(
            {
                "type": "error",
                "message": "Set EIGNA_TELEGRAM_API_ID and EIGNA_TELEGRAM_API_HASH locally to scan full Telegram history.",
            }
        )
        return 1

    session_path = Path(args.session).expanduser()
    session_path.parent.mkdir(parents=True, exist_ok=True)
    client = TelegramClient(str(session_path), int(api_id), str(api_hash))

    scanned_chats = 0
    scanned_messages = 0
    try:
        await client.connect()
        if not await client.is_user_authorized():
            emit(
                {
                    "type": "error",
                    "message": "Local Telegram session is not authorized yet. Complete Telegram pairing first.",
                }
            )
            return 1

        seal_session_file(session_path)
        dialogs = await client.get_dialogs(limit=args.limit_chats or None)
        total_chats = len(dialogs)
        emit(
            {
                "type": "progress",
                "scanned_chats": 0,
                "total_chats": total_chats,
                "scanned_messages": 0,
                "cursor": args.cursor,
            }
        )

        skipping = bool(args.cursor)
        for dialog in dialogs:
            chat_id = str(dialog.id)
            if skipping:
                if chat_id == args.cursor:
                    skipping = False
                continue

            recent_texts: list[str] = []
            chat_msg_count = 0
            last_iso: str | None = None
            async for msg in client.iter_messages(dialog.entity, limit=args.messages_per_chat):
                chat_msg_count += 1
                scanned_messages += 1
                if last_iso is None and getattr(msg, "date", None) is not None:
                    last_iso = msg.date.date().isoformat()
                if getattr(msg, "message", None):
                    recent_texts.append(str(msg.message))

            scanned_chats += 1
            entity = dialog.entity
            username = getattr(entity, "username", None)
            handle = f"@{username}" if username else None
            name = (dialog.name or "").strip() or (handle or f"Chat {chat_id}")
            followups = extract_commitments(recent_texts)
            summary = recent_texts[0][:180].strip() if recent_texts else "Telegram conversation"

            emit(
                {
                    "type": "contact",
                    "id": f"tg-{chat_id}",
                    "name": name,
                    "telegram_handle": handle,
                    "last_contact_iso": last_iso,
                    "summary": summary,
                    "open_followups": followups,
                    "message_count": chat_msg_count,
                }
            )
            emit(
                {
                    "type": "progress",
                    "scanned_chats": scanned_chats,
                    "total_chats": total_chats,
                    "scanned_messages": scanned_messages,
                    "cursor": chat_id,
                }
            )
            await asyncio.sleep(0.05)

        emit(
            {
                "type": "done",
                "scanned_chats": scanned_chats,
                "scanned_messages": scanned_messages,
            }
        )
        return 0
    except Exception as exc:  # noqa: BLE001
        emit({"type": "error", "message": f"Telegram history scan error: {exc}"})
        return 1
    finally:
        await client.disconnect()
        seal_session_file(session_path)


def main() -> int:
    parser = argparse.ArgumentParser(description="Eigna Secretary Bot local Telegram history scanner")
    parser.add_argument(
        "--session",
        default=str(Path.home() / ".config" / "eigna-bots" / "telegram-scan"),
        help="Path to local sealed Telethon session file",
    )
    parser.add_argument("--api-id", default=None)
    parser.add_argument("--api-hash", default=None)
    parser.add_argument("--cursor", default=None, help="Resume scanning after this chat ID")
    parser.add_argument("--limit-chats", type=int, default=0, help="0 = scan all chats")
    parser.add_argument("--messages-per-chat", type=int, default=200)
    args = parser.parse_args()
    return asyncio.run(run_scan(args))


if __name__ == "__main__":
    sys.exit(main())
