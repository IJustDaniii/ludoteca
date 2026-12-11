//! Lanzamiento de juegos y rastreo de su ejecución.
//!
//! Cada juego se lanza dentro de un Job Object de Windows con un puerto de finalización: el sistema avisa
//! cuando muere el ÚLTIMO proceso del árbol (el juego, el launcher que lo arrancó, sus hijos...). Es un
//! bloqueo por eventos, sin sondeo ni consumo de CPU mientras se juega.

use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum LaunchError {
    Other(String),
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let LaunchError::Other(s) = self;
        write!(f, "{s}")
    }
}

/// Minutos que cuenta una sesión: redondeo al minuto más cercano; lo que dura menos de 20 s no es una sesión.
pub fn session_minutes(d: Duration) -> i64 {
    let secs = d.as_secs() as i64;
    if secs < 20 {
        return 0;
    }
    ((secs + 30) / 60).max(1)
}

/// Prepara la línea de comandos. Los .bat/.cmd van por `cmd.exe /c`.
pub fn command_line(exe: &str, args: &str) -> String {
    let lower = exe.to_lowercase();
    let args = args.trim();
    if lower.ends_with(".bat") || lower.ends_with(".cmd") {
        format!("cmd.exe /c \"\"{exe}\" {args}\"")
    } else if args.is_empty() {
        format!("\"{exe}\"")
    } else {
        format!("\"{exe}\" {args}")
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    use windows::Win32::System::IO::{CreateIoCompletionPort, GetQueuedCompletionStatus};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_ASSOCIATE_COMPLETION_PORT, JobObjectAssociateCompletionPortInformation, SetInformationJobObject,
    };
    use windows::Win32::System::Threading::{CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, INFINITE, PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::core::{PCWSTR, PWSTR};

    const JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO: u32 = 4;
    const ERROR_ELEVATION_REQUIRED: i32 = 740;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    // Los HANDLE de `windows` no son Send; los envolvemos porque solo se usan desde el hilo que espera.
    pub struct SendHandle(HANDLE);
    unsafe impl Send for SendHandle {}

    pub enum Tracked {
        Job { job: SendHandle, port: SendHandle },
        /// Proceso elevado: se espera a su manejador principal.
        Process(SendHandle),
        /// Sin manejador utilizable: se vigila por nombre de imagen (sondeo ligero cada 5 s).
        ByName(String),
    }

    pub fn launch(exe: &str, args: &str, work_dir: &Path) -> Result<Tracked, LaunchError> {
        unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null()).map_err(|e| LaunchError::Other(format!("no se pudo crear el Job Object: {e}")))?;
            let port = CreateIoCompletionPort(INVALID_HANDLE_VALUE, None, 0, 1).map_err(|e| LaunchError::Other(format!("puerto de finalización: {e}")))?;
            let info = JOBOBJECT_ASSOCIATE_COMPLETION_PORT { CompletionKey: std::ptr::null_mut(), CompletionPort: port };
            SetInformationJobObject(
                job,
                JobObjectAssociateCompletionPortInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_ASSOCIATE_COMPLETION_PORT>() as u32,
            )
            .map_err(|e| LaunchError::Other(format!("no se pudo asociar el puerto: {e}")))?;

            let mut cmd = wide(&command_line(exe, args));
            let cwd = wide(&work_dir.to_string_lossy());
            let si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, ..Default::default() };
            let mut pi = PROCESS_INFORMATION::default();
            // Suspendido hasta estar dentro del Job: así ningún hijo escapa antes de asignarlo.
            let res = CreateProcessW(PCWSTR::null(), Some(PWSTR(cmd.as_mut_ptr())), None, None, false, CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT, None, PCWSTR(cwd.as_ptr()), &si, &mut pi);
            if let Err(e) = res {
                let _ = CloseHandle(job);
                let _ = CloseHandle(port);
                if e.code().0 as u32 & 0xFFFF == ERROR_ELEVATION_REQUIRED as u32 {
                    return launch_elevated(exe, args, work_dir);
                }
                return Err(LaunchError::Other(format!("no se pudo iniciar el juego: {e}")));
            }
            if let Err(e) = AssignProcessToJobObject(job, pi.hProcess) {
                // Si el proceso ya pertenece a un job que no admite anidar, se sigue sin rastrear el árbol.
                let _ = ResumeThread(pi.hThread);
                let _ = CloseHandle(pi.hThread);
                let _ = CloseHandle(job);
                let _ = CloseHandle(port);
                let _ = e;
                return Ok(Tracked::Process(SendHandle(pi.hProcess)));
            }
            ResumeThread(pi.hThread);
            let _ = CloseHandle(pi.hThread);
            let _ = CloseHandle(pi.hProcess);
            Ok(Tracked::Job { job: SendHandle(job), port: SendHandle(port) })
        }
    }

    fn launch_elevated(exe: &str, args: &str, work_dir: &Path) -> Result<Tracked, LaunchError> {
        unsafe {
            let verb = wide("runas");
            let file = wide(exe);
            let params = wide(args);
            let dir = wide(&work_dir.to_string_lossy());
            let mut sei = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: PCWSTR(verb.as_ptr()),
                lpFile: PCWSTR(file.as_ptr()),
                lpParameters: PCWSTR(params.as_ptr()),
                lpDirectory: PCWSTR(dir.as_ptr()),
                nShow: 1,
                ..Default::default()
            };
            ShellExecuteExW(&mut sei).map_err(|e| LaunchError::Other(format!("no se pudo iniciar como administrador: {e}")))?;
            if sei.hProcess.is_invalid() {
                let name = Path::new(exe).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                return Ok(Tracked::ByName(name));
            }
            Ok(Tracked::Process(SendHandle(sei.hProcess)))
        }
    }

    fn process_running(image: &str) -> bool {
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut found = false;
            if Process32FirstW(snap, &mut e).is_ok() {
                loop {
                    let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                    if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(image) {
                        found = true;
                        break;
                    }
                    if Process32NextW(snap, &mut e).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
            found
        }
    }

    impl Tracked {
        /// Bloquea hasta que termina todo el árbol de procesos y devuelve cuánto duró.
        pub fn wait(self) -> Duration {
            let start = Instant::now();
            unsafe {
                match self {
                    Tracked::Job { job, port } => {
                        loop {
                            let (mut code, mut key, mut ov) = (0u32, 0usize, std::ptr::null_mut());
                            let ok = GetQueuedCompletionStatus(port.0, &mut code, &mut key, &mut ov, INFINITE);
                            if ok.is_err() || code == JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO {
                                break;
                            }
                        }
                        let _ = CloseHandle(job.0);
                        let _ = CloseHandle(port.0);
                    }
                    Tracked::Process(h) => {
                        let r = WaitForSingleObject(h.0, INFINITE);
                        let _ = (r == WAIT_OBJECT_0, CloseHandle(h.0));
                    }
                    Tracked::ByName(name) => {
                        // Margen para que el proceso aparezca tras aceptar el UAC.
                        std::thread::sleep(Duration::from_secs(8));
                        while process_running(&name) {
                            std::thread::sleep(Duration::from_secs(5));
                        }
                    }
                }
            }
            start.elapsed()
        }
    }
}

