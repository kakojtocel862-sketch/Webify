//! `ResStringPool` — пул строк, используемый и в `resources.arsc`, и в
//! бинарном `AndroidManifest.xml` (AXML).
//!
//! Умеет разбирать пул (UTF-8 и UTF-16 варианты), пересобирать его и
//! заменять строки по индексу с сохранением количества и порядка строк
//! (индексы строк используются в ATTR-записях XML и в таблице ресурсов).

use crate::error::{Result, WebifyError};

pub const RES_STRING_POOL_TYPE: u16 = 0x0001;
const HEADER_SIZE: usize = 28;
const FLAG_SORTED: u32 = 0x0000_0001;
const FLAG_UTF8: u32 = 0x0000_0100;

#[derive(Debug, Clone)]
pub struct StringPool {
    pub utf8: bool,
    pub sorted: bool,
    pub strings: Vec<String>,
    pub style_count: u32,
    pub style_offsets: Vec<u32>,
    /// Сырые данные стилей (то, что лежит после строк, начиная со `stylesStart`).
    pub styles_data: Vec<u8>,
}

impl StringPool {
    pub fn flags(&self) -> u32 {
        let mut flags = 0u32;
        if self.utf8 {
            flags |= FLAG_UTF8;
        }
        if self.sorted {
            flags |= FLAG_SORTED;
        }
        flags
    }

    /// Пересобирает чанк пула строк. Длина результата кратна 4.
    pub fn build(&self) -> Result<Vec<u8>> {
        let count = self.strings.len();
        if count > 0x7fff_ffff {
            return Err(WebifyError::template("Слишком много строк в пуле ресурсов"));
        }
        if self.style_count as usize != self.style_offsets.len() {
            return Err(WebifyError::template(
                "Повреждённый пул строк: styleCount не совпадает с числом смещений",
            ));
        }

        let mut string_offsets: Vec<u32> = Vec::with_capacity(count);
        let mut string_data: Vec<u8> = Vec::new();
        for s in &self.strings {
            string_offsets.push(string_data.len() as u32);
            encode_string(s, self.utf8, &mut string_data);
        }
        pad_to_4(&mut string_data);

        let offsets_bytes = (count + self.style_offsets.len()) * 4;
        let strings_start = HEADER_SIZE + offsets_bytes;
        let styles_start = if self.style_count > 0 {
            strings_start + string_data.len()
        } else {
            0
        };

        let mut styles_data = self.styles_data.clone();
        if self.style_count > 0 {
            pad_to_4(&mut styles_data);
        } else {
            styles_data.clear();
        }

        let total_size = if self.style_count > 0 {
            styles_start + styles_data.len()
        } else {
            strings_start + string_data.len()
        };

        let mut out = Vec::with_capacity(total_size);
        // ResChunk_header
        out.extend_from_slice(&RES_STRING_POOL_TYPE.to_le_bytes());
        out.extend_from_slice(&(HEADER_SIZE as u16).to_le_bytes());
        out.extend_from_slice(&(total_size as u32).to_le_bytes());
        // ResStringPool_header
        out.extend_from_slice(&(count as u32).to_le_bytes());
        out.extend_from_slice(&self.style_count.to_le_bytes());
        out.extend_from_slice(&self.flags().to_le_bytes());
        out.extend_from_slice(&(strings_start as u32).to_le_bytes());
        out.extend_from_slice(&(styles_start as u32).to_le_bytes());
        for offset in &string_offsets {
            out.extend_from_slice(&offset.to_le_bytes());
        }
        for offset in &self.style_offsets {
            out.extend_from_slice(&offset.to_le_bytes());
        }
        out.extend_from_slice(&string_data);
        if self.style_count > 0 {
            out.extend_from_slice(&styles_data);
        }

        debug_assert_eq!(out.len(), total_size);
        Ok(out)
    }

    /// Возвращает индекс первой строки с точным значением `value`.
    pub fn find(&self, value: &str) -> Option<usize> {
        self.strings.iter().position(|s| s == value)
    }

