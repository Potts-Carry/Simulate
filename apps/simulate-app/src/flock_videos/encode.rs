//! Streaming `ffmpeg` capture and strict `< 10 MB` 2-pass H.264 encoder for flock videos.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use tracing::info;

use crate::error::AppSimError;

/// Strict upper bound before triggering a lower-bitrate 2-pass re-encode (leaves margin below 10 MB).
pub const MAX_MP4_BYTES: u64 = 9_800_000;
const MAX_ENCODE_ATTEMPTS: usize = 3;
const TARGET_MB: f64 = 7.8;

/// Locates `ffmpeg` on `PATH` or at `/opt/homebrew/bin/ffmpeg`.
pub fn find_ffmpeg() -> Result<PathBuf, AppSimError> {
    let candidates: [&str; 3] = [
        "ffmpeg",
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
    ];
    for bin in candidates {
        let ok = Command::new(bin)
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            return Ok(PathBuf::from(bin));
        }
    }
    Err(AppSimError::Screenshot {
        detail: "ffmpeg not found on PATH or /opt/homebrew/bin/ffmpeg".to_owned(),
    })
}

/// Active `ffmpeg` child consuming raw `RGBA8` frames on stdin into a high-quality temp MP4.
pub struct RawVideoPipe {
    child: Child,
    stdin: Option<ChildStdin>,
    tmp_path: PathBuf,
}

impl RawVideoPipe {
    /// Spawns `ffmpeg` reading `width×height @ fps` raw RGBA frames into `tmp_path`.
    pub fn spawn(
        ffmpeg: &Path,
        tmp_path: PathBuf,
        size: [u32; 2],
        fps: u32,
    ) -> Result<Self, AppSimError> {
        let [w, h] = size;
        let size_arg = format!("{w}x{h}");
        let fps_arg = fps.to_string();
        let mut child = Command::new(ffmpeg)
            .args([
                "-y",
                "-loglevel",
                "warning",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &size_arg,
                "-r",
                &fps_arg,
                "-i",
                "-",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "12",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&tmp_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("spawning ffmpeg raw pipe: {err}"),
            })?;
        let stdin = child.stdin.take();
        Ok(Self {
            child,
            stdin,
            tmp_path,
        })
    }

    /// Writes one tight `RGBA8` frame into `ffmpeg` stdin.
    pub fn write_frame(&mut self, rgba: &[u8]) -> Result<(), AppSimError> {
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(AppSimError::Screenshot {
                detail: "ffmpeg stdin closed unexpectedly".to_owned(),
            });
        };
        stdin
            .write_all(rgba)
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("writing RGBA frame to ffmpeg: {err}"),
            })
    }

    /// Closes stdin and waits for `ffmpeg` to finalize the temporary MP4, returning its path.
    pub fn finish(mut self) -> Result<PathBuf, AppSimError> {
        drop(self.stdin.take());
        let status = self.child.wait().map_err(|err| AppSimError::Screenshot {
            detail: format!("waiting on ffmpeg raw pipe: {err}"),
        })?;
        if !status.success() {
            remove_if_exists(&self.tmp_path);
            return Err(AppSimError::Screenshot {
                detail: format!("ffmpeg raw capture exited with {status}"),
            });
        }
        Ok(self.tmp_path)
    }
}

