//! Windows calls: Roblox clients in every session, their memory, Windows users, admin rights.

use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::{PCWSTR, PWSTR, w};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HLOCAL, LocalFree, LUID};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LookupAccountSidW, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SID_NAME_USE, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::Win32::System::RemoteDesktop::{ProcessIdToSessionId, WTSGetActiveConsoleSessionId};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX, OSVERSIONINFOW};
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetActiveProcessorCount, GetCurrentProcess, GetPriorityClass, GetProcessTimes, IDLE_PRIORITY_CLASS,
    PROCESS_NAME_WIN32, QueryFullProcessImageNameW,
    NORMAL_PRIORITY_CLASS, PROCESS_TERMINATE, TerminateProcess,
    OpenProcess, OpenProcessToken, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    ProcessPowerThrottling, SetPriorityClass, SetProcessAffinityMask, SetProcessInformation, ALL_PROCESSOR_GROUPS,
};

use crate::config::Priority;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const ROBLOX_EXE: &str = "RobloxPlayerBeta.exe";

/// One running Roblox window, in any session (RDP users included).
#[derive(Clone, Debug)]
pub struct Client {
    pub pid: u32,
    pub session: u32,
    /// the Windows account it runs as, as a SID string; matches `Profile::sid`
    pub sid: String,
    pub user: String,
    pub ram: u64,
    /// when it started (Windows file time), to tell newer clients from older ones
    pub started: u64,
    /// CPU time used so far (100 ns units), for its CPU % between two looks
    pub cpu_time: u64,
}

/// A Windows account on this PC that has Roblox installed.
#[derive(Clone, Debug)]
pub struct Profile {
    pub sid: String,
    pub name: String,
    pub local: PathBuf,
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

/// One Potato per login: the user found a pile of Potatoes under the tray's ^ arrow, each a running copy. A copy that
/// starts while another runs shows that one's window and quits. It waits a few seconds first, because an update
/// starts the new copy just before the old one closes.
pub fn already_running() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    for _ in 0..20 {
        if let Ok(h) = unsafe { CreateMutexW(None, false, w!("Local\\PotatoApp")) } {
            if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
                return false;   // ours now; the handle stays open until Potato exits
            }
            let _ = unsafe { CloseHandle(h) };
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    show_other_potato();
    true
}

/// Whether the Potato app (not a helper) runs in this login. It runs as admin and the helper doesn't, so the helper
/// may be refused its mutex: that means it's there too.
pub fn app_open_here() -> bool {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\PotatoApp")) } {
        Ok(h) => {
            let _ = unsafe { CloseHandle(h) };
            true
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// Bring the running Potato's window up (it may be minimized): a top-level window titled "Potato" from
/// another potato*.exe process, so a folder named Potato in File Explorer doesn't count.
fn show_other_potato() {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::core::BOOL;
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow};
    unsafe extern "system" fn add(h: HWND, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<isize>)).push(h.0 as isize) };
        BOOL(1)
    }
    let mut all: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    let me = std::process::id();
    for h in all {
        let hwnd = HWND(h as *mut _);
        let mut buf = [0u16; 16];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if String::from_utf16_lossy(&buf[..n]) != "Potato" || pid == me || !image_name(pid).is_some_and(|n| n.starts_with("potato")) {
            continue;
        }
        unsafe {
            let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
}

/// A process's exe file name, lowercase.
fn image_name(pid: u32) -> Option<String> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.is_ok();
    let _ = unsafe { CloseHandle(h) };
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    ok.then(|| path.rsplit('\\').next().unwrap_or_default().to_lowercase())
}

/// Start Potato again with admin rights (Windows asks first) and let this copy close.
pub fn relaunch_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe: Vec<u16> = exe.as_os_str().encode_wide_z();
    let r = unsafe { ShellExecuteW(None, w!("runas"), PCWSTR(exe.as_ptr()), None, None, SW_SHOWNORMAL) };
    r.0 as usize > 32
}

/// Rights an admin has but has to switch on: reaching other users' processes, and freeing the PC's RAM.
pub fn enable_privileges() {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).is_err() {
            return;
        }
        for name in [w!("SeDebugPrivilege"), w!("SeProfileSingleProcessPrivilege"), w!("SeIncreaseQuotaPrivilege")] {
            let mut luid = LUID::default();
            if LookupPrivilegeValueW(None, name, &mut luid).is_ok() {
                let mut tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
                tp.Privileges[0].Luid = luid;
                tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
                let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
            }
        }
        let _ = CloseHandle(token);
    }
}

