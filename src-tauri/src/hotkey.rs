use crate::config::{HotkeyConfig, VK_SNAPSHOT_CODE};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub enum HotkeyEvent {
    Triggered { baseline_clipboard_seq: u32 },
    Recorded(HotkeyConfig),
    RecordCancelled,
    HookReady,
    HookError(String),
}

#[derive(Debug, Clone)]
pub struct HotkeyRuntimeConfig {
    pub hotkey: HotkeyConfig,
    pub paused: bool,
    pub recording: bool,
}

pub type SharedHotkeyState = Arc<Mutex<HotkeyRuntimeConfig>>;

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5
    )
}

pub fn vk_to_label(vk: u32) -> Option<String> {
    match vk {
        0x2C => Some("Druck (PrintScreen)".to_string()),
        0x08 => Some("Backspace".to_string()),
        0x09 => Some("Tab".to_string()),
        0x0D => Some("Enter".to_string()),
        0x13 => Some("Pause".to_string()),
        0x14 => Some("CapsLock".to_string()),
        0x1B => Some("Esc".to_string()),
        0x20 => Some("Leertaste".to_string()),
        0x21 => Some("BildAuf".to_string()),
        0x22 => Some("BildAb".to_string()),
        0x23 => Some("Ende".to_string()),
        0x24 => Some("Pos1".to_string()),
        0x25 => Some("Links".to_string()),
        0x26 => Some("Oben".to_string()),
        0x27 => Some("Rechts".to_string()),
        0x28 => Some("Unten".to_string()),
        0x2D => Some("Einfg".to_string()),
        0x2E => Some("Entf".to_string()),
        0x91 => Some("Rollen".to_string()),
        0x30..=0x39 => Some(char::from_u32(vk)?.to_string()),
        0x41..=0x5A => Some(char::from_u32(vk)?.to_string()),
        0x60..=0x69 => Some(format!("Num{}", vk - 0x60)),
        0x70..=0x87 => Some(format!("F{}", vk - 0x70 + 1)),
        0xBA => Some("Ü / ;".to_string()),
        0xBB => Some("+".to_string()),
        0xBC => Some(",".to_string()),
        0xBD => Some("-".to_string()),
        0xBE => Some(".".to_string()),
        0xBF => Some("#".to_string()),
        0xDC => Some("^".to_string()),
        _ => None,
    }
}

