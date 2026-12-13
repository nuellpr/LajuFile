//! Embedded file-type and category icons rendered as egui textures.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use egui::{
    Color32, ColorImage, Context, Id, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2,
};
use lajufile_core::store::Category;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconKey {
    AppLogo,
    EmptyHero,
    CatCompressed,
    CatDocuments,
    CatMusic,
    CatOther,
    CatPrograms,
    CatVideo,
    CatWebsite,
    Ext7z,
    ExtApk,
    ExtAvi,
    ExtDoc,
    ExtExe,
    ExtGif,
    ExtGz,
    ExtIso,
    ExtJpg,
    ExtMkv,
    ExtMp3,
    ExtMp4,
    ExtMsi,
    ExtPdf,
    ExtPng,
    ExtPpt,
    ExtRar,
    ExtWav,
    ExtXls,
    ExtZip,
}

fn png_bytes(key: IconKey) -> &'static [u8] {
    match key {
        IconKey::AppLogo => include_bytes!("../../../../assets/icons/icon-128.png"),
        IconKey::EmptyHero => include_bytes!("../../../../assets/ui/empty-hero.png"),
        IconKey::CatCompressed => {
            include_bytes!("../../../../assets/file-icons/kategori/compressed.png")
        }
        IconKey::CatDocuments => {
            include_bytes!("../../../../assets/file-icons/kategori/documents.png")
        }
        IconKey::CatMusic => include_bytes!("../../../../assets/file-icons/kategori/music.png"),
        IconKey::CatOther => include_bytes!("../../../../assets/file-icons/kategori/other.png"),
        IconKey::CatPrograms => {
            include_bytes!("../../../../assets/file-icons/kategori/programs.png")
        }
        IconKey::CatVideo => include_bytes!("../../../../assets/file-icons/kategori/video.png"),
        IconKey::CatWebsite => include_bytes!("../../../../assets/file-icons/kategori/website.png"),
        IconKey::Ext7z => include_bytes!("../../../../assets/file-icons/jenis-file/7z.png"),
        IconKey::ExtApk => include_bytes!("../../../../assets/file-icons/jenis-file/apk.png"),
        IconKey::ExtAvi => include_bytes!("../../../../assets/file-icons/jenis-file/avi.png"),
        IconKey::ExtDoc => include_bytes!("../../../../assets/file-icons/jenis-file/doc.png"),
        IconKey::ExtExe => include_bytes!("../../../../assets/file-icons/jenis-file/exe.png"),
        IconKey::ExtGif => include_bytes!("../../../../assets/file-icons/jenis-file/gif.png"),
        IconKey::ExtGz => include_bytes!("../../../../assets/file-icons/jenis-file/gz.png"),
        IconKey::ExtIso => include_bytes!("../../../../assets/file-icons/jenis-file/iso.png"),
        IconKey::ExtJpg => include_bytes!("../../../../assets/file-icons/jenis-file/jpg.png"),
        IconKey::ExtMkv => include_bytes!("../../../../assets/file-icons/jenis-file/mkv.png"),
        IconKey::ExtMp3 => include_bytes!("../../../../assets/file-icons/jenis-file/mp3.png"),
        IconKey::ExtMp4 => include_bytes!("../../../../assets/file-icons/jenis-file/mp4.png"),
        IconKey::ExtMsi => include_bytes!("../../../../assets/file-icons/jenis-file/msi.png"),
        IconKey::ExtPdf => include_bytes!("../../../../assets/file-icons/jenis-file/pdf.png"),
        IconKey::ExtPng => include_bytes!("../../../../assets/file-icons/jenis-file/png.png"),
        IconKey::ExtPpt => include_bytes!("../../../../assets/file-icons/jenis-file/ppt.png"),
        IconKey::ExtRar => include_bytes!("../../../../assets/file-icons/jenis-file/rar.png"),
        IconKey::ExtWav => include_bytes!("../../../../assets/file-icons/jenis-file/wav.png"),
        IconKey::ExtXls => include_bytes!("../../../../assets/file-icons/jenis-file/xls.png"),
        IconKey::ExtZip => include_bytes!("../../../../assets/file-icons/jenis-file/zip.png"),
    }
}

pub fn category_key(category: Category) -> IconKey {
    match category {
        Category::Video => IconKey::CatVideo,
        Category::Music => IconKey::CatMusic,
        Category::Images => IconKey::ExtPng,
        Category::Documents => IconKey::CatDocuments,
        Category::Programs => IconKey::CatPrograms,
        Category::Compressed => IconKey::CatCompressed,
        Category::Other => IconKey::CatOther,
    }
}

