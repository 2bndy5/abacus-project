//! Identification, ZIP extraction, and opt-in download of official HP ROMs from hpcalc.org.

use super::{Hp, HpModel};
use saturnus_core::Model;

/// A known official ROM image hosted on hpcalc.org with HP's permission for emulator use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownRom {
    /// Lowercase hex SHA-256 of the uncompressed ROM image.
    pub sha256: &'static str,
    /// The models that run this ROM.
    pub models: &'static [HpModel],
    /// Short revision label shown in menus.
    pub revision: &'static str,
    /// File name inside the zip archive.
    pub file: &'static str,
    /// Exact uncompressed size in bytes.
    pub size: usize,
    /// Direct download URL of the zip on hpcalc.org.
    pub url: &'static str,
    /// Human-readable details page on hpcalc.org.
    pub page: &'static str,
}

/// Official ROMs available from hpcalc.org.
pub const KNOWN: [KnownRom; 6] = [
    KnownRom {
        sha256: "e5eb3af020e4910f35a7580a705cf0a46f3ba9d7ba5516582d98010c93af7c74",
        models: &[HpModel::Hp48sx],
        revision: "48SX J",
        file: "sxrom-j",
        size: 256 * 1024,
        url: "https://www.hpcalc.org/hp48/pc/emulators/sxrom-j.zip",
        page: "https://www.hpcalc.org/details/4371",
    },
    KnownRom {
        sha256: "de3a5a07b0f00640f4ba3599ea4092e9473113aad75c04bd03d3e37c059b5b33",
        models: &[HpModel::Hp48gx],
        revision: "48GX R",
        file: "gxrom-r",
        size: 512 * 1024,
        url: "https://www.hpcalc.org/hp48/pc/emulators/gxrom-r.zip",
        page: "https://www.hpcalc.org/details/4368",
    },
    KnownRom {
        sha256: "3c9f747f637757d3adc414ed14d7f3636033f34f0a72e6e453ee197987f16be7",
        models: &[HpModel::Hp38g],
        revision: "38G A1.67",
        file: "38G_A167.ROM",
        size: 512 * 1024,
        url: "https://www.hpcalc.org/hp38/pc/38grom.zip",
        page: "https://www.hpcalc.org/details/4775",
    },
    KnownRom {
        sha256: "b01c13e24a692f35e6087106d58ec205b4696d5b5e35d57f8f94015f8bb1f1ca",
        models: &[HpModel::Hp49g],
        revision: "49G 2.15",
        file: "rom.49g",
        size: 2 * 1024 * 1024,
        url: "https://www.hpcalc.org/hp49/pc/rom/hp4950emurom.zip",
        page: "https://www.hpcalc.org/details/6744",
    },
    KnownRom {
        sha256: "58c3de6b7fc75a0ba65fca7437c4d49d8f26ca9e334a57e4d3bc4f8fb2dc8c11",
        models: &[HpModel::Hp49g],
        revision: "49G 2.10",
        file: "rom.49g",
        size: 2 * 1024 * 1024,
        url: "https://www.hpcalc.org/hp49/pc/rom/hp4950v210.zip",
        page: "https://www.hpcalc.org/details/8888",
    },
    KnownRom {
        sha256: "69220f42d5e90dd8825e7d1596d9eaca490ee6a7a52a3b8b96469a5f3d3f627f",
        models: &[HpModel::Hp39g, HpModel::Hp40g],
        revision: "39G/40G",
        file: "rom.39g",
        size: 2 * 1024 * 1024,
        url: "https://www.hpcalc.org/hp39/pc/rom3940.zip",
        page: "https://www.hpcalc.org/details/6739",
    },
];

/// The official ROM entry to download for `model`.
pub fn known_for(model: HpModel) -> &'static KnownRom {
    KNOWN
        .iter()
        .find(|entry| entry.models.contains(&model))
        .unwrap_or(&KNOWN[1])
}

/// What a ROM file appears to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    /// Matches a known SHA-256 hash.
    Exact {
        /// The model(s) that run this ROM.
        models: &'static [HpModel],
        /// The revision name.
        revision: &'static str,
    },
    /// Unknown hash, but size and encoding match these model(s).
    Fits(Vec<HpModel>),
    /// Does not match any supported HP Saturn model.
    Unknown,
}

impl Identity {
    /// The models this ROM could run on.
    pub fn models(&self) -> &[HpModel] {
        match self {
            Self::Exact { models, .. } => models,
            Self::Fits(models) => models,
            Self::Unknown => &[],
        }
    }
}

