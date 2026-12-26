use super::*;
pub unsafe fn icon(size: i32) -> HICON {
    LoadImageW(
        GetModuleHandleW(null()),
        101usize as *const u16,
        IMAGE_ICON,
        size,
        size,
        LR_SHARED,
    ) as _
}
pub fn logo(s: &mut Surface, x: i32, y: i32, n: i32) {
    unsafe {
        let px = s.px(n);
        DrawIconEx(
            s.dc,
            s.px(x),
            s.px(y),
            icon(px),
            px,
            px,
            0,
            null_mut(),
            DI_NORMAL,
        );
    }
}