pub fn file_key(file_name: &str, category: Category, is_video_kind: bool) -> IconKey {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "7z" => IconKey::Ext7z,
        "apk" => IconKey::ExtApk,
        "avi" => IconKey::ExtAvi,
        "doc" | "docx" | "txt" | "rtf" | "odt" | "md" => IconKey::ExtDoc,
        "exe" => IconKey::ExtExe,
        "gif" => IconKey::ExtGif,
        "gz" | "tgz" | "xz" | "bz2" | "zst" | "tar" => IconKey::ExtGz,
        "iso" | "img" => IconKey::ExtIso,
        "jpg" | "jpeg" | "webp" | "avif" | "heic" | "heif" | "tif" | "tiff" => IconKey::ExtJpg,
        "mkv" | "webm" | "flv" => IconKey::ExtMkv,
        "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" => IconKey::ExtMp3,
        "mp4" | "mov" | "m4v" | "wmv" => IconKey::ExtMp4,
        "msi" | "msix" => IconKey::ExtMsi,
        "pdf" | "epub" => IconKey::ExtPdf,
        "png" | "bmp" | "ico" | "svg" | "psd" => IconKey::ExtPng,
        "ppt" | "pptx" => IconKey::ExtPpt,
        "rar" => IconKey::ExtRar,
        "wav" => IconKey::ExtWav,
        "xls" | "xlsx" | "csv" => IconKey::ExtXls,
        "zip" => IconKey::ExtZip,
        "html" | "htm" => IconKey::CatWebsite,
        _ if is_video_kind => IconKey::ExtMp4,
        _ => category_key(category),
    }
}

fn texture_for(ctx: &Context, key: IconKey) -> Option<TextureHandle> {
    let cache_id = Id::unique("lajufile_icon_textures");
    if let Some(handle) = ctx.data_mut(|data| {
        data.get_temp::<Arc<HashMap<IconKey, TextureHandle>>>(cache_id)
            .and_then(|map| map.get(&key).cloned())
    }) {
        return Some(handle);
    }

    let icon = eframe::icon_data::from_png_bytes(png_bytes(key)).ok()?;
    let image =
        ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let handle = ctx.load_texture(
        format!("lajufile_icon_{key:?}"),
        image,
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| {
        let mut map = data
            .get_temp::<Arc<HashMap<IconKey, TextureHandle>>>(cache_id)
            .map(|arc| (*arc).clone())
            .unwrap_or_default();
        map.insert(key, handle.clone());
        data.insert_temp(cache_id, Arc::new(map));
    });
    Some(handle)
}

pub fn paint_icon_at(ui: &Ui, rect: Rect, key: IconKey) {
    if let Some(tex) = texture_for(ui.ctx(), key) {
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
    }
}