/// Identifies a ROM image by SHA-256, falling back to size and nibble encoding.
pub fn identify(bytes: &[u8]) -> Identity {
    let hash = sha256_hex(bytes);
    if let Some(known) = KNOWN.iter().find(|known| known.sha256 == hash) {
        return Identity::Exact {
            models: known.models,
            revision: known.revision,
        };
    }
    const TWO_MB: usize = 2 * 1024 * 1024;
    let is_unpacked = || bytes.iter().all(|&byte| byte < 16);
    let unpacked_2mb = bytes.len() == TWO_MB && is_unpacked();
    let models: Vec<HpModel> = HpModel::ALL
        .into_iter()
        .filter(|model| model.core().accepts_rom_len(bytes.len()))
        .filter(|model| match model.core() {
            Model::Hp49g if bytes.len() == TWO_MB => !unpacked_2mb,
            Model::Hp49g => is_unpacked(),
            Model::Hp39g | Model::Hp40g if bytes.len() == TWO_MB => unpacked_2mb,
            _ => true,
        })
        .collect();
    if models.is_empty() {
        Identity::Unknown
    } else {
        Identity::Fits(models)
    }
}

/// If `bytes` looks like a ZIP archive, extracts either `preferred` (case-insensitive) or the
/// first entry that looks like a supported HP ROM. Otherwise returns `bytes` unchanged.
///
/// # Errors
///
/// A reason if the file is a ZIP archive that is corrupt, too large, or holds no matching ROM.
pub fn unpack_if_zip(bytes: Vec<u8>, preferred: Option<&str>) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Ok(bytes);
    }
    let entries = zip_entries(&bytes)?;
    if let Some(name) = preferred
        && let Some(entry) = entries.iter().find(|entry| {
            entry
                .name
                .rsplit('/')
                .next()
                .is_some_and(|base| base.eq_ignore_ascii_case(name))
        })
    {
        return extract_entry(&bytes, entry);
    }
    const MOST_WORK: usize = 32 << 20;
    const MOST_ENTRIES: usize = 256;
    let mut worked = 0usize;
    let mut checked = 0usize;
    for entry in &entries {
        if entry.name.ends_with('/') || entry.uncompressed == 0 || entry.uncompressed > Hp::MOST {
            continue;
        }
        checked += 1;
        if checked > MOST_ENTRIES {
            break;
        }
        if let Ok(data) = extract_entry(&bytes, entry) {
            worked = match worked.checked_add(data.len()) {
                Some(worked) if worked <= MOST_WORK => worked,
                _ => break,
            };
            if !matches!(identify(&data), Identity::Unknown) {
                return Ok(data);
            }
        }
    }
    Err("This zip file does not contain a supported HP ROM".into())
}

struct ZipEntry {
    name: String,
    method: u16,
    compressed: usize,
    uncompressed: usize,
    data_offset: usize,
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Reads the central directory of a ZIP archive.
fn zip_entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, String> {
    // End of Central Directory (EOCD) is at least 22 bytes, within the last 65557 bytes.
    let start = bytes.len().saturating_sub(22 + u16::MAX as usize);
    let eocd = (start..=bytes.len().saturating_sub(22))
        .rev()
        .find(|&pos| bytes.get(pos..pos + 4) == Some(b"PK\x05\x06"))
        .ok_or_else(|| "This zip file is damaged".to_string())?;
    let count = read_u16(bytes, eocd + 10).ok_or("This zip file is damaged")? as usize;
    let cd_offset = read_u32(bytes, eocd + 16).ok_or("This zip file is damaged")? as usize;
    let mut pos = cd_offset;
    let mut entries = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        if bytes.get(pos..pos.saturating_add(4)) != Some(b"PK\x01\x02") {
            return Err("This zip file is damaged".into());
        }
        let method = read_u16(bytes, pos + 10).ok_or("This zip file is damaged")?;
        let compressed = read_u32(bytes, pos + 20).ok_or("This zip file is damaged")? as usize;
        let uncompressed = read_u32(bytes, pos + 24).ok_or("This zip file is damaged")? as usize;
        let name_len = read_u16(bytes, pos + 28).ok_or("This zip file is damaged")? as usize;
        let extra_len = read_u16(bytes, pos + 30).ok_or("This zip file is damaged")? as usize;
        let comment_len = read_u16(bytes, pos + 32).ok_or("This zip file is damaged")? as usize;
        let local_offset = read_u32(bytes, pos + 42).ok_or("This zip file is damaged")? as usize;
        let name_end = pos
            .checked_add(46)
            .and_then(|start| start.checked_add(name_len))
            .ok_or("This zip file is damaged")?;
        let name_bytes = bytes
            .get(pos + 46..name_end)
            .ok_or("This zip file is damaged")?;
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        // Resolve actual data offset from the local file header.
        if bytes.get(local_offset..local_offset.saturating_add(4)) != Some(b"PK\x03\x04") {
            return Err("This zip file is damaged".into());
        }
        let local_name =
            read_u16(bytes, local_offset + 26).ok_or("This zip file is damaged")? as usize;
        let local_extra =
            read_u16(bytes, local_offset + 28).ok_or("This zip file is damaged")? as usize;
        let data_offset = local_offset
            .checked_add(30)
            .and_then(|at| at.checked_add(local_name))
            .and_then(|at| at.checked_add(local_extra))
            .ok_or("This zip file is damaged")?;
        entries.push(ZipEntry {
            name,
            method,
            compressed,
            uncompressed,
            data_offset,
        });
        pos = name_end
            .checked_add(extra_len)
            .and_then(|at| at.checked_add(comment_len))
            .ok_or("This zip file is damaged")?;
    }
    Ok(entries)
}

