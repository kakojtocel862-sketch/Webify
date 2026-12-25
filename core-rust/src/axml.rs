//! Патч бинарного `AndroidManifest.xml` (AXML): package id, versionCode,
//! versionName.
//!
//! APK-шаблон компилируется AAPT2 один раз, а `webify-core` лишь меняет
//! строки в пуле строк и целочисленные поля атрибутов. Остальные чанки XML
//! (элементы, пространства имён) остаются нетронутыми.

use crate::error::{Result, WebifyError};
use crate::pool::{parse_pool, read_u16, read_u32};

const RES_XML_TYPE: u16 = 0x0003;
const RES_XML_START_ELEMENT_TYPE: u16 = 0x0102;

const NO_INDEX: u32 = 0xffff_ffff;

const TYPE_STRING: u8 = 0x03;
const TYPE_INT_DEC: u8 = 0x10;
const TYPE_INT_HEX: u8 = 0x11;

/// Описание правки манифеста.
pub struct ManifestPatch<'a> {
    pub package_id: &'a str,
    pub version_name: &'a str,
    pub version_code: u32,
}

/// Патчит `AndroidManifest.xml` и возвращает новое содержимое файла.
pub fn patch_manifest(xml: &[u8], patch: &ManifestPatch<'_>) -> Result<Vec<u8>> {
    let err = |msg: &str| WebifyError::template(format!("AndroidManifest.xml: {msg}"));

    if xml.len() < 8 {
        return Err(err("файл слишком короткий"));
    }
    let file_type = read_u16(xml, 0).ok_or_else(|| err("нет заголовка"))?;
    if file_type != RES_XML_TYPE {
        return Err(err("неожиданный тип файла (ожидался бинарный XML)"));
    }
    let old_total = read_u32(xml, 4).ok_or_else(|| err("нет размера файла"))? as usize;
    let effective_len = xml.len().min(old_total.max(8));

    // Пул строк идёт сразу после 8-байтового заголовка.
    let (pool, pool_chunk_size) = parse_pool(xml.get(8..effective_len).ok_or_else(|| err("нет пула строк"))?)?;
    let rest_start = 8 + pool_chunk_size;

    let mut replacements: Vec<(usize, String)> = Vec::new();
    let mut version_code_patch: Option<(usize, u32)> = None;
    let mut found_manifest = false;

    // Проходим по всем стартовым элементам.
    let mut pos = rest_start;
    while pos + 8 <= effective_len {
        let chunk_type = read_u16(xml, pos).ok_or_else(|| err("обрыв чанка"))?;
        let chunk_size = read_u32(xml, pos + 4).ok_or_else(|| err("обрыв чанка"))? as usize;
        if chunk_size < 8 || pos + chunk_size > effective_len {
            return Err(err("некорректный размер чанка XML"));
        }
        if chunk_type == RES_XML_START_ELEMENT_TYPE {
            if chunk_size >= 36 {
                let name_idx = read_u32(xml, pos + 20).ok_or_else(|| err("нет имени элемента"))? as usize;
                let element_name = pool.strings.get(name_idx).map(String::as_str).unwrap_or("");
                if element_name == "manifest" {
                    found_manifest = true;
                    patch_manifest_element(
                        xml,
                        pos,
                        chunk_size,
                        &pool,
                        patch,
                        &mut replacements,
                        &mut version_code_patch,
                    )?;
                } else if element_name == "provider" {
                    // FileProvider обновлений: authority должен быть
                    // привязан к package id, иначе два приложения,
                    // собранных через Webify, конфликтовали бы.
                    let authority = format!("{}.webify.update", patch.package_id);
                    patch_string_attr(
                        xml,
                        pos,
                        chunk_size,
                        &pool,
                        "authorities",
                        &authority,
                        &mut replacements,
                    )?;
                }
            }
        }
        pos += chunk_size;
    }

    if !found_manifest {
        return Err(err("не найден элемент <manifest>"));
    }

    // Применяем целочисленную правку versionCode прямо в XML.
    let mut out = xml[..effective_len].to_vec();
    if let Some((offset, value)) = version_code_patch {
        out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        // rawValue у числовых атрибутов обычно -1; если там строка — сбрасываем.
        let raw_offset = offset - 8;
        if read_u32(&out, raw_offset) != Some(NO_INDEX) {
            out[raw_offset..raw_offset + 4].copy_from_slice(&NO_INDEX.to_le_bytes());
        }
    }

    // Пересобираем пул строк с заменами и склеиваем файл заново.
    let new_pool = if replacements.is_empty() {
        xml[8..rest_start].to_vec()
    } else {
        pool.with_replacements(&replacements).build()?
    };

    let mut result = Vec::with_capacity(8 + new_pool.len() + (effective_len - rest_start));
    result.extend_from_slice(&xml[0..8]);
    result.extend_from_slice(&new_pool);
    result.extend_from_slice(&out[rest_start..]);
    let total = result.len() as u32;
    result[4..8].copy_from_slice(&total.to_le_bytes());
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn patch_manifest_element(
    xml: &[u8],
    chunk_pos: usize,
    chunk_size: usize,
    pool: &crate::pool::StringPool,
    patch: &ManifestPatch<'_>,
    replacements: &mut Vec<(usize, String)>,
    version_code_patch: &mut Option<(usize, u32)>,
) -> Result<()> {
    let err = |msg: &str| WebifyError::template(format!("AndroidManifest.xml: {msg}"));
    let chunk_end = chunk_pos + chunk_size;
    let attr_start = read_u16(xml, chunk_pos + 24).ok_or_else(|| err("нет attributeStart"))? as usize;
    let attr_size = read_u16(xml, chunk_pos + 26).ok_or_else(|| err("нет attributeSize"))? as usize;
    let attr_count = read_u16(xml, chunk_pos + 28).ok_or_else(|| err("нет attributeCount"))? as usize;
    if attr_size < 20 {
        return Err(err("attributeSize меньше 20"));
    }
    let attrs_base = chunk_pos
        .checked_add(16)
        .and_then(|v| v.checked_add(attr_start))
        .ok_or_else(|| err("переполнение смещения атрибутов"))?;

    for i in 0..attr_count {
        let attr = attrs_base
            .checked_add(i * attr_size)
            .ok_or_else(|| err("переполнение списка атрибутов"))?;
        if attr + attr_size > chunk_end {
            return Err(err("атрибут выходит за пределы элемента"));
        }
        let name_idx = read_u32(xml, attr + 4).ok_or_else(|| err("нет имени атрибута"))? as usize;
        let attr_name = pool.strings.get(name_idx).map(String::as_str).unwrap_or("");
        let raw_value = read_u32(xml, attr + 8).ok_or_else(|| err("нет rawValue"))?;
        let data_type = *xml.get(attr + 15).ok_or_else(|| err("нет dataType"))?;
        let data_offset = attr + 16;
        let data = read_u32(xml, data_offset).ok_or_else(|| err("нет data"))?;

        match attr_name {
            "package" => {
                if data_type == TYPE_STRING {
                    let str_idx = data as usize;
                    replacements.push((str_idx, patch.package_id.to_string()));
                    if raw_value != NO_INDEX && raw_value != data {
                        replacements.push((raw_value as usize, patch.package_id.to_string()));
                    }
                } else {
                    return Err(err("атрибут package не является строкой"));
                }
            }
            "versionName" => {
                if data_type == TYPE_STRING {
                    let str_idx = data as usize;
                    replacements.push((str_idx, patch.version_name.to_string()));
                    if raw_value != NO_INDEX && raw_value != data {
                        replacements.push((raw_value as usize, patch.version_name.to_string()));
                    }
                } else if raw_value != NO_INDEX {
                    replacements.push((raw_value as usize, patch.version_name.to_string()));
                }
            }
            "versionCode" => {
                if matches!(data_type, TYPE_INT_DEC | TYPE_INT_HEX) {
                    *version_code_patch = Some((data_offset, patch.version_code));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Заменяет строковое значение атрибута `attr_target` у элемента
/// (например, `authorities` у `<provider>`).
fn patch_string_attr(
    xml: &[u8],
    chunk_pos: usize,
    chunk_size: usize,
    pool: &crate::pool::StringPool,
    attr_target: &str,
    value: &str,
    replacements: &mut Vec<(usize, String)>,
) -> Result<()> {
    let err = |msg: &str| WebifyError::template(format!("AndroidManifest.xml: {msg}"));
    let chunk_end = chunk_pos + chunk_size;
    let attr_start = read_u16(xml, chunk_pos + 24).ok_or_else(|| err("нет attributeStart"))? as usize;
    let attr_size = read_u16(xml, chunk_pos + 26).ok_or_else(|| err("нет attributeSize"))? as usize;
    let attr_count = read_u16(xml, chunk_pos + 28).ok_or_else(|| err("нет attributeCount"))? as usize;
    if attr_size < 20 {
        return Err(err("attributeSize меньше 20"));
    }
    let attrs_base = chunk_pos
        .checked_add(16)
        .and_then(|v| v.checked_add(attr_start))
        .ok_or_else(|| err("переполнение смещения атрибутов"))?;

    for i in 0..attr_count {
        let attr = attrs_base
            .checked_add(i * attr_size)
            .ok_or_else(|| err("переполнение списка атрибутов"))?;
        if attr + attr_size > chunk_end {
            return Err(err("атрибут выходит за пределы элемента"));
        }
        let name_idx = read_u32(xml, attr + 4).ok_or_else(|| err("нет имени атрибута"))? as usize;
        let attr_name = pool.strings.get(name_idx).map(String::as_str).unwrap_or("");
        if attr_name != attr_target {
            continue;
        }
        let raw_value = read_u32(xml, attr + 8).ok_or_else(|| err("нет rawValue"))?;
        let data_type = *xml.get(attr + 15).ok_or_else(|| err("нет dataType"))?;
        let data = read_u32(xml, attr + 16).ok_or_else(|| err("нет data"))?;
        if data_type == TYPE_STRING {
            replacements.push((data as usize, value.to_string()));
        }
        if raw_value != NO_INDEX && raw_value != data {
            replacements.push((raw_value as usize, value.to_string()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pool::StringPool;

    fn build_test_xml(package: &str, version_name: &str, version_code: u32) -> Vec<u8> {
        let strings = vec![
            "package".to_string(),
            "versionCode".to_string(),
            "versionName".to_string(),
            package.to_string(),
            version_name.to_string(),
            "manifest".to_string(),
        ];
        let pool = StringPool {
            utf8: true,
            sorted: false,
            strings,
            style_count: 0,
            style_offsets: Vec::new(),
            styles_data: Vec::new(),
        };
        let pool_bytes = pool.build().unwrap();

        // <manifest package=.. versionCode=.. versionName=..>
        let attr_start = 20u16;
        let chunk_size = 16 + 20 + 3 * 20;
        let mut element = vec![0u8; chunk_size];
        element[0..2].copy_from_slice(&RES_XML_START_ELEMENT_TYPE.to_le_bytes());
        element[2..4].copy_from_slice(&16u16.to_le_bytes());
        element[4..8].copy_from_slice(&(chunk_size as u32).to_le_bytes());
        element[16..20].copy_from_slice(&NO_INDEX.to_le_bytes()); // ns
        element[20..24].copy_from_slice(&5u32.to_le_bytes()); // name = "manifest"
        element[24..26].copy_from_slice(&attr_start.to_le_bytes());
        element[26..28].copy_from_slice(&20u16.to_le_bytes());
        element[28..30].copy_from_slice(&3u16.to_le_bytes());

        let write_attr = |el: &mut Vec<u8>, i: usize, name: u32, raw: u32, dtype: u8, data: u32| {
            let a = 16 + attr_start as usize + i * 20;
            el[a..a + 4].copy_from_slice(&NO_INDEX.to_le_bytes());
            el[a + 4..a + 8].copy_from_slice(&name.to_le_bytes());
            el[a + 8..a + 12].copy_from_slice(&raw.to_le_bytes());
            el[a + 12..a + 14].copy_from_slice(&8u16.to_le_bytes());
            el[a + 14] = 0;
            el[a + 15] = dtype;
            el[a + 16..a + 20].copy_from_slice(&data.to_le_bytes());
        };
        write_attr(&mut element, 0, 0, 3, TYPE_STRING, 3); // package
        write_attr(&mut element, 1, 1, NO_INDEX, TYPE_INT_DEC, version_code);
        write_attr(&mut element, 2, 2, 4, TYPE_STRING, 4); // versionName

        let total = 8 + pool_bytes.len() + element.len();
        let mut xml = Vec::with_capacity(total);
        xml.extend_from_slice(&RES_XML_TYPE.to_le_bytes());
        xml.extend_from_slice(&8u16.to_le_bytes());
        xml.extend_from_slice(&(total as u32).to_le_bytes());
        xml.extend_from_slice(&pool_bytes);
        xml.extend_from_slice(&element);
        xml
    }

    #[test]
    fn patches_manifest() {
        let xml = build_test_xml("org.webify.template", "__WEBIFY_VERSION__", 1);
        let patched = patch_manifest(
            &xml,
            &ManifestPatch {
                package_id: "com.example.app",
                version_name: "2.3.1",
                version_code: 2301,
            },
        )
        .unwrap();
        let (pool, pool_size) = parse_pool(&patched[8..]).unwrap();
        assert_eq!(pool.strings[3], "com.example.app");
        assert_eq!(pool.strings[4], "2.3.1");
        // versionCode лежит во втором атрибуте (attrs_base + 20 + 16).
        let attr_off = 8 + pool_size + 16 + 20 + 20 + 16;
        let code = read_u32(&patched, attr_off).unwrap();
        assert_eq!(code, 2301);
        assert_eq!(read_u32(&patched, 4).unwrap() as usize, patched.len());
    }

    #[test]
    fn patches_provider_authority_with_package() {
        // manifest (3 атрибута) + provider с authorities.
        let strings = vec![
            "package".to_string(),          // 0
            "versionCode".to_string(),      // 1
            "versionName".to_string(),      // 2
            "org.webify.template".to_string(), // 3
            "1.0.0".to_string(),            // 4
            "manifest".to_string(),         // 5
            "provider".to_string(),         // 6
            "authorities".to_string(),      // 7
            "org.webify.template.webify.update".to_string(), // 8
        ];
        let pool = StringPool {
            utf8: true,
            sorted: false,
            strings,
            style_count: 0,
            style_offsets: Vec::new(),
            styles_data: Vec::new(),
        };
        let pool_bytes = pool.build().unwrap();

        let make_element = |name_idx: u32, attrs: &[(u32, u32, u8, u32)]| -> Vec<u8> {
            let attr_start = 20u16;
            let chunk_size = 16 + 20 + attrs.len() * 20;
            let mut element = vec![0u8; chunk_size];
            element[0..2].copy_from_slice(&RES_XML_START_ELEMENT_TYPE.to_le_bytes());
            element[2..4].copy_from_slice(&16u16.to_le_bytes());
            element[4..8].copy_from_slice(&(chunk_size as u32).to_le_bytes());
            element[16..20].copy_from_slice(&NO_INDEX.to_le_bytes());
            element[20..24].copy_from_slice(&name_idx.to_le_bytes());
            element[24..26].copy_from_slice(&attr_start.to_le_bytes());
            element[26..28].copy_from_slice(&20u16.to_le_bytes());
            element[28..30].copy_from_slice(&(attrs.len() as u16).to_le_bytes());
            for (i, (attr_name, raw, dtype, data)) in attrs.iter().enumerate() {
                let a = 16 + attr_start as usize + i * 20;
                element[a..a + 4].copy_from_slice(&NO_INDEX.to_le_bytes());
                element[a + 4..a + 8].copy_from_slice(&attr_name.to_le_bytes());
                element[a + 8..a + 12].copy_from_slice(&raw.to_le_bytes());
                element[a + 12..a + 14].copy_from_slice(&8u16.to_le_bytes());
                element[a + 14] = 0;
                element[a + 15] = *dtype;
                element[a + 16..a + 20].copy_from_slice(&data.to_le_bytes());
            }
            element
        };

        let manifest = make_element(
            5,
            &[
                (0, 3, TYPE_STRING, 3),
                (1, NO_INDEX, TYPE_INT_DEC, 1),
                (2, 4, TYPE_STRING, 4),
            ],
        );
        let provider = make_element(6, &[(7, 8, TYPE_STRING, 8)]);

        let total = 8 + pool_bytes.len() + manifest.len() + provider.len();
        let mut xml = Vec::with_capacity(total);
        xml.extend_from_slice(&RES_XML_TYPE.to_le_bytes());
        xml.extend_from_slice(&8u16.to_le_bytes());
        xml.extend_from_slice(&(total as u32).to_le_bytes());
        xml.extend_from_slice(&pool_bytes);
        xml.extend_from_slice(&manifest);
        xml.extend_from_slice(&provider);

        let patched = patch_manifest(
            &xml,
            &ManifestPatch {
                package_id: "com.example.app",
                version_name: "2.3.1",
                version_code: 2301,
            },
        )
        .unwrap();
        let (pool, _) = parse_pool(&patched[8..]).unwrap();
        assert_eq!(pool.strings[3], "com.example.app");
        assert_eq!(pool.strings[4], "2.3.1");
        assert_eq!(pool.strings[8], "com.example.app.webify.update");
    }
}