pub fn clients() -> Vec<Client> {
    pids_named(ROBLOX_EXE).into_iter().map(client).collect()
}

/// Processes whose exe name starts with this (lowercase): a downloaded Potato may be "potato (1).exe".
pub fn pids_starting(name: &str) -> Vec<u32> {
    all_processes().into_iter().filter(|(_, _, exe)| exe.starts_with(name)).map(|(pid, ..)| pid).collect()
}

/// Every running process with this exe name, in any session.
pub fn pids_named(exe: &str) -> Vec<u32> {
    pids_of(&[exe])
}

/// Free the RAM of these programs in every RDP login: not Windows' own session 0, nor the login at the PC's screen.
pub fn trim_rdps(exes: &[&str]) {
    let console = console_session();
    for pid in pids_of(exes) {
        let mut session = 0;
        if unsafe { ProcessIdToSessionId(pid, &mut session) }.is_ok() && session != 0 && session != console {
            trim(pid);
        }
    }
}

/// Every running process with one of these exe names, in any session. One look at the PC's programs, however many names.
pub fn pids_of(exes: &[&str]) -> Vec<u32> {
    all_processes().into_iter().filter(|(_, _, name)| exes.iter().any(|x| name.eq_ignore_ascii_case(x))).map(|(pid, ..)| pid).collect()
}

/// The svchost.exe that runs Windows' Remote Desktop service.
pub fn rdp_service_pid() -> Option<u32> {
    use windows::Win32::System::Services::{CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_QUERY_STATUS, SERVICE_STATUS_PROCESS};
    unsafe {
        let manager = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).ok()?;
        let mut buf = [0u8; size_of::<SERVICE_STATUS_PROCESS>()];
        let mut pid = None;
        if let Ok(service) = OpenServiceW(manager, w!("TermService"), SERVICE_QUERY_STATUS) {
            if QueryServiceStatusEx(service, SC_STATUS_PROCESS_INFO, Some(&mut buf), &mut 0).is_ok() {
                pid = Some(buf.as_ptr().cast::<SERVICE_STATUS_PROCESS>().read_unaligned().dwProcessId).filter(|p| *p != 0);
            }
            let _ = CloseServiceHandle(service);
        }
        let _ = CloseServiceHandle(manager);
        pid
    }
}

/// A program as the CPU balancer sees it (balance.rs).
pub struct Program {
    pub key: crate::balance::Key,
    pub parent: u32,
    pub name: String,
    /// CPU time used so far (100 ns units)
    pub cpu_time: u64,
}

/// When a process started and the CPU time it used, both in 100 ns units.
unsafe fn times(process: HANDLE) -> Option<(u64, u64)> {
    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user).ok()? };
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some((t(created), t(kernel) + t(user)))
}

/// Every program in this login, and services. Other logins are alts: Roblox and its macros.
pub fn programs() -> Vec<Program> {
    let here = current_session();
    all_processes().into_iter().filter_map(|(pid, parent, name)| {
        let mut session = 0;
        unsafe {
            ProcessIdToSessionId(pid, &mut session).ok()?;
            if session != 0 && session != here {
                return None;
            }
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let t = times(h);
            let _ = CloseHandle(h);
            let (started, cpu_time) = t?;
            Some(Program { key: (pid, started), parent, name, cpu_time })
        }
    }).collect()
}

/// The program whose window is in front.
pub fn front_program() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

/// Programs that are AutoHotkey macros whatever their exe is called: each has a hidden window of this class.
pub fn macro_programs() -> Vec<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    let mut out = Vec::new();
    let mut last = None;
    while let Ok(win) = unsafe { FindWindowExW(None, last, w!("AutoHotkey"), None) } {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(win, Some(&mut pid)) };
        out.push(pid);
        last = Some(win);
    }
    out
}

pub fn is_slowed(key: crate::balance::Key) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, key.0) else { return false };
        let yes = times(h).is_some_and(|t| t.0 == key.1) && GetPriorityClass(h) == BELOW_NORMAL_PRIORITY_CLASS.0;
        let _ = CloseHandle(h);
        yes
    }
}

