//! How many frames a second each Roblox really shows, in every login. Windows itself notes each frame a program puts
//! on screen (an event trace, what PresentMon reads); this counts them. Nothing is put into Roblox. Needs admin.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::core::{GUID, PCWSTR, PWSTR, w};

const NAME: PCWSTR = w!("PotatoFps");
/// Microsoft-Windows-DXGI
const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
/// a frame shown, the usual way and with overlays
const SHOWN: [u16; 2] = [42, 55];

static COUNTS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct Properties {
    p: EVENT_TRACE_PROPERTIES,
    /// Windows writes the trace's name after it
    name: [u16; 64],
}

fn properties() -> Properties {
    let mut p = Properties { p: Default::default(), name: [0; 64] };
    p.p.Wnode.BufferSize = size_of::<Properties>() as u32;
    p.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    p.p.Wnode.ClientContext = 1;
    p.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    p.p.BufferSize = 64;
    p.p.FlushTimer = 1;
    p.p.LoggerNameOffset = std::mem::offset_of!(Properties, name) as u32;
    p
}

/// A trace outlives the program that began it, so quitting has to end it.
pub fn stop() {
    unsafe {
        let _ = ControlTraceW(Default::default(), NAME, &mut properties().p, EVENT_TRACE_CONTROL_STOP);
    }
}

pub fn start() {
    std::thread::spawn(|| {
        stop();   // one a crashed Potato left behind
        unsafe {
            let (mut p, mut session) = (properties(), Default::default());
            if StartTraceW(&mut session, NAME, &mut p.p) != ERROR_SUCCESS {
                return;
            }
            // only these two kinds of event, so nothing else a game does is even recorded
            let ids: [u16; 4] = [1, SHOWN.len() as u16, SHOWN[0], SHOWN[1]];   // EVENT_FILTER_EVENT_ID: FilterIn, Reserved, Count, Events
            let mut filter = EVENT_FILTER_DESCRIPTOR { Ptr: ids.as_ptr() as u64, Size: size_of_val(&ids) as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
            let how = ENABLE_TRACE_PARAMETERS { Version: ENABLE_TRACE_PARAMETERS_VERSION_2, EnableFilterDesc: &mut filter, FilterDescCount: 1, ..Default::default() };
            if EnableTraceEx2(session, &DXGI, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0 as u32, 4, 0, 0, 0, Some(&how)) != ERROR_SUCCESS {
                return stop();
            }
            let mut log = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(NAME.0 as *mut _), ..Default::default() };
            log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log.Anonymous2.EventRecordCallback = Some(shown);
            let trace = OpenTraceW(&mut log);
            RUNNING.store(true, Ordering::Relaxed);
            let _ = ProcessTrace(&[trace], None, None);   // until stop()
            RUNNING.store(false, Ordering::Relaxed);
        }
    });
}

unsafe extern "system" fn shown(event: *mut EVENT_RECORD) {
    let head = unsafe { &(*event).EventHeader };
    if SHOWN.contains(&head.EventDescriptor.Id) {
        *COUNTS.lock().unwrap().get_or_insert_default().entry(head.ProcessId).or_default() += 1;
    }
}

/// Frames a second for each program since the last call. None: Windows isn't counting, or it's too soon to tell.
pub fn read() -> Option<HashMap<u32, f32>> {
    let mut since = SINCE.lock().unwrap();
    let took = since.map(|t| t.elapsed());
    if took.is_some_and(|t| t < Duration::from_secs(1)) {
        return None;
    }
    *since = Some(Instant::now());
    let counts = COUNTS.lock().unwrap().replace(HashMap::new()).unwrap_or_default();
    let secs = took.filter(|_| RUNNING.load(Ordering::Relaxed))?.as_secs_f32();
    Some(counts.into_iter().map(|(pid, n)| (pid, n as f32 / secs)).collect())
}
