use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{ImageFormat, RgbaImage};
use std::io::Cursor;

#[cfg(windows)]
pub fn capture_region(x: i32, y: i32, width: i32, height: i32) -> Result<RgbaImage, String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };

    let w = width.max(1);
    let h = height.max(1);

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return Err("GetDC failed".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.0.is_null() {
            ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleDC failed".into());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if bmp.0.is_null() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleBitmap failed".into());
        }

        let old_obj = SelectObject(mem_dc, bmp);
        let blt_ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY).is_ok();

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            bmiColors: [Default::default()],
        };

        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = if blt_ok {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);

        if lines == 0 {
            return Err("BitBlt/GetDIBits returned 0 lines".into());
        }

        // Convert BGRA -> RGBA
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        RgbaImage::from_raw(w as u32, h as u32, buf)
            .ok_or_else(|| "Failed to build RgbaImage".to_string())
    }
}

#[cfg(windows)]
pub fn primary_screen_size() -> (i32, i32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(1),
            GetSystemMetrics(SM_CYSCREEN).max(1),
        )
    }
}

#[cfg(not(windows))]
pub fn capture_region(_x: i32, _y: i32, width: i32, height: i32) -> Result<RgbaImage, String> {
    Ok(RgbaImage::new(width.max(1) as u32, height.max(1) as u32))
}

#[cfg(not(windows))]
pub fn primary_screen_size() -> (i32, i32) {
    (1920, 1080)
}

pub fn capture_fullscreen() -> Result<RgbaImage, String> {
    let (w, h) = primary_screen_size();
    capture_region(0, 0, w, h)
}

pub fn image_to_png_data_url(img: &RgbaImage) -> Result<String, String> {
    let mut bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", BASE64.encode(&bytes)))
}

pub fn crop_rgba(img: &RgbaImage, x: i32, y: i32, width: i32, height: i32) -> RgbaImage {
    let max_w = img.width() as i32;
    let max_h = img.height() as i32;
    let cx = x.clamp(0, (max_w - 1).max(0)) as u32;
    let cy = y.clamp(0, (max_h - 1).max(0)) as u32;
    let cw = width.clamp(1, (max_w - cx as i32).max(1)) as u32;
    let ch = height.clamp(1, (max_h - cy as i32).max(1)) as u32;
    image::imageops::crop_imm(img, cx, cy, cw, ch).to_image()
}
