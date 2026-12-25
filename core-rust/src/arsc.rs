//! Патч `resources.arsc`: имя приложения в глобальном пуле строк и имя
//! пакета в заголовке `ResTable_package`.
//!
//! Пересборка ограничена глобальным пулом строк в начале файла: он идёт
//! сразу после `ResTable_header`, а все смещения внутри пакетов отсчитываются
//! от собственных заголовков, поэтому изменение длины пула требует лишь
//! обновить общий размер таблицы.

use crate::error::{Result, WebifyError};
use crate::pool::{parse_pool, read_u32};

const RES_TABLE_TYPE: u16 = 0x0002;
const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
const APP_NAME_PLACEHOLDER: &str = "__WEBIFY_APP_NAME__";

/// Патчит `resources.arsc`.
pub fn patch_resources_arsc(data: &[u8], package_id: &str, app_name: &str) -> Result<Vec<u8>> {
    let err = |msg: &str| WebifyError::template(format!("resources.arsc: {msg}"));

    if data.len() < 12 {
        return Err(err("файл слишком короткий"));
    }
    if read_u32(data, 0).map(|v| (v & 0xffff) as u16) != Some(RES_TABLE_TYPE) {
        return Err(err("неожиданный тип таблицы ресурсов"));
    }
    let header_size = (read_u32(data, 0).unwrap_or(0) >> 16) as usize;
    let header_size = if header_size == 0 { 12 } else { header_size };
    if header_size < 12 || header_size > data.len() {
        return Err(err("некорректный размер заголовка"));
    }
    let old_total = read_u32(data, 4).unwrap_or(data.len() as u32) as usize;
    let effective_len = data.len().min(old_total.max(header_size));

    if header_size + 8 > effective_len {
        return Err(err("нет глобального пула строк"));
    }
    let (pool, pool_chunk_size) = parse_pool(&data[header_size..effective_len])
        .map_err(|e| WebifyError::template(format!("resources.arsc: {e}")))?;

    let mut replacements: Vec<(usize, String)> = Vec::new();
    if let Some(idx) = pool.find(APP_NAME_PLACEHOLDER) {
        replacements.push((idx, app_name.to_string()));
    }
    let new_pool = if replacements.is_empty() {
        data[header_size..header_size + pool_chunk_size].to_vec()
    } else {
        pool.with_replacements(&replacements).build()?
    };

    let rest = &data[header_size + pool_chunk_size..effective_len];
    let mut out = Vec::with_capacity(header_size + new_pool.len() + rest.len());
    out.extend_from_slice(&data[..header_size]);
    out.extend_from_slice(&new_pool);
    out.extend_from_slice(rest);

    // Имя пакета в ResTable_package (char16 name[128] со смещения 12).
    let package_offset = find_package_chunk(&out, header_size + new_pool.len())
        .ok_or_else(|| err("не найден пакет ресурсов (ResTable_package)"))?;
    if package_offset + 12 + 256 > out.len() {
        return Err(err("заголовок пакета обрезан"));
    }
    let units: Vec<u16> = package_id.encode_utf16().take(127).collect();
    let mut name_bytes = [0u8; 256];
    for (i, unit) in units.iter().enumerate() {
        let b = unit.to_le_bytes();
        name_bytes[i * 2] = b[0];
        name_bytes[i * 2 + 1] = b[1];
    }
    out[package_offset + 12..package_offset + 12 + 256].copy_from_slice(&name_bytes);

    let total = out.len() as u32;
    out[4..8].copy_from_slice(&total.to_le_bytes());
    Ok(out)
}

fn find_package_chunk(data: &[u8], mut pos: usize) -> Option<usize> {
    while pos + 8 <= data.len() {
        let chunk_type = read_u32(data, pos)? as u16 & 0xffff;
        let chunk_size = read_u32(data, pos + 4)? as usize;
        if chunk_type == RES_TABLE_PACKAGE_TYPE {
            return Some(pos);
        }
        if chunk_size < 8 || pos.checked_add(chunk_size).map(|e| e > data.len()).unwrap_or(true) {
            return None;
        }
        pos += chunk_size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pool::StringPool;

    #[test]
    fn patches_pool_and_package() {
        let pool = StringPool {
            utf8: false,
            sorted: false,
            strings: vec![
                "res/mipmap-mdpi-v4/ic_launcher.png".to_string(),
                APP_NAME_PLACEHOLDER.to_string(),
                "index.html".to_string(),
            ],
            style_count: 0,
            style_offsets: Vec::new(),
            styles_data: Vec::new(),
        };
        let pool_bytes = pool.build().unwrap();

        // Заголовок ResTable (12 байт).
        let mut arsc = Vec::new();
        arsc.extend_from_slice(&RES_TABLE_TYPE.to_le_bytes());
        arsc.extend_from_slice(&12u16.to_le_bytes());
        arsc.extend_from_slice(&0u32.to_le_bytes()); // размер — заполним позже
        arsc.extend_from_slice(&1u32.to_le_bytes()); // packageCount
        arsc.extend_from_slice(&pool_bytes);

        // ResTable_package (288 байт) + typeStrings/keyStrings для вида.
        let package_start = arsc.len();
        let mut package = vec![0u8; 288];
        package[0..2].copy_from_slice(&RES_TABLE_PACKAGE_TYPE.to_le_bytes());
        package[2..4].copy_from_slice(&288u16.to_le_bytes());
        package[4..8].copy_from_slice(&(288u32 + 16).to_le_bytes());
        package[8..12].copy_from_slice(&0x7fu32.to_le_bytes());
        for (i, unit) in "org.webify.template".encode_utf16().enumerate() {
            package[12 + i * 2..14 + i * 2].copy_from_slice(&unit.to_le_bytes());
        }
        arsc.extend_from_slice(&package);
        // Мусорный дочерний чанк (пул строк типов) — должен остаться нетронутым.
        arsc.extend_from_slice(&[0u8; 16]);
        let total = arsc.len() as u32;
        arsc[4..8].copy_from_slice(&total.to_le_bytes());

        let patched = patch_resources_arsc(&arsc, "com.example.app", "Моё приложение").unwrap();
        assert_eq!(read_u32(&patched, 4).unwrap() as usize, patched.len());

        let (new_pool, new_pool_size) = parse_pool(&patched[12..]).unwrap();
        assert_eq!(new_pool.strings[1], "Моё приложение");
        assert_eq!(new_pool.strings[0], "res/mipmap-mdpi-v4/ic_launcher.png");

        let pkg_off = 12 + new_pool_size;
        let mut units = Vec::new();
        for i in 0..127 {
            let b = [patched[pkg_off + 12 + i * 2], patched[pkg_off + 13 + i * 2]];
            let u = u16::from_le_bytes(b);
            if u == 0 {
                break;
            }
            units.push(u);
        }
        assert_eq!(String::from_utf16(&units).unwrap(), "com.example.app");
        // Хвост таблицы (после старого заголовка пакета) на месте.
        assert!(package_start > 0);
        assert_eq!(patched.len(), 12 + new_pool_size + 288 + 16);
    }
}
