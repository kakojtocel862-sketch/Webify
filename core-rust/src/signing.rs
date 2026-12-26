//! Подпись APK по схеме APK Signature Scheme v2 (ECDSA P-256 / SHA-256).
//!
//! Android 11+ (API 30+) отказывается устанавливать APK без подписи v2+,
//! поэтому `webify-core` пересобирает блок подписи сам, без apksigner и
//! JDK. Ключ ECDSA P-256 создаётся один раз и хранится в
//! `<output_dir>/.webify/keys/<package_id>.p8` (+ `.crt.der`): обновления
//! приложения, собранные в том же каталоге, подписываются тем же
//! сертификатом и ставятся поверх старой версии.
//!
//! Формат блока (сверено с AOSP `V2SchemeSigner` / `ApkSigningBlockUtils`):
//!
//! ```text
//! value        = lp( lp(signer) )
//! signer       = lp(signed_data) || lp(signatures) || lp(spki)
//! signed_data  = lp(digests) || lp(certs) || lp(attrs) || lp(empty)
//! digests      = [ u32(40) | u32(0x0201) | u32(32) | sha256_chunked ]
//! certs        = lp(cert_der)
//! signatures   = [ u32(8+sig.len) | u32(0x0201) | u32(sig.len) | sig ]
//! ```
//!
//! Хэш содержимого (`CHUNKED_SHA256`) считается по трём секциям
//! `[содержимое ZIP до CD] [central directory] [EOCD с cd_offset = старому]`.

use std::fs;
use std::path::{Path, PathBuf};

use rcgen::{
    CertificateParams, DistinguishedName, DnType, IsCa, KeyPair, KeyUsagePurpose, PublicKeyData,
    SerialNumber, SigningKey, PKCS_ECDSA_P256_SHA256,
};
use sha2::{Digest, Sha256};

use crate::config::random_bytes;
use crate::error::{Result, WebifyError};

/// Сигнатура EOCD (`PK\x05\x06`).
pub const EOCD_MAGIC: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
/// Магический хвост APK Signing Block.
pub const APK_SIG_BLOCK_MAGIC: &[u8; 16] = b"APK Sig Block 42";
/// ID блока APK Signature Scheme v2.
pub const V2_BLOCK_ID: u32 = 0x7109_871a;
/// ID пары-паддинга (из AOSP: «verity padding»).
pub const VERITY_PADDING_BLOCK_ID: u32 = 0x4272_6577;
/// Алгоритм подписи: ECDSA с SHA-256.
pub const SIG_ECDSA_SHA256: u32 = 0x0201;

const CHUNK_SIZE: usize = 1024 * 1024;
const SIGNING_BLOCK_ALIGN: usize = 4096;
const MIN_PADDING_PAIR: usize = 12;
const EOCD_MIN_LEN: usize = 22;

/// Ключ и самоподписанный сертификат для сборки APK.
pub struct SigningIdentity {
    pub key_pair: KeyPair,
    pub cert_der: Vec<u8>,
}

/// Каталог с ключами подписи внутри выходной папки.
pub fn key_store_dir(output_dir: &Path) -> PathBuf {
    output_dir.join(".webify").join("keys")
}

