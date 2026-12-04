use manwe_core::{AppPaths, LicenseKind};
use serde::Serialize;
use tauri::Manager;

#[derive(Debug, Serialize)]
pub struct CoreInfo {
    pub version: &'static str,
    pub offline_only: bool,
    pub permitted_licenses: [LicenseKind; 2],
}

#[tauri::command]
fn get_core_info() -> CoreInfo {
    CoreInfo {
        version: env!("CARGO_PKG_VERSION"),
        offline_only: true,
        permitted_licenses: [LicenseKind::Apache2, LicenseKind::Mit],
    }
}

/// Resolve cross-platform directories for models, audio cache, and exports.
pub fn resolve_app_paths(app: &tauri::AppHandle) -> manwe_core::Result<AppPaths> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| manwe_core::ManweError::ModelError(e.to_string()))?;
    Ok(AppPaths::new(
        base.join("models"),
        base.join("cache"),
        base.join("exports"),
    ))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_core_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_info_reports_offline_and_permissive_licenses() {
        let info = get_core_info();
        assert!(info.offline_only);
        assert_eq!(info.permitted_licenses, [LicenseKind::Apache2, LicenseKind::Mit]);
    }
}
