//! Патч ресурсов Windows PE: подмена иконок приложения.
//!
//! Windows-раннер (`.exe`) содержит таблицу ресурсов — манифест,
//! VERSIONINFO и иконку. Переписывать старую секцию `.rsrc` на месте
//! нельзя (на неё ссылаются заголовок PE и само дерево), поэтому
//! `webify-core` дописывает в конец файла новую секцию `.rsrc2`,
//! переносит туда всё дерево ресурсов (остальные типы сохраняются,
//! `RT_ICON` и `RT_GROUP_ICON` заменяются новыми PNG-кадрами) и обновляет
//! `DataDirectory[RESOURCE]`, `SizeOfImage` и `NumberOfSections`.
//!
//! Если старое дерево ресурсов не разбирается, собирается дерево только
//! из иконок — приложение всё равно получит правильную иконку.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::error::{Result, WebifyError};
use crate::icon::IconRgba;
use crate::pool::{read_u16, read_u32};

const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const RESOURCE_LANG_EN_US: u32 = 0x0409;
const MAX_RESOURCE_DEPTH: usize = 8;

/// Размеры кадров иконки Windows (как в `scripts/gen_icons.py`).
pub const ICON_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

// ---------------------------------------------------------------------------
// Дерево ресурсов
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum ResName {
    Id(u32),
    Name(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResLeaf {
    data: Vec<u8>,
    codepage: u32,
    reserved: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ResDir {
    characteristics: u32,
    time_date_stamp: u32,
    major_version: u16,
    minor_version: u16,
    entries: Vec<ResEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResEntry {
    name: ResName,
    child: ResChild,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ResChild {
    Dir(ResDir),
    Leaf(ResLeaf),
}

fn res_err(message: impl std::fmt::Display) -> WebifyError {
    WebifyError::template(format!("Ресурсы PE: {message}"))
}

fn slice(data: &[u8], offset: usize, len: usize) -> Option<&[u8]> {
    data.get(offset..offset.checked_add(len)?)
}

/// Разбирает дерево `IMAGE_RESOURCE_DIRECTORY`.
///
/// * `dir_base` — смещение корневого каталога в `section` (обычно 0);
/// * `section_va` — RVA секции, в которой лежит таблица (от него считаются
///   RVA сырых данных в `IMAGE_RESOURCE_DATA_ENTRY`). Смещения внутри
///   каталогов и строк отсчитываются от `dir_base`.
fn parse_resource_tree(section: &[u8], dir_base: usize, section_va: u32) -> Result<ResDir> {
    parse_dir(section, dir_base, 0, section_va, 0)
}

fn parse_dir(
    data: &[u8],
    dir_base: usize,
    rel: usize,
    section_va: u32,
    depth: usize,
) -> Result<ResDir> {
    if depth > MAX_RESOURCE_DEPTH {
        return Err(res_err("слишком глубокая вложенность каталогов ресурсов"));
    }
    let offset = dir_base
        .checked_add(rel)
        .ok_or_else(|| res_err("переполнение смещения каталога"))?;
    let header = slice(data, offset, 16).ok_or_else(|| res_err("каталог ресурсов обрезан"))?;
    let characteristics = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let time_date_stamp = u32::from_le_bytes(header[4..8].try_into().unwrap());
    let major_version = u16::from_le_bytes(header[8..10].try_into().unwrap());
    let minor_version = u16::from_le_bytes(header[10..12].try_into().unwrap());
    let named = u16::from_le_bytes(header[12..14].try_into().unwrap()) as usize;
    let ids = u16::from_le_bytes(header[14..16].try_into().unwrap()) as usize;
    let count = named
        .checked_add(ids)
        .ok_or_else(|| res_err("переполнение числа записей"))?;

    let entries_off = offset
        .checked_add(16)
        .ok_or_else(|| res_err("переполнение смещения записей"))?;
    let entries_end = entries_off
        .checked_add(count.checked_mul(8).ok_or_else(|| res_err("переполнение таблицы"))?)
        .ok_or_else(|| res_err("переполнение таблицы"))?;
    if entries_end > data.len() {
        return Err(res_err("таблица записей выходит за пределы секции"));
    }

    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let pos = entries_off + index * 8;
        let name_or_id = read_u32(data, pos).ok_or_else(|| res_err("нет записи каталога"))?;
        let offset_to_data =
            read_u32(data, pos + 4).ok_or_else(|| res_err("нет записи каталога"))?;

        let name = if name_or_id & 0x8000_0000 != 0 {
            parse_res_string(data, dir_base, (name_or_id & 0x7fff_ffff) as usize)?
        } else {
            ResName::Id(name_or_id & 0xffff)
        };

        let child = if offset_to_data & 0x8000_0000 != 0 {
            let child_rel = (offset_to_data & 0x7fff_ffff) as usize;
            ResChild::Dir(parse_dir(
                data,
                dir_base,
                child_rel,
                section_va,
                depth + 1,
            )?)
        } else {
            let de_off = dir_base
                .checked_add(offset_to_data as usize)
                .ok_or_else(|| res_err("переполнение смещения данных"))?;
            let de = slice(data, de_off, 16)
                .ok_or_else(|| res_err("запись данных ресурса выходит за пределы секции"))?;
            let data_rva = u32::from_le_bytes(de[0..4].try_into().unwrap());
            let size = u32::from_le_bytes(de[4..8].try_into().unwrap()) as usize;
            let codepage = u32::from_le_bytes(de[8..12].try_into().unwrap());
            let reserved = u32::from_le_bytes(de[12..16].try_into().unwrap());
            let start = data_rva
                .checked_sub(section_va)
                .map(|v| v as usize)
                .ok_or_else(|| res_err("RVA данных ресурса меньше RVA секции"))?;
            let bytes = slice(data, start, size)
                .ok_or_else(|| res_err("данные ресурса выходят за пределы секции"))?;
            ResChild::Leaf(ResLeaf {
                data: bytes.to_vec(),
                codepage,
                reserved,
            })
        };
        entries.push(ResEntry { name, child });
    }

    Ok(ResDir {
        characteristics,
        time_date_stamp,
        major_version,
        minor_version,
        entries,
    })
}

fn parse_res_string(data: &[u8], dir_base: usize, rel: usize) -> Result<ResName> {
    let offset = dir_base
        .checked_add(rel)
        .ok_or_else(|| res_err("переполнение смещения имени"))?;
    let len = read_u16(data, offset).ok_or_else(|| res_err("имя ресурса обрезано"))? as usize;
    let bytes = slice(data, offset + 2, len * 2).ok_or_else(|| res_err("имя ресурса обрезано"))?;
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    Ok(ResName::Name(String::from_utf16_lossy(&units)))
}

// ---------------------------------------------------------------------------
// Сериализация дерева ресурсов
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Pending {
    /// Позиция поля NameOrId и строка, на которую его надо заменить.
    string_fixups: Vec<(usize, String)>,
    /// Позиция поля OffsetToData и индекс листа.
    leaf_fixups: Vec<(usize, usize)>,
}

fn compare_names(a: &ResName, b: &ResName) -> Ordering {
    match (a, b) {
        (ResName::Id(x), ResName::Id(y)) => x.cmp(y),
        (ResName::Name(x), ResName::Name(y)) => x
            .to_lowercase()
            .cmp(&y.to_lowercase())
            .then_with(|| x.cmp(y)),
        (ResName::Name(_), ResName::Id(_)) => Ordering::Less,
        (ResName::Id(_), ResName::Name(_)) => Ordering::Greater,
    }
}

/// Сериализует дерево в содержимое секции `.rsrc`:
/// `[каталоги][строки][записи данных][выровненные сырые данные]`.
fn serialize_resources(root: &ResDir, section_rva: u32) -> Result<Vec<u8>> {
    let mut dirs: Vec<u8> = Vec::new();
    let mut pending = Pending::default();
    let mut leaves: Vec<ResLeaf> = Vec::new();
    write_dir(root, &mut dirs, &mut pending, &mut leaves, 0)?;
    let dirs_len = dirs.len();

    // Строки имён (UTF-16LE с u16-длиной в символах).
    let mut strings: Vec<u8> = Vec::new();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    for (pos, name) in &pending.string_fixups {
        let offset = match seen.get(name) {
            Some(offset) => *offset,
            None => {
                let units: Vec<u16> = name.encode_utf16().collect();
                if units.len() > u16::MAX as usize {
                    return Err(res_err("слишком длинное имя ресурса"));
                }
                let offset = u32::try_from(dirs_len + strings.len())
                    .map_err(|_| res_err("секция ресурсов больше 4 ГБ"))?;
                strings.extend_from_slice(&(units.len() as u16).to_le_bytes());
                for unit in &units {
                    strings.extend_from_slice(&unit.to_le_bytes());
                }
                seen.insert(name.clone(), offset);
                offset
            }
        };
        if offset >= 0x8000_0000 {
            return Err(res_err("секция ресурсов больше 2 ГБ"));
        }
        dirs[*pos..*pos + 4].copy_from_slice(&(0x8000_0000u32 | offset).to_le_bytes());
    }

    let header_len = dirs_len + strings.len();
    let data_entries_len = leaves.len() * 16;

    // Сырые данные: каждое значение выравнивается на 4.
    let mut raw_offsets: Vec<u32> = Vec::with_capacity(leaves.len());
    let mut raw: Vec<u8> = Vec::new();
    let mut cursor = header_len + data_entries_len;
    for leaf in &leaves {
        let aligned = align_up_usize(cursor, 4)
            .ok_or_else(|| res_err("переполнение размера секции ресурсов"))?;
        raw.resize(aligned - header_len - data_entries_len, 0);
        raw_offsets.push(
            u32::try_from(aligned).map_err(|_| res_err("секция ресурсов больше 4 ГБ"))?,
        );
        raw.extend_from_slice(&leaf.data);
        cursor = aligned + leaf.data.len();
    }

    // Смещения IMAGE_RESOURCE_DATA_ENTRY (от начала таблицы ресурсов).
    for (pos, leaf_index) in &pending.leaf_fixups {
        let offset = header_len + leaf_index * 16;
        let offset = u32::try_from(offset).map_err(|_| res_err("секция ресурсов больше 4 ГБ"))?;
        dirs[*pos..*pos + 4].copy_from_slice(&offset.to_le_bytes());
    }

    let mut out = Vec::with_capacity(cursor);
    out.extend_from_slice(&dirs);
    out.extend_from_slice(&strings);
    for (index, leaf) in leaves.iter().enumerate() {
        let data_rva = section_rva
            .checked_add(raw_offsets[index])
            .ok_or_else(|| res_err("RVA данных ресурса выходит за 32 бита"))?;
        out.extend_from_slice(&data_rva.to_le_bytes());
        out.extend_from_slice(
            &u32::try_from(leaf.data.len())
                .map_err(|_| res_err("ресурс больше 4 ГБ"))?
                .to_le_bytes(),
        );
        out.extend_from_slice(&leaf.codepage.to_le_bytes());
        out.extend_from_slice(&leaf.reserved.to_le_bytes());
    }
    out.extend_from_slice(&raw);
    debug_assert_eq!(out.len(), cursor);
    Ok(out)
}

fn write_dir(
    dir: &ResDir,
    dirs: &mut Vec<u8>,
    pending: &mut Pending,
    leaves: &mut Vec<ResLeaf>,
    depth: usize,
) -> Result<u32> {
    if depth > MAX_RESOURCE_DEPTH {
        return Err(res_err("слишком глубокая вложенность каталогов ресурсов"));
    }
    let mut entries: Vec<&ResEntry> = dir.entries.iter().collect();
    entries.sort_by(|a, b| compare_names(&a.name, &b.name));

    let named = entries
        .iter()
        .filter(|entry| matches!(entry.name, ResName::Name(_)))
        .count();
    let ids = entries.len() - named;
    if named > u16::MAX as usize || ids > u16::MAX as usize {
        return Err(res_err("слишком много записей в каталоге ресурсов"));
    }

    let dir_offset =
        u32::try_from(dirs.len()).map_err(|_| res_err("секция ресурсов больше 4 ГБ"))?;
    dirs.extend_from_slice(&dir.characteristics.to_le_bytes());
    dirs.extend_from_slice(&dir.time_date_stamp.to_le_bytes());
    dirs.extend_from_slice(&dir.major_version.to_le_bytes());
    dirs.extend_from_slice(&dir.minor_version.to_le_bytes());
    dirs.extend_from_slice(&(named as u16).to_le_bytes());
    dirs.extend_from_slice(&(ids as u16).to_le_bytes());

    let mut positions = Vec::with_capacity(entries.len());
    for entry in &entries {
        let pos = dirs.len();
        match &entry.name {
            ResName::Name(name) => {
                dirs.extend_from_slice(&0u32.to_le_bytes());
                pending.string_fixups.push((pos, name.clone()));
            }
            ResName::Id(id) => {
                if *id > 0xffff {
                    return Err(res_err(format!(
                        "идентификатор ресурса {id} не помещается в 16 бит"
                    )));
                }
                dirs.extend_from_slice(&id.to_le_bytes());
            }
        }
        dirs.extend_from_slice(&0u32.to_le_bytes());
        positions.push(pos);
    }

    for (entry, pos) in entries.iter().zip(positions) {
        match &entry.child {
            ResChild::Dir(child) => {
                let child_offset = write_dir(child, dirs, pending, leaves, depth + 1)?;
                if child_offset >= 0x8000_0000 {
                    return Err(res_err("секция ресурсов больше 2 ГБ"));
                }
                let value = 0x8000_0000u32 | child_offset;
                dirs[pos + 4..pos + 8].copy_from_slice(&value.to_le_bytes());
            }
            ResChild::Leaf(leaf) => {
                let index = leaves.len();
                leaves.push(leaf.clone());
                pending.leaf_fixups.push((pos + 4, index));
            }
        }
    }
    Ok(dir_offset)
}

// ---------------------------------------------------------------------------
// Иконки Windows и сборка нового дерева
// ---------------------------------------------------------------------------

/// Готовит PNG-кадры иконки для Windows (16…256 px).
pub fn render_icon_frames(icon: &IconRgba) -> Result<Vec<(u32, Vec<u8>)>> {
    let mut frames = Vec::with_capacity(ICON_SIZES.len());
    for &size in ICON_SIZES {
        frames.push((size, icon.resized(size).to_png()?));
    }
    Ok(frames)
}

/// Собирает `GRPICONDIR` (ресурс `RT_GROUP_ICON`) для набора PNG-кадров.
///
/// `first_icon_id` — ID первого кадра в `RT_ICON`; последующие получают
/// `first_icon_id + 1`, `+ 2` и т.д.
pub fn build_group_icon(frames: &[(u32, Vec<u8>)], first_icon_id: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + frames.len() * 14);
    out.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    out.extend_from_slice(&1u16.to_le_bytes()); // idType = icon
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes()); // idCount
    for (index, (size, data)) in frames.iter().enumerate() {
        // В GRPICONDIRENTRY 0 означает 256 px.
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim); // bWidth
        out.push(dim); // bHeight
        out.push(0); // bColorCount
        out.push(0); // bReserved
        out.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // dwBytesInRes
        out.extend_from_slice(&first_icon_id.saturating_add(index as u16).to_le_bytes()); // nID
    }
    out
}

fn leaf_dir(leaf: ResLeaf) -> ResChild {
    ResChild::Dir(ResDir {
        entries: vec![ResEntry {
            name: ResName::Id(RESOURCE_LANG_EN_US),
            child: ResChild::Leaf(leaf),
        }],
        ..ResDir::default()
    })
}

fn build_resource_tree(old: Option<ResDir>, frames: &[(u32, Vec<u8>)]) -> ResDir {
    let mut root = old.unwrap_or_default();

    // Сохраняем ID существующей группы иконок (например, IDI_ICON1 = 101),
    // чтобы LoadIcon(MAKEINTRESOURCE(...)) в коде приложения не сломался.
    let mut group_name = ResName::Id(1);
    if let Some(group_entry) = root
        .entries
        .iter()
        .find(|entry| entry.name == ResName::Id(RT_GROUP_ICON))
    {
        if let ResChild::Dir(group_dir) = &group_entry.child {
            if let Some(first) = group_dir.entries.first() {
                group_name = match &first.name {
                    ResName::Name(name) => ResName::Name(name.clone()),
                    ResName::Id(id) => ResName::Id((*id).max(1)),
                };
            }
        }
    }

    root.entries.retain(|entry| {
        !matches!(entry.name, ResName::Id(RT_ICON) | ResName::Id(RT_GROUP_ICON))
    });

    let first_icon_id: u16 = 1;
    let icon_entries: Vec<ResEntry> = frames
        .iter()
        .enumerate()
        .map(|(index, (_, png))| ResEntry {
            name: ResName::Id(first_icon_id as u32 + index as u32),
            child: leaf_dir(ResLeaf {
                data: png.clone(),
                codepage: 0,
                reserved: 0,
            }),
        })
        .collect();
    root.entries.push(ResEntry {
        name: ResName::Id(RT_ICON),
        child: ResChild::Dir(ResDir {
            entries: icon_entries,
            ..ResDir::default()
        }),
    });

    let group_data = build_group_icon(frames, first_icon_id);
    root.entries.push(ResEntry {
        name: ResName::Id(RT_GROUP_ICON),
        child: ResChild::Dir(ResDir {
            entries: vec![ResEntry {
                name: group_name,
                child: leaf_dir(ResLeaf {
                    data: group_data,
                    codepage: 0,
                    reserved: 0,
                }),
            }],
            ..ResDir::default()
        }),
    });

    root
}

// ---------------------------------------------------------------------------
// PE-заголовок и новая секция `.rsrc2`
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct PeSection {
    virtual_size: u32,
    virtual_address: u32,
    raw_size: u32,
    raw_ptr: u32,
}

fn align_up_u64(value: u64, alignment: u64) -> u64 {
    if alignment <= 1 {
        value
    } else {
        (value + alignment - 1) / alignment * alignment
    }
}

fn align_up_usize(value: usize, alignment: usize) -> Option<usize> {
    if alignment <= 1 {
        Some(value)
    } else {
        value
            .checked_add(alignment - 1)
            .map(|v| v / alignment * alignment)
    }
}

fn pe_err(message: impl std::fmt::Display) -> WebifyError {
    WebifyError::build(format!("PE-ресурсы: {message}"))
}

fn section_for_rva(sections: &[PeSection], rva: u32) -> Option<PeSection> {
    sections.iter().copied().find(|section| {
        let len = section.virtual_size.max(section.raw_size);
        rva >= section.virtual_address && (rva - section.virtual_address) < len.max(1)
    })
}

/// Патчит ресурсы PE: заменяет иконки приложения.
///
/// `frames` — пары `(сторона в пикселях, PNG-байты)` от 16 до 256 px.
pub fn patch_icons(exe: &[u8], frames: &[(u32, Vec<u8>)]) -> Result<Vec<u8>> {
    if frames.is_empty() {
        return Err(pe_err("не передано ни одного кадра иконки"));
    }
    if exe.len() < 0x40 || &exe[0..2] != b"MZ" {
        return Err(pe_err("файл не является PE-исполняемым (нет сигнатуры MZ)"));
    }
    let pe_off = read_u32(exe, 0x3c).ok_or_else(|| pe_err("нет e_lfanew"))? as usize;
    if slice(exe, pe_off, 4) != Some(&b"PE\0\0"[..]) {
        return Err(pe_err("нет сигнатуры PE"));
    }

    let coff = pe_off + 4;
    let num_sections = read_u16(exe, coff + 2).ok_or_else(|| pe_err("COFF-заголовок обрезан"))? as usize;
    let opt_header_size =
        read_u16(exe, coff + 16).ok_or_else(|| pe_err("COFF-заголовок обрезан"))? as usize;
    let opt = coff + 20;

    let magic = read_u16(exe, opt).ok_or_else(|| pe_err("optional header обрезан"))?;
    let (dir_base, num_rva_off) = match magic {
        0x10b => (opt + 96, opt + 92),
        0x20b => (opt + 112, opt + 108),
        _ => return Err(pe_err("неизвестный формат PE (ожидался PE32/PE32+)")),
    };
    if (dir_base + 24) > exe.len() {
        return Err(pe_err("optional header обрезан"));
    }

    let section_alignment = read_u32(exe, opt + 32)
        .filter(|v| *v > 0 && v.is_power_of_two())
        .ok_or_else(|| pe_err("некорректный SectionAlignment"))?;
    let file_alignment = read_u32(exe, opt + 36)
        .filter(|v| *v > 0 && v.is_power_of_two())
        .ok_or_else(|| pe_err("некорректный FileAlignment"))?;
    let size_of_image = read_u32(exe, opt + 56).ok_or_else(|| pe_err("нет SizeOfImage"))?;
    let size_of_headers =
        read_u32(exe, opt + 60).ok_or_else(|| pe_err("нет SizeOfHeaders"))? as usize;
    let num_rva = read_u32(exe, num_rva_off).ok_or_else(|| pe_err("нет NumberOfRvaAndSizes"))?;
    if num_rva < 3 {
        return Err(pe_err("в PE нет DataDirectory для ресурсов"));
    }

    let section_table = opt + opt_header_size;
    let headers_end = section_table
        .checked_add(
            num_sections
                .checked_mul(40)
                .ok_or_else(|| pe_err("слишком много секций"))?,
        )
        .ok_or_else(|| pe_err("переполнение таблицы секций"))?;
    if headers_end > exe.len() {
        return Err(pe_err("таблица секций обрезана"));
    }

    let mut sections = Vec::with_capacity(num_sections);
    for index in 0..num_sections {
        let base = section_table + index * 40;
        sections.push(PeSection {
            virtual_size: read_u32(exe, base + 8).ok_or_else(|| pe_err("секция обрезана"))?,
            virtual_address: read_u32(exe, base + 12).ok_or_else(|| pe_err("секция обрезана"))?,
            raw_size: read_u32(exe, base + 16).ok_or_else(|| pe_err("секция обрезана"))?,
            raw_ptr: read_u32(exe, base + 20).ok_or_else(|| pe_err("секция обрезана"))?,
        });
    }

    // --- старое дерево ресурсов -----------------------------------------
    let old_rva = read_u32(exe, dir_base + 16).ok_or_else(|| pe_err("нет DataDirectory[RESOURCE]"))?;
    let old_tree = if old_rva != 0 {
        section_for_rva(&sections, old_rva).and_then(|section| {
            if section.raw_size == 0 || section.raw_ptr == 0 {
                return None;
            }
            let dir_offset = (old_rva - section.virtual_address) as usize;
            let raw_ptr = section.raw_ptr as usize;
            let raw_size = (section.raw_size as usize).min(exe.len().checked_sub(raw_ptr)?);
            let bytes = slice(exe, raw_ptr, raw_size)?;
            if dir_offset >= bytes.len() {
                return None;
            }
            parse_resource_tree(bytes, dir_offset, section.virtual_address).ok()
        })
    } else {
        None
    };

    // --- RVA и содержимое новой секции ----------------------------------
    let mut image_end = size_of_image as u64;
    for section in &sections {
        let span = section.virtual_size.max(section.raw_size) as u64;
        let end = section.virtual_address as u64 + align_up_u64(span, section_alignment as u64);
        if end > image_end {
            image_end = end;
        }
    }
    let new_rva = u32::try_from(align_up_u64(image_end, section_alignment as u64))
        .map_err(|_| pe_err("образ PE слишком большой"))?;

    let tree = build_resource_tree(old_tree, frames);
    let resource_bytes = serialize_resources(&tree, new_rva)?;
    let new_virtual_size =
        u32::try_from(resource_bytes.len()).map_err(|_| pe_err("ресурсы больше 4 ГБ"))?;

    // --- проверяем, что в заголовке есть место под новую секцию ---------
    let new_header_end = headers_end.checked_add(40).ok_or_else(|| pe_err("переполнение"))?;
    if new_header_end > size_of_headers || new_header_end > exe.len() {
        return Err(pe_err(
            "в заголовке PE нет места для ещё одной секции (таблица секций упирается в SizeOfHeaders)",
        ));
    }
    if num_sections + 1 > u16::MAX as usize {
        return Err(pe_err("слишком много секций"));
    }

    // --- раскладка новой секции в файле ---------------------------------
    let raw_ptr = align_up_u64(exe.len() as u64, file_alignment as u64);
    let raw_size = align_up_u64(resource_bytes.len() as u64, file_alignment as u64);
    let raw_ptr_usize = usize::try_from(raw_ptr).map_err(|_| pe_err("слишком большой файл"))?;
    let raw_size_usize = usize::try_from(raw_size).map_err(|_| pe_err("слишком большой файл"))?;
    if raw_ptr + raw_size > u32::MAX as u64 {
        return Err(pe_err("файл превысит 4 ГБ (PE32+ не поддерживает такой размер)"));
    }

    let mut out = Vec::with_capacity(raw_ptr_usize + raw_size_usize);
    out.extend_from_slice(exe);
    out.resize(raw_ptr_usize, 0);
    out.extend_from_slice(&resource_bytes);
    out.resize(raw_ptr_usize + raw_size_usize, 0);

    // --- заголовок новой секции -----------------------------------------
    let header = section_table + num_sections * 40;
    out[header..header + 8].copy_from_slice(b".rsrc2\0\0");
    out[header + 8..header + 12].copy_from_slice(&new_virtual_size.to_le_bytes());
    out[header + 12..header + 16].copy_from_slice(&new_rva.to_le_bytes());
    out[header + 16..header + 20].copy_from_slice(&(raw_size as u32).to_le_bytes());
    out[header + 20..header + 24].copy_from_slice(&(raw_ptr as u32).to_le_bytes());
    out[header + 24..header + 28].copy_from_slice(&0u32.to_le_bytes());
    out[header + 28..header + 32].copy_from_slice(&0u32.to_le_bytes());
    out[header + 32..header + 34].copy_from_slice(&0u16.to_le_bytes());
    out[header + 34..header + 36].copy_from_slice(&0u16.to_le_bytes());
    // IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ
    out[header + 36..header + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());

    // NumberOfSections
    out[coff + 2..coff + 4].copy_from_slice(&((num_sections + 1) as u16).to_le_bytes());

    // SizeOfImage = новое начало + выровненный виртуальный размер.
    let new_image_end = new_rva as u64
        + align_up_u64(resource_bytes.len() as u64, section_alignment as u64);
    let new_image_end = u32::try_from(new_image_end).map_err(|_| pe_err("образ PE слишком большой"))?;
    out[opt + 56..opt + 60].copy_from_slice(&new_image_end.to_le_bytes());

    // DataDirectory[RESOURCE] (индекс 2).
    out[dir_base + 16..dir_base + 20].copy_from_slice(&new_rva.to_le_bytes());
    out[dir_base + 20..dir_base + 24].copy_from_slice(&new_virtual_size.to_le_bytes());

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> ResDir {
        let group = build_group_icon(&[(16, vec![1, 2, 3, 4])], 1);
        ResDir {
            entries: vec![
                ResEntry {
                    name: ResName::Name("WEBIFY_MANIFEST".to_string()),
                    child: ResChild::Leaf(ResLeaf {
                        data: b"manifest".to_vec(),
                        codepage: 65001,
                        reserved: 0,
                    }),
                },
                ResEntry {
                    name: ResName::Id(RT_GROUP_ICON),
                    child: ResChild::Dir(ResDir {
                        entries: vec![ResEntry {
                            name: ResName::Id(101),
                            child: leaf_dir(ResLeaf {
                                data: group,
                                codepage: 0,
                                reserved: 0,
                            }),
                        }],
                        ..ResDir::default()
                    }),
                },
                ResEntry {
                    name: ResName::Id(RT_ICON),
                    child: ResChild::Dir(ResDir {
                        entries: vec![ResEntry {
                            name: ResName::Id(1),
                            child: leaf_dir(ResLeaf {
                                data: vec![9, 8, 7, 6, 5],
                                codepage: 0,
                                reserved: 0,
                            }),
                        }],
                        ..ResDir::default()
                    }),
                },
            ],
            ..ResDir::default()
        }
    }

    #[test]
    fn group_icon_layout() {
        let frames = vec![
            (16, vec![0u8; 10]),
            (256, vec![0u8; 20]),
        ];
        let bytes = build_group_icon(&frames, 1);
        assert_eq!(bytes.len(), 6 + 2 * 14);
        assert_eq!(&bytes[0..6], &[0, 0, 1, 0, 2, 0]);
        let first = &bytes[6..20];
        assert_eq!(first[0], 16);
        assert_eq!(first[1], 16);
        assert_eq!(&first[8..12], &10u32.to_le_bytes());
        assert_eq!(&first[12..14], &1u16.to_le_bytes());
        let second = &bytes[20..34];
        assert_eq!(second[0], 0); // 256 px кодируется нулём
        assert_eq!(&second[8..12], &20u32.to_le_bytes());
        assert_eq!(&second[12..14], &2u16.to_le_bytes());
    }

    #[test]
    fn tree_roundtrip() {
        let tree = sample_tree();
        let rva = 0x2000u32;
        let bytes = serialize_resources(&tree, rva).unwrap();
        let parsed = parse_resource_tree(&bytes, 0, rva).unwrap();

        // Строки имён идут после каталогов: у корня две записи (ID 3, 14)
        // и одна именованная, порядок: Name → Id → Id.
        assert_eq!(parsed.entries.len(), 3);
        assert_eq!(parsed.entries[0].name, ResName::Name("WEBIFY_MANIFEST".into()));
        assert_eq!(parsed.entries[1].name, ResName::Id(RT_ICON));
        assert_eq!(parsed.entries[2].name, ResName::Id(RT_GROUP_ICON));

        match &parsed.entries[0].child {
            ResChild::Leaf(leaf) => {
                assert_eq!(leaf.data, b"manifest");
                assert_eq!(leaf.codepage, 65001);
            }
            _ => panic!("ожидался лист"),
        }
        let icon_dir = match &parsed.entries[1].child {
            ResChild::Dir(dir) => dir,
            _ => panic!("ожидался каталог RT_ICON"),
        };
        assert_eq!(icon_dir.entries[0].name, ResName::Id(1));
        match &icon_dir.entries[0].child {
            ResChild::Dir(lang) => match &lang.entries[0].child {
                ResChild::Leaf(leaf) => assert_eq!(leaf.data, vec![9, 8, 7, 6, 5]),
                _ => panic!("ожидался лист кадра"),
            },
            _ => panic!("ожидался языковой каталог"),
        }
        // Размер секции кратен 4.
        assert_eq!(bytes.len() % 4, 0);
    }

    #[test]
    fn replaces_only_icon_types() {
        let old = sample_tree();
        let frames = vec![(16, vec![1u8; 4]), (32, vec![2u8; 4])];
        let tree = build_resource_tree(Some(old), &frames);
        // Имя группы (ID 101) сохранено, манифест на месте.
        let group = tree
            .entries
            .iter()
            .find(|e| e.name == ResName::Id(RT_GROUP_ICON))
            .unwrap();
        match &group.child {
            ResChild::Dir(dir) => assert_eq!(dir.entries[0].name, ResName::Id(101)),
            _ => panic!(),
        }
        let icon = tree
            .entries
            .iter()
            .find(|e| e.name == ResName::Id(RT_ICON))
            .unwrap();
        match &icon.child {
            ResChild::Dir(dir) => assert_eq!(dir.entries.len(), 2),
            _ => panic!(),
        }
        assert!(tree
            .entries
            .iter()
            .any(|e| e.name == ResName::Name("WEBIFY_MANIFEST".into())));
    }
}