/// Put a program behind the others, or back to normal. Only one that is at normal is slowed and only one that is still
/// slowed goes back, so a priority somebody picked stays. Windows' own programs are never touched.
pub fn slow_down(key: crate::balance::Key, slow: bool) -> bool {
    let (from, to) = if slow { (NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS) } else { (BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS) };
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, key.0) else { return false };
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let windows = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()).to_lowercase() + "\\";
        let ours = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len).is_ok()
            && !String::from_utf16_lossy(&path[..len as usize]).to_lowercase().starts_with(&windows);
        let ok = (ours || !slow) && times(h).is_some_and(|t| t.0 == key.1) && GetPriorityClass(h) == from.0 && SetPriorityClass(h, to).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

/// A PowerShell window the person can see and use, running this.
pub fn open_script(script: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const NEW_CONSOLE: u32 = 0x10;
    std::process::Command::new("powershell").args(["-NoProfile", "-NoExit", "-Command", script]).creation_flags(NEW_CONSOLE).spawn().is_ok()
}

/// Every process, the one that started it, and its exe's name, lowercase.
fn all_processes() -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase()));
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn client(pid: u32) -> Client {
    let mut session = 0;
    let _ = unsafe { ProcessIdToSessionId(pid, &mut session) };
    let mut c = Client { pid, session, sid: String::new(), user: String::new(), ram: 0, started: 0, cpu_time: 0 };
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION, false, pid)
            .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
        else {
            return c;
        };
        let mut mem = PROCESS_MEMORY_COUNTERS::default();
        if K32GetProcessMemoryInfo(h, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).as_bool() {
            c.ram = mem.WorkingSetSize as u64;
        }
        let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user).is_ok() {
            let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
            c.started = t(created);
            c.cpu_time = t(kernel) + t(user);
        }
        if let Some((sid, user)) = owner(h) {
            c.sid = sid;
            c.user = user;
        }
        let _ = CloseHandle(h);
    }
    c
}

/// The account a process runs as: (SID string, user name).
unsafe fn owner(process: HANDLE) -> Option<(String, String)> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()? };
    let mut buf = vec![0u8; 256];
    let mut len = 0;
    let got = unsafe { GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as *mut c_void), buf.len() as u32, &mut len) };
    let _ = unsafe { CloseHandle(token) };
    got.ok()?;
    let sid = unsafe { (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid };
    let mut text = PWSTR::null();
    unsafe { ConvertSidToStringSidW(sid, &mut text).ok()? };
    let sid_text = unsafe { text.to_string().unwrap_or_default() };
    unsafe { LocalFree(Some(HLOCAL(text.0 as *mut c_void))) };
    let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
    let (mut nl, mut dl, mut use_) = (256u32, 256u32, SID_NAME_USE::default());
    let user = unsafe {
        LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut nl, Some(PWSTR(domain.as_mut_ptr())), &mut dl, &mut use_)
    }
    .map(|_| String::from_utf16_lossy(&name[..nl as usize]))
    .unwrap_or_default();
    Some((sid_text, user))
}

/// The Windows login session at the PC's own screen; every other session is someone connected over RDP.
pub fn console_session() -> u32 {
    unsafe { WTSGetActiveConsoleSessionId() }
}

/// Windows' "Animation effects" setting (Settings, Accessibility, Visual effects).
pub fn animations_on() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows::core::BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}

/// Minutes since midnight, PC time.
pub fn local_minutes() -> u32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    t.wHour as u32 * 60 + t.wMinute as u32
}

/// Whether a Task Scheduler task by this name is there.
pub fn task_exists(name: &str) -> bool {
    run("schtasks", &["/Query", "/TN", name])
}

pub fn delete_task(name: &str) {
    if task_exists(name) {
        run("schtasks", &["/Delete", "/TN", name, "/F"]);
    }
}

