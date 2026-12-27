#!/usr/bin/env python3
"""Проверка корректности установки Volna: тихая установка, целостность, запуск, удаление."""
import argparse
import ctypes
import ctypes.wintypes as wt
import hashlib
import os
import re
import shutil
import subprocess
import sys
import time
import winreg
from pathlib import Path

import psutil

user32 = ctypes.windll.user32
EnumWindowsProc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def window_title(pid):
    found = []

    def cb(hwnd, _):
        wpid = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(wpid))
        if wpid.value == pid and user32.IsWindowVisible(hwnd):
            n = user32.GetWindowTextLengthW(hwnd)
            buf = ctypes.create_unicode_buffer(n + 1)
            user32.GetWindowTextW(hwnd, buf, n + 1)
            if "Volna" in buf.value:
                found.append(buf.value)
        return True

    user32.EnumWindows(EnumWindowsProc(cb), 0)
    return found[0] if found else None


def reg_exists(key, name=None):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as k:
            if name is None:
                return True
            winreg.QueryValueEx(k, name)
            return True
    except OSError:
        return False


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_sums(path):
    sums = {}
    for line in Path(path).read_text(encoding="utf-8-sig").splitlines():
        m = re.match(r"^([0-9a-fA-F]{64})\s+(.+)$", line.strip())
        if m:
            sums[m.group(2).strip()] = m.group(1).lower()
    return sums


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--setup", required=True, help="Путь к Volna-Setup-*.exe")
    ap.add_argument("--dest", required=True, help="Каталог тестовой установки (без пробелов)")
    ap.add_argument("--checksums", required=True, help="Путь к SHA256SUMS.txt")
    ap.add_argument("--media", default="", help="Опциональный медиафайл для проверки запуска")
    args = ap.parse_args()

    setup = Path(args.setup).resolve()
    dest = Path(args.dest).resolve()
    sums = load_sums(args.checksums)
    assert setup.is_file(), f"Установщик не найден: {setup}"
    assert " " not in str(dest), "Каталог проверки не должен содержать пробелов (ограничение NSIS /D)"
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    checks = []

    def check(label, ok, detail=""):
        checks.append((label, ok, detail))
        print(f"{'PASS' if ok else 'FAIL'}  {label}" + (f" — {detail}" if detail else ""), flush=True)

    # 1. Тихая установка в выбранный каталог
    print(f"Установка: {setup.name} -> {dest}", flush=True)
    r = subprocess.run([str(setup), "/S", f"/D={dest}"], timeout=180)
    check("тихая установка завершилась без ошибки", r.returncode == 0, f"exit={r.returncode}")

    expected = ["volna.exe", "libmpv-2.dll", "LICENSE", "README.md", "unins000.exe"]
    for name in expected:
        p = dest / name
        ok = p.is_file() and p.stat().st_size > 0
        detail = f"{p.stat().st_size} байт" if ok else "отсутствует или пуст"
        check(f"файл {name}", ok, detail)
        if name in sums and ok:
            actual = sha256(p)
            check(f"SHA256 {name}", actual == sums[name], actual)

    check("реестр: InstallDir", reg_exists(r"Software\Volna", "InstallDir"))
    check("реестр: запись об удалении", reg_exists(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Volna"))

    # 2. Запуск установленного плеера
    exe = dest / "volna.exe"
    cmd = [str(exe)] + ([args.media] if args.media and Path(args.media).is_file() else [])
    proc = subprocess.Popen(cmd, cwd=str(dest), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        title = None
        deadline = time.time() + 12
        while time.time() < deadline and not title:
            if proc.poll() is not None:
                break
            title = window_title(proc.pid)
            if not title:
                time.sleep(0.2)
        check("запуск установленного volna.exe", title is not None, f"окно: {title}")
        if title:
            p = psutil.Process(proc.pid)
            check("процесс отвечает", p.is_running() and p.status() != psutil.STATUS_ZOMBIE,
                  f"RSS={p.memory_info().rss / 1048576:.1f} МБ, потоков={p.num_threads()}")
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except psutil.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)

    # 3. Тихое удаление
    unins = dest / "unins000.exe"
    if unins.is_file():
        r = subprocess.run([str(unins), "/S", f"_?={dest}"], timeout=120)
        check("тихое удаление завершилось без ошибки", r.returncode == 0, f"exit={r.returncode}")
        time.sleep(0.5)
        payload = ["volna.exe", "libmpv-2.dll", "LICENSE", "README.md"]
        leftover_unins = dest / "unins000.exe"
        if leftover_unins.exists():
            try:
                leftover_unins.unlink()
            except OSError:
                pass
        left = [name for name in payload if (dest / name).exists()]
        check("все файлы удалены", not left, f"остатки: {left}" if left else "")
        check("записи реестра удалены",
              not reg_exists(r"Software\Volna")
              and not reg_exists(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Volna"))
    else:
        check("удаление: unins000.exe", False, "не найден")

    failed = [c for c in checks if not c[1]]
    print(f"\nИтого: {len(checks) - len(failed)}/{len(checks)} проверок пройдено", flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
