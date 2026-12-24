//! Saber si un programa tiene una ventana abierta. Cerrado a la bandeja no cuenta; minimizado, sí.

use std::cell::Cell;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
    IsWindowVisible, WS_EX_TOOLWINDOW,
};

const PATH_UNITS: usize = 1_024;

pub struct Follow {
    /// Nombre del ejecutable, como `claude.exe`.
    program: String,
    open: Cell<bool>,
}

struct Search<'a> {
    program: &'a str,
    found: bool,
}

impl Follow {
    pub fn new(program: String) -> Follow {
        let open = Cell::new(has_window(&program));
        Follow { program, open }
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// `Some` solo cuando cambia: `true` si se acaba de abrir, `false` si se acaba de cerrar.
    pub fn change(&self) -> Option<bool> {
        let open = has_window(&self.program);
        (self.open.replace(open) != open).then_some(open)
    }
}

fn has_window(program: &str) -> bool {
    let mut search = Search {
        program,
        found: false,
    };
    // SAFETY: `check` solo usa el puntero durante esta llamada.
    unsafe { EnumWindows(Some(check), (&raw mut search) as LPARAM) };
    search.found
}

/// Devuelve 0 para dejar de buscar.
unsafe extern "system" fn check(hwnd: HWND, search: LPARAM) -> i32 {
    // SAFETY: es el `Search` que `has_window` mantiene vivo durante la enumeración.
    let search = unsafe { &mut *(search as *mut Search) };
    // SAFETY: consultas sobre una ventana ajena; si ya no existe devuelven 0.
    let main = unsafe {
        IsWindowVisible(hwnd) != 0
            && GetWindow(hwnd, GW_OWNER).is_null()
            && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
    };
    search.found = main && belongs_to(hwnd, search.program);
    i32::from(!search.found)
}

fn belongs_to(hwnd: HWND, program: &str) -> bool {
    let mut path = [0_u16; PATH_UNITS];
    let mut length = PATH_UNITS as u32;
    // SAFETY: los punteros son locales, `length` es la capacidad y el proceso se cierra aquí.
    let read = unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let read =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length);
        CloseHandle(process);
        read
    };
    let path = String::from_utf16_lossy(&path[..length as usize]);
    let name = Path::new(&path).file_name();
    read != 0 && name.is_some_and(|name| name.eq_ignore_ascii_case(program))
}