/// Add Potato to Windows' startup programs for every user (Some: the command), or take it out (None). It shows in
/// Task Manager's Startup tab and Settings > Apps > Startup, where it can be turned off.
pub fn set_startup(command: Option<&str>) -> bool {
    use windows::Win32::System::Registry::{KEY_SET_VALUE, REG_SZ, RegDeleteValueW, RegSetValueExW};
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"), None, KEY_SET_VALUE, &mut key).is_err() {
            return false;
        }
        let ok = match command {
            Some(c) => {
                let v = std::ffi::OsStr::new(c).encode_wide_z();
                RegSetValueExW(key, w!("Potato"), None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), v.len() * 2))).is_ok()
            }
            None => {
                let _ = RegDeleteValueW(key, w!("Potato"));   // not there is fine
                true
            }
        };
        let _ = RegCloseKey(key);
        ok
    }
}

/// Run a Windows command without a console window; true if it worked.
pub fn run(program: &str, args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(program).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
}

/// Close a Roblox client.
pub fn close(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let ok = TerminateProcess(h, 0).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

/// The SID of the account this copy of Potato runs as.
pub fn current_sid() -> String {
    unsafe { owner(GetCurrentProcess()) }.map(|(sid, _)| sid).unwrap_or_default()
}

/// Move a client's memory out to the page file, Roblox pulls back what it uses.
pub fn trim(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, false, pid) else { return false };
        let ok = K32EmptyWorkingSet(h).as_bool();
        let _ = CloseHandle(h);
        ok
    }
}

/// Logical cores (threads) on the PC.
pub fn logical_cores() -> usize {
    unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) as usize }
}

/// The CPU's physical cores (the guide counts RDPs from these and the logical processors).
pub fn physical_cores() -> usize {
    use windows::Win32::System::SystemInformation::{GetLogicalProcessorInformation, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION};
    let mut len = 0u32;
    unsafe {
        let _ = GetLogicalProcessorInformation(None, &mut len);
        let mut buf = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); len as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>() + 1];
        if GetLogicalProcessorInformation(Some(buf.as_mut_ptr()), &mut len).is_err() {
            return logical_cores();
        }
        buf.truncate(len as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>());
        buf.iter().filter(|i| i.Relationship == RelationProcessorCore).count().max(1)
    }
}

/// The CPU's rated speed in MHz, as Windows lists it (the guide's "Base Speed"), or 0 if it can't be read.
pub fn base_mhz() -> u32 {
    use windows::Win32::System::Registry::RRF_RT_REG_DWORD;
    let mut mhz = 0u32;
    let mut size = 4u32;
    let ok = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("~MHz"), RRF_RT_REG_DWORD, None,
                     Some((&mut mhz as *mut u32).cast()), Some(&mut size))
    };
    if ok.is_ok() { mhz } else { 0 }
}

/// How one client should use the CPU. Off values put it back to Windows' normal.
pub struct Cpu {
    pub priority: Priority,
    /// None: every core
    pub cores: Option<u64>,
    pub efficiency: bool,
    pub fewer_wakeups: bool,
}

/// Windows 11 is version 10.0 too; only its build number tells it apart.
pub fn windows_11() -> bool {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        unsafe { RtlGetVersion(&mut v) };
        v.dwBuildNumber
    }) >= 22000
}

/// Set a client's priority, cores and Efficiency Mode. Returns false if Windows refused.
pub fn set_cpu(pid: u32, cpu: &Cpu) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let class = match cpu.priority {
            Priority::Normal => NORMAL_PRIORITY_CLASS,
            Priority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
            Priority::Idle => IDLE_PRIORITY_CLASS,
        };
        let all = if logical_cores() >= 64 { u64::MAX } else { (1u64 << logical_cores()) - 1 };
        let mut ok = SetPriorityClass(h, class).is_ok();
        ok &= SetProcessAffinityMask(h, cpu.cores.unwrap_or(all) as usize).is_ok();
        // Windows 10 refuses the whole call when it holds the timer part, Efficiency Mode with it. Off leaves the
        // timer to Windows, as if Potato never touched it.
        let timer = if cpu.fewer_wakeups && windows_11() { PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION } else { 0 };
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | timer,
            StateMask: if cpu.efficiency { PROCESS_POWER_THROTTLING_EXECUTION_SPEED | timer } else { timer },
        };
        ok &= SetProcessInformation(h, ProcessPowerThrottling, &state as *const _ as *const c_void,
                                    size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    fn NtSetSystemInformation(class: i32, info: *const c_void, len: u32) -> i32;
    fn NtQueryInformationProcess(process: HANDLE, class: i32, info: *mut c_void, len: u32, written: *mut u32) -> i32;
}

