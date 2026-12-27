# Сборка и параметры сборки

## prerequisites

| Компонент | Версия | Назначение |
|---|---|---|
| Rust (rustup) | 1.85+ | компилятор, cargo |
| MinGW-w64 | x86_64, POSIX/SEH | линковка цели `x86_64-pc-windows-gnu` |
| libmpv-2.dll | 0.42+ (сборки shinchiro) | декодирование и рендеринг |
| NSIS | 3.10+ | сборка установщика Windows |
| Python 3 | 3.9+ (опционально) | скрипт проверки установки |
| Python 3 | 3.9+ (опционально) | скрипт проверки установки (`psutil`) |

В этой среде сборка выполнялась с:
- `RUSTUP_HOME=C:/Users/Admin/.rustup`, `CARGO_HOME=C:/Users/Admin/.cargo`
- `PATH` = `C:/Users/Admin/.cargo/bin;D:/System folders/Documents/ProjectVolna/tools/winlibs/mingw64/bin`
- `CARGO_TARGET_DIR=target_build`
- NSIS: `D:/System folders/Documents/ProjectVolna/tools/nsis/nsis-3.10/makensis.exe`

## Загрузка шрифтов и libmpv-2.dll

TTF-шрифты Inter и `libmpv-2.dll` не хранятся в Git (бинарные зависимости). Скрипты загружают их автоматически; `fetch-libmpv.ps1` при необходимости временно ставит переносный 7-Zip без прав администратора.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\fetch-fonts.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-libmpv.ps1
```

## Ручная загрузка libmpv-2.dll

Д DLL не хранится в Git (118 МБ > лимита файлов GitHub). Скрипт сам забирает последний релиз `shinchiro/mpv-winbuild-cmake`, при необходимости временно устанавливает переносный 7-Zip без прав администратора и извлекает `libmpv-2.dll` в `runtime/`:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\fetch-libmpv.ps1
```

Можно также поместить `libmpv-2.dll` в `runtime/` вручную или задать путь через переменную окружения `VOLNA_LIBMPV`.

## Сборка приложения

```powershell
powershell -ExecutionPolicy Bypass -File scripts\fetch-fonts.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-libmpv.ps1
$env:CARGO_TARGET_DIR = 'target_build'
cargo build --release --locked
```

`build.rs` копирует `runtime/libmpv-2.dll` в `<profile>/libmpv-2.dll` и `<target>/runtime/libmpv-2.dll`, чтобы `volna.exe` находил библиотеку рядом с собой.

### Профили Cargo (`Cargo.toml`)

| Профиль | Параметры |
|---|---|
| `release` | `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"` |
| `dev` | `opt-level = 1` (быстрая отладка) |

Итоговый размер `volna.exe` в release ≈ 7,6 МБ; `libmpv-2.dll` ≈ 117,6 МБ.

## Сборка установщика

Полный сценарий (загрузка DLL → cargo → SHA256 → NSIS → проверка):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build_release.ps1 -Version 1.0.0
```

Параметры `scripts/build_release.ps1`:

| Параметр | По умолчанию | Описание |
|---|---|---|
| `-Version` | `1.0.0` | версия для имени установщика и реестра |
| `-NsisDir` | `D:\System folders\Documents\ProjectVolna\tools\nsis\nsis-3.10` | каталог с `makensis.exe` |
| `-TargetDir` | `target_build` | значение `CARGO_TARGET_DIR` |
| `-SkipFetchLibmpv` | выкл. | не вызывать загрузку DLL (если уже есть) |
| `-SkipInstaller` | выкл. | только собрать приложение и `SHA256SUMS.txt` |

Скрипт передаёт в `makensis` следующие определения:

| Defines NSIS | Назначение |
|---|---|
| `VOLNA_VERSION` | версия приложения |
| `VOLNA_SOURCE` | каталог с `volna.exe` и `libmpv-2.dll` |
| `VOLNA_ARCH` | архитектура (`x86_64`), входит в имя файла |
| `VOLNA_EXE_SIZE` | ожидаемый размер `volna.exe` в байтах |
| `VOLNA_DLL_SIZE` | ожидаемый размер `libmpv-2.dll` в байтах |

Результат: `dist/Volna-Setup-<Version>-<Arch>.exe` и `dist/SHA256SUMS.txt` (SHA256 exe, DLL и установщика).

Ручная сборка установщика:

```powershell
cd installer
& 'D:\System folders\Documents\ProjectVolna\tools\nsis\nsis-3.10\makensis.exe' `
  /DVOLNA_VERSION=1.0.0 `
  /DVOLNA_SOURCE='..\target_build\release' `
  /DVOLNA_ARCH=x86_64 `
  /DVOLNA_EXE_SIZE=7635456 `
  /DVOLNA_DLL_SIZE=123267584 `
  Volna.nsi
```

> Важно: `Volna.nsi` использует пути `..\LICENSE`, `..\README.md`, `..\dist` относительно **текущего каталога**, поэтому запускать `makensis` нужно из `installer/`.

## Проверка сборки

```powershell
cargo test --locked
powershell -ExecutionPolicy Bypass -File scripts\verify_install.py ...
```

Подробнее о проверке — в [TESTING.md](TESTING.md).
