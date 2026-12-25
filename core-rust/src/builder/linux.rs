//! Сборка Linux-бинарника: раннер (WebKitGTK 4.1) + ZIP-оверлей в конце.

use std::fs;
use std::path::Path;

use crate::error::{Result, WebifyError};
use crate::overlay::append_overlay;
use crate::templates;
use crate::types::Platform;

use super::{artifact_name, BuildContext};

pub(crate) fn build(ctx: &BuildContext<'_>, overlay_zip: &[u8]) -> Result<()> {
    let runner = templates::runner_linux()?;
    let output = append_overlay(runner, overlay_zip);

    let path = ctx
        .output_dir
        .join(artifact_name(Platform::Linux, ctx.slug));
    fs::write(&path, &output).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось записать «{}»: {err}",
            path.display()
        ))
    })?;
    set_executable(&path)?;
    Ok(())
}

/// Выставляет права `rwxr-xr-x` на Unix-хостах (на Windows — no-op).
pub(crate) fn set_executable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|err| {
            WebifyError::Io(format!(
                "Не удалось выставить права на «{}»: {err}",
                path.display()
            ))
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}