/// The command line a client was started with (the same text Task Manager shows), to find a private server.
pub fn command_line(pid: u32) -> Option<String> {
    const PROCESS_COMMAND_LINE_INFORMATION: i32 = 60;
    #[repr(C)]
    struct UnicodeString {
        length: u16,
        _max: u16,
        buffer: *const u16,
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut len = 0u32;
        let _ = NtQueryInformationProcess(h, PROCESS_COMMAND_LINE_INFORMATION, std::ptr::null_mut(), 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(2)];   // u64s keep the pointer inside aligned
        let ok = len > 0 && NtQueryInformationProcess(h, PROCESS_COMMAND_LINE_INFORMATION, buf.as_mut_ptr() as *mut c_void, len, &mut len) >= 0;
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let s = &*(buf.as_ptr() as *const UnicodeString);
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(s.buffer, s.length as usize / 2)))
    }
}

/// Open a Roblox join link in this session, as this user.
pub fn launch(link: &str) -> bool {
    let link: Vec<u16> = link.encode_utf16().chain([0]).collect();
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(link.as_ptr()), None, None, SW_SHOWNORMAL) }.0 as usize > 32
}

/// The login session this copy of Potato runs in.
pub fn current_session() -> u32 {
    let mut s = 0;
    let _ = unsafe { ProcessIdToSessionId(std::process::id(), &mut s) };
    s
}

/// Free the RAM of every program and of Windows itself. Needs admin. True when the programs' part worked; Windows
/// versions that lack one of the smaller steps skip it.
pub fn clean_ram() -> bool {
    const MEMORY_LIST: i32 = 80;
    const EMPTY_WORKING_SETS: u32 = 2;
    // only the least useful cached files: dropping the whole list makes the PC stutter while it reads them again
    const PURGE_LOW_PRIORITY_STANDBY: u32 = 5;
    const FILE_CACHE: i32 = 81;
    const COMBINE_MEMORY: i32 = 130;
    const REGISTRY_CACHE: i32 = 155;
    #[repr(C)]
    #[derive(Default)]
    struct FileCache {
        current: usize,
        peak: usize,
        faults: u32,
        minimum: usize,
        maximum: usize,
        current_with_transition: usize,
        peak_with_transition: usize,
        repurposed: u32,
        flags: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Combine {
        handle: usize,
        pages: usize,
        flags: u32,
    }
    fn set<T>(class: i32, value: &T) -> bool {
        unsafe { NtSetSystemInformation(class, value as *const T as *const c_void, size_of::<T>() as u32) >= 0 }
    }
    let ok = set(MEMORY_LIST, &EMPTY_WORKING_SETS);
    set(FILE_CACHE, &FileCache { minimum: usize::MAX, maximum: usize::MAX, ..Default::default() });   // both at MAX: empty it now
    // write files still waiting in RAM to their drives; by itself, a slow drive would hold up the window
    std::thread::spawn(|| for drive in 'C'..='Z' {
        if let Ok(volume) = std::fs::OpenOptions::new().write(true).open(format!(r"\\.\{drive}:")) {
            let _ = volume.sync_all();
        }
    });
    set(MEMORY_LIST, &PURGE_LOW_PRIORITY_STANDBY);
    unsafe { NtSetSystemInformation(REGISTRY_CACHE, std::ptr::null(), 0) };
    set(COMBINE_MEMORY, &Combine::default());
    ok
}

/// A Windows notification from Potato's tray icon (Windows shows tray balloons as toasts).
pub fn notify(text: &str) {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;
    // A real toast (tray balloons are held back while the PC is idle or a window fills the screen). An unpackaged app
    // needs its name registered under AppUserModelId first; Windows shows that name and icon on the toast.
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let icon = esc(&register_toast_name().to_string_lossy());
    let xml = format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><image placement=\"appLogoOverride\" src=\"file:///{icon}\"/></binding></visual></toast>", esc(text));
    let show = || -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(xml))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(TOAST_ID))?.Show(&ToastNotification::CreateToastNotification(&doc)?)
    };
    let _ = show();
}

const TOAST_ID: &str = "Potato";

