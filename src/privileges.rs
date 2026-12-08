//! Elevation is requested only for an explicit network action. Credentials stay
//! in the DPAPI-protected settings file, never in command-line arguments.
use std::{mem::size_of, os::windows::ffi::OsStrExt, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, WAIT_OBJECT_0},
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    },
    UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Repair,
    Stop,
}

impl Action {
    fn flag(self) -> &'static str {
        match self {
            Self::Start => "--resume-start",
            Self::Repair => "--resume-repair",
            Self::Stop => "--resume-stop",
        }
    }
}

pub fn requested(args: &[String]) -> Option<Action> {
    match args.get(1)?.as_str() {
        "--resume-start" => Some(Action::Start),
        "--resume-repair" => Some(Action::Repair),
        "--resume-stop" => Some(Action::Stop),
        _ => None,
    }
}

pub fn is_elevated() -> Result<bool, String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut length = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        let error = std::io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 {
            Err(error.to_string())
        } else {
            Ok(elevation.TokenIsElevated != 0)
        }
    }
}

pub fn relaunch(action: Action) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let file: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let parameters: Vec<u16> = format!("{} --wait-for {}\0", action.flag(), std::process::id())
        .encode_utf16()
        .collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: 1,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let code = unsafe { GetLastError() };
        if code == ERROR_CANCELLED {
            Err("Startup was cancelled in Windows. Click Start network and allow access to create a network.".into())
        } else {
            Err(format!(
                "Windows could not request administrator permission: {}",
                std::io::Error::from_raw_os_error(code as i32)
            ))
        }
    } else {
        Ok(())
    }
}

/// Wait before acquiring the single-instance mutex; never kill the old process.
pub fn wait_for_parent(args: &[String]) -> Result<(), String> {
    if requested(args).is_none() {
        return Ok(());
    }
    let pid = args
        .get(2)
        .filter(|s| s.as_str() == "--wait-for")
        .and_then(|_| args.get(3))
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or("Invalid startup continuation parameters.")?;
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            // ERROR_INVALID_PARAMETER means the original process has already exited.
            if GetLastError() == 87 {
                return Ok(());
            }
            return Err("The previous window did not close in time. Close it and reopen the app.".into());
        }
        let result = WaitForSingleObject(process, 20_000);
        CloseHandle(process);
        if result == WAIT_OBJECT_0 {
            Ok(())
        } else {
            Err("The previous window is still open. Exit BlackoutNet and reopen it.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_launch_never_resumes_network_operations() {
        assert_eq!(requested(&["app.exe".into()]), None);
        assert_eq!(requested(&["app.exe".into(), "--diagnose".into()]), None);
        for action in [Action::Start, Action::Repair, Action::Stop] {
            assert_eq!(
                requested(&["app.exe".into(), action.flag().into()]),
                Some(action)
            );
        }
    }
}
