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
pub fn video_size(path: &HSTRING) -> WinResult<(u32, u32)> {
    unsafe {
        let reader = MFCreateSourceReaderFromURL(path, None)?;
        let format = reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0)?;
        let size = format.GetUINT64(&MF_MT_FRAME_SIZE)?;
        Ok(((size >> 32) as u32, size as u32))
    }
}

/// Sample RGB pixels from the first decoded video frame.
pub fn sample_color(path: &HSTRING) -> WinResult<[u8; 3]> {
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.ok_or_else(windows::core::Error::from_thread)?;
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let reader = MFCreateSourceReaderFromURL(path, &attributes)?;
        let format = MFCreateMediaType()?;
        format.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        format.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader.SetCurrentMediaType(stream, None, &format)?;
        let mut sample = None;
        for _ in 0..16 {
            let mut actual_stream = 0;
            let mut flags = 0;
            let mut timestamp = 0;
            reader.ReadSample(
                stream,
                0,
                Some(&mut actual_stream),
                Some(&mut flags),
                Some(&mut timestamp),
                Some(&mut sample),
            )?;
            if sample.is_some() {
                break;
            }
        }
        let sample = sample.ok_or_else(windows::core::Error::from_thread)?;
        let buffer = sample.ConvertToContiguousBuffer()?;
        let mut data = std::ptr::null_mut();
        let mut len = 0;
        buffer.Lock(&mut data, None, Some(&mut len))?;
        let result = if data.is_null() || len < 4 {
            Err(windows::core::Error::from_thread())
        } else {
            let bytes = std::slice::from_raw_parts(data, len as usize);
            let pixels = bytes.len() / 4;
            let step = (pixels / 4096).max(1);
            let mut sum = [0u64; 3];
            let mut count = 0u64;
            for pixel in bytes.chunks_exact(4).step_by(step) {
                sum[0] += pixel[2] as u64;
                sum[1] += pixel[1] as u64;
                sum[2] += pixel[0] as u64;
                count += 1;
            }
            Ok([
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
            ])
        };
        buffer.Unlock()?;
        result
    }
}

/// Returns the centered video rectangle within a clipping viewport.
pub fn video_rect(view: (u32, u32), video: (u32, u32), fill: bool) -> (i32, i32, u32, u32) {
    video_rect_at(view, video, fill, 4)
}

pub fn video_rect_at(
    view: (u32, u32),
    video: (u32, u32),
    fill: bool,
    position: u32,
) -> (i32, i32, u32, u32) {
    let (vw, vh) = (view.0 as u64, view.1 as u64);
    let (w, h) = (video.0 as u64, video.1 as u64);
    if vw == 0 || vh == 0 || w == 0 || h == 0 {
        return (0, 0, view.0, view.1);
    }
    let by_width = if fill {
        vw * h >= vh * w
    } else {
        vw * h <= vh * w
    };
    let (width, height) = if by_width {
        (vw, (vw * h / w).max(1))
    } else {
        ((vh * w / h).max(1), vh)
    };
    let position = position.min(8);
    (
        ((vw as i64 - width as i64) * (position % 3) as i64 / 2) as i32,
        ((vh as i64 - height as i64) * (position / 3) as i64 / 2) as i32,
        width as u32,
        height as u32,
    )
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
    #[test]
    fn preserves_proportions_for_fit_and_fill() {
        assert_eq!(
            video_rect((1920, 1080), (1080, 1920), true),
            (0, -1166, 1920, 3413)
        );
        assert_eq!(
            video_rect((1920, 1080), (1080, 1920), false),
            (656, 0, 607, 1080)
        );
        assert_eq!(
            video_rect((1920, 1080), (1920, 1080), true),
            (0, 0, 1920, 1080)
        );
        assert_eq!(video_rect((0, 1080), (0, 0), true), (0, 0, 0, 1080));
    }
    #[test]
    fn aligns_cropped_video_to_requested_edge() {
        assert_eq!(video_rect_at((1920, 1080), (1080, 1920), true, 0).1, 0);
        assert_eq!(video_rect_at((1920, 1080), (1080, 1920), true, 8).1, -2333);
        assert_eq!(
            video_rect_at((1920, 1080), (1920, 1080), true, 4),
            (0, 0, 1920, 1080)
        );
    }
}