    /// Заменяет строки по индексу; порядок и количество строк сохраняются.
    /// Флаг SORTED сбрасывается, так как порядок мог нарушиться.
    pub fn with_replacements(&self, replacements: &[(usize, String)]) -> Self {
        let mut next = self.clone();
        for (index, value) in replacements {
            if let Some(slot) = next.strings.get_mut(*index) {
                *slot = value.clone();
            }
        }
        next.sorted = false;
        next
    }
}

/// Разбирает пул строк, начинающийся с `data[0]`.
/// Возвращает пул и полный размер чанка (из заголовка).
pub fn parse_pool(data: &[u8]) -> Result<(StringPool, usize)> {
    let err = |msg: &str| WebifyError::template(format!("Пул строк: {msg}"));

    if data.len() < HEADER_SIZE {
        return Err(err("данные короче заголовка"));
    }
    let chunk_type = read_u16(data, 0).ok_or_else(|| err("нет заголовка"))?;
    if chunk_type != RES_STRING_POOL_TYPE {
        return Err(err("неожиданный тип чанка"));
    }
    let header_size = read_u16(data, 2).ok_or_else(|| err("нет заголовка"))? as usize;
    let chunk_size = read_u32(data, 4).ok_or_else(|| err("нет размера"))? as usize;
    if header_size < HEADER_SIZE || chunk_size < header_size || chunk_size > data.len() {
        return Err(err("некорректные размеры чанка"));
    }

    let string_count = read_u32(data, 8).ok_or_else(|| err("нет stringCount"))? as usize;
    let style_count = read_u32(data, 12).ok_or_else(|| err("нет styleCount"))?;
    let flags = read_u32(data, 16).ok_or_else(|| err("нет flags"))?;
    let strings_start = read_u32(data, 20).ok_or_else(|| err("нет stringsStart"))? as usize;
    let styles_start = read_u32(data, 24).ok_or_else(|| err("нет stylesStart"))? as usize;

    let offsets_end = HEADER_SIZE
        .checked_add(string_count.saturating_mul(4))
        .and_then(|v| v.checked_add((style_count as usize).saturating_mul(4)))
        .ok_or_else(|| err("переполнение таблицы смещений"))?;
    if offsets_end > chunk_size {
        return Err(err("таблица смещений выходит за пределы чанка"));
    }
    if string_count > 0
        && (strings_start < offsets_end || strings_start > chunk_size)
    {
        return Err(err("stringsStart вне диапазона"));
    }

    let utf8 = (flags & FLAG_UTF8) != 0;
    let sorted = (flags & FLAG_SORTED) != 0;

    let mut strings = Vec::with_capacity(string_count);
    for i in 0..string_count {
        let offset = read_u32(data, HEADER_SIZE + i * 4).ok_or_else(|| err("нет смещения"))? as usize;
        let pos = strings_start
            .checked_add(offset)
            .ok_or_else(|| err("переполнение смещения строки"))?;
        if pos > chunk_size {
            return Err(err("смещение строки за пределами пула"));
        }
        let (s, _) = decode_string(data, pos, chunk_size, utf8)
            .ok_or_else(|| err("не удалось декодировать строку"))?;
        strings.push(s);
    }

    let mut style_offsets = Vec::with_capacity(style_count as usize);
    for i in 0..style_count as usize {
        let offset = read_u32(data, HEADER_SIZE + string_count * 4 + i * 4)
            .ok_or_else(|| err("нет смещения стиля"))?;
        style_offsets.push(offset);
    }

    let styles_data = if style_count > 0 {
        if styles_start < chunk_size {
            data[styles_start..chunk_size].to_vec()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    Ok((
        StringPool {
            utf8,
            sorted,
            strings,
            style_count,
            style_offsets,
            styles_data,
        },
        chunk_size,
    ))
}

fn decode_string(
    data: &[u8],
    pos: usize,
    limit: usize,
    utf8: bool,
) -> Option<(String, usize)> {
    if pos >= limit {
        return None;
    }
    if utf8 {
        let (_, len_size_1) = decode_len8(data, pos, limit)?;
        let p1 = pos + len_size_1;
        let (byte_len, len_size_2) = decode_len8(data, p1, limit)?;
        let start = p1 + len_size_2;
        let end = start.checked_add(byte_len)?;
        if end > limit {
            return None;
        }
        let s = String::from_utf8_lossy(&data[start..end]).into_owned();
        // Пропускаем нулевой терминатор, если он есть.
        let next = if end < limit && data[end] == 0 { end + 1 } else { end };
        Some((s, next))
    } else {
        let first = read_u16(data, pos)?;
        let (char_len, len_size) = if first & 0x8000 != 0 {
            let second = read_u16(data, pos + 2)?;
            ((((first as u32) & 0x7fff) << 16) | second as u32, 4usize)
        } else {
            (first as u32, 2usize)
        };
        let start = pos + len_size;
        let byte_len = (char_len as usize).checked_mul(2)?;
        let end = start.checked_add(byte_len)?;
        if end > limit {
            return None;
        }
        let mut units = Vec::with_capacity(char_len as usize);
        for chunk in data[start..end].chunks_exact(2) {
            units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        let s = String::from_utf16_lossy(&units);
        let next = if end + 2 <= limit { end + 2 } else { end };
        Some((s, next))
    }
}

fn decode_len8(data: &[u8], pos: usize, limit: usize) -> Option<(usize, usize)> {
    let first = *data.get(pos)?;
    if pos >= limit {
        return None;
    }
    if first & 0x80 != 0 {
        let second = *data.get(pos + 1)?;
        if pos + 1 >= limit {
            return None;
        }
        Some(((((first as usize) & 0x7f) << 8) | second as usize, 2))
    } else {
        Some((first as usize, 1))
    }
}

fn encode_string(s: &str, utf8: bool, out: &mut Vec<u8>) {
    if utf8 {
        let utf16_len = s.encode_utf16().count().min(0x7fff);
        let bytes = s.as_bytes();
        let byte_len = bytes.len().min(0x7fff);
        encode_len8(utf16_len, out);
        encode_len8(byte_len, out);
        out.extend_from_slice(&bytes[..byte_len]);
        out.push(0);
    } else {
        let units: Vec<u16> = s.encode_utf16().collect();
        let len = units.len();
        if len > 0x7fff {
            // Длинная строка: два слова длины (старший бит в первом).
            out.extend_from_slice(&(((len >> 16) as u16) | 0x8000).to_le_bytes());
            out.extend_from_slice(&((len & 0xffff) as u16).to_le_bytes());
        } else {
            out.extend_from_slice(&(len as u16).to_le_bytes());
        }
        for unit in units {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
}

fn encode_len8(value: usize, out: &mut Vec<u8>) {
    if value > 0x7f {
        out.push(((value >> 8) as u8) | 0x80);
        out.push((value & 0xff) as u8);
    } else {
        out.push(value as u8);
    }
}

fn pad_to_4(data: &mut Vec<u8>) {
    while data.len() % 4 != 0 {
        data.push(0);
    }
}

pub fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub fn read_u64(data: &[u8], offset: usize) -> Option<u64> {
    let bytes = data.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes(bytes.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_and_utf16_roundtrip() {
        for utf8 in [true, false] {
            let pool = StringPool {
                utf8,
                sorted: false,
                strings: vec![
                    "index.html".to_string(),
                    "Привет, мир!".to_string(),
                    "".to_string(),
                    "emoji 🚀 ok".to_string(),
                ],
                style_count: 0,
                style_offsets: Vec::new(),
                styles_data: Vec::new(),
            };
            let bytes = pool.build().unwrap();
            assert_eq!(bytes.len() % 4, 0);
            let (parsed, size) = parse_pool(&bytes).unwrap();
            assert_eq!(size, bytes.len());
            assert_eq!(parsed.strings, pool.strings);
            assert_eq!(parsed.utf8, utf8);
        }
    }

    #[test]
    fn replacement_keeps_indices() {
        let pool = StringPool {
            utf8: false,
            sorted: true,
            strings: vec!["a".into(), "__WEBIFY_APP_NAME__".into(), "b".into()],
            style_count: 0,
            style_offsets: Vec::new(),
            styles_data: Vec::new(),
        };
        let replaced = pool.with_replacements(&[(1, "Моё длинное приложение".into())]);
        assert!(!replaced.sorted);
        let bytes = replaced.build().unwrap();
        let (parsed, _) = parse_pool(&bytes).unwrap();
        assert_eq!(parsed.strings[1], "Моё длинное приложение");
        assert_eq!(parsed.strings.len(), 3);
    }
}