/// Runs 2-pass H.264 (`yuv420p`, `High@L4.1`, `+faststart`) encoding guaranteeing `< 10 MB`.
///
/// Cleans up `tmp_input` and all `ffmpeg` pass-log files before returning the final byte size.
pub fn encode_two_pass_under_10mb(
    ffmpeg: &Path,
    tmp_input: &Path,
    out_mp4: &Path,
    duration_s: f64,
    log_prefix: &Path,
) -> Result<u64, AppSimError> {
    let base_kbps = ((TARGET_MB * 8192.0) / duration_s.max(1.0)).round() as u32;
    let mut kbps = base_kbps.clamp(5200, 7200);
    let mut last_size = 0_u64;

    for attempt in 0..MAX_ENCODE_ATTEMPTS {
        let max_kbps = (f64::from(kbps) * 1.15).round() as u32;
        let buf_kbps = kbps.saturating_mul(2);
        run_pass_one(ffmpeg, tmp_input, kbps, max_kbps, buf_kbps, log_prefix)?;
        run_pass_two(
            ffmpeg, tmp_input, out_mp4, kbps, max_kbps, buf_kbps, log_prefix,
        )?;
        cleanup_pass_logs(log_prefix);

        let bytes = std::fs::metadata(out_mp4)
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("stat {}: {err}", out_mp4.display()),
            })?
            .len();
        last_size = bytes;
        if bytes <= MAX_MP4_BYTES {
            remove_if_exists(tmp_input);
            info!(
                file = %out_mp4.display(),
                attempt = attempt.wrapping_add(1),
                kbps,
                bytes,
                "encoded 2-pass H.264 MP4 under 10 MB"
            );
            return Ok(bytes);
        }
        info!(
            file = %out_mp4.display(),
            kbps,
            bytes,
            "MP4 exceeded 9.8 MB threshold; retrying at 0.82x bitrate"
        );
        kbps = ((f64::from(kbps) * 0.82).round() as u32).max(2000);
    }

    remove_if_exists(tmp_input);
    cleanup_pass_logs(log_prefix);
    Err(AppSimError::Screenshot {
        detail: format!(
            "{} remained {last_size} bytes (> {MAX_MP4_BYTES}) after {MAX_ENCODE_ATTEMPTS} 2-pass attempts",
            out_mp4.display()
        ),
    })
}

fn run_pass_one(
    ffmpeg: &Path,
    input: &Path,
    kbps: u32,
    max_kbps: u32,
    buf_kbps: u32,
    log_prefix: &Path,
) -> Result<(), AppSimError> {
    let b_arg = format!("{kbps}k");
    let m_arg = format!("{max_kbps}k");
    let buf_arg = format!("{buf_kbps}k");
    let null_sink = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let status = Command::new(ffmpeg)
        .args(["-y", "-loglevel", "warning", "-i"])
        .arg(input)
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-profile:v",
            "high",
            "-level",
            "4.1",
            "-b:v",
            &b_arg,
            "-maxrate",
            &m_arg,
            "-bufsize",
            &buf_arg,
            "-pix_fmt",
            "yuv420p",
            "-pass",
            "1",
            "-passlogfile",
        ])
        .arg(log_prefix)
        .args(["-an", "-f", "null", null_sink])
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|err| AppSimError::Screenshot {
            detail: format!("spawning ffmpeg pass 1: {err}"),
        })?;
    if !status.success() {
        return Err(AppSimError::Screenshot {
            detail: format!("ffmpeg pass 1 failed with {status}"),
        });
    }
    Ok(())
}

fn run_pass_two(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    kbps: u32,
    max_kbps: u32,
    buf_kbps: u32,
    log_prefix: &Path,
) -> Result<(), AppSimError> {
    let b_arg = format!("{kbps}k");
    let m_arg = format!("{max_kbps}k");
    let buf_arg = format!("{buf_kbps}k");
    let status = Command::new(ffmpeg)
        .args(["-y", "-loglevel", "warning", "-i"])
        .arg(input)
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-profile:v",
            "high",
            "-level",
            "4.1",
            "-b:v",
            &b_arg,
            "-maxrate",
            &m_arg,
            "-bufsize",
            &buf_arg,
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-pass",
            "2",
            "-passlogfile",
        ])
        .arg(log_prefix)
        .arg(output)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|err| AppSimError::Screenshot {
            detail: format!("spawning ffmpeg pass 2: {err}"),
        })?;
    if !status.success() {
        return Err(AppSimError::Screenshot {
            detail: format!("ffmpeg pass 2 failed with {status}"),
        });
    }
    Ok(())
}

fn cleanup_pass_logs(prefix: &Path) {
    let base = prefix.to_string_lossy();
    remove_if_exists(Path::new(&format!("{base}-0.log")));
    remove_if_exists(Path::new(&format!("{base}-0.log.mbtree")));
}

fn remove_if_exists(path: &Path) {
    if path.exists() {
        drop(std::fs::remove_file(path));
    }
}
