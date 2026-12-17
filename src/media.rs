use std::{fs::File, io::Read, path::Path};
use windows::{
    Win32::Media::MediaFoundation::*,
    core::{HSTRING, Result as WinResult},
};

// Restrict imports to standalone ISO base media files with an MP4-compatible brand.
fn mp4_header(bytes: &[u8]) -> bool {
    if bytes.len() < 16 || &bytes[4..8] != b"ftyp" {
        return false;
    }
    let size = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
    if size < 16 || size > bytes.len() || size % 4 != 0 {
        return false;
    }
    let supported = |brand: &[u8]| {
        matches!(
            brand,
            b"isom" | b"iso2" | b"mp41" | b"mp42" | b"avc1" | b"M4V "
        )
    };
    supported(&bytes[8..12]) || bytes[16..size].chunks_exact(4).any(supported)
}

pub fn open_local(path: &Path) -> Result<(File, HSTRING), Box<dyn std::error::Error>> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Component, Prefix};
    let path = path.canonicalize()?;
    let local_drive = matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)));
    if !local_drive
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
    {
        return Err("Escolha um arquivo .mp4 em uma unidade local.".into());
    }
    let file = File::options().read(true).share_mode(1).open(&path)?;
    if !file.metadata()?.is_file() {
        return Err("Selecione um arquivo regular.".into());
    }
    let mut header = Vec::new();
    (&file).take(4096).read_to_end(&mut header)?;
    if !mp4_header(&header) {
        return Err("Cabeçalho MP4 incompatível.".into());
    }
    // Media Foundation expects a conventional DOS path for local playback.
    let wide: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).collect();
    let name = HSTRING::from_wide(wide.strip_prefix(&[92, 92, 63, 92]).unwrap_or(&wide));
    Ok((file, name))
}

pub fn validate_video(path: &HSTRING) -> WinResult<bool> {
    unsafe {
        let reader = MFCreateSourceReaderFromURL(path, None)?;
        let format = reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0)?;
        let size = format.GetUINT64(&MF_MT_FRAME_SIZE)?;
        Ok(format.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_H264
            && (1..=8192).contains(&(size >> 32))
            && (1..=8192).contains(&(size & 0xffff_ffff)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_box_bounds_and_brands() {
        assert!(mp4_header(b"\0\0\0\x14ftypxxxx\0\0\0\0mp42"));
        assert!(!mp4_header(b"\0\0\0\x20ftypisom\0\0\0\0"));
        assert!(!mp4_header(b"\0\0\0\x10ftypxxxxmp42"));
        assert!(!mp4_header(b"MZ"));
    }
}