#[cfg(windows)]
pub use imp::Tracked;

#[cfg(windows)]
pub fn launch(exe: &str, args: &str, work_dir: &Path) -> Result<Tracked, LaunchError> {
    imp::launch(exe, args, work_dir)
}

#[cfg(not(windows))]
pub struct Tracked;
#[cfg(not(windows))]
impl Tracked {
    pub fn wait(self) -> Duration { Duration::ZERO }
}
#[cfg(not(windows))]
pub fn launch(_: &str, _: &str, _: &Path) -> Result<Tracked, LaunchError> {
    Err(LaunchError::Other("solo Windows".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minutos_de_sesion() {
        assert_eq!(session_minutes(Duration::from_secs(5)), 0);
        assert_eq!(session_minutes(Duration::from_secs(25)), 1);
        assert_eq!(session_minutes(Duration::from_secs(89)), 1);
        assert_eq!(session_minutes(Duration::from_secs(90)), 2);
        assert_eq!(session_minutes(Duration::from_secs(3600)), 60);
    }

    #[test]
    fn linea_de_comandos() {
        assert_eq!(command_line("C:\\a b\\j.exe", ""), "\"C:\\a b\\j.exe\"");
        assert_eq!(command_line("C:\\j.exe", " -windowed -w 800 "), "\"C:\\j.exe\" -windowed -w 800");
        assert_eq!(command_line("C:\\run.bat", "x"), "cmd.exe /c \"\"C:\\run.bat\" x\"");
    }

    /// El juego de verdad es un proceso nieto: `cmd` arranca `ping` y termina enseguida.
    /// Si solo se esperara al primer proceso, la sesión duraría ~0 s; con el Job Object dura lo que el ping.
    #[cfg(windows)]
    #[test]
    fn el_job_espera_a_todo_el_arbol_de_procesos() {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let cmd = format!("{sys}\\System32\\cmd.exe");
        let t0 = Instant::now();
        let tracked = launch(&cmd, "/c start /b ping -n 4 127.0.0.1 >nul", Path::new(&sys)).expect("lanzar");
        let dur = tracked.wait();
        assert!(dur >= Duration::from_millis(2000), "esperó solo {dur:?}: se perdió el proceso nieto");
        assert!(t0.elapsed() < Duration::from_secs(20));
    }

    #[cfg(windows)]
    #[test]
    fn un_proceso_simple_termina_rapido() {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let cmd = format!("{sys}\\System32\\cmd.exe");
        let dur = launch(&cmd, "/c exit 0", Path::new(&sys)).expect("lanzar").wait();
        assert!(dur < Duration::from_secs(5), "{dur:?}");
    }

    #[cfg(windows)]
    #[test]
    fn un_ejecutable_inexistente_da_error() {
        assert!(launch("C:\\no\\existe\\x.exe", "", Path::new("C:\\")).is_err());
    }
}