/// Загружает сохранённую пару «ключ + сертификат» из
/// `<output_dir>/.webify/keys/` или создаёт новую при первом запуске.
///
/// Ключ и сертификат всегда рассматриваются как единая пара:
/// * если оба файла на месте и читаются — они переиспользуются без
///   изменений (повторная сборка того же проекта подписывается тем же
///   сертификатом и ставится поверх старой версии);
/// * если ключа или сертификата нет (либо файл повреждён) — генерируется
///   новая случайная пара: свой ECDSA P-256 ключ, свой самоподписанный
///   сертификат со случайным серийным номером и Subject с `CN=<package_id>`.
///
/// Разные package_id хранятся в разных файлах (`<package_id>.p8`), поэтому
/// у каждого нового приложения собственный ключ подписи.
pub fn load_or_create_identity(
    output_dir: &Path,
    package_id: &str,
    _app_name: &str,
) -> Result<SigningIdentity> {
    let dir = key_store_dir(output_dir);
    fs::create_dir_all(&dir).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать каталог ключей подписи «{}»: {err}",
            dir.display()
        ))
    })?;

    let stem = file_stem(package_id);
    let key_path = dir.join(format!("{stem}.p8"));
    let cert_path = dir.join(format!("{stem}.crt.der"));

    // Полная сохранённая пара: ключ читается как PKCS#8, сертификат непустой.
    let loaded_key = fs::read(&key_path)
        .ok()
        .and_then(|der| KeyPair::try_from(der.as_slice()).ok());
    let loaded_cert = fs::read(&cert_path).ok().filter(|bytes| !bytes.is_empty());
    if let (Some(key_pair), Some(cert_der)) = (loaded_key, loaded_cert) {
        return Ok(SigningIdentity { key_pair, cert_der });
    }

    // Пары нет или она неполная/повреждена — создаём новую целиком.
    let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|err| {
        WebifyError::build(format!("Не удалось сгенерировать ключ подписи: {err}"))
    })?;
    let cert_der = make_self_signed_cert(&key_pair, package_id)?;
    write_private_file(&key_path, &key_pair.serialize_der())?;
    fs::write(&cert_path, &cert_der).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось сохранить сертификат подписи «{}»: {err}",
            cert_path.display()
        ))
    })?;

    Ok(SigningIdentity { key_pair, cert_der })
}

/// Имя файла ключа без расширения: только `[A-Za-z0-9._-]`.
pub fn file_stem(package_id: &str) -> String {
    let cleaned: String = package_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "app".to_string()
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось сохранить ключ подписи «{}»: {err}",
            path.display()
        ))
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Случайный положительный серийный номер сертификата (120 бит).
///
/// Старший байт обнуляем, чтобы DER-INTEGER гарантированно был
/// положительным, и не даём номеру стать нулём.
fn random_serial_number() -> SerialNumber {
    let mut bytes = random_bytes(16);
    bytes[0] &= 0x7f;
    if bytes[0] == 0 {
        bytes[0] = 0x01;
    }
    SerialNumber::from_slice(&bytes)
}

/// Самоподписанный сертификат для APK-подписи.
///
/// Subject уникален для каждого package_id: `CN=<package_id>`,
/// `O=Webify`, `OU=Webify self-signed APK signing`. Серийный номер
/// случайный, поэтому даже теоретически совпадающие сертификаты
/// различаются.
fn make_self_signed_cert(key_pair: &KeyPair, package_id: &str) -> Result<Vec<u8>> {
    let mut params = CertificateParams::new(Vec::<String>::new()).map_err(|err| {
        WebifyError::build(format!("Не удалось подготовить сертификат подписи: {err}"))
    })?;

    let common_name: String = package_id
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    let common_name = if common_name.is_empty() {
        crate::config::DEFAULT_PACKAGE_ID.to_string()
    } else {
        common_name
    };
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, common_name);
    dn.push(DnType::OrganizationName, "Webify");
    dn.push(DnType::OrganizationalUnitName, "Webify self-signed APK signing");
    params.distinguished_name = dn;
    params.serial_number = Some(random_serial_number());
    params.not_before = rcgen::date_time_ymd(2020, 1, 1);
    params.not_after = rcgen::date_time_ymd(2099, 12, 31);
    params.is_ca = IsCa::NoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];

    let cert = params.self_signed(key_pair).map_err(|err| {
        WebifyError::build(format!("Не удалось выпустить сертификат подписи: {err}"))
    })?;
    Ok(cert.der().as_ref().to_vec())
}

