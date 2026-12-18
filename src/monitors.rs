//! Lista os monitores do sistema **na mesma ordem do `available_monitors()` do
//! winit**, porque a projeção usa `ViewportBuilder::with_monitor(índice)`, que
//! indexa essa lista.
//!
//! - Linux: RandR via X11, replicando `query_monitor_list` do winit (o eframe é
//!   compilado só com X11; em sessões Wayland roda via XWayland).
//! - Windows: `EnumDisplayMonitors`, a mesma chamada que o winit usa.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// Posição na lista do winit (argumento de `with_monitor`).
    pub index: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

impl Monitor {
    pub fn describe(&self) -> String {
        format!(
            "{}: {} — {}×{} · {} em ({}, {}){}",
            self.index + 1,
            self.name,
            self.width,
            self.height,
            crate::aspect::label(self.width as i32, self.height as i32),
            self.x,
            self.y,
            if self.primary { " · principal" } else { "" }
        )
    }
}

/// Seleção padrão: todos os monitores secundários.
pub fn default_selection(monitors: &[Monitor]) -> Vec<bool> {
    monitors.iter().map(|m| !m.primary).collect()
}

/// Mesma regra do winit: se nenhum for o principal, o primeiro passa a ser.
fn ensure_primary(mut list: Vec<Monitor>) -> Vec<Monitor> {
    if !list.is_empty() && !list.iter().any(|m| m.primary) {
        list[0].primary = true;
    }
    list
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn list() -> Result<Vec<Monitor>, String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;

    let err = |e: &dyn std::fmt::Display| format!("Falha ao listar monitores (X11/RandR): {}", e);

    let (conn, screen_num) = x11rb::connect(None).map_err(|e| err(&e))?;
    let root = conn.setup().roots[screen_num].root;

    let resources = conn
        .randr_get_screen_resources_current(root)
        .map_err(|e| err(&e))?
        .reply()
        .map_err(|e| err(&e))?;
    let primary_output = conn
        .randr_get_output_primary(root)
        .map_err(|e| err(&e))?
        .reply()
        .map_err(|e| err(&e))?
        .output;

    let mut list = Vec::new();
    for &crtc in &resources.crtcs {
        let info = conn
            .randr_get_crtc_info(crtc, x11rb::CURRENT_TIME)
            .map_err(|e| err(&e))?
            .reply()
            .map_err(|e| err(&e))?;
        // Mesmo filtro do winit: CRTCs desligados não contam
        if info.width == 0 || info.height == 0 || info.outputs.is_empty() {
            continue;
        }
        let output = info.outputs[0];
        let name = conn
            .randr_get_output_info(output, x11rb::CURRENT_TIME)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|o| String::from_utf8_lossy(&o.name).to_string())
            .unwrap_or_else(|| format!("Monitor {}", list.len() + 1));
        list.push(Monitor {
            index: list.len(),
            name,
            x: info.x as i32,
            y: info.y as i32,
            width: info.width as u32,
            height: info.height as u32,
            primary: output == primary_output,
        });
    }
    Ok(ensure_primary(list))
}

#[cfg(windows)]
pub fn list() -> Result<Vec<Monitor>, String> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };

    const MONITORINFOF_PRIMARY: u32 = 1;

    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data as *mut Vec<Monitor>);
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) != 0 {
            let r = info.monitorInfo.rcMonitor;
            let len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let name = String::from_utf16_lossy(&info.szDevice[..len])
                .trim_start_matches(r"\\.\")
                .to_string();
            list.push(Monitor {
                index: list.len(),
                name,
                x: r.left,
                y: r.top,
                width: (r.right - r.left).max(0) as u32,
                height: (r.bottom - r.top).max(0) as u32,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        1 // continua enumerando
    }

    let mut list: Vec<Monitor> = Vec::new();
    let ok = unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(callback),
            &mut list as *mut Vec<Monitor> as LPARAM,
        )
    };
    if ok == 0 {
        return Err("Falha ao listar monitores (EnumDisplayMonitors)".into());
    }
    Ok(ensure_primary(list))
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
pub fn list() -> Result<Vec<Monitor>, String> {
    Err("Listagem de monitores não suportada nesta plataforma".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(index: usize, primary: bool) -> Monitor {
        Monitor {
            index,
            name: format!("M{}", index),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            primary,
        }
    }

    #[test]
    fn selecao_padrao_e_secundarios() {
        assert_eq!(
            default_selection(&[m(0, true), m(1, false), m(2, false)]),
            vec![false, true, true]
        );
    }

    #[test]
    fn sem_principal_o_primeiro_vira_principal() {
        let l = ensure_primary(vec![m(0, false), m(1, false)]);
        assert!(l[0].primary && !l[1].primary);
    }
}
