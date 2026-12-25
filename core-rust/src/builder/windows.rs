//! Сборка Windows EXE: ресурсы-иконки в PE + ZIP-оверлей в конце файла.

use std::fs;

use crate::error::{Result, WebifyError};
use crate::overlay::append_overlay;
use crate::pe;
use crate::templates;
use crate::types::Platform;

use super::{artifact_name, BuildContext};

pub(crate) fn build(ctx: &BuildContext<'_>, overlay_zip: &[u8]) -> Result<()> {
    let runner = templates::runner_windows()?;
    let frames = pe::render_icon_frames(ctx.icon)?;
    let patched = pe::patch_icons(runner, &frames)?;
    let output = append_overlay(&patched, overlay_zip);

    let path = ctx
        .output_dir
        .join(artifact_name(Platform::Windows, ctx.slug));
    fs::write(&path, &output).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось записать «{}»: {err}",
            path.display()
        ))
    })?;
    Ok(())
}
