//! Hace que la barra de título propia se comporte como la de Windows.
//!
//! La ventana conserva los estilos normales, y aquí se responde a
//! `WM_NCHITTEST` para que Windows sepa qué zona es la barra, qué son bordes y
//! dónde está el botón de maximizar. Con eso el arrastre, el ajuste a los lados,
//! el doble clic, el menú del sistema y los diseños de Windows 11 son los nativos.

use egui::Rect;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static CONTEXT: OnceLock<egui::Context> = OnceLock::new();
/// Geometría en píxeles, relativa a la esquina superior izquierda de la ventana.
static BAR_HEIGHT: AtomicI32 = AtomicI32::new(0);
static MAX_LEFT: AtomicI32 = AtomicI32::new(0);
static MAX_RIGHT: AtomicI32 = AtomicI32::new(0);
static BUTTONS_LEFT: AtomicI32 = AtomicI32::new(0);
static MAX_HOVERED: AtomicBool = AtomicBool::new(false);

pub fn install(cc: &eframe::CreationContext<'_>) {
    let Ok(handle) = cc.window_handle() else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let hwnd = handle.hwnd.get() as HWND;
    let _ = CONTEXT.set(cc.egui_ctx.clone());
    // SAFETY: `hwnd` es la ventana de este hilo y `procedure` vive todo el programa.
    unsafe {
        SetWindowSubclass(hwnd, Some(procedure), 1, 0);
        set_icon(hwnd);
        // En Windows 10 no existe el atributo y la llamada falla sin consecuencias.
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corner).cast(), 4);
    }
}

/// Pone el icono del ejecutable en la ventana, en los tamaños que piden la barra de
/// tareas y Alt+Tab.
unsafe fn set_icon(hwnd: HWND) {
    // SAFETY: el recurso 1 está en este mismo ejecutable (build.rs) y el icono, compartido,
    // vive lo que el programa.
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetricsForDpi(metric, dpi);
            let icon = LoadImageW(GetModuleHandleW(null()), 1 as _, IMAGE_ICON, size, size, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, kind as WPARAM, icon as LPARAM);
            }
        }
    }
}

pub fn set_layout(ctx: &egui::Context, bar: Rect, maximize: Rect) {
    let scale = ctx.pixels_per_point();
    let pixels = |x: f32| (x * scale).round() as i32;
    BAR_HEIGHT.store(pixels(bar.height()), Relaxed);
    MAX_LEFT.store(pixels(maximize.left()), Relaxed);
    MAX_RIGHT.store(pixels(maximize.right()), Relaxed);
    BUTTONS_LEFT.store(pixels(maximize.left() - maximize.width()), Relaxed);
}

pub fn maximize_hovered() -> bool {
    MAX_HOVERED.load(Relaxed)
}

fn set_hovered(value: bool) {
    if MAX_HOVERED.swap(value, Relaxed) != value {
        if let Some(ctx) = CONTEXT.get() {
            ctx.request_repaint();
        }
    }
}

/// Zona de la ventana en la que cae un punto (en píxeles, relativo a la ventana).
fn hit_test(x: i32, y: i32, width: i32, height: i32, border: i32) -> u32 {
    let (left, right) = (x < border, x >= width - border);
    // Sobre los botones, el borde de arriba es más fino para poder pulsarlos cómodamente.
    let top_border = if x >= BUTTONS_LEFT.load(Relaxed) { border / 2 } else { border };
    let (top, bottom) = (y < top_border, y >= height - border);
    match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, ..) => HTLEFT,
        (_, true, ..) if y >= BAR_HEIGHT.load(Relaxed) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (.., true) => HTBOTTOM,
        _ if y < BAR_HEIGHT.load(Relaxed) => {
            if x < BUTTONS_LEFT.load(Relaxed) {
                HTCAPTION
            } else if (MAX_LEFT.load(Relaxed)..MAX_RIGHT.load(Relaxed)).contains(&x) {
                HTMAXBUTTON
            } else {
                HTCLIENT
            }
        }
        _ => HTCLIENT,
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
    let on_maximize = wparam as u32 == HTMAXBUTTON;
    // SAFETY: `hwnd` es válida mientras se procesa el mensaje y los punteros son a variables locales.
    unsafe {
        match msg {
            WM_NCHITTEST => {
                let mut rect: RECT = std::mem::zeroed();
                GetWindowRect(hwnd, &mut rect);
                // Coordenadas con signo: hay monitores a la izquierda del principal.
                let (x, y) = (i32::from(lparam as i16), i32::from((lparam >> 16) as i16));
                let (mut x, mut y) = (x - rect.left, y - rect.top);
                let dpi = GetDpiForWindow(hwnd);
                let mut border = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                if IsZoomed(hwnd) != 0 {
                    // Maximizada no hay bordes, y la parte visible empieza donde el monitor.
                    let mut client: RECT = std::mem::zeroed();
                    GetClientRect(hwnd, &mut client);
                    let hidden = (rect.right - rect.left - client.right) / 2;
                    (x, y) = (x - hidden, y - hidden);
                    border = 0;
                }
                hit_test(x, y, rect.right - rect.left, rect.bottom - rect.top, border) as LRESULT
            }
            WM_NCMOUSEMOVE => {
                set_hovered(on_maximize);
                if on_maximize {
                    let mut track: TRACKMOUSEEVENT = std::mem::zeroed();
                    track.cbSize = size_of::<TRACKMOUSEEVENT>() as u32;
                    track.dwFlags = TME_LEAVE | TME_NONCLIENT;
                    track.hwndTrack = hwnd;
                    TrackMouseEvent(&mut track);
                }
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            WM_NCMOUSELEAVE | WM_MOUSEMOVE | WM_MOUSELEAVE => {
                set_hovered(false);
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            // Sin esto Windows dibujaría encima su botón clásico.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_maximize => 0,
            WM_NCLBUTTONUP if on_maximize => {
                let command = if IsZoomed(hwnd) != 0 { SC_RESTORE } else { SC_MAXIMIZE };
                PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0);
                0
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones() {
        BAR_HEIGHT.store(40, Relaxed);
        BUTTONS_LEFT.store(1000 - 138, Relaxed);
        MAX_LEFT.store(1000 - 92, Relaxed);
        MAX_RIGHT.store(1000 - 46, Relaxed);
        let at = |x, y| hit_test(x, y, 1000, 600, 8);
        assert_eq!(at(0, 0), HTTOPLEFT);
        assert_eq!(at(999, 0), HTTOPRIGHT);
        assert_eq!(at(0, 599), HTBOTTOMLEFT);
        assert_eq!(at(999, 599), HTBOTTOMRIGHT);
        assert_eq!(at(3, 300), HTLEFT);
        assert_eq!(at(995, 300), HTRIGHT);
        assert_eq!(at(400, 3), HTTOP);
        assert_eq!(at(400, 595), HTBOTTOM);
        assert_eq!(at(400, 20), HTCAPTION);
        assert_eq!(at(880, 20), HTCLIENT);
        assert_eq!(at(930, 20), HTMAXBUTTON);
        assert_eq!(at(980, 20), HTCLIENT);
        assert_eq!(at(400, 300), HTCLIENT);
        // Maximizada, la esquina es el botón de cerrar.
        assert_eq!(hit_test(999, 0, 1000, 600, 0), HTCLIENT);
    }
}