pub fn format_hotkey(ctrl: bool, alt: bool, shift: bool, win: bool, key_code: u32) -> Option<HotkeyConfig> {
    if key_code == 0 || is_modifier_vk(key_code) {
        return None;
    }
    let key_label = vk_to_label(key_code).unwrap_or_else(|| format!("Taste 0x{:02X}", key_code));
    let mut parts: Vec<String> = Vec::new();
    if ctrl {
        parts.push("Strg".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Umschalt".to_string());
    }
    if win {
        parts.push("Win".to_string());
    }
    parts.push(key_label);

    Some(HotkeyConfig {
        ctrl,
        alt,
        shift,
        win,
        key_code,
        display: parts.join(" + "),
    })
}

pub fn matches_hotkey(
    configured: &HotkeyConfig,
    pressed_vk: u32,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
) -> bool {
    if pressed_vk != configured.key_code {
        return false;
    }
    // For bare PrintScreen (default), also catch Alt+PrintScreen (active window)
    // and Shift+PrintScreen so native Windows screenshot variants all work seamlessly.
    if configured.key_code == VK_SNAPSHOT_CODE
        && !configured.ctrl
        && !configured.alt
        && !configured.shift
        && !configured.win
    {
        return !ctrl;
    }

    configured.ctrl == ctrl
        && configured.alt == alt
        && configured.shift == shift
        && configured.win == win
}

#[cfg(windows)]
pub fn start_keyboard_hook<F>(shared: SharedHotkeyState, on_event: F)
where
    F: Fn(HotkeyEvent) + Send + Sync + 'static,
{
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HMODULE, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
        WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    struct HookContext {
        shared: SharedHotkeyState,
        on_event: Arc<dyn Fn(HotkeyEvent) + Send + Sync>,
        pressed_keys: RefCell<HashMap<u32, Instant>>,
    }

    thread_local! {
        static HOOK_CTX: RefCell<Option<HookContext>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn ll_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let msg = wparam.0 as u32;
            let vk = kb.vkCode;

            let swallow = HOOK_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow().as_ref() {
                    if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                        ctx.pressed_keys.borrow_mut().remove(&vk);
                    } else if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                        let now = Instant::now();
                        let mut pressed = ctx.pressed_keys.borrow_mut();
                        let is_fresh_press = match pressed.get(&vk) {
                            None => true,
                            Some(prev) => now.duration_since(*prev) > Duration::from_secs(2),
                        };
                        if is_fresh_press {
                            pressed.insert(vk, now);
                        }
                        drop(pressed);

                        if is_fresh_press && !is_modifier_vk(vk) {
                            let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                            let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
                            let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                            let win = ((GetAsyncKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0)
                                || ((GetAsyncKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0);

                            let mut state = match ctx.shared.lock() {
                                Ok(guard) => guard,
                                Err(_) => return false,
                            };

                            if state.recording {
                                if vk == VK_ESCAPE.0 as u32 {
                                    state.recording = false;
                                    drop(state);
                                    (ctx.on_event)(HotkeyEvent::RecordCancelled);
                                    return true;
                                } else if let Some(hk) = format_hotkey(ctrl, alt, shift, win, vk) {
                                    state.recording = false;
                                    drop(state);
                                    (ctx.on_event)(HotkeyEvent::Recorded(hk));
                                    return true;
                                }
                            } else if !state.paused
                                && matches_hotkey(&state.hotkey, vk, ctrl, alt, shift, win)
                            {
                                drop(state);
                                let seq = GetClipboardSequenceNumber();
                                (ctx.on_event)(HotkeyEvent::Triggered {
                                    baseline_clipboard_seq: seq,
                                });
                            }
                        }
                    }
                }
                false
            });
            if swallow {
                return LRESULT(1);
            }
        }
        CallNextHookEx(HHOOK::default(), code, wparam, lparam)
    }

    let callback: Arc<dyn Fn(HotkeyEvent) + Send + Sync> = Arc::new(on_event);
    let cb_for_thread = callback.clone();
    std::thread::Builder::new()
        .name("omega-keyboard-hook".to_string())
        .spawn(move || unsafe {
            HOOK_CTX.with(|cell| {
                *cell.borrow_mut() = Some(HookContext {
                    shared,
                    on_event: cb_for_thread.clone(),
                    pressed_keys: RefCell::new(HashMap::new()),
                });
            });

            let hmod: HMODULE = GetModuleHandleW(None).unwrap_or_default();
            let hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0) {
                Ok(h) => {
                    cb_for_thread(HotkeyEvent::HookReady);
                    h
                }
                Err(e) => {
                    let msg = format!(
                        "Systemweite Tastenerkennung konnte nicht gestartet werden ({:?}). Bitte prüfe Sicherheitssoftware oder nutze den Vollbild-Modus.",
                        e
                    );
                    eprintln!("[Hotkey] {}", msg);
                    cb_for_thread(HotkeyEvent::HookError(msg));
                    return;
                }
            };

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let _ = UnhookWindowsHookEx(hook);
        })
        .map(|_| ())
        .unwrap_or_else(|e| {
            callback(HotkeyEvent::HookError(format!(
                "Hintergrund-Thread für Tastenerkennung konnte nicht gestartet werden: {}",
                e
            )));
        });
}

#[cfg(not(windows))]
pub fn start_keyboard_hook<F>(_shared: SharedHotkeyState, _on_event: F)
where
    F: Fn(HotkeyEvent) + Send + Sync + 'static,
{
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_printscreen_matches_plain_and_alt_variant() {
        let cfg = HotkeyConfig::default();
        assert!(matches_hotkey(&cfg, VK_SNAPSHOT_CODE, false, false, false, false));
        assert!(matches_hotkey(&cfg, VK_SNAPSHOT_CODE, false, true, false, false));
        assert!(!matches_hotkey(&cfg, VK_SNAPSHOT_CODE, true, false, false, false));
        assert!(!matches_hotkey(&cfg, 0x41, false, false, false, false));
    }

    #[test]
    fn custom_combo_requires_exact_modifiers() {
        let cfg = format_hotkey(true, false, true, false, 0x53).unwrap();
        assert_eq!(cfg.display, "Strg + Umschalt + S");
        assert!(matches_hotkey(&cfg, 0x53, true, false, true, false));
        assert!(!matches_hotkey(&cfg, 0x53, true, false, false, false));
        assert!(!matches_hotkey(&cfg, 0x53, false, false, false, false));
    }

    #[test]
    fn modifier_only_key_is_rejected() {
        assert!(format_hotkey(true, false, false, false, 0x11).is_none());
        assert!(format_hotkey(false, false, false, false, 0xA0).is_none());
    }
}