/// Подписывает уже собранный (неподписанный) APK и возвращает новый файл.
///
/// Если APK уже содержал блок подписи, он вырезается и заменяется новым.
pub fn sign_apk_v2(apk: &[u8], identity: &SigningIdentity) -> Result<Vec<u8>> {
    if identity.cert_der.is_empty() {
        return Err(WebifyError::build("Пустой сертификат подписи APK"));
    }

    let eocd_pos = find_eocd(apk).ok_or_else(|| {
        WebifyError::build("Не найден EOCD (конец центрального каталога) в APK")
    })?;

    let cd_size = le_u32(apk, eocd_pos + 12) as usize;
    let cd_offset = le_u32(apk, eocd_pos + 16) as usize;
    if cd_offset > eocd_pos || cd_size > eocd_pos - cd_offset {
        return Err(WebifyError::build(
            "Повреждён ZIP: центральный каталог выходит за пределы файла",
        ));
    }
    if cd_offset > u32::MAX as usize || eocd_pos > u32::MAX as usize {
        return Err(WebifyError::build(
            "APK больше 4 ГБ — ZIP64-подпись не поддерживается",
        ));
    }

    // Если в файле уже есть APK Signing Block, он лежит прямо перед CD.
    let mut entries_end = cd_offset;
    if cd_offset >= 32 && &apk[cd_offset - 16..cd_offset] == APK_SIG_BLOCK_MAGIC {
        let footer = u64::from_le_bytes(
            apk[cd_offset - 24..cd_offset - 16]
                .try_into()
                .map_err(|_| WebifyError::build("Повреждён блок подписи APK"))?,
        );
        let total = usize::try_from(footer)
            .ok()
            .and_then(|v| v.checked_add(8))
            .filter(|&v| v >= 32 && v <= cd_offset)
            .ok_or_else(|| WebifyError::build("Повреждён размер блока подписи APK"))?;
        let block_start = cd_offset - total;
        let header = u64::from_le_bytes(
            apk[block_start..block_start + 8]
                .try_into()
                .map_err(|_| WebifyError::build("Повреждён блок подписи APK"))?,
        );
        if header != footer {
            return Err(WebifyError::build(
                "Повреждён блок подписи APK: размеры в начале и конце не совпадают",
            ));
        }
        entries_end = block_start;
    }

    // EOCD для подсчёта дайджеста: cd_offset = начало центрального каталога
    // (то есть там, где он лежал до вставки блока подписи).
    let mut eocd_for_digest = apk[eocd_pos..].to_vec();
    eocd_for_digest[16..20].copy_from_slice(&(entries_end as u32).to_le_bytes());

    let sections: [&[u8]; 3] = [
        &apk[..entries_end],
        &apk[cd_offset..cd_offset + cd_size],
        &eocd_for_digest,
    ];
    let digest = chunked_sha256(&sections);

    // --- signed data -----------------------------------------------------
    // Запись дайджеста: u32(8 + 32) | u32(algId) | u32(32) | digest.
    let mut digests = Vec::with_capacity(44);
    digests.extend_from_slice(&40u32.to_le_bytes());
    digests.extend_from_slice(&SIG_ECDSA_SHA256.to_le_bytes());
    digests.extend_from_slice(&32u32.to_le_bytes());
    digests.extend_from_slice(&digest);

    let mut certs_seq = Vec::with_capacity(4 + identity.cert_der.len());
    push_lp(&mut certs_seq, &identity.cert_der)?;

    let mut signed_data = Vec::new();
    push_lp(&mut signed_data, &digests)?;
    push_lp(&mut signed_data, &certs_seq)?;
    push_lp(&mut signed_data, &[])?;
    push_lp(&mut signed_data, &[])?;

    // --- подпись ---------------------------------------------------------
    let signature = identity.key_pair.sign(&signed_data).map_err(|err| {
        WebifyError::build(format!("Не удалось подписать APK-манифест: {err}"))
    })?;
    let mut signatures = Vec::with_capacity(12 + signature.len());
    signatures.extend_from_slice(&((8 + signature.len()) as u32).to_le_bytes());
    signatures.extend_from_slice(&SIG_ECDSA_SHA256.to_le_bytes());
    signatures.extend_from_slice(&(signature.len() as u32).to_le_bytes());
    signatures.extend_from_slice(&signature);

    let spki = identity.key_pair.subject_public_key_info();

    let mut signer = Vec::new();
    push_lp(&mut signer, &signed_data)?;
    push_lp(&mut signer, &signatures)?;
    push_lp(&mut signer, &spki)?;

    let mut signers_seq = Vec::new();
    push_lp(&mut signers_seq, &signer)?;

    let mut value = Vec::new();
    push_lp(&mut value, &signers_seq)?;

    // --- APK Signing Block ----------------------------------------------
    let mut pairs = Vec::new();
    pairs.extend_from_slice(&(4u64 + value.len() as u64).to_le_bytes());
    pairs.extend_from_slice(&V2_BLOCK_ID.to_le_bytes());
    pairs.extend_from_slice(&value);

    let base_len = 8 + pairs.len() + 8 + 16;
    let mut total = base_len;
    let mut padding_pair: Vec<u8> = Vec::new();
    if base_len % SIGNING_BLOCK_ALIGN != 0 {
        let mut padding = SIGNING_BLOCK_ALIGN - (base_len % SIGNING_BLOCK_ALIGN);
        if padding < MIN_PADDING_PAIR {
            padding += SIGNING_BLOCK_ALIGN;
        }
        padding_pair.extend_from_slice(&((padding - 8) as u64).to_le_bytes());
        padding_pair.extend_from_slice(&VERITY_PADDING_BLOCK_ID.to_le_bytes());
        padding_pair.resize(padding, 0);
        total += padding;
    }
    debug_assert_eq!(total % SIGNING_BLOCK_ALIGN, 0);
    // Размер блока кратен 4096; заголовок блока — u64(total - 8).
    let size_field = (total - 8) as u64;

    let mut out =
        Vec::with_capacity(entries_end + total + cd_size + eocd_for_digest.len());
    out.extend_from_slice(&apk[..entries_end]);
    out.extend_from_slice(&size_field.to_le_bytes());
    out.extend_from_slice(&pairs);
    out.extend_from_slice(&padding_pair);
    out.extend_from_slice(&size_field.to_le_bytes());
    out.extend_from_slice(APK_SIG_BLOCK_MAGIC);
    debug_assert_eq!(out.len(), entries_end + total);

    out.extend_from_slice(&apk[cd_offset..cd_offset + cd_size]);
    let new_cd_offset = entries_end + total;
    let mut final_eocd = apk[eocd_pos..].to_vec();
    final_eocd[16..20].copy_from_slice(&(new_cd_offset as u32).to_le_bytes());
    out.extend_from_slice(&final_eocd);

    Ok(out)
}

