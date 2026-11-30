use serde::{Deserialize, Serialize};

pub const DEX_HEADER_SIZE: usize = 0x70;
const ENDIAN_CONSTANT: u32 = 0x1234_5678;
const REVERSE_ENDIAN_CONSTANT: u32 = 0x7856_3412;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DexHeader {
    pub version: String,
    pub file_size: u32,
    pub class_defs: u32,
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

pub fn parse_header(bytes: &[u8]) -> Result<DexHeader, String> {
    if bytes.len() < DEX_HEADER_SIZE {
        return Err(format!(
            "file is {} bytes, shorter than the {DEX_HEADER_SIZE}-byte DEX header",
            bytes.len()
        ));
    }
    let version = &bytes[4..7];
    if &bytes[0..4] != b"dex\n" || bytes[7] != 0 || !version.iter().all(u8::is_ascii_digit) {
        return Err("missing the `dex\\n0NN\\0` magic".into());
    }
    match read_u32(bytes, 0x28) {
        ENDIAN_CONSTANT => {}
        REVERSE_ENDIAN_CONSTANT => return Err("big-endian DEX files are not supported".into()),
        other => return Err(format!("unknown endian tag 0x{other:08x}")),
    }
    let header_size = read_u32(bytes, 0x24);
    if (header_size as usize) < DEX_HEADER_SIZE {
        return Err(format!("header size {header_size} is too small"));
    }
    Ok(DexHeader {
        version: String::from_utf8_lossy(version).into_owned(),
        file_size: read_u32(bytes, 0x20),
        class_defs: read_u32(bytes, 0x60),
    })
}

#[cfg(test)]
pub(crate) fn synthetic_header(version: &str, class_defs: u32, file_size: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; DEX_HEADER_SIZE];
    bytes[0..4].copy_from_slice(b"dex\n");
    bytes[4..7].copy_from_slice(version.as_bytes());
    bytes[0x20..0x24].copy_from_slice(&file_size.to_le_bytes());
    bytes[0x24..0x28].copy_from_slice(&(DEX_HEADER_SIZE as u32).to_le_bytes());
    bytes[0x28..0x2c].copy_from_slice(&ENDIAN_CONSTANT.to_le_bytes());
    bytes[0x60..0x64].copy_from_slice(&class_defs.to_le_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_size_and_class_count() {
        let header = parse_header(&synthetic_header("035", 42, 4096)).unwrap();
        assert_eq!(
            header,
            DexHeader {
                version: "035".into(),
                file_size: 4096,
                class_defs: 42
            }
        );
    }

    #[test]
    fn rejects_bad_magic_truncation_and_endianness() {
        let mut bad_magic = synthetic_header("035", 1, 112);
        bad_magic[0] = b'x';
        assert!(parse_header(&bad_magic).unwrap_err().contains("magic"));

        assert!(parse_header(&synthetic_header("039", 1, 112)[..40])
            .unwrap_err()
            .contains("shorter"));

        let mut big_endian = synthetic_header("035", 1, 112);
        big_endian[0x28..0x2c].copy_from_slice(&REVERSE_ENDIAN_CONSTANT.to_le_bytes());
        assert!(parse_header(&big_endian)
            .unwrap_err()
            .contains("big-endian"));
    }
}