fn extract_entry(bytes: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, String> {
    if entry.uncompressed > Hp::MOST {
        return Err(Hp::TOO_LARGE.into());
    }
    let end = entry
        .data_offset
        .checked_add(entry.compressed)
        .ok_or("This zip file is damaged")?;
    let payload = bytes
        .get(entry.data_offset..end)
        .ok_or("This zip file is damaged")?;
    match entry.method {
        0 => Ok(payload.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(payload, Hp::MOST)
            .map_err(|_| "Could not unpack this zip file".to_string()),
        _ => Err("This zip file uses an unsupported compression method".into()),
    }
}

/// Computes the lowercase hex SHA-256 digest of `data` (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (slot, chunk) in w.iter_mut().take(16).zip(block.as_chunks::<4>().0) {
            *slot = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h = [
            h[0].wrapping_add(a),
            h[1].wrapping_add(b),
            h[2].wrapping_add(c),
            h[3].wrapping_add(d),
            h[4].wrapping_add(e),
            h[5].wrapping_add(f),
            h[6].wrapping_add(g),
            h[7].wrapping_add(hh),
        ];
    }
    let mut out = String::with_capacity(64);
    for word in h {
        for byte in word.to_be_bytes() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

/// Downloads and verifies the official ROM zip for `model` from hpcalc.org.
///
/// # Errors
///
/// A reason for the owner if downloading, unpacking, or verification fails.
#[cfg(not(target_arch = "wasm32"))]
pub fn download(model: HpModel) -> Result<Vec<u8>, String> {
    use std::io::Read;
    use std::sync::Arc;
    use std::time::Duration;
    use ureq::Agent;
    use ureq::tls::{RootCerts, TlsConfig};

    let known = known_for(model);
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(provider);
    let agent = Agent::config_builder()
        .tls_config(tls.build())
        .https_only(true)
        .max_redirects(2)
        .user_agent("")
        .timeout_global(Some(Duration::from_secs(30)));
    let mut answer = Agent::from(agent.build())
        .get(known.url)
        .call()
        .map_err(|error| format!("Could not download the {} ROM: {error}", model.title()))?;
    if answer.status() != 200 {
        return Err(format!(
            "Could not download the {} ROM (HTTP {})",
            model.title(),
            answer.status()
        ));
    }
    let mut zip_bytes = Vec::new();
    answer
        .body_mut()
        .with_config()
        .limit(Hp::MOST as u64 + 1)
        .reader()
        .read_to_end(&mut zip_bytes)
        .map_err(|error| format!("Could not read the downloaded file: {error}"))?;
    if zip_bytes.len() > Hp::MOST {
        return Err(Hp::TOO_LARGE.into());
    }
    let rom = unpack_if_zip(zip_bytes, Some(known.file))?;
    if rom.len() != known.size {
        return Err(format!(
            "The downloaded {} ROM has an unexpected size",
            model.title()
        ));
    }
    if sha256_hex(&rom) != known.sha256 {
        return Err(format!(
            "The downloaded {} ROM failed verification",
            model.title()
        ));
    }
    Ok(rom)
}