/// `CHUNKED_SHA256` по секциям APK (см. `ApkSigningBlockUtils`).
pub fn chunked_sha256(sections: &[&[u8]]) -> Vec<u8> {
    let mut chunk_digests: Vec<[u8; 32]> = Vec::new();
    for section in sections {
        for chunk in section.chunks(CHUNK_SIZE) {
            let mut hasher = Sha256::new();
            hasher.update([0xa5u8]);
            hasher.update((chunk.len() as u32).to_le_bytes());
            hasher.update(chunk);
            let digest = hasher.finalize();
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&digest);
            chunk_digests.push(arr);
        }
    }

    let mut top = Sha256::new();
    top.update([0x5au8]);
    top.update((chunk_digests.len() as u32).to_le_bytes());
    for digest in &chunk_digests {
        top.update(digest);
    }
    top.finalize().to_vec()
}

fn push_lp(out: &mut Vec<u8>, data: &[u8]) -> Result<()> {
    let len = u32::try_from(data.len())
        .map_err(|_| WebifyError::build("Слишком большой блок подписи APK"))?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(data);
    Ok(())
}

fn le_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]])
}

/// Ищет EOCD с конца файла (комментарий ZIP учитывается).
pub fn find_eocd(apk: &[u8]) -> Option<usize> {
    if apk.len() < EOCD_MIN_LEN {
        return None;
    }
    let min_pos = apk.len().saturating_sub(EOCD_MIN_LEN + u16::MAX as usize);
    let mut pos = apk.len() - EOCD_MIN_LEN;
    loop {
        if apk[pos..pos + 4] == EOCD_MAGIC {
            let comment_len = u16::from_le_bytes([apk[pos + 20], apk[pos + 21]]) as usize;
            if pos + EOCD_MIN_LEN + comment_len == apk.len() {
                return Some(pos);
            }
        }
        if pos == min_pos {
            return None;
        }
        pos -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_apk() -> Vec<u8> {
        let entries = b"PK\x03\x04some compressed entries";
        let central = b"PK\x01\x02central directory bytes";
        let cd_offset = entries.len() as u32;
        let cd_size = central.len() as u32;
        let mut out = Vec::new();
        out.extend_from_slice(entries);
        out.extend_from_slice(central);
        // EOCD
        out.extend_from_slice(&EOCD_MAGIC);
        out.extend_from_slice(&0u16.to_le_bytes()); // disk
        out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
        out.extend_from_slice(&1u16.to_le_bytes()); // entries on disk
        out.extend_from_slice(&1u16.to_le_bytes()); // entries total
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }

    const FAKE_ENTRIES: &[u8] = b"PK\x03\x04some compressed entries";
    const FAKE_CENTRAL: &[u8] = b"PK\x01\x02central directory bytes";

    #[test]
    fn signs_apk_and_aligns_block() {
        let entries_len = FAKE_ENTRIES.len();
        let cd_len = FAKE_CENTRAL.len();
        let apk = fake_apk();
        let tmp = std::env::temp_dir().join(format!(
            "webify-signing-test-{}",
            std::process::id()
        ));
        let identity = load_or_create_identity(&tmp, "org.webify.test", "Тест").unwrap();
        let signed = sign_apk_v2(&apk, &identity).unwrap();
        let _ = fs::remove_dir_all(&tmp);

        let eocd_pos = find_eocd(&signed).unwrap();
        let new_cd_offset = le_u32(&signed, eocd_pos + 16) as usize;
        let cd_size = le_u32(&signed, eocd_pos + 12) as usize;
        assert_eq!(cd_size, cd_len);
        assert_eq!(&signed[new_cd_offset..new_cd_offset + cd_len], &apk[entries_len..entries_len + cd_len]);

        let block_len = new_cd_offset - entries_len;
        assert_eq!(block_len % 4096, 0);
        assert_eq!(&signed[..entries_len], FAKE_ENTRIES);
        assert_eq!(&signed[new_cd_offset - 16..new_cd_offset], APK_SIG_BLOCK_MAGIC);
        let size_field = u64::from_le_bytes(
            signed[entries_len..entries_len + 8].try_into().unwrap(),
        );
        assert_eq!(size_field as usize, block_len - 8);

        // Разбираем пару v2 внутри блока.
        let mut pos = entries_len + 8;
        let pair_len = u64::from_le_bytes(signed[pos..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        let id = le_u32(&signed, pos);
        pos += 4;
        assert_eq!(id, V2_BLOCK_ID);
        let value = &signed[pos..pos + pair_len - 4];
        // value = lp(lp(signer))
        let (signers, _) = take_lp(value).unwrap();
        let (signer, _) = take_lp(signers).unwrap();
        let (signed_data, rest) = take_lp(signer).unwrap();
        let (signatures, rest) = take_lp(rest).unwrap();
        let (spki, rest) = take_lp(rest).unwrap();
        assert!(rest.is_empty());
        assert!(!spki.is_empty());

        // signed_data: digests | certs | attrs | empty
        let (digests, rest) = take_lp(signed_data).unwrap();
        let (certs, rest) = take_lp(rest).unwrap();
        let (attrs, rest) = take_lp(rest).unwrap();
        let (trailing, rest2) = take_lp(rest).unwrap();
        assert!(rest2.is_empty());
        assert!(attrs.is_empty() && trailing.is_empty());
        assert_eq!(take_lp(certs).unwrap().0, &identity.cert_der[..]);
        assert_eq!(digests.len(), 44);
        assert_eq!(le_u32(digests, 0), 40);
        assert_eq!(le_u32(digests, 4), SIG_ECDSA_SHA256);
        assert_eq!(le_u32(digests, 8), 32);

        // Запись подписи: u32(8 + len) | alg | u32(len) | sig.
        assert_eq!(le_u32(signatures, 4), SIG_ECDSA_SHA256);
        let sig_len = le_u32(signatures, 8) as usize;
        assert_eq!(le_u32(signatures, 0) as usize, 8 + sig_len);
        assert_eq!(signatures.len(), 12 + sig_len);
    }

    fn take_lp(data: &[u8]) -> Option<(&[u8], &[u8])> {
        if data.len() < 4 {
            return None;
        }
        let len = le_u32(data, 0) as usize;
        let end = 4usize.checked_add(len)?;
        if end > data.len() {
            return None;
        }
        Some((&data[4..end], &data[end..]))
    }

    fn unique_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "webify-signing-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Минимальный разбор DER: читает TLV и возвращает (тег, значение).
    fn read_tlv<'a>(data: &'a [u8], pos: &mut usize) -> Option<(u8, &'a [u8])> {
        let tag = *data.get(*pos)?;
        *pos += 1;
        let first = *data.get(*pos)?;
        *pos += 1;
        let len = if first & 0x80 == 0 {
            first as usize
        } else {
            let n = (first & 0x7f) as usize;
            if n == 0 || n > 4 {
                return None;
            }
            let mut value = 0usize;
            for _ in 0..n {
                value = (value << 8) | *data.get(*pos)? as usize;
                *pos += 1;
            }
            value
        };
        let end = pos.checked_add(len)?;
        let slice = data.get(*pos..end)?;
        *pos = end;
        Some((tag, slice))
    }

    /// Серийный номер из TBSCertificate (Certificate → TBSCertificate → [0] → INTEGER).
    fn cert_serial(cert_der: &[u8]) -> Vec<u8> {
        let mut pos = 0;
        let (tag, cert) = read_tlv(cert_der, &mut pos).unwrap();
        assert_eq!(tag, 0x30);
        let mut pos = 0;
        let (tag, tbs) = read_tlv(cert, &mut pos).unwrap();
        assert_eq!(tag, 0x30);
        let mut pos = 0;
        let (mut tag, mut value) = read_tlv(tbs, &mut pos).unwrap();
        if tag == 0xa0 {
            // version [0] EXPLICIT — пропускаем, дальше serialNumber.
            let next = read_tlv(tbs, &mut pos).unwrap();
            tag = next.0;
            value = next.1;
        }
        assert_eq!(tag, 0x02, "ожидался INTEGER serialNumber");
        value.to_vec()
    }

    fn key_bytes(identity: &SigningIdentity) -> Vec<u8> {
        identity.key_pair.serialize_der()
    }

    #[test]
    fn different_package_ids_get_unique_key_cert_and_serial() {
        let tmp = unique_dir("unique");
        let a = load_or_create_identity(&tmp, "org.webify.alpha.k3f9q2", "Одно имя").unwrap();
        let b = load_or_create_identity(&tmp, "org.webify.beta.p7m2x4", "Одно имя").unwrap();

        // Разные ключи.
        assert_ne!(key_bytes(&a), key_bytes(&b));
        // Разные сертификаты и разные серийные номера.
        assert_ne!(a.cert_der, b.cert_der);
        let serial_a = cert_serial(&a.cert_der);
        let serial_b = cert_serial(&b.cert_der);
        assert_ne!(serial_a, serial_b);
        assert!(!serial_a.is_empty() && serial_a.len() <= 16);
        assert_eq!(serial_a[0] & 0x80, 0, "серийный номер должен быть положительным");
        // Subject содержит CN=<package_id>.
        assert!(a
            .cert_der
            .windows("org.webify.alpha.k3f9q2".len())
            .any(|w| w == b"org.webify.alpha.k3f9q2"));
        assert!(b
            .cert_der
            .windows("org.webify.beta.p7m2x4".len())
            .any(|w| w == b"org.webify.beta.p7m2x4"));
        // Каждый package id лежит в своём файле .webify/keys/<package_id>.p8.
        assert!(key_store_dir(&tmp)
            .join(format!("{}.p8", file_stem("org.webify.alpha.k3f9q2")))
            .is_file());
        assert!(key_store_dir(&tmp)
            .join(format!("{}.p8", file_stem("org.webify.beta.p7m2x4")))
            .is_file());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn rebuild_reuses_saved_key_and_certificate() {
        let tmp = unique_dir("reuse");
        let package = "org.webify.reuse.ab12cd";
        let first = load_or_create_identity(&tmp, package, "Приложение").unwrap();
        let key_path = key_store_dir(&tmp).join(format!("{}.p8", file_stem(package)));
        let cert_path = key_store_dir(&tmp).join(format!("{}.crt.der", file_stem(package)));
        assert!(key_path.is_file());
        assert!(cert_path.is_file());
        let first_serial = cert_serial(&first.cert_der);

        // Повторная сборка: те же байты ключа и сертификата, тот же серийник.
        let second = load_or_create_identity(&tmp, package, "Приложение").unwrap();
        assert_eq!(key_bytes(&first), key_bytes(&second));
        assert_eq!(first.cert_der, second.cert_der);
        assert_eq!(first_serial, cert_serial(&second.cert_der));
        assert_eq!(fs::read(&key_path).unwrap(), key_bytes(&first));
        assert_eq!(fs::read(&cert_path).unwrap(), first.cert_der);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn incomplete_key_pair_is_regenerated_consistently() {
        let tmp = unique_dir("incomplete");
        let package = "org.webify.incomplete.z9y8x7";
        let first = load_or_create_identity(&tmp, package, "Приложение").unwrap();
        let key_path = key_store_dir(&tmp).join(format!("{}.p8", file_stem(package)));
        let cert_path = key_store_dir(&tmp).join(format!("{}.crt.der", file_stem(package)));

        // Сертификат пропал: новая согласованная пара (ключ тоже новый),
        // иначе Android увидел бы другого подписанта.
        fs::remove_file(&cert_path).unwrap();
        let after_missing_cert = load_or_create_identity(&tmp, package, "Приложение").unwrap();
        assert_ne!(key_bytes(&first), key_bytes(&after_missing_cert));
        assert_ne!(first.cert_der, after_missing_cert.cert_der);
        assert!(cert_path.is_file());
        // Новая пара сохранена и переиспользуется.
        let repeated = load_or_create_identity(&tmp, package, "Приложение").unwrap();
        assert_eq!(key_bytes(&after_missing_cert), key_bytes(&repeated));
        assert_eq!(after_missing_cert.cert_der, repeated.cert_der);

        // Ключ пропал, сертификат остался: снова новая пара, старый
        // сертификат не переиспользуется.
        fs::remove_file(&key_path).unwrap();
        let after_missing_key = load_or_create_identity(&tmp, package, "Приложение").unwrap();
        assert_ne!(key_bytes(&after_missing_cert), key_bytes(&after_missing_key));
        assert_ne!(after_missing_cert.cert_der, after_missing_key.cert_der);
        assert_eq!(fs::read(&cert_path).unwrap(), after_missing_key.cert_der);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn chunked_digest_changes_with_content() {
        let a = chunked_sha256(&[b"hello", b"world"]);
        let b = chunked_sha256(&[b"hello", b"worlx"]);
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        // Пустые секции не добавляют чанков: [a, "", b] == [a, b].
        assert_eq!(chunked_sha256(&[b"a", b"", b"b"]), chunked_sha256(&[b"a", b"b"]));
    }
}
