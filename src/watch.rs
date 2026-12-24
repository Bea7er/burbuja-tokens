//! Aviso de cambios en la carpeta de registros. Solo dice «refresca»: el detalle se ignora.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_IO_INCOMPLETE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    ReadDirectoryChangesW,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent};

const BUFFER_WORDS: usize = 4096;

pub struct DirWatcher {
    dir: HANDLE,
    event: HANDLE,
    /// En el montón y con dirección fija: el sistema escribe en ambos mientras hay petición.
    overlapped: Box<OVERLAPPED>,
    buffer: Box<[u32; BUFFER_WORDS]>,
    armed: bool,
}

impl DirWatcher {
    /// Abre la carpeta y deja hecha la primera petición.
    pub fn open(root: &Path) -> io::Result<DirWatcher> {
        // SAFETY: sin nombre ni atributos; se comprueba el resultado.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        let path = to_verbatim_wide(root);
        // SAFETY: `path` termina en NUL y vive durante la llamada.
        let dir = unsafe {
            CreateFileW(
                path.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        };
        if dir == INVALID_HANDLE_VALUE {
            let error = io::Error::last_os_error();
            // SAFETY: el evento es nuestro y nadie más lo usa.
            unsafe { CloseHandle(event) };
            return Err(error);
        }
        let mut watcher = DirWatcher {
            dir,
            event,
            overlapped: Box::default(),
            buffer: Box::new([0; BUFFER_WORDS]),
            armed: false,
        };
        watcher.request()?;
        Ok(watcher)
    }

    /// Evento que se activa cuando hay cambios. Reinicio manual.
    pub fn event(&self) -> HANDLE {
        self.event
    }

    /// Recoge el resultado sin esperar y vuelve a pedir.
    pub fn rearm(&mut self) -> io::Result<()> {
        if self.armed {
            let mut bytes = 0;
            // SAFETY: `overlapped` es el de la petición en curso.
            let done =
                unsafe { GetOverlappedResult(self.dir, &*self.overlapped, &mut bytes, 0) } != 0;
            // SAFETY: solo consulta el error de este hilo.
            if !done && unsafe { GetLastError() } == ERROR_IO_INCOMPLETE {
                return Ok(());
            }
            // Un desbordamiento también es «hubo cambios»: cualquier otro final vale.
            self.armed = false;
        }
        self.request()
    }

    fn request(&mut self) -> io::Result<()> {
        *self.overlapped = OVERLAPPED {
            hEvent: self.event,
            ..Default::default()
        };
        // SAFETY: no hay petición en curso; búfer y OVERLAPPED viven en el montón y `drop`
        // espera a que el sistema los suelte antes de liberarlos.
        let ok = unsafe {
            ResetEvent(self.event);
            ReadDirectoryChangesW(
                self.dir,
                self.buffer.as_mut_ptr().cast(),
                (BUFFER_WORDS * size_of::<u32>()) as u32,
                1,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_SIZE
                    | FILE_NOTIFY_CHANGE_LAST_WRITE,
                null_mut(),
                &mut *self.overlapped,
                None,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        self.armed = true;
        Ok(())
    }
}

impl Drop for DirWatcher {
    fn drop(&mut self) {
        // SAFETY: se cancela y se espera el final antes de cerrar y de liberar el búfer.
        unsafe {
            if self.armed {
                let mut bytes = 0;
                CancelIoEx(self.dir, &*self.overlapped);
                GetOverlappedResult(self.dir, &*self.overlapped, &mut bytes, 1);
            }
            CloseHandle(self.dir);
            CloseHandle(self.event);
        }
    }
}

/// "\\?\" + ruta absoluta + NUL, en UTF-16. No añade el prefijo si ya está.
pub fn to_verbatim_wide(path: &Path) -> Vec<u16> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    let encode = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let (prefix, rest) = if wide.starts_with(&encode(r"\\?\")) {
        (Vec::new(), &wide[..])
    } else if wide.starts_with(&encode(r"\\")) {
        (encode(r"\\?\UNC\"), &wide[2..])
    } else {
        (encode(r"\\?\"), &wide[..])
    };
    prefix.iter().chain(rest).copied().chain([0]).collect()
}
