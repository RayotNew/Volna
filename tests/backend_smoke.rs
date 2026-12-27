//! Временная проверка бэкенда: открывает тестовые файлы, рендерит кадры,
//! проверяет seek и переход к следующему файлу. Запуск:
//!   cargo test --test backend_smoke -- --nocapture --test-threads=1

#[path = "../src/mpv/mod.rs"]
#[allow(dead_code)]
mod mpv;

use mpv::ffi::*;
use mpv::{Mpv, MpvEvent, PropValue, VideoBuffer};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

fn media(name: &str) -> PathBuf {
    let dir = std::env::var("VOLNA_TEST_MEDIA").unwrap_or_else(|_| "C:/Temp/volna_test".to_string());
    let p = PathBuf::from(dir).join(name);
    assert!(p.exists(), "нет тестового файла {}", p.display());
    p
}

struct Rig {
    mpv: Mpv,
    rx: Receiver<MpvEvent>,
    logs: Vec<String>,
}

impl Rig {
    fn new() -> Self {
        let (tx, rx) = channel();
        let mpv = Mpv::new(|| {}, tx).expect("Mpv::new");
        Self { mpv, rx, logs: Vec::new() }
    }

    fn drain(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            if let MpvEvent::Log { level, prefix, text } = &ev {
                self.logs.push(format!("[{level}] {prefix}: {}", text.trim()));
            }
        }
    }

    /// Ждёт FileLoaded (или ошибку) до таймаута. Промежуточные END_FILE(STOP)
    /// от предыдущего файла (mpv присылает их при `loadfile replace`) игнорируются.
    fn wait_loaded(&mut self, timeout: Duration) -> Result<(), String> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            while let Ok(ev) = self.rx.try_recv() {
                match ev {
                    MpvEvent::FileLoaded => return Ok(()),
                    MpvEvent::EndFile { reason, error, error_text } => {
                        if reason == MPV_END_FILE_REASON_ERROR {
                            return Err(format!("end-file error {error}: {error_text}"));
                        }
                    }
                    MpvEvent::Log { level, prefix, text } => self.logs.push(format!("[{level}] {prefix}: {}", text.trim())),
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!(
            "таймаут ожидания FileLoaded; pause={:?} idle={:?} path={:?} logs={:?}",
            self.mpv.get_i64("pause"),
            self.mpv.get_string("idle-active"),
            self.mpv.get_string("path"),
            self.logs
        ))
    }

    /// Ждёт первый кадр (dirty) и рендерит его целиком в буфер.
    fn grab_frame(&mut self, w: u32, h: u32, timeout: Duration) -> Result<Vec<u8>, String> {
        let start = Instant::now();
        let buf = VideoBuffer::new(w, h);
        while start.elapsed() < timeout {
            self.drain();
            if self.mpv.take_dirty() {
                self.mpv.render_sw(&buf)?;
                let mut out = Vec::with_capacity(w as usize * h as usize * 3);
                for y in 0..h as usize {
                    for px in buf.row(y).chunks_exact(4) {
                        out.extend_from_slice(&px[..3]);
                    }
                }
                return Ok(out);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Err(format!("таймаут кадра; логи: {:?}", self.logs))
    }

    /// Ждёт, пока mpv сообщит размеры видео (они появляются чуть позже FileLoaded).
    fn wait_dims(&mut self, timeout: Duration) -> (i64, i64) {
        let start = Instant::now();
        loop {
            let w = self.mpv.get_i64("dwidth").unwrap_or(0);
            let h = self.mpv.get_i64("dheight").unwrap_or(0);
            if w > 0 && h > 0 {
                return (w, h);
            }
            if start.elapsed() > timeout {
                return (w, h);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Ждёт, пока mpv вернётся в idle (после END_FILE предыдущего файла).
    fn wait_idle(&mut self, timeout: Duration) {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if self.mpv.get_string("idle-active").as_deref() == Some("yes") {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Рисует кадр 80x45 (RGB) как ASCII-градиент для визуальной проверки.
    fn ascii(frame: &[u8], w: usize, h: usize) -> String {
        let cw = 80usize;
        let ch = 40usize;
        let chars = b" .:-=+*#%@";
        let mut s = String::new();
        for cy in 0..ch {
            for cx in 0..cw {
                let x = cx * w / cw;
                let y = cy * h / ch;
                let i = (y * w + x) * 3;
                let (r, g, b) = (frame[i] as u32, frame[i + 1] as u32, frame[i + 2] as u32);
                let lum = (r * 3 + g * 6 + b) / 10;
                s.push(chars[(lum as usize * chars.len() / 256).min(chars.len() - 1)] as char);
            }
            s.push('\n');
        }
        s
    }

    fn stats(frame: &[u8]) -> (u64, u64, u64, usize) {
        let mut r = 0u64;
        let mut g = 0u64;
        let mut b = 0u64;
        let mut nonzero = 0usize;
        for px in frame.chunks_exact(3) {
            r += px[0] as u64;
            g += px[1] as u64;
            b += px[2] as u64;
            if px[0] | px[1] | px[2] != 0 {
                nonzero += 1;
            }
        }
        (r, g, b, nonzero)
    }
}

#[test]
fn mp4_h264_aac_decodes_and_renders() {
    let rig = &mut Rig::new();
    let p = media("sample.mp4");
    rig.mpv.load_file(&p.to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("loaded");

    let (dw, dh) = rig.wait_dims(Duration::from_secs(5));
    let dur = rig.mpv.get_double("duration");
    let vcodec = rig.mpv.get_string("video-codec");
    let acodec = rig.mpv.get_string("audio-codec-name");
    println!("mp4: duration={dur:?} dims={dw}x{dh} video={vcodec:?} audio={acodec:?}");
    assert_eq!((dw, dh), (1280, 720), "dwidth/dheight");
    assert!(vcodec.unwrap_or_default().contains("264"), "video-codec");
    assert!(acodec.as_deref().unwrap_or_default().contains("aac"), "audio-codec-name ({acodec:?})");

    let (w, h) = (320u32, 180u32);
    let frame = rig.grab_frame(w, h, Duration::from_secs(10)).expect("frame");
    let (r, g, b, nz) = Rig::stats(&frame);
    let total = (w * h) as u64;
    println!("frame stats: avg rgb=({}, {}, {}) nonzero={nz}/{total}", r / total, g / total, b / total);
    assert!(nz as u64 > total * 95 / 100, "почти все пиксели кадра должны быть ненулевыми");

    // Проверяем, что время идёт.
    let t0 = rig.mpv.get_double("time-pos").unwrap_or(-1.0);
    std::thread::sleep(Duration::from_millis(700));
    let t1 = rig.mpv.get_double("time-pos").unwrap_or(-1.0);
    println!("time-pos: {t0:.3} -> {t1:.3}");
    assert!(t1 > t0 + 0.2, "время воспроизведения должно расти");

    // Seek вперёд: кадр должен измениться и время должен быть около цели.
    rig.mpv.seek_absolute(5.0).expect("seek");
    std::thread::sleep(Duration::from_millis(200));
    let frame2 = rig.grab_frame(w, h, Duration::from_secs(10)).expect("frame after seek");
    let t2 = rig.mpv.get_double("time-pos").unwrap_or(-1.0);
    println!("after seek: time-pos={t2:.3}");
    assert!((t2 - 5.0).abs() < 1.5, "time-pos после seek: {t2}");
    assert_ne!(frame, frame2, "кадр после seek должен отличаться");
    println!("{}", Rig::ascii(&frame2, w as usize, h as usize));

    rig.mpv.stop().expect("stop");
}

#[test]
fn webm_vp9_and_audio_only_and_avi() {
    // webm vp9 (только видео)
    let rig = &mut Rig::new();
    rig.mpv.load_file(&media("sample.webm").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("webm loaded");
    println!("webm: dims={:?} video={:?} audio={:?}", rig.wait_dims(Duration::from_secs(5)),
             rig.mpv.get_string("video-codec"), rig.mpv.get_string("audio-codec-name"));
    let f = rig.grab_frame(160, 90, Duration::from_secs(10)).expect("webm frame");
    assert!(Rig::stats(&f).3 > 0);
    rig.mpv.stop().unwrap();

    // mp3 (только аудио): кадров нет, но дорожка декодируется
    rig.mpv.load_file(&media("music.mp3").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("mp3 loaded");
    println!("mp3: duration={:?} dwidth={:?} audio={:?}", rig.mpv.get_double("duration"), rig.mpv.get_i64("dwidth"),
             rig.mpv.get_string("audio-codec-name"));
    assert!(rig.mpv.get_i64("dwidth").unwrap_or(0) == 0);
    std::thread::sleep(Duration::from_millis(600));
    let t = rig.mpv.get_double("time-pos").unwrap_or(0.0);
    println!("mp3 time-pos={t:.3}");
    assert!(t > 0.1, "mp3 должен воспроизводиться");
    rig.mpv.stop().unwrap();

    // flac (только аудио)
    rig.mpv.load_file(&media("song.flac").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("flac loaded");
    println!("flac: duration={:?} audio={:?}", rig.mpv.get_double("duration"), rig.mpv.get_string("audio-codec-name"));
    rig.mpv.stop().unwrap();

    // avi (mpeg4 + aac)
    rig.mpv.load_file(&media("clip.avi").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("avi loaded");
    println!("avi: dims={:?} video={:?} audio={:?}", rig.wait_dims(Duration::from_secs(5)),
             rig.mpv.get_string("video-codec"), rig.mpv.get_string("audio-codec-name"));
    let f = rig.grab_frame(160, 90, Duration::from_secs(10)).expect("avi frame");
    assert!(Rig::stats(&f).3 > 0);
    rig.mpv.stop().unwrap();
}

#[test]
fn eof_event_and_pause_and_missing_file_error() {
    let rig = &mut Rig::new();
    // Короткий файл: ждём EOF.
    rig.mpv.load_file(&media("music.mp3").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("loaded");
    rig.mpv.seek_absolute(4.5).expect("seek near end");
    let start = Instant::now();
    let mut eof = false;
    while start.elapsed() < Duration::from_secs(8) {
        while let Ok(ev) = rig.rx.try_recv() {
            if let MpvEvent::EndFile { reason, error, .. } = ev {
                println!("EndFile reason={reason} error={error}");
                if reason == MPV_END_FILE_REASON_EOF && error == 0 {
                    eof = true;
                }
            }
        }
        if eof { break; }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(eof, "должно прийти EndFile(EOF)");

    // Пауза: время не растёт. Сначала дожидаемся, пока mpv доиграет END_FILE от
    // предыдущего файла: loadfile replace до этого может быть отменён (reason STOP).
    rig.wait_idle(Duration::from_secs(3));
    rig.mpv.load_file(&media("sample.mp4").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("loaded");
    std::thread::sleep(Duration::from_millis(400));
    rig.mpv.set_pause(true).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    let p0 = rig.mpv.get_double("time-pos").unwrap_or(-1.0);
    std::thread::sleep(Duration::from_millis(500));
    let p1 = rig.mpv.get_double("time-pos").unwrap_or(-1.0);
    println!("paused time-pos: {p0:.3} -> {p1:.3} (pause={:?})", rig.mpv.get_i64("pause"));
    assert!((p1 - p0).abs() < 0.05, "на паузе время не должно идти");

    // Несуществующий файл: ошибка загрузки.
    rig.mpv.stop().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let _ = rig.mpv.load_file("C:/Temp/volna_test/definitely-missing.mp4");
    let start = Instant::now();
    let mut err = None;
    while start.elapsed() < Duration::from_secs(6) && err.is_none() {
        while let Ok(ev) = rig.rx.try_recv() {
            if let MpvEvent::EndFile { reason, error, error_text } = ev {
                println!("missing file EndFile reason={reason} error={error} text={error_text}");
                if reason == MPV_END_FILE_REASON_ERROR || error != 0 { err = Some(error); }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(err.is_some(), "несуществующий файл должен дать ошибку EndFile");
    println!("missing-file case done, dropping rig...");
}

#[test]
fn observed_properties_are_pumped_during_playback() {
    let rig = &mut Rig::new();
    rig.mpv.load_file(&media("sample.mp4").to_string_lossy()).expect("loadfile");
    rig.wait_loaded(Duration::from_secs(10)).expect("loaded");
    let start = Instant::now();
    let mut time_updates = 0;
    let mut saw_duration = false;
    let mut saw_media_title = false;
    while start.elapsed() < Duration::from_millis(1500) {
        while let Ok(ev) = rig.rx.try_recv() {
            if let MpvEvent::Property { name, value } = ev {
                match (name.as_str(), &value) {
                    ("time-pos", PropValue::Double(_)) => time_updates += 1,
                    ("duration", v) if v.as_f64().unwrap_or(0.0) > 0.0 => saw_duration = true,
                    ("media-title", PropValue::String(s)) => { saw_media_title |= s.contains("sample"); }
                    (other, v) if other != "time-pos" => println!("prop {other} = {v:?}"),
                    _ => {}
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let direct_title = rig.mpv.get_string("media-title");
    println!("time-pos updates: {time_updates}, duration={saw_duration}, media-title-event={saw_media_title}, get_string={direct_title:?}");
    assert!(time_updates >= 2, "time-pos должен обновляться");
    assert!(saw_duration);
    let _ = saw_media_title; // событие media-title приходит до FileLoaded и уже прочитано wait_loaded
    assert_eq!(direct_title.as_deref(), Some("sample.mp4"));
}