/// Registers once, then returns the icon file the toast shows.
fn register_toast_name() -> &'static std::path::Path {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCreateKeyExW, RegSetValueExW};
    static ICON: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let icon = crate::engine::config_path().with_file_name("icon.png");
        let _ = std::fs::write(&icon, include_bytes!("../assets/icon.png"));
        let mut key = HKEY::default();
        let sub = std::ffi::OsStr::new(&format!("Software\\Classes\\AppUserModelId\\{TOAST_ID}")).encode_wide_z();
        unsafe {
            if RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_ok() {
                for (name, value) in [("DisplayName", std::ffi::OsString::from("Potato")), ("IconUri", icon.clone().into_os_string())] {
                    let v = value.encode_wide_z();
                    let bytes = std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), v.len() * 2);
                    let _ = RegSetValueExW(key, PCWSTR(std::ffi::OsStr::new(name).encode_wide_z().as_ptr()), None, REG_SZ, Some(bytes));
                }
                let _ = RegCloseKey(key);
            }
        }
        icon
    })
}

/// Windows keeps its own copies of a program's icon, so after an update the taskbar, desktop shortcuts and search would
/// go on showing the old one.
pub fn refresh_icon(exe: &std::path::Path) {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLAGS, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify};
    let path = exe.as_os_str().encode_wide_z();
    unsafe {
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(path.as_ptr().cast()), None);
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLAGS(SHCNF_IDLIST.0), None, None);
    }
    // search has its own folder of icon pictures, named after each program; it makes a missing one again
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    let Ok(apps) = std::fs::read_dir(PathBuf::from(local).join("Packages")) else { return };
    for app in apps.flatten().filter(|a| a.file_name().to_string_lossy().starts_with("Microsoft.Windows.Search")) {
        let Ok(sizes) = std::fs::read_dir(app.path().join("LocalState").join("AppIconCache")) else { continue };
        for icon in sizes.flatten().filter_map(|d| std::fs::read_dir(d.path()).ok()).flatten().flatten() {
            if icon.file_name().to_string_lossy().to_lowercase().contains("potato_exe") {
                let _ = std::fs::remove_file(icon.path());
            }
        }
    }
}

/// Out of sight in File Explorer.
pub fn hide_file(file: &std::path::Path) {
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};
    let path = file.as_os_str().encode_wide_z();
    let _ = unsafe { SetFileAttributesW(windows::core::PCWSTR(path.as_ptr()), FILE_ATTRIBUTE_HIDDEN) };
}

/// (in use, total) bytes of RAM.
pub fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return (0, 0);
    }
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

/// How long the PC's cores have been idle and how long in all, added up over every core.
pub fn cpu_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { windows::Win32::System::Threading::GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return (0, 0);
    }
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    (t(idle), t(kernel) + t(user))   // Windows counts idle as part of kernel
}

/// Every Windows account on the PC with Roblox installed, from the registry's profile list.
pub fn profiles() -> Vec<Profile> {
    let mut out = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList"), None, KEY_READ, &mut key).is_err() {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = 256u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            let sid = String::from_utf16_lossy(&name[..len as usize]);
            if !sid.starts_with("S-1-5-21-") {
                continue;   // system accounts
            }
            let mut buf = [0u16; 520];
            let mut size = (buf.len() * 2) as u32;
            let sub: Vec<u16> = sid.encode_utf16().chain([0]).collect();
            if RegGetValueW(key, PCWSTR(sub.as_ptr()), w!("ProfileImagePath"), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                            None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut size)).is_err() {
                continue;
            }
            let home = PathBuf::from(String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]));
            let local = home.join("AppData").join("Local");
            if local.join("Roblox").is_dir() {
                let name = home.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| sid.clone());
                out.push(Profile { sid, name, local });
            }
        }
        let _ = RegCloseKey(key);
    }
    out
}

trait WideZ {
    fn encode_wide_z(&self) -> Vec<u16>;
}

impl WideZ for std::ffi::OsStr {
    fn encode_wide_z(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain([0]).collect()
    }
}

