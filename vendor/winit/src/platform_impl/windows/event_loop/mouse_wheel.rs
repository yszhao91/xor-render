//! Xor：仅补原滚轮消息缺失的上下文，不改变原消息循环、缓冲或窗口寿命。
use crate::dpi::PhysicalPosition;
use crate::event::MouseWheelPointer;
use crate::keyboard::ModifiersState;
use crate::platform_impl::platform::dpi::dpi_to_scale_factor;
use crate::platform_impl::platform::util::GET_DPI_FOR_WINDOW;
use std::io;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::Input::KeyboardAndMouse::{GetKeyState, VK_LWIN, VK_MENU, VK_RWIN},
};

pub(super) fn capture(
    window: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    window_scale_factor: f64,
) -> io::Result<MouseWheelPointer> {
    let [x, y] = signed_screen_position(lparam);
    let mut client = POINT { x, y };
    // 安全：window为当前原WndProc有效窗口，坐标来自此WM_WHEEL的lParam。
    if unsafe { ScreenToClient(window, &mut client) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let scale_factor = if let Some(get_dpi) = *GET_DPI_FOR_WINDOW {
        // 安全：读取原WndProc有效窗口；不申请DC，不把API失败伪装成96DPI。
        dpi_to_scale_factor(unsafe { get_dpi(window) })
    } else {
        // 旧系统沿原winit窗口DPI Owner在消息入口的值，不读取后续派发时状态。
        window_scale_factor
    };
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "滚轮事件DPI无效",
        ));
    }
    // 安全：GetKeyState是当前线程消息键盘状态，不是处理时全局异步按键查询。
    let held = |key| unsafe { GetKeyState(i32::from(key)) < 0 };
    Ok(MouseWheelPointer {
        position: PhysicalPosition::new(f64::from(client.x), f64::from(client.y)),
        scale_factor,
        modifiers: message_modifiers(wparam, held(VK_MENU), held(VK_LWIN) || held(VK_RWIN)),
    })
}

fn signed_screen_position(lparam: LPARAM) -> [i32; 2] {
    [i32::from(lparam as i16), i32::from((lparam >> 16) as i16)]
}

fn message_modifiers(wparam: WPARAM, alt: bool, meta: bool) -> ModifiersState {
    let mut modifiers = ModifiersState::empty();
    modifiers.set(ModifiersState::SHIFT, wparam & 0x0004 != 0);
    modifiers.set(ModifiersState::CONTROL, wparam & 0x0008 != 0);
    modifiers.set(ModifiersState::ALT, alt);
    modifiers.set(ModifiersState::SUPER, meta);
    modifiers
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_virtual_screen_and_message_modifiers_keep_original_bits() {
        let packed = ((-320_i16 as u16 as u32) << 16) | (-1920_i16 as u16 as u32);
        assert_eq!(signed_screen_position(packed as isize), [-1920, -320]);
        for bits in 0..16 {
            let modifiers = message_modifiers(
                (if bits & 1 != 0 { 4 } else { 0 }) | (if bits & 2 != 0 { 8 } else { 0 }),
                bits & 4 != 0,
                bits & 8 != 0,
            );
            assert_eq!(modifiers.shift_key(), bits & 1 != 0);
            assert_eq!(modifiers.control_key(), bits & 2 != 0);
            assert_eq!(modifiers.alt_key(), bits & 4 != 0);
            assert_eq!(modifiers.super_key(), bits & 8 != 0);
        }
    }
}
