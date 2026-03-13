//! Windows Volume Shadow Copy Service (VSS) support
//!
//! Uses PowerShell WMI cmdlets to manage VSS snapshots.
//! VSS requires Administrator privileges.

#[cfg(windows)]
mod vss_impl {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use anyhow::{bail, format_err, Error};

    /// Represents a VSS shadow copy snapshot
    pub struct VssSnapshot {
        shadow_id: String,
        device_path: String,
        volume: String,
    }

    /// Run a PowerShell command and return stdout as String.
    fn run_powershell(script: &str) -> Result<String, Error> {
        use std::os::windows::process::CommandExt;

        // CREATE_NO_WINDOW (0x08000000): run PowerShell without inheriting
        // the parent console, so it cannot corrupt the caller's code page.
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy", "Bypass",
                "-Command",
                script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format_err!("failed to execute powershell: {}", e))?;

        // PowerShell without a console defaults to UTF-8 output
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();

        if !output.status.success() {
            let msg = if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            };
            bail!("PowerShell error: {}", msg);
        }

        Ok(stdout)
    }

    impl VssSnapshot {
        /// Create a new VSS snapshot for the volume containing `path`.
        ///
        /// Requires Administrator privileges.
        pub fn create(path: &Path) -> Result<Self, Error> {
            let volume = get_volume_for_path(path)?;

            // Use WMI via PowerShell to create shadow copy
            let script = format!(
                r#"$result = (Get-WmiObject -List Win32_ShadowCopy).Create('{}','ClientAccessible'); if ($result.ReturnValue -ne 0) {{ Write-Error "VSS create failed with code $($result.ReturnValue). Make sure you are running as Administrator."; exit 1 }}; Write-Output $result.ShadowID"#,
                volume
            );

            let stdout = run_powershell(&script)
                .map_err(|e| format_err!("failed to create VSS snapshot for volume {}: {}", volume, e))?;

            let shadow_id = stdout.trim().to_string();
            if shadow_id.is_empty() || !shadow_id.starts_with('{') {
                bail!(
                    "unexpected VSS create output (no ShadowID returned). Are you running as Administrator?\nOutput: {}",
                    stdout.trim()
                );
            }

            let device_path = get_shadow_device_path(&shadow_id)?;

            log::info!("created VSS snapshot {} for volume {}", shadow_id, volume);
            log::info!("shadow copy device: {}", device_path);

            Ok(Self {
                shadow_id,
                device_path,
                volume,
            })
        }

        /// Translate an original path to its shadow copy equivalent.
        pub fn shadow_path(&self, original_path: &Path) -> Result<PathBuf, Error> {
            let original = original_path.to_string_lossy();
            let volume_prefix = self.volume.trim_end_matches('\\');

            if !original.to_uppercase().starts_with(&volume_prefix.to_uppercase()) {
                bail!(
                    "path {} is not on volume {}",
                    original,
                    self.volume
                );
            }

            let relative = &original[volume_prefix.len()..];
            let shadow = format!(
                "{}{}",
                self.device_path.trim_end_matches('\\'),
                relative
            );
            Ok(PathBuf::from(shadow))
        }

        pub fn device_path(&self) -> &str {
            &self.device_path
        }

        pub fn shadow_id(&self) -> &str {
            &self.shadow_id
        }

        pub fn volume(&self) -> &str {
            &self.volume
        }

        fn delete(&mut self) -> Result<(), Error> {
            if self.shadow_id.is_empty() {
                return Ok(());
            }

            log::info!("deleting VSS snapshot {}", self.shadow_id);

            let script = format!(
                r#"Get-WmiObject Win32_ShadowCopy | Where-Object {{ $_.ID -eq '{}' }} | ForEach-Object {{ $_.Delete() }}"#,
                self.shadow_id
            );

            if let Err(e) = run_powershell(&script) {
                // Fallback: try vssadmin
                log::warn!("PowerShell delete failed ({}), trying vssadmin...", e);
                let output = Command::new("vssadmin")
                    .args([
                        "delete", "shadows",
                        &format!("/Shadow={}", self.shadow_id),
                        "/Quiet",
                    ])
                    .output()
                    .map_err(|e| format_err!("vssadmin failed: {}", e))?;

                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    bail!("failed to delete VSS snapshot: {}", stderr.trim());
                }
            }

            self.shadow_id.clear();
            Ok(())
        }
    }

    impl Drop for VssSnapshot {
        fn drop(&mut self) {
            if let Err(e) = self.delete() {
                log::error!("failed to cleanup VSS snapshot: {}", e);
            }
        }
    }

    /// Get the volume root for a given path (e.g., `"C:\"`).
    fn get_volume_for_path(path: &Path) -> Result<String, Error> {
        let path = std::fs::canonicalize(path)
            .map_err(|e| format_err!("failed to canonicalize path {:?}: {}", path, e))?;

        let path_str = path.to_string_lossy();

        // \\?\C:\... → C:\
        if let Some(rest) = path_str.strip_prefix("\\\\?\\") {
            if rest.len() >= 2 && rest.as_bytes()[1] == b':' {
                return Ok(format!("{}\\", &rest[..2]));
            }
        }

        // C:\... → C:\
        if path_str.len() >= 2 && path_str.as_bytes()[1] == b':' {
            return Ok(format!("{}\\", &path_str[..2]));
        }

        bail!("cannot determine volume for path: {:?}", path);
    }

    /// Query the device path for a shadow copy by its ID.
    fn get_shadow_device_path(shadow_id: &str) -> Result<String, Error> {
        let script = format!(
            r#"(Get-WmiObject Win32_ShadowCopy | Where-Object {{ $_.ID -eq '{}' }}).DeviceObject"#,
            shadow_id
        );

        let stdout = run_powershell(&script)?;
        let device = stdout.trim();

        if device.is_empty() {
            bail!("could not find device path for shadow copy {}", shadow_id);
        }

        Ok(device.to_string())
    }
}

#[cfg(windows)]
pub use vss_impl::VssSnapshot;