/// Paints a squircle app/file icon for a download row.
/// On Windows, extracts the real executable/associated-app icon via `SHGetFileInfoW`
/// (cached per path for executables and per extension for other files), falling back
/// to the embedded file-type icon.
pub fn paint_download_icon(
    ui: &Ui,
    rect: Rect,
    save_path: &Path,
    file_name: &str,
    category: Category,
    is_video_kind: bool,
    is_done: bool,
) {
    #[cfg(windows)]
    if let Some(tex) = native_windows_icon(ui.ctx(), save_path, file_name, is_done) {
        // Subtle squircle tile backing so dark/light native icons pop cleanly.
        let backing = if ui.visuals().dark_mode {
            Color32::from_rgb(0x1B, 0x26, 0x32)
        } else {
            Color32::from_rgb(0xEB, 0xF3, 0xF5)
        };
        let border = if ui.visuals().dark_mode {
            Color32::from_white_alpha(22)
        } else {
            Color32::from_black_alpha(18)
        };
        ui.painter().rect_filled(rect, 10.0, backing);
        ui.painter().rect_stroke(
            rect,
            10.0,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink(4.0);
        egui::Image::from_texture(&tex)
            .corner_radius(6.0)
            .paint_at(ui, inner);
        return;
    }

    let _ = (save_path, is_done);
    let key = file_key(file_name, category, is_video_kind);
    if let Some(tex) = texture_for(ui.ctx(), key) {
        egui::Image::from_texture(&tex)
            .corner_radius(10.0)
            .paint_at(ui, rect);
    }
}

#[cfg(windows)]
fn native_windows_icon(
    ctx: &Context,
    save_path: &Path,
    file_name: &str,
    is_done: bool,
) -> Option<TextureHandle> {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_exe_like = matches!(ext.as_str(), "exe" | "msi" | "ico" | "lnk");
    let use_per_file = is_exe_like && is_done;
    let cache_key = if use_per_file {
        format!("path:{}", save_path.display())
    } else if !ext.is_empty() {
        format!("ext:{ext}")
    } else {
        return None;
    };

    let cache_id = Id::unique("lajufile_native_file_icons");
    if let Some(cached) = ctx.data_mut(|data| {
        data.get_temp::<Arc<HashMap<String, Option<TextureHandle>>>>(cache_id)
            .and_then(|map| map.get(&cache_key).cloned())
    }) {
        return cached;
    }

    // Only touch the filesystem on a cache miss (never per-frame on the UI thread).
    let per_file = use_per_file && save_path.is_file();
    let query_path = if per_file {
        save_path.as_os_str().to_owned()
    } else {
        std::ffi::OsString::from(format!("file.{ext}"))
    };
    let handle = extract_win32_shell_icon(&query_path, !per_file).map(|img| {
        ctx.load_texture(
            format!("lajufile_native_icon_{cache_key}"),
            img,
            TextureOptions::LINEAR,
        )
    });

    ctx.data_mut(|data| {
        let mut map = data
            .get_temp::<Arc<HashMap<String, Option<TextureHandle>>>>(cache_id)
            .map(|arc| (*arc).clone())
            .unwrap_or_default();
        if map.len() >= 256 {
            map.clear();
        }
        map.insert(cache_key, handle.clone());
        data.insert_temp(cache_id, Arc::new(map));
    });
    handle
}

#[cfg(windows)]
fn extract_win32_shell_icon(
    path: &std::ffi::OsStr,
    use_file_attributes: bool,
) -> Option<ColorImage> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDIBits, GetObjectW,
    };
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows_sys::Win32::UI::Shell::{
        SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let wide: Vec<u16> = path.encode_wide().chain(std::iter::once(0)).collect();
    let mut shfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
    if use_file_attributes {
        flags |= SHGFI_USEFILEATTRIBUTES;
    }
    let res = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            FILE_ATTRIBUTE_NORMAL,
            &mut shfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if res == 0 || shfi.hIcon.is_null() {
        return None;
    }
    let hicon = shfi.hIcon;
    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    let got_info = unsafe { GetIconInfo(hicon, &mut info) } != 0;
    if !got_info {
        unsafe { DestroyIcon(hicon) };
        return None;
    }

    let bmp_handle = if !info.hbmColor.is_null() {
        info.hbmColor
    } else {
        info.hbmMask
    };
    let mut bm: BITMAP = unsafe { std::mem::zeroed() };
    let got_bm = unsafe {
        GetObjectW(
            bmp_handle,
            std::mem::size_of::<BITMAP>() as i32,
            (&mut bm as *mut BITMAP).cast(),
        )
    } != 0;

    let mut image = None;
    let raw_h = if info.hbmColor.is_null() {
        bm.bmHeight / 2
    } else {
        bm.bmHeight
    };
    if got_bm && bm.bmWidth > 0 && raw_h > 0 && bm.bmWidth <= 256 && raw_h <= 256 {
        let w = bm.bmWidth as usize;
        let h = raw_h as usize;
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = bm.bmWidth;
        bmi.bmiHeader.biHeight = -raw_h; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut pixels = vec![0u8; w * h * 4];
        let hdc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
        if !hdc.is_null() {
            let lines = unsafe {
                GetDIBits(
                    hdc,
                    bmp_handle,
                    0,
                    raw_h as u32,
                    pixels.as_mut_ptr().cast(),
                    &mut bmi,
                    DIB_RGB_COLORS,
                )
            };
            unsafe { DeleteDC(hdc) };
            if lines > 0 {
                // Convert BGRA -> RGBA and handle icons whose alpha channel is all zero.
                let mut any_alpha = false;
                for px in pixels.chunks_exact_mut(4) {
                    px.swap(0, 2);
                    if px[3] != 0 {
                        any_alpha = true;
                    }
                }
                if !any_alpha {
                    for px in pixels.chunks_exact_mut(4) {
                        if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                            px[3] = 255;
                        }
                    }
                }
                image = Some(ColorImage::from_rgba_unmultiplied([w, h], &pixels));
            }
        }
    }

    unsafe {
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(hicon);
    }
    image
}

pub fn draw_rounded_graphic(ui: &mut Ui, key: IconKey, size: Vec2, corner_radius: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if let Some(tex) = texture_for(ui.ctx(), key) {
        egui::Image::from_texture(&tex)
            .corner_radius(corner_radius)
            .paint_at(ui, rect);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_extensions_and_categories_to_icons() {
        assert_eq!(
            file_key("clip.mp4", Category::Video, false),
            IconKey::ExtMp4
        );
        assert_eq!(
            file_key("setup.exe", Category::Programs, false),
            IconKey::ExtExe
        );
        assert_eq!(
            file_key("book.pdf", Category::Documents, false),
            IconKey::ExtPdf
        );
        assert_eq!(
            file_key("watch (1)", Category::Video, true),
            IconKey::ExtMp4
        );
        assert_eq!(
            file_key("test.bin", Category::Other, false),
            IconKey::CatOther
        );
    }

    #[cfg(windows)]
    #[test]
    fn extracts_native_windows_shell_icon_for_common_types() {
        let exe = extract_win32_shell_icon(std::ffi::OsStr::new("app.exe"), true);
        assert!(exe.is_some(), "expected native icon for .exe");
        let img = exe.unwrap();
        assert!(img.width() >= 16 && img.height() >= 16);
    }
}
