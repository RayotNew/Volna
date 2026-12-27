# Тестирование и проверка установки

## Интеграционные тесты бэкенда

`tests/backend_smoke.rs` подключает `src/mpv/mod.rs` напрямую и проверяет реальные медиафайлы через libmpv:

| Тест | Проверка |
|---|---|
| `mp4_h264_aac_decodes_and_renders` | H.264 1280×720 + AAC: длительность 8 с, кодеры, отрисовка ненулевого кадра, рост `time-pos`, seek на 5 с и смена кадра |
| `webm_vp9_and_audio_only_and_avi` | VP9 640×480, MP3, FLAC, AVI (MPEG-4 Part 2 + AAC) |
| `eof_event_and_pause_and_missing_file_error` | `END_FILE(EOF)`, пауза (время стоит), ошибка для несуществующего файла (`reason=4, error=-13`) |
| `observed_properties_are_pumped_during_playback` | события `time-pos`, `duration`, `media-title` |

Тестам нужны тестовые файлы в `C:/Temp/volna_test` (переопределяется переменной `VOLNA_TEST_MEDIA`): `sample.mp4`, `sample.webm`, `music.mp3`, `song.flac`, `clip.avi`. Пример генерации через FFmpeg:

```bash
ffmpeg -f lavfi -i testsrc2=size=1280x720:rate=30:duration=8 -f lavfi -i sine=frequency=440:duration=8 -c:v libx264 -c:a aac -shortest sample.mp4
ffmpeg -f lavfi -i testsrc2=size=640x480:rate=30:duration=5 -c:v libvpx-vp9 -an sample.webm
ffmpeg -f lavfi -i sine=frequency=440:duration=6 -c:a libmp3lame music.mp3
ffmpeg -f lavfi -i sine=frequency=440:duration=5 -c:a flac song.flac
ffmpeg -f lavfi -i testsrc2=size=854x480:rate=30:duration=5 -f lavfi -i sine=frequency=440:duration=5 -c:v mpeg4 -c:a aac -shortest clip.avi
```

Запуск:

```powershell
$env:VOLNA_TEST_MEDIA = 'C:\Temp\volna_test'
cargo test --locked
cargo test --locked -- --test-threads=1
```

## Проверка установщика

`scripts/verify_install.py` выполняет полный цикл:

1. тихая установка в отдельный каталог (`/S /D=<dest>`);
2. проверка наличия и ненулевого размера `volna.exe`, `libmpv-2.dll`, `LICENSE`, `README.md`, `unins000.exe`;
3. сверка SHA256 `volna.exe` и `libmpv-2.dll` с `dist/SHA256SUMS.txt`;
4. проверка записей реестра (`HKCU\Software\Volna`, ключ деинсталлятора);
5. запуск установленного `volna.exe` (с тестовым медиафайлом), ожидание окна и проверка отзывчивости;
6. тихое удаление (`unins000.exe /S _?=<dest>`), проверка отсутствия файлов и записей реестра.

```powershell
python scripts\verify_install.py `
  --setup dist\Volna-Setup-1.0.0-x86_64.exe `
  --dest D:\System folders\Documents\ProjectVolna\temp_check `
  --checksums dist\SHA256SUMS.txt `
  --media C:\Temp\volna_test\sample.mp4
```

> Каталог `--dest` не должен содержать пробелов (ограничение параметра NSIS `/D=`). Требуется Python-модуль `psutil` (`pip install psutil`).

Результат проверки этой сборки: **15/15 проверок пройдено**.

## Профилирование ресурсов (справочно)

Замеры на release-сборке (Windows, 1920×1080, 4 логических ядра):

| Состояние | CPU средн. | RSS пик | Потоки | Дескрипторы |
|---|---|---|---|---|
| Пустой плеер | 6,4% | 79 МБ | 20 | 363 |
| MP4 H.264 720p + AAC | 16,7% | 118 МБ | 31 | 429 |
| WebM VP9 480p | 13,7% | 98 МБ | 31 | 376 |
| MP3 / FLAC | ~7% | 84 МБ | 23 | 420 |
| Пауза | 2,0% | 118 МБ | 31 | 428 |
| Полный экран | 15,0% | 124 МБ | 32 | 432 |

45-секундный soak-тест с автопереходом по 4 файлам показал стабильный RSS (~98 МБ после видеофазы), без роста потоков и дескрипторов.
