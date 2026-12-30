//! On-demand TinyASR model downloader with explicit consent, progress events,
//! cancellation, gzip decompression, and atomic `.part → target` writes.
//!
//! No model weights are bundled in the JusYap installer. Files live under
//! `<models_dir>/tinyasr/` and are never downloaded automatically.

use super::catalog::{
    find_pack, raw_model_url, tinyasr_models_dir, SharedAssetSpec, TinyAsrPackStatus,
    TinyAsrStatus, SHARED_LID, SHARED_VAD, STARTER_PACKS,
};
use flate2::read::GzDecoder;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
pub struct TinyAsrDownloadProgress {
    pub pack_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub struct TinyAsrManager {
    models_dir: PathBuf,
    cancel_flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl TinyAsrManager {
    pub fn new(models_dir: PathBuf) -> Self {
        Self {
            models_dir,
            cancel_flags: Mutex::new(HashMap::new()),
        }
    }

    pub fn default_manager() -> Self {
        Self::new(tinyasr_models_dir())
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    pub fn vad_path(&self) -> PathBuf {
        self.models_dir.join(SHARED_VAD.local_filename)
    }

    pub fn lid_path(&self) -> PathBuf {
        self.models_dir.join(SHARED_LID.local_filename)
    }

    pub fn pack_path(&self, pack_id: &str) -> Option<PathBuf> {
        find_pack(pack_id).map(|p| self.models_dir.join(p.local_filename))
    }

    pub fn installed_pack_ids(&self) -> Vec<String> {
        STARTER_PACKS
            .iter()
            .filter(|p| {
                let path = self.models_dir.join(p.local_filename);
                path.is_file() && fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false)
            })
            .map(|p| p.pack_id.to_string())
            .collect()
    }

    pub fn is_vad_installed(&self) -> bool {
        let p = self.vad_path();
        p.is_file() && fs::metadata(&p).map(|m| m.len() > 0).unwrap_or(false)
    }

    pub fn is_lid_installed(&self) -> bool {
        let p = self.lid_path();
        p.is_file() && fs::metadata(&p).map(|m| m.len() > 0).unwrap_or(false)
    }

    pub fn is_ready(&self) -> bool {
        self.is_vad_installed() && !self.installed_pack_ids().is_empty()
    }

    pub fn status(&self, active_pack_id: Option<String>) -> TinyAsrStatus {
        let packs = STARTER_PACKS
            .iter()
            .map(|p| {
                let path = self.models_dir.join(p.local_filename);
                let disk_bytes = fs::metadata(&path).ok().filter(|m| m.len() > 0).map(|m| m.len());
                TinyAsrPackStatus {
                    pack_id: p.pack_id.to_string(),
                    display_name: p.display_name.to_string(),
                    description: p.description.to_string(),
                    size_bytes: p.size_bytes,
                    disk_bytes,
                    languages: p.languages.iter().map(|s| (*s).to_string()).collect(),
                    recommended: p.recommended,
                    license: p.license.to_string(),
                    installed: disk_bytes.is_some(),
                }
            })
            .collect();

        TinyAsrStatus {
            models_dir: self.models_dir.display().to_string(),
            vad_installed: self.is_vad_installed(),
            lid_installed: self.is_lid_installed(),
            active_pack_id,
            packs,
        }
    }

    pub fn cancel_download(&self, pack_id: &str) -> bool {
        if let Ok(guard) = self.cancel_flags.lock() {
            if let Some(flag) = guard.get(pack_id) {
                flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn delete_pack(&self, pack_id: &str) -> Result<bool, String> {
        let Some(spec) = find_pack(pack_id) else {
            return Err(format!("Unknown TinyASR pack '{pack_id}'."));
        };
        let mut removed = false;
        for name in [
            spec.local_filename.to_string(),
            target_part_name(spec.local_filename, "gz.part"),
            target_part_name(spec.local_filename, "tmp"),
        ] {
            let p = self.models_dir.join(name);
            if p.exists() {
                fs::remove_file(&p).map_err(|e| format!("Failed to delete {}: {e}", p.display()))?;
                removed = true;
            }
        }
        // Clean up shared VAD/LID files once no language pack remains.
        if self.installed_pack_ids().is_empty() {
            for shared in [SHARED_VAD.local_filename, SHARED_LID.local_filename] {
                let p = self.models_dir.join(shared);
                if p.exists() {
                    let _ = fs::remove_file(&p);
                }
            }
        }
        Ok(removed)
    }

    fn emit_progress(
        app: &AppHandle,
        pack_id: &str,
        downloaded_bytes: u64,
        total_bytes: u64,
        status: &str,
        error: Option<String>,
    ) {
        let percent = if total_bytes == 0 {
            0.0
        } else {
            ((downloaded_bytes as f64 / total_bytes as f64) * 100.0).min(100.0)
        };
        let _ = app.emit(
            "tinyasr://download-progress",
            TinyAsrDownloadProgress {
                pack_id: pack_id.to_string(),
                downloaded_bytes,
                total_bytes,
                percent: (percent * 10.0).round() / 10.0,
                status: status.to_string(),
                error,
            },
        );
    }

    async fn download_and_gunzip(
        &self,
        client: &reqwest::Client,
        url: &str,
        target_path: &Path,
        expected_gz_bytes: u64,
        cancel_flag: &AtomicBool,
        mut on_bytes: impl FnMut(u64, u64),
    ) -> Result<(), String> {
        fs::create_dir_all(&self.models_dir)
            .map_err(|e| format!("Could not create TinyASR models folder: {e}"))?;

        let gz_part = self.models_dir.join(target_part_name(
            target_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("model"),
            "gz.part",
        ));
        let tmp_out = self.models_dir.join(target_part_name(
            target_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("model"),
            "tmp",
        ));
        let _ = fs::remove_file(&gz_part);
        let _ = fs::remove_file(&tmp_out);

        let mut resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Server returned HTTP {} for {url}", resp.status()));
        }
        let total = resp.content_length().unwrap_or(expected_gz_bytes);
        let mut out = File::create(&gz_part)
            .map_err(|e| format!("Could not create temp file: {e}"))?;

        let mut downloaded = 0u64;
        let mut last_emit = 0u64;
        while let Some(chunk) = match resp.chunk().await {
            Ok(c) => c,
            Err(e) => {
                drop(out);
                let _ = fs::remove_file(&gz_part);
                return Err(format!("Download interrupted: {e}"));
            }
        } {
            if cancel_flag.load(Ordering::SeqCst) {
                drop(out);
                let _ = fs::remove_file(&gz_part);
                return Err("Download cancelled.".to_string());
            }
            if let Err(e) = out.write_all(&chunk) {
                drop(out);
                let _ = fs::remove_file(&gz_part);
                return Err(format!("Disk write failed (check free space): {e}"));
            }
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded.saturating_sub(last_emit) >= 262_144 || downloaded >= total {
                last_emit = downloaded;
                on_bytes(downloaded, total);
            }
        }
        if let Err(e) = out.flush() {
            drop(out);
            let _ = fs::remove_file(&gz_part);
            return Err(format!("Failed to flush download: {e}"));
        }
        drop(out);

        if cancel_flag.load(Ordering::SeqCst) {
            let _ = fs::remove_file(&gz_part);
            return Err("Download cancelled.".to_string());
        }

        // Decompress `.gz.part` into `.tmp` and rename atomically so half-written files
        // can never be mistaken for an installed model.
        let src_file = match File::open(&gz_part) {
            Ok(f) => f,
            Err(e) => {
                let _ = fs::remove_file(&gz_part);
                return Err(format!("Could not open downloaded archive: {e}"));
            }
        };
        let mut decoder = GzDecoder::new(src_file);
        let mut dst_file = match File::create(&tmp_out) {
            Ok(f) => f,
            Err(e) => {
                let _ = fs::remove_file(&gz_part);
                return Err(format!("Could not create extracted model file: {e}"));
            }
        };
        let copied = match io::copy(&mut decoder, &mut dst_file) {
            Ok(n) => n,
            Err(e) => {
                drop(dst_file);
                let _ = fs::remove_file(&gz_part);
                let _ = fs::remove_file(&tmp_out);
                return Err(format!("Decompression failed (corrupted download): {e}"));
            }
        };
        if let Err(e) = dst_file.flush() {
            drop(dst_file);
            let _ = fs::remove_file(&gz_part);
            let _ = fs::remove_file(&tmp_out);
            return Err(format!("Could not flush model file: {e}"));
        }
        drop(dst_file);
        let _ = fs::remove_file(&gz_part);

        if copied == 0 {
            let _ = fs::remove_file(&tmp_out);
            return Err("Decompressed model file was empty.".to_string());
        }

        // On Windows, `fs::rename` fails if the destination file already exists.
        if target_path.exists() {
            let _ = fs::remove_file(target_path);
        }
        if let Err(e) = fs::rename(&tmp_out, target_path) {
            let _ = fs::remove_file(&tmp_out);
            return Err(format!("Could not finalize model file: {e}"));
        }
        Ok(())
    }

    async fn ensure_shared(
        &self,
        client: &reqwest::Client,
        spec: SharedAssetSpec,
        cancel_flag: &AtomicBool,
    ) -> Result<(), String> {
        let target = self.models_dir.join(spec.local_filename);
        if target.is_file() && fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
            return Ok(());
        }
        let url = raw_model_url(spec.gz_filename);
        self.download_and_gunzip(
            client,
            &url,
            &target,
            spec.size_bytes,
            cancel_flag,
            |_, _| {},
        )
        .await
    }

    pub async fn download_pack(
        &self,
        app: &AppHandle,
        pack_id: &str,
        user_consent: bool,
    ) -> Result<(), String> {
        if !user_consent {
            return Err("Explicit user consent is required before downloading TinyASR models.".to_string());
        }
        let Some(spec) = find_pack(pack_id) else {
            return Err(format!("Unknown TinyASR pack '{pack_id}'."));
        };

        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            let mut guard = self
                .cancel_flags
                .lock()
                .map_err(|_| "TinyASR download lock poisoned".to_string())?;
            if guard.contains_key(pack_id) {
                return Err(format!("TinyASR pack '{pack_id}' is already downloading."));
            }
            guard.insert(pack_id.to_string(), Arc::clone(&cancel_flag));
        }

        let result = async {
            Self::emit_progress(app, pack_id, 0, spec.size_bytes, "queued", None);

            let client = reqwest::Client::builder()
                .build()
                .map_err(|e| format!("Could not initialize downloader: {e}"))?;

            // Step 1: Ensure shared Silero VAD (~1.9 MB) + tinylid (~3.9 MB) are installed.
            if !self.is_vad_installed() || !self.is_lid_installed() {
                Self::emit_progress(app, pack_id, 0, spec.size_bytes, "installing_runtime", None);
                self.ensure_shared(&client, SHARED_VAD, &cancel_flag).await?;
                self.ensure_shared(&client, SHARED_LID, &cancel_flag).await?;
            }

            // Step 2: Download and decompress the language pack atomically.
            let target = self.models_dir.join(spec.local_filename);
            let url = raw_model_url(spec.gz_filename);
            let app_cb = app.clone();
            let pid_cb = pack_id.to_string();
            self.download_and_gunzip(
                &client,
                &url,
                &target,
                spec.size_bytes,
                &cancel_flag,
                move |dl, total| {
                    Self::emit_progress(&app_cb, &pid_cb, dl, total, "downloading", None);
                },
            )
            .await?;

            // Step 3: Validate the file header immediately by checking loadability metadata.
            Self::emit_progress(app, pack_id, spec.size_bytes, spec.size_bytes, "verifying", None);
            let vad_path = self.vad_path();
            if let Err(err) = tinyasr::Models::load_file(&target, &vad_path) {
                let _ = fs::remove_file(&target);
                return Err(format!("Downloaded TinyASR model failed validation: {err}"));
            }

            Self::emit_progress(app, pack_id, spec.size_bytes, spec.size_bytes, "completed", None);
            Ok(())
        }
        .await;

        if let Ok(mut guard) = self.cancel_flags.lock() {
            guard.remove(pack_id);
        }

        if let Err(ref err) = result {
            let status = if cancel_flag.load(Ordering::SeqCst) {
                "cancelled"
            } else {
                "failed"
            };
            Self::emit_progress(app, pack_id, 0, spec.size_bytes, status, Some(err.clone()));
        }

        result
    }
}

fn target_part_name(local_filename: &str, ext: &str) -> String {
    Path::new(local_filename)
        .with_extension(ext)
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{local_filename}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_part_names_match_delete_and_download() {
        assert_eq!(target_part_name("en-es-it-pt.tzf", "gz.part"), "en-es-it-pt.gz.part");
        assert_eq!(target_part_name("en-es-it-pt.tzf", "tmp"), "en-es-it-pt.tmp");

        let dir = std::env::temp_dir().join(format!("jusyap-tinyasr-del-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mgr = TinyAsrManager::new(dir.clone());
        fs::write(dir.join("en-es-it-pt.gz.part"), b"partial").unwrap();
        fs::write(dir.join("en-es-it-pt.tmp"), b"tmp").unwrap();
        assert!(mgr.delete_pack("en-es-it-pt").unwrap());
        assert!(!dir.join("en-es-it-pt.gz.part").exists());
        assert!(!dir.join("en-es-it-pt.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