/// Run a PowerShell script with no window. `env` carries values (like passwords) that mustn't show in the command
/// line. The script is passed as plain text: antivirus can read it. Ok(output), or Err(its first error).
pub fn powershell(script: &str, env: &[(&str, &str)]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    // progress bars (Expand-Archive, Unregister-ScheduledTask...) fail with no console window, and take the script down
    let script = format!("$ProgressPreference = 'SilentlyContinue'\n{script}");
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .envs(env.iter().copied()).creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        Ok(text(&out.stdout))
    } else {
        let err = text(&out.stderr);
        Err(err.lines().find(|l| !l.trim().is_empty()).unwrap_or("PowerShell Failed").to_string())
    }
}

/// Why Windows won't take this password for a user of this PC, or None when it's right. A reason other than the
/// password itself (a sign-in rule, say) means the password was accepted.
pub fn login_problem(user: &str, password: &str) -> Option<&'static str> {
    use windows::Win32::Foundation::{ERROR_ACCOUNT_LOCKED_OUT, ERROR_LOGON_FAILURE, HANDLE};
    use windows::Win32::Security::{LOGON32_LOGON_NETWORK, LOGON32_PROVIDER_DEFAULT, LogonUserW};
    let [user, here, pass] = [user, ".", password].map(|t| std::ffi::OsStr::new(t).encode_wide_z());
    let mut token = HANDLE::default();
    let tried = unsafe { LogonUserW(PCWSTR(user.as_ptr()), PCWSTR(here.as_ptr()), PCWSTR(pass.as_ptr()), LOGON32_LOGON_NETWORK, LOGON32_PROVIDER_DEFAULT, &mut token) };
    match tried {
        Ok(()) => {
            let _ = unsafe { CloseHandle(token) };
            None
        }
        Err(e) if e.code() == ERROR_LOGON_FAILURE.to_hresult() => Some("That Password Is Wrong"),
        Err(e) if e.code() == ERROR_ACCOUNT_LOCKED_OUT.to_hresult() => Some("Windows Locked This Account After Too Many Tries. Wait 10 Minutes"),
        Err(_) => None,
    }
}

/// The login `save_rdp_login` stored for a Remote Desktop address, as (user, password).
pub fn read_rdp_login(host: &str) -> Option<(String, String)> {
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW};
    let target = std::ffi::OsStr::new(&format!("TERMSRV/{host}")).encode_wide_z();
    let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut cred).ok()?;
        let c = &*cred;
        let blob = if c.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize) };
        let pass = String::from_utf16_lossy(&blob.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect::<Vec<_>>());
        let user = c.UserName.to_string().unwrap_or_default();
        CredFree(cred as *const c_void);
        Some((user, pass))
    }
}

/// Save a Remote Desktop login in Credential Manager (what `cmdkey /generic:TERMSRV/<host>` does), so mstsc
/// signs in without asking and the password never sits in a file or a command line.
pub fn save_rdp_login(host: &str, user: &str, password: &str) -> bool {
    use windows::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW};
    let mut target = std::ffi::OsStr::new(&format!("TERMSRV/{host}")).encode_wide_z();
    let mut name = std::ffi::OsStr::new(user).encode_wide_z();
    let blob: Vec<u8> = password.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(name.as_mut_ptr()),
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0) }.is_ok()
}

/// The port Remote Desktop listens on (3389 unless someone changed it).
pub fn rdp_port() -> u16 {
    use windows::Win32::System::Registry::RRF_RT_REG_DWORD;
    let (mut port, mut size) = (0u32, 4u32);
    let ok = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Control\\Terminal Server\\WinStations\\RDP-Tcp"), w!("PortNumber"),
                     RRF_RT_REG_DWORD, None, Some(&mut port as *mut _ as *mut c_void), Some(&mut size))
    }.is_ok();
    if ok && port > 0 { port as u16 } else { 3389 }
}

/// Tick "Don't ask me again for connections to this computer" for a loopback address, so opening Potato's
/// unsigned .rdp files skips the unknown publisher prompt. 0x4c covers the clipboard and printers those files allow.
pub fn trust_rdp_file(host: &str) {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, RegCreateKeyExW, RegSetValueExW};
    let mut key = HKEY::default();
    let name = std::ffi::OsStr::new(host).encode_wide_z();
    unsafe {
        if RegCreateKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Terminal Server Client\\LocalDevices"), None, None,
            REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_ok() {
            let _ = RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_DWORD, Some(&0x4c_u32.to_le_bytes()));
            let _ = RegCloseKey(key);
        }
    }
}
