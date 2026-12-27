//! Native Windows shell around the existing CEASER NIX brain and client.
//! Dry-run only: Drive mode is not exposed by this UI.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("ceaser-nix-windows-desktop can only run on Windows");
}

#[cfg(windows)]
mod app {
    use serde::{Deserialize, Serialize};
    use std::{
        ffi::c_void,
        io::{BufRead, BufReader},
        net::{SocketAddr, TcpStream},
        os::windows::io::{AsHandle, AsRawHandle},
        path::PathBuf,
        process::{Child, Command, Stdio},
        sync::{
            Arc, Mutex, OnceLock,
            atomic::{AtomicBool, Ordering},
            mpsc::{self, Receiver, Sender},
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };
    use windows::{
        Win32::{
            Foundation::{
                CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
            },
            Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
            Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW},
            System::JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JobObjectExtendedLimitInformation, SetInformationJobObject,
            },
            System::LibraryLoader::GetModuleHandleW,
            System::Threading::CreateMutexW,
            UI::{
                HiDpi::GetDpiForWindow,
                Input::KeyboardAndMouse::{
                    EnableWindow, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, SetFocus, UnregisterHotKey,
                    VK_SPACE,
                },
                Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW},
                WindowsAndMessaging::*,
            },
        },
        core::{PCWSTR, w},
    };

    const INPUT: usize = 101;
    const OUTPUT: usize = 102;
    const STATUS: usize = 103;
    const RUN: usize = 104;
    const STOP: usize = 105;
    const SETTINGS: usize = 106;
    const HISTORY: usize = 107;
    const TRAY_OPEN: usize = 108;
    const TRAY_HIDE: usize = 109;
    const TRAY_QUIT: usize = 110;
    const RESTART_BRAIN: usize = 111;
    const TRAY_STATUS: usize = 112;
    const TRAY_SETTINGS: usize = 113;
    const TRAY_STOP: usize = 114;
    const TRAY_RESTART: usize = 115;
    const OVERLAY: usize = 116;
    const SETTINGS_SAVE: usize = 120;
    const SETTINGS_CANCEL: usize = 121;
    const SETTINGS_LABEL: usize = 122;
    const PROVIDER_SPEC: usize = 123;
    const SETTINGS_HELP: usize = 124;
    const VOICE_DEMO: usize = 125;
    const VOICE_CANCEL: usize = 126;
    const PRIVACY: usize = 127;
    const MEMORY: usize = 128;
    const EDIT_SET_SELECTION: u32 = 0x00B1;
    const HOTKEY_ASSISTANT: i32 = 1;
    const TIMER: usize = 1;
    const TRAY_CALLBACK: u32 = WM_APP + 1;

    const APPLE_REFERENCE_UNIX_OFFSET: f64 = 978_307_200.0;

    #[derive(Clone, Debug, Deserialize, Serialize)]
    struct HistoryRecord {
        id: String,
        run: Option<String>,
        title: String,
        state: String,
        started: f64,
        ended: Option<f64>,
        mode: String,
        #[serde(default)]
        notes: Vec<String>,
        #[serde(default)]
        steps: Vec<serde_json::Value>,
    }

    #[derive(Clone, Debug, Deserialize)]
    struct MemoryEntry {
        text: String,
        at: String,
    }

    #[derive(Clone, Debug, Deserialize)]
    struct MemoryContents {
        version: u32,
        #[serde(default)]
        tasks: Vec<MemoryEntry>,
        #[serde(default)]
        preferences: Vec<MemoryEntry>,
    }

    struct State {
        input: isize,
        output: isize,
        status: isize,
        run: isize,
        stop: isize,
        events: Receiver<String>,
        tx: Sender<String>,
        brain: Arc<Mutex<Option<Child>>>,
        task: Arc<Mutex<Option<Child>>>,
        brain_start: Option<JoinHandle<()>>,
        shutdown: Arc<AtomicBool>,
        job: Arc<JobObject>,
        fake_client: bool,
        task_running: bool,
        brain_ready: bool,
        current_task: Option<String>,
        current_history_id: Option<String>,
        history: Vec<HistoryRecord>,
        history_file_error: Option<String>,
        cancelled: Arc<AtomicBool>,
        client: PathBuf,
        tray_added: bool,
        overlay: bool,
        normal_rect: windows::Win32::Foundation::RECT,
        hotkey_registered: bool,
        settings_visible: bool,
        voice_state: usize,
    }
    static STATE: OnceLock<Mutex<Option<State>>> = OnceLock::new();

    struct JobObject(HANDLE);
    unsafe impl Send for JobObject {}
    unsafe impl Sync for JobObject {}
    impl JobObject {
        fn create() -> Result<Arc<Self>, String> {
            unsafe {
                let handle =
                    CreateJobObjectW(None, None).map_err(|e| format!("cannot create child-process job: {e}"))?;
                let info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
                    BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                        LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                if let Err(error) = SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const c_void,
                    std::mem::size_of_val(&info) as u32,
                ) {
                    let _ = CloseHandle(handle);
                    return Err(format!("cannot configure child-process cleanup: {error}"));
                }
                Ok(Arc::new(Self(handle)))
            }
        }

        fn assign(&self, child: &Child) -> Result<(), String> {
            let process = HANDLE(child.as_handle().as_raw_handle() as *mut c_void);
            unsafe { AssignProcessToJobObject(self.0, process).map_err(|e| e.to_string()) }
        }
    }

    struct InstanceMutex(HANDLE);
    impl InstanceMutex {
        fn acquire() -> Result<Option<Self>, String> {
            unsafe {
                let handle = CreateMutexW(None, false, w!("Local\\CEASER-NIX-Desktop"))
                    .map_err(|error| format!("cannot create application instance guard: {error}"))?;
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    Ok(None)
                } else {
                    Ok(Some(Self(handle)))
                }
            }
        }
    }
    impl Drop for InstanceMutex {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    impl Drop for JobObject {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    fn state() -> &'static Mutex<Option<State>> {
        STATE.get_or_init(|| Mutex::new(None))
    }

    pub fn run() -> Result<(), String> {
        if activate_existing_window() {
            return Ok(());
        }
        let Some(_instance) = InstanceMutex::acquire()? else {
            for _ in 0..20 {
                if activate_existing_window() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(50));
            }
            return Err("CEASER NIX is already starting. Open it from the system tray when ready.".into());
        };
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let client = exe.with_file_name("ceaser-nix-windows.exe");
        if !client.is_file() {
            return Err(format!("Windows engine missing beside app: {}", client.display()));
        }
        let (tx, events) = mpsc::channel();
        let (history, history_file_error) = load_history();
        let brain = Arc::new(Mutex::new(None));
        let task = Arc::new(Mutex::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));
        let job = JobObject::create()?;
        let fake_client = fake_client_requested();
        *state().lock().map_err(|_| "desktop state unavailable")? = Some(State {
            input: 0,
            output: 0,
            status: 0,
            run: 0,
            stop: 0,
            events,
            tx: tx.clone(),
            brain: brain.clone(),
            task: task.clone(),
            brain_start: None,
            shutdown: shutdown.clone(),
            job: job.clone(),
            fake_client,
            task_running: false,
            brain_ready: false,
            current_task: None,
            current_history_id: None,
            history,
            history_file_error,
            cancelled: Arc::new(AtomicBool::new(false)),
            client,
            tray_added: false,
            overlay: false,
            normal_rect: windows::Win32::Foundation::RECT::default(),
            hotkey_registered: false,
            settings_visible: false,
            voice_state: 5,
        });
        unsafe {
            let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
            let module = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = w!("CeaserNixDesktopWindow");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: HINSTANCE(module.0),
                lpszClassName: class,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err("could not register desktop window".into());
            }
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                w!("CEASER NIX"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                520,
                620,
                None,
                None,
                Some(HINSTANCE(module.0)),
                None,
            )
            .map_err(|e| format!("could not create desktop window: {e}"))?;
            let shortcut_ok = RegisterHotKey(
                Some(hwnd),
                HOTKEY_ASSISTANT,
                MOD_ALT | MOD_CONTROL | MOD_NOREPEAT,
                VK_SPACE.0 as u32,
            )
            .is_ok();
            if let Some(s) = state().lock().unwrap().as_mut() {
                s.hotkey_registered = shortcut_ok;
                if !shortcut_ok {
                    set_status(s, shortcut_unavailable_status());
                }
            }
            let starter = start_brain(brain, tx, shutdown, job);
            if let Some(s) = state().lock().unwrap().as_mut() {
                s.brain_start = Some(starter);
            }
            add_tray(hwnd);
            run_first_launch_setup(hwnd);
            let _ = SetTimer(Some(hwnd), TIMER, 120, None);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        cleanup();
        Ok(())
    }

    fn activate_existing_window() -> bool {
        unsafe {
            let Ok(existing) = FindWindowW(w!("CeaserNixDesktopWindow"), w!("CEASER NIX")) else {
                return false;
            };
            if existing.is_invalid() {
                return false;
            }
            let _ = ShowWindow(existing, SW_RESTORE);
            let _ = SetForegroundWindow(existing);
            true
        }
    }

    fn shortcut_unavailable_status() -> &'static str {
        "Global shortcut unavailable. Use the window or system tray to open CEASER NIX."
    }

    fn run_first_launch_setup(hwnd: HWND) {
        let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
            return;
        };
        let config_exists = home.join(".config\\ceaser-nix\\config.toml").is_file();
        let marker = setup_marker_path();
        if config_exists
            || std::env::var_os("CEASER_NIX_PROVIDER").is_some()
            || marker.as_ref().is_some_and(|p| p.is_file())
        {
            return;
        }
        let answer = unsafe {
            MessageBoxW(
                Some(hwnd),
                w!(
                    "Welcome to CEASER NIX. The local brain runs on this computer; requests may be sent to the provider you configure. Provider credentials stay in environment variables. Each screen-sharing task asks before sharing the primary display, and this app currently uses dry-run only. Voice and Drive mode are unavailable. Set up a provider and model now?"
                ),
                w!("CEASER NIX first launch"),
                MB_YESNO | MB_ICONINFORMATION | MB_DEFBUTTON1,
            )
        };
        if answer == IDYES {
            open_settings(hwnd);
        } else if let Some(marker) = marker {
            let _ = write_setup_marker(&marker);
        }
    }

    fn setup_marker_path() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("CEASER NIX\\onboarding-complete"))
    }

    fn write_setup_marker(path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, b"version=1\n")
    }

    fn control(
        parent: HWND,
        class: PCWSTR,
        title: PCWSTR,
        style: u32,
        id: usize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> HWND {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                title,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                x,
                y,
                w,
                h,
                Some(parent),
                Some(HMENU(id as *mut c_void)),
                None,
                None,
            )
            .unwrap_or_default()
        }
    }

    unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_CREATE => {
                    let input = control(
                        hwnd,
                        w!("EDIT"),
                        w!(""),
                        0x0004 | 0x0040 | 0x0080_0000 | 0x0020_0000,
                        INPUT,
                        16,
                        16,
                        472,
                        88,
                    );
                    let run = control(hwnd, w!("BUTTON"), w!("Run dry-run"), 0, RUN, 16, 112, 120, 30);
                    let stop = control(hwnd, w!("BUTTON"), w!("Stop"), 0, STOP, 144, 112, 72, 30);
                    control(hwnd, w!("BUTTON"), w!("Settings"), 0, SETTINGS, 224, 112, 80, 30);
                    control(hwnd, w!("BUTTON"), w!("History"), 0, HISTORY, 312, 112, 80, 30);
                    control(hwnd, w!("BUTTON"), w!("Float"), 0, OVERLAY, 400, 112, 70, 30);
                    control(
                        hwnd,
                        w!("BUTTON"),
                        w!("Restart brain"),
                        0,
                        RESTART_BRAIN,
                        16,
                        566,
                        110,
                        30,
                    );
                    control(hwnd, w!("BUTTON"), w!("Voice demo"), 0, VOICE_DEMO, 136, 566, 94, 30);
                    control(
                        hwnd,
                        w!("BUTTON"),
                        w!("Cancel voice"),
                        0,
                        VOICE_CANCEL,
                        238,
                        566,
                        94,
                        30,
                    );
                    control(hwnd, w!("BUTTON"), w!("Privacy"), 0, PRIVACY, 340, 566, 82, 30);
                    control(hwnd, w!("BUTTON"), w!("Memory"), 0, MEMORY, 430, 566, 70, 30);
                    let status = control(
                        hwnd,
                        w!("STATIC"),
                        w!("Starting local brain..."),
                        0,
                        STATUS,
                        16,
                        150,
                        472,
                        28,
                    );
                    let output = control(
                        hwnd,
                        w!("EDIT"),
                        w!(""),
                        0x0004 | 0x0040 | 0x0800 | 0x0080_0000 | 0x0020_0000,
                        OUTPUT,
                        16,
                        184,
                        472,
                        380,
                    );
                    if let Some(s) = state().lock().unwrap().as_mut() {
                        s.input = input.0 as isize;
                        s.output = output.0 as isize;
                        s.status = status.0 as isize;
                        s.run = run.0 as isize;
                        s.stop = stop.0 as isize;
                        let _ = EnableWindow(stop, false);
                        let _ = EnableWindow(run, false);
                        let _ = GetWindowRect(hwnd, &mut s.normal_rect);
                    }
                    LRESULT(0)
                }
                WM_COMMAND => {
                    match wp.0 & 0xffff {
                        RUN => submit(hwnd),
                        STOP => stop_task(),
                        SETTINGS => open_settings(hwnd),
                        RESTART_BRAIN => restart_brain(),
                        HISTORY => show_history(hwnd),
                        OVERLAY => toggle_overlay(hwnd),
                        VOICE_DEMO => advance_voice_demo(),
                        VOICE_CANCEL => stop_voice_demo(),
                        PRIVACY => show_privacy(hwnd),
                        MEMORY => show_memory(hwnd),
                        SETTINGS_SAVE => save_settings(hwnd),
                        SETTINGS_CANCEL => close_settings(hwnd),
                        TRAY_OPEN => show_window(hwnd),
                        TRAY_HIDE => {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        TRAY_QUIT => {
                            let _ = DestroyWindow(hwnd);
                        }
                        TRAY_SETTINGS => open_settings(hwnd),
                        TRAY_STOP => stop_task(),
                        TRAY_RESTART => restart_brain(),
                        TRAY_STATUS => {}
                        _ => {}
                    }
                    LRESULT(0)
                }
                WM_HOTKEY if wp.0 as i32 == HOTKEY_ASSISTANT => {
                    if IsWindowVisible(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        if !state().lock().unwrap().as_ref().is_some_and(|s| s.overlay) {
                            toggle_overlay(hwnd);
                        }
                        show_window(hwnd);
                    }
                    LRESULT(0)
                }
                WM_DPICHANGED => {
                    if lp.0 != 0 {
                        let suggested = *(lp.0 as *const windows::Win32::Foundation::RECT);
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            suggested.left,
                            suggested.top,
                            suggested.right - suggested.left,
                            suggested.bottom - suggested.top,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                        let overlay = state().lock().unwrap().as_ref().is_some_and(|s| s.overlay);
                        layout_controls(hwnd, overlay);
                    }
                    LRESULT(0)
                }
                WM_DISPLAYCHANGE => {
                    if state().lock().unwrap().as_ref().is_some_and(|s| s.overlay) {
                        position_overlay(hwnd);
                    }
                    LRESULT(0)
                }
                m if m == TRAY_CALLBACK && (lp.0 as u32 == WM_LBUTTONDBLCLK || lp.0 as u32 == WM_LBUTTONUP) => {
                    show_window(hwnd);
                    LRESULT(0)
                }
                m if m == TRAY_CALLBACK && lp.0 as u32 == WM_RBUTTONUP => {
                    tray_menu(hwnd);
                    LRESULT(0)
                }
                WM_TIMER => {
                    poll_events();
                    LRESULT(0)
                }
                WM_CLOSE => {
                    let can_reopen = state()
                        .lock()
                        .unwrap()
                        .as_ref()
                        .is_some_and(|s| s.tray_added || s.hotkey_registered);
                    if can_reopen {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        let _ = DestroyWindow(hwnd);
                    }
                    LRESULT(0)
                }
                WM_DESTROY => {
                    remove_tray(hwnd);
                    let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ASSISTANT);
                    let _ = KillTimer(Some(hwnd), TIMER);
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wp, lp),
            }
        }
    }

    fn submit(hwnd: HWND) {
        let guard = state().lock().unwrap();
        let Some(s) = guard.as_ref() else {
            return;
        };
        if s.task_running || !s.brain_ready {
            if !s.brain_ready {
                set_status(
                    s,
                    "Local brain is not ready. Check the status and restart it if needed.",
                );
            }
            return;
        }
        let edit = HWND(s.input as *mut c_void);
        let len = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = unsafe { GetWindowTextW(edit, &mut buf) }.max(0) as usize;
        let text = String::from_utf16_lossy(&buf[..n]).trim().to_string();
        if text.is_empty() {
            set_status(s, "Enter a request first.");
            return;
        }
        let fake_client = s.fake_client;
        drop(guard);
        let answer = unsafe {
            MessageBoxW(
                Some(hwnd),
                if fake_client {
                    w!(
                        "Developer test mode uses a synthetic fixture screen. It captures no real screen or microphone and posts no mouse or keyboard input. Continue?"
                    )
                } else {
                    w!(
                        "This dry-run captures the primary display and sends it to the local CEASER NIX brain and its configured model. It does not post mouse or keyboard input. Continue?"
                    )
                },
                if fake_client {
                    w!("Fake UI test consent")
                } else {
                    w!("Screen sharing for this task")
                },
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        let mut guard = state().lock().unwrap();
        let Some(s) = guard.as_mut() else {
            return;
        };
        if answer != IDYES {
            set_status(s, "No screen was shared. Ready.");
            return;
        }
        if s.task_running || !s.brain_ready {
            return;
        }
        s.task_running = true;
        s.current_task = Some(text.clone());
        begin_history(s, &text);
        s.cancelled.store(false, Ordering::SeqCst);
        unsafe {
            let _ = EnableWindow(HWND(s.run as *mut c_void), false);
            let _ = EnableWindow(HWND(s.stop as *mut c_void), true);
        }
        set_status(
            s,
            if s.fake_client {
                "Running in fake-client dry-run mode..."
            } else {
                "Running in dry-run mode..."
            },
        );
        let _ = clear(s);
        let (client, child, tx, cancel, job, fake_client) = (
            s.client.clone(),
            s.task.clone(),
            s.tx.clone(),
            s.cancelled.clone(),
            s.job.clone(),
            s.fake_client,
        );
        thread::spawn(move || task_worker(client, text, child, tx, cancel, job, fake_client));
    }

    fn task_worker(
        exe: PathBuf,
        text: String,
        slot: Arc<Mutex<Option<Child>>>,
        tx: Sender<String>,
        cancel: Arc<AtomicBool>,
        job: Arc<JobObject>,
        fake_client: bool,
    ) {
        let mut command = Command::new(exe);
        if fake_client {
            command.arg("--fake");
        }
        let mut child = match command
            .args(["--mode", "dry-run", "--seconds", "600", "--text", &text])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(format!("Task could not start: {e}"));
                let _ = tx.send("!done:failed".into());
                return;
            }
        };
        if let Err(error) = job.assign(&child) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = tx.send(format!("Could not register task process for cleanup: {error}"));
            let _ = tx.send("!done:failed".into());
            return;
        }
        let mut readers = Vec::new();
        if let Some(out) = child.stdout.take() {
            let t = tx.clone();
            readers.push(thread::spawn(move || read_lines(out, t, "")));
        }
        if let Some(err) = child.stderr.take() {
            let t = tx.clone();
            readers.push(thread::spawn(move || read_lines(err, t, "Error: ")));
        }
        *slot.lock().unwrap() = Some(child);
        let outcome = loop {
            if cancel.load(Ordering::SeqCst) {
                if let Some(c) = slot.lock().unwrap().as_mut() {
                    let _ = c.kill();
                }
            }
            let result = slot.lock().unwrap().as_mut().and_then(|c| c.try_wait().ok()).flatten();
            if let Some(code) = result {
                break task_outcome(code.success(), cancel.load(Ordering::SeqCst));
            }
            thread::sleep(Duration::from_millis(100));
        };
        for reader in readers {
            let _ = reader.join();
        }
        *slot.lock().unwrap() = None;
        let message = match outcome {
            "done" => "Task completed.",
            "stopped" => "Task stopped.",
            _ => "Task ended; see the output above.",
        };
        let _ = tx.send(message.into());
        let _ = tx.send(format!("!done:{outcome}"));
    }
    fn read_lines<R: std::io::Read + Send + 'static>(stream: R, tx: Sender<String>, prefix: &'static str) {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let _ = tx.send(format!("{prefix}{line}"));
        }
    }

    fn task_outcome(success: bool, cancelled: bool) -> &'static str {
        if cancelled {
            "stopped"
        } else if success {
            "done"
        } else {
            "failed"
        }
    }

    fn stop_task() {
        if let Some(s) = state().lock().unwrap().as_mut() {
            s.cancelled.store(true, Ordering::SeqCst);
            if let Some(c) = s.task.lock().unwrap().as_mut() {
                let _ = c.kill();
            }
            set_status(s, "Stopping task...");
        }
    }

    fn toggle_overlay(hwnd: HWND) {
        let Some((enable, rect)) = (|| {
            let mut guard = state().lock().ok()?;
            let s = guard.as_mut()?;
            let enable = !s.overlay;
            if enable {
                let _ = unsafe { GetWindowRect(hwnd, &mut s.normal_rect) };
            }
            s.overlay = enable;
            Some((enable, s.normal_rect))
        })() else {
            return;
        };
        unsafe {
            if enable {
                let _ = SetWindowLongPtrW(
                    hwnd,
                    GWL_EXSTYLE,
                    GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_TOOLWINDOW.0 as isize,
                );
                for id in [
                    SETTINGS,
                    HISTORY,
                    RESTART_BRAIN,
                    VOICE_DEMO,
                    VOICE_CANCEL,
                    PRIVACY,
                    MEMORY,
                ] {
                    let _ = ShowWindow(dialog_item(hwnd, id), SW_HIDE);
                }
                layout_controls(hwnd, true);
                position_overlay(hwnd);
            } else {
                let _ = SetWindowLongPtrW(
                    hwnd,
                    GWL_EXSTYLE,
                    GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_TOOLWINDOW.0 as isize),
                );
                layout_controls(hwnd, false);
                for id in [
                    SETTINGS,
                    HISTORY,
                    RESTART_BRAIN,
                    VOICE_DEMO,
                    VOICE_CANCEL,
                    PRIVACY,
                    MEMORY,
                ] {
                    let _ = ShowWindow(dialog_item(hwnd, id), SW_SHOW);
                }
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_NOTOPMOST),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            let _ = SetFocus(Some(dialog_item(hwnd, INPUT)));
        }
    }

    fn scale(hwnd: HWND, value: i32) -> i32 {
        unsafe { value * GetDpiForWindow(hwnd) as i32 / 96 }
    }

    fn place(hwnd: HWND, id: usize, x: i32, y: i32, width: i32, height: i32) {
        unsafe {
            let _ = SetWindowPos(
                dialog_item(hwnd, id),
                None,
                scale(hwnd, x),
                scale(hwnd, y),
                scale(hwnd, width),
                scale(hwnd, height),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn layout_controls(hwnd: HWND, overlay: bool) {
        unsafe {
            let label = if overlay { w!("Expand") } else { w!("Float") };
            let _ = SetWindowTextW(dialog_item(hwnd, OVERLAY), label);
        }
        if overlay {
            place(hwnd, INPUT, 16, 16, 348, 48);
            place(hwnd, RUN, 16, 76, 100, 30);
            place(hwnd, STOP, 122, 76, 62, 30);
            place(hwnd, OVERLAY, 190, 76, 92, 30);
            place(hwnd, STATUS, 16, 114, 348, 28);
            place(hwnd, OUTPUT, 16, 148, 348, 78);
        } else {
            place(hwnd, INPUT, 16, 16, 472, 88);
            place(hwnd, RUN, 16, 112, 120, 30);
            place(hwnd, STOP, 144, 112, 72, 30);
            place(hwnd, SETTINGS, 224, 112, 80, 30);
            place(hwnd, HISTORY, 312, 112, 80, 30);
            place(hwnd, OVERLAY, 400, 112, 70, 30);
            place(hwnd, RESTART_BRAIN, 16, 566, 110, 30);
            place(hwnd, VOICE_DEMO, 136, 566, 94, 30);
            place(hwnd, VOICE_CANCEL, 238, 566, 94, 30);
            place(hwnd, PRIVACY, 340, 566, 82, 30);
            place(hwnd, MEMORY, 430, 566, 70, 30);
            place(hwnd, STATUS, 16, 150, 472, 28);
            place(hwnd, OUTPUT, 16, 184, 472, 380);
        }
    }

    fn position_overlay(hwnd: HWND) {
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let mut x = scale(hwnd, 16);
            let mut y = scale(hwnd, 16);
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                x = info.rcWork.right - scale(hwnd, 412);
                y = info.rcWork.top + scale(hwnd, 16);
            }
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                scale(hwnd, 396),
                scale(hwnd, 270),
                SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    fn dialog_item(hwnd: HWND, id: usize) -> HWND {
        unsafe { GetDlgItem(Some(hwnd), id as i32).unwrap_or_default() }
    }

    fn show_history(hwnd: HWND) {
        let guard = state().lock().unwrap();
        let Some(s) = guard.as_ref() else { return };
        let body = history_body(&s.history, s.history_file_error.as_deref());
        drop(guard);
        show(hwnd, &body);
    }

    fn history_body(history: &[HistoryRecord], error: Option<&str>) -> String {
        if let Some(error) = error {
            format!("Task history is read-only because its file could not be read or written safely.\n\n{error}")
        } else if history.is_empty() {
            "No task history yet. Completed and active dry-run tasks will appear here.".to_string()
        } else {
            format!(
                "Recent tasks (saved locally in the macOS-compatible history.json format):\n\n{}",
                history
                    .iter()
                    .take(20)
                    .map(|record| {
                        let result = record.notes.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
                        if result.is_empty() {
                            format!("[{}] {}", record.state, record.title)
                        } else {
                            format!("[{}] {}\n{}", record.state, record.title, result)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n")
            )
        }
    }

    fn advance_voice_demo() {
        const STATES: [&str; 6] = ["Connecting", "Listening", "Transcript", "Speaking", "Stopped", "Failed"];
        let mut guard = state().lock().unwrap();
        let Some(s) = guard.as_mut() else { return };
        s.voice_state = (s.voice_state + 1) % STATES.len();
        let name = STATES[s.voice_state];
        set_status(
            s,
            &format!("Simulated voice UI state: {name}. No microphone or audio service is used."),
        );
        append(
            s,
            if name == "Transcript" {
                "Simulated transcript: fixture words only; no audio was recorded or sent."
            } else if name == "Speaking" {
                "Simulated speaking state only; no playback was started."
            } else {
                name
            },
        );
    }

    fn stop_voice_demo() {
        if let Some(s) = state().lock().unwrap().as_mut() {
            s.voice_state = 4;
            set_status(s, "Voice demo stopped. No microphone was opened.");
        }
    }

    fn show_privacy(hwnd: HWND) {
        let active = state().lock().unwrap().as_ref().is_some_and(|s| s.task_running);
        show(
            hwnd,
            &format!(
                "Current task privacy contract\n\nMedia: primary display image for each task.\nScope: primary display.\nDestination: local CEASER NIX brain and the configured provider for that task.\nMode: dry-run; the client does not post mouse or keyboard actions.\nConsent: a Yes/No prompt appears before each screen-sharing task. No persistent grant is stored.\nRevocation: Stop ends the active task{}; no service-enforced persistent consent is integrated yet. Drive mode is unavailable.",
                if active { "" } else { " (there is no active task now)" }
            ),
        );
    }

    fn show_memory(hwnd: HWND) {
        let body = match read_memory_file() {
            Ok(Some(memory)) => memory_body(&memory),
            Ok(None) => "No saved CEASER NIX memory exists for this Windows user.".to_string(),
            Err(error) => format!("Saved memory is unavailable or could not be read.\n\n{error}"),
        };
        show(hwnd, &body);
    }

    fn memory_path() -> Result<PathBuf, String> {
        let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
            return Err("USERPROFILE is unavailable.".into());
        };
        let current = home.join(".ceaser-nix");
        let legacy = home.join(".freefall");
        let directory = if !current.exists() && legacy.exists() {
            legacy
        } else {
            current
        };
        Ok(directory.join("memory.json"))
    }

    fn read_memory_file() -> Result<Option<MemoryContents>, String> {
        let path = memory_path()?;
        read_memory_path(&path)
    }

    fn read_memory_path(path: &std::path::Path) -> Result<Option<MemoryContents>, String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
        };
        parse_memory(&bytes)
            .map(Some)
            .map_err(|error| format!("Could not parse {}: {error}", path.display()))
    }

    fn parse_memory(bytes: &[u8]) -> Result<MemoryContents, String> {
        let memory: MemoryContents = serde_json::from_slice(bytes).map_err(|error| format!("invalid JSON: {error}"))?;
        if memory.version != 1 {
            return Err(format!("Unsupported memory file version {}.", memory.version));
        }
        Ok(memory)
    }

    fn memory_body(memory: &MemoryContents) -> String {
        if memory.tasks.is_empty() && memory.preferences.is_empty() {
            return "Saved memory is empty.".into();
        }
        let mut lines = vec!["Saved local memory (read-only):".to_string()];
        if !memory.preferences.is_empty() {
            lines.push("\nStated preferences:".into());
            lines.extend(
                memory
                    .preferences
                    .iter()
                    .take(12)
                    .map(|entry| format!("- {} ({})", entry.text, entry.at)),
            );
        }
        if !memory.tasks.is_empty() {
            lines.push("\nRecent tasks:".into());
            lines.extend(
                memory
                    .tasks
                    .iter()
                    .take(12)
                    .map(|entry| format!("- {} ({})", entry.text, entry.at)),
            );
        }
        let text = lines.join("\n");
        if text.chars().count() <= 1_500 {
            text
        } else {
            text.chars().take(1_497).collect::<String>() + "..."
        }
    }

    #[cfg(test)]
    mod memory_tests {
        use super::{memory_body, parse_memory, read_memory_path, task_outcome};

        fn unique_dir() -> std::path::PathBuf {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            std::env::temp_dir().join(format!("ceaser-nix-memory-test-{}-{nonce}", std::process::id()))
        }

        #[test]
        fn empty_memory_has_a_clear_empty_state() {
            let memory = parse_memory(br#"{"version":1,"tasks":[],"preferences":[]}"#).unwrap();
            assert_eq!(memory_body(&memory), "Saved memory is empty.");
        }

        #[test]
        fn populated_memory_shows_existing_preferences_and_tasks() {
            let memory = parse_memory(
                br#"{"version":1,"tasks":[{"text":"Open the weekly report","at":"2026-01-02T03:04:05Z"}],"preferences":[{"text":"I prefer concise replies","at":"2026-01-02T03:04:05Z"}]}"#,
            )
            .unwrap();
            let body = memory_body(&memory);
            assert!(body.contains("I prefer concise replies"));
            assert!(body.contains("Open the weekly report"));
            assert!(body.contains("2026-01-02T03:04:05Z"));
        }

        #[test]
        fn invalid_or_unsupported_memory_is_an_error() {
            assert!(parse_memory(b"not-json").unwrap_err().contains("invalid JSON"));
            assert!(parse_memory(br#"{"version":2}"#).unwrap_err().contains("Unsupported"));
        }

        #[test]
        fn file_read_handles_empty_populated_and_corrupt_storage() {
            let dir = unique_dir();
            let path = dir.join("memory.json");
            assert!(read_memory_path(&path).unwrap().is_none());
            std::fs::create_dir_all(&dir).expect("create isolated memory directory");
            std::fs::write(
                &path,
                br#"{"version":1,"tasks":[{"text":"Inspect report","at":"2026-01-02T03:04:05Z"}],"preferences":[]}"#,
            )
            .expect("write sample memory");
            let memory = read_memory_path(&path).unwrap().unwrap();
            assert!(memory_body(&memory).contains("Inspect report"));
            std::fs::write(&path, b"not-json").expect("write corrupt sample");
            assert!(read_memory_path(&path).unwrap_err().contains("invalid JSON"));
            assert_eq!(std::fs::read(&path).expect("corrupt file preserved"), b"not-json");
            std::fs::remove_dir_all(dir).expect("remove isolated memory directory");
        }

        #[test]
        fn unreadable_memory_path_is_reported() {
            let dir = unique_dir();
            std::fs::create_dir_all(&dir).expect("create isolated memory directory");
            assert!(read_memory_path(&dir).unwrap_err().contains("Could not read"));
            std::fs::remove_dir_all(dir).expect("remove isolated memory directory");
        }

        #[test]
        fn task_history_distinguishes_completion_failure_and_cancellation() {
            assert_eq!(task_outcome(true, false), "done");
            assert_eq!(task_outcome(false, false), "failed");
            assert_eq!(task_outcome(false, true), "stopped");
            assert_eq!(task_outcome(true, true), "stopped");
        }
    }

    fn history_path() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("CEASER NIX\\history.json"))
    }

    fn load_history() -> (Vec<HistoryRecord>, Option<String>) {
        let Some(path) = history_path() else {
            return (Vec::new(), Some("LOCALAPPDATA is unavailable.".into()));
        };
        load_history_file(&path)
    }

    fn load_history_file(path: &std::path::Path) -> (Vec<HistoryRecord>, Option<String>) {
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), None),
            Err(error) => return (Vec::new(), Some(format!("Could not read {}: {error}", path.display()))),
        };
        match serde_json::from_slice::<Vec<HistoryRecord>>(&data) {
            Ok(mut records) => {
                records.truncate(200);
                (records, None)
            }
            Err(error) => (Vec::new(), Some(format!("Could not read {}: {error}", path.display()))),
        }
    }

    fn save_history(s: &mut State) {
        if s.history_file_error.is_some() {
            return;
        }
        let Some(path) = history_path() else {
            s.history_file_error = Some("LOCALAPPDATA is unavailable.".into());
            return;
        };
        let result = write_history_file(&path, &s.history);
        if let Err(error) = result {
            s.history_file_error = Some(format!("Could not save {}: {error}", path.display()));
        }
    }

    fn write_history_file(path: &std::path::Path, records: &[HistoryRecord]) -> std::io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| std::io::Error::other("history path has no parent"))?;
        std::fs::create_dir_all(parent)?;
        let tmp = parent.join("history.json.tmp");
        let data = serde_json::to_vec_pretty(records).map_err(std::io::Error::other)?;
        std::fs::write(&tmp, data)?;
        replace_file(&tmp, path)
    }

    fn replace_file(source: &std::path::Path, destination: &std::path::Path) -> std::io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let destination: Vec<u16> = destination.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            MoveFileExW(
                PCWSTR(source.as_ptr()),
                PCWSTR(destination.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        }
        .map_err(|error| std::io::Error::other(error.to_string()))
    }

    fn now_apple_time() -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
            - APPLE_REFERENCE_UNIX_OFFSET
    }

    fn begin_history(s: &mut State, title: &str) {
        let now = now_apple_time();
        let id = format!("windows-{}-{}", std::process::id(), now.to_bits());
        let session = format!("windows-{}", std::process::id());
        s.history.insert(
            0,
            HistoryRecord {
                id: id.clone(),
                run: Some(format!("{session}/{id}")),
                title: title.to_string(),
                state: "active".into(),
                started: now,
                ended: None,
                mode: "dry-run".into(),
                notes: Vec::new(),
                steps: Vec::new(),
            },
        );
        s.history.truncate(200);
        s.current_history_id = Some(id);
        save_history(s);
    }

    fn finish_history(s: &mut State, state: &str) {
        if let Some(id) = s.current_history_id.take()
            && let Some(record) = s.history.iter_mut().find(|record| record.id == id)
        {
            record.state = state.into();
            record.ended = Some(now_apple_time());
        }
        save_history(s);
    }

    fn record_history_output(s: &mut State, line: &str) {
        let Some(id) = s.current_history_id.as_ref() else {
            return;
        };
        let Some(record) = s.history.iter_mut().find(|record| &record.id == id) else {
            return;
        };
        if record.notes.len() < 8 {
            let mut note = line.to_string();
            if note.chars().count() > 500 {
                note = note.chars().take(500).collect();
            }
            record.notes.push(note);
        }
    }

    #[cfg(test)]
    mod history_tests {
        use super::{HistoryRecord, history_body, write_history_file};

        fn unique_dir(label: &str) -> std::path::PathBuf {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            std::env::temp_dir().join(format!("ceaser-nix-{label}-{}-{nonce}", std::process::id()))
        }

        #[test]
        fn history_record_uses_the_existing_mac_json_shape() {
            let record = HistoryRecord {
                id: "windows-test-1".into(),
                run: Some("windows-test/windows-test-1".into()),
                title: "Test a task".into(),
                state: "done".into(),
                started: 12.5,
                ended: Some(13.5),
                mode: "dry-run".into(),
                notes: vec![],
                steps: vec![],
            };
            let json = serde_json::to_value(&record).expect("history serializes");
            assert_eq!(json["started"], 12.5);
            assert_eq!(json["ended"], 13.5);
            assert_eq!(json["state"], "done");
            let decoded: HistoryRecord = serde_json::from_value(json).expect("history deserializes");
            assert_eq!(decoded.title, "Test a task");
            assert!(decoded.steps.is_empty());
        }

        #[test]
        fn history_replaces_an_existing_file_and_keeps_the_newest_value() {
            let dir = unique_dir("history-replace-test");
            let path = dir.join("history.json");
            let make_record = |title: &str| HistoryRecord {
                id: "test".into(),
                run: None,
                title: title.into(),
                state: "done".into(),
                started: 1.0,
                ended: Some(2.0),
                mode: "dry-run".into(),
                notes: vec![],
                steps: vec![],
            };
            write_history_file(&path, &[make_record("First")]).expect("initial history write");
            write_history_file(&path, &[make_record("Second")]).expect("replace existing history");
            let content = std::fs::read(&path).expect("history file exists");
            let records: Vec<HistoryRecord> = serde_json::from_slice(&content).expect("history parses");
            assert_eq!(records[0].title, "Second");
            std::fs::remove_dir_all(dir).expect("test history directory cleanup");
        }

        #[test]
        fn previous_tasks_and_output_load_from_the_persistent_file() {
            let dir = unique_dir("history-load-test");
            let path = dir.join("history.json");
            let record = HistoryRecord {
                id: "seed-1".into(),
                run: Some("session/seed-1".into()),
                title: "Previous fixture task".into(),
                state: "done".into(),
                started: 123.0,
                ended: Some(124.0),
                mode: "dry-run".into(),
                notes: vec!["Fixture result was stored.".into()],
                steps: vec![],
            };
            write_history_file(&path, &[record]).expect("write initial record");
            let (loaded, error) = super::load_history_file(&path);
            assert!(error.is_none());
            assert_eq!(loaded.len(), 1);
            assert_eq!(loaded[0].title, "Previous fixture task");
            assert_eq!(loaded[0].notes, ["Fixture result was stored."]);
            std::fs::remove_dir_all(dir).expect("test history directory cleanup");
        }

        #[test]
        fn corrupt_history_is_reported_without_replacing_the_file() {
            let dir = unique_dir("history-corrupt-test");
            let path = dir.join("history.json");
            std::fs::create_dir_all(&dir).expect("create test directory");
            std::fs::write(&path, b"not-json").expect("write invalid history");
            let (loaded, error) = super::load_history_file(&path);
            assert!(loaded.is_empty());
            assert!(error.is_some());
            assert_eq!(std::fs::read(&path).expect("original history remains"), b"not-json");
            std::fs::remove_dir_all(dir).expect("test history directory cleanup");
        }

        #[test]
        fn history_view_renders_previous_task_state_and_result() {
            let record = HistoryRecord {
                id: "seed-2".into(),
                run: None,
                title: "Find the report".into(),
                state: "done".into(),
                started: 10.0,
                ended: Some(11.0),
                mode: "dry-run".into(),
                notes: vec!["The report is in Downloads.".into()],
                steps: vec![],
            };
            let text = history_body(&[record], None);
            assert!(text.contains("[done] Find the report"));
            assert!(text.contains("The report is in Downloads."));
        }

        #[test]
        fn history_view_handles_empty_and_corrupt_storage_states() {
            assert!(history_body(&[], None).contains("No task history yet"));
            let error = history_body(&[], Some("invalid JSON"));
            assert!(error.contains("read-only"));
            assert!(error.contains("invalid JSON"));
        }
    }

    fn restart_brain() {
        let (slot, tx, shutdown, job, previous, old_owned) = {
            let mut guard = state().lock().unwrap();
            let Some(s) = guard.as_mut() else { return };
            if s.task_running {
                set_status(s, "Stop the active task before restarting the local brain.");
                return;
            }
            if s.brain_start.as_ref().is_some_and(|worker| !worker.is_finished()) {
                set_status(s, "Local brain startup is still in progress.");
                return;
            }
            let was_ready = s.brain_ready;
            let old_owned = {
                let mut child = s.brain.lock().unwrap();
                if child.as_mut().is_some_and(|c| c.try_wait().ok().flatten().is_none()) {
                    child.take()
                } else {
                    let _ = child.take();
                    None
                }
            };
            if was_ready && old_owned.is_none() {
                set_status(
                    s,
                    "Connected to a brain started outside this app. Restart it from its own console or service.",
                );
                return;
            }
            let previous = s.brain_start.take();
            s.brain_ready = false;
            unsafe {
                let _ = EnableWindow(HWND(s.run as *mut c_void), false);
            }
            set_status(s, "Starting local brain...");
            (
                s.brain.clone(),
                s.tx.clone(),
                s.shutdown.clone(),
                s.job.clone(),
                previous,
                old_owned,
            )
        };
        if let Some(previous) = previous {
            let _ = previous.join();
        }
        let starter = thread::spawn(move || {
            if let Some(child) = old_owned {
                stop_owned(child);
            }
            let _ = start_brain(slot, tx, shutdown, job).join();
        });
        if let Some(s) = state().lock().unwrap().as_mut() {
            s.brain_start = Some(starter);
        }
    }

    fn add_tray(hwnd: HWND) {
        unsafe {
            let Ok(icon) = LoadIconW(None, IDI_APPLICATION) else {
                return;
            };
            let mut data = NOTIFYICONDATAW::default();
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            data.uCallbackMessage = TRAY_CALLBACK;
            data.hIcon = icon;
            let tip: Vec<u16> = "CEASER NIX".encode_utf16().chain(Some(0)).collect();
            data.szTip[..tip.len()].copy_from_slice(&tip);
            let added = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
            if let Some(s) = state().lock().unwrap().as_mut() {
                s.tray_added = added;
                append(
                    s,
                    if added {
                        "System tray icon registered."
                    } else {
                        "System tray icon unavailable; Ctrl+Alt+Space can still reopen the assistant."
                    },
                );
            }
        }
    }
    fn remove_tray(hwnd: HWND) {
        unsafe {
            let mut data = NOTIFYICONDATAW::default();
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }
    fn show_window(hwnd: HWND) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
    fn tray_menu(hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let (ready, active) = state()
                .lock()
                .ok()
                .and_then(|s| s.as_ref().map(|s| (s.brain_ready, s.task_running)))
                .unwrap_or((false, false));
            let _ = AppendMenuW(
                menu,
                MF_STRING | MF_GRAYED,
                TRAY_STATUS,
                if ready {
                    w!("Brain: connected")
                } else {
                    w!("Brain: unavailable")
                },
            );
            let _ = AppendMenuW(menu, MF_STRING, TRAY_OPEN, w!("Open assistant"));
            let _ = AppendMenuW(menu, MF_STRING, TRAY_HIDE, w!("Hide assistant"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, TRAY_SETTINGS, w!("Settings"));
            let _ = AppendMenuW(
                menu,
                MF_STRING | if active { MF_ENABLED } else { MF_GRAYED },
                TRAY_STOP,
                w!("Stop active task"),
            );
            let _ = AppendMenuW(menu, MF_STRING, TRAY_RESTART, w!("Restart brain"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, TRAY_QUIT, w!("Quit"));
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let selected =
                TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None).0 as usize;
            let _ = DestroyMenu(menu);
            if selected != 0 {
                let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(selected), LPARAM(0));
            }
        }
    }

    fn start_brain(
        slot: Arc<Mutex<Option<Child>>>,
        tx: Sender<String>,
        shutdown: Arc<AtomicBool>,
        job: Arc<JobObject>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            let Some(python) = find_python() else {
                let _ = tx.send("!error: Python was not found. Set CEASER_NIX_PYTHON.".into());
                return;
            };
            let addr: SocketAddr = "127.0.0.1:8765".parse().unwrap();
            if TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok() {
                let _ = tx.send("!ready: Connected to an existing local brain.".into());
                return;
            }
            let mut child = match Command::new(python)
                .args(["-m", "ceaser_nix.cli", "serve", "--host", "127.0.0.1", "--port", "8765"])
                .env("CEASER_NIX_EXIT_WITH_APP", "1")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(format!("!error: Brain startup failed: {e}"));
                    return;
                }
            };
            if let Err(error) = job.assign(&child) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = tx.send(format!("!error: Could not register brain process for cleanup: {error}"));
                return;
            }
            if let Some(out) = child.stdout.take() {
                let t = tx.clone();
                thread::spawn(move || read_lines(out, t, "Brain: "));
            }
            if let Some(err) = child.stderr.take() {
                let t = tx.clone();
                thread::spawn(move || read_lines(err, t, "Brain error: "));
            }
            *slot.lock().unwrap() = Some(child);
            let until = Instant::now() + Duration::from_secs(20);
            loop {
                if shutdown.load(Ordering::SeqCst) {
                    if let Some(c) = slot.lock().unwrap().take() {
                        stop_owned(c);
                    }
                    return;
                }
                if TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok() {
                    let _ = tx.send("!ready: Local brain ready on 127.0.0.1:8765.".into());
                    return;
                }
                let exit_status = slot.lock().unwrap().as_mut().and_then(|c| c.try_wait().ok().flatten());
                if let Some(exit_status) = exit_status {
                    let _ = slot.lock().unwrap().take();
                    let _ = tx.send(
                        format!(
                            "!error: Brain exited while starting ({exit_status}); inspect provider configuration and dependencies."
                        ),
                    );
                    return;
                }
                if Instant::now() >= until {
                    if let Some(c) = slot.lock().unwrap().take() {
                        stop_owned(c);
                    }
                    let _ = tx.send("!error: Brain did not become ready within 20 seconds.".into());
                    return;
                }
                thread::sleep(Duration::from_millis(120));
            }
        })
    }

    fn find_python() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let root = exe.parent()?.ancestors().nth(3).unwrap_or(exe.parent()?);
        let mut v = Vec::new();
        if let Some(p) = std::env::var_os("CEASER_NIX_PYTHON") {
            v.push(PathBuf::from(p));
        }
        v.extend([
            exe.parent()?.join("..\\brain\\python\\python.exe"),
            root.join("brain\\python\\python.exe"),
            root.join(".venv\\Scripts\\python.exe"),
        ]);
        v.into_iter()
            .find(|p| p.is_file())
            .or_else(|| Some("python.exe".into()))
    }

    fn fake_client_requested() -> bool {
        #[cfg(debug_assertions)]
        {
            return std::env::var("CEASER_NIX_UI_TEST_FAKE_CLIENT").as_deref() == Ok("1");
        }
        #[cfg(not(debug_assertions))]
        false
    }
    fn open_settings(hwnd: HWND) {
        if state().lock().unwrap().as_ref().is_some_and(|s| s.settings_visible) {
            return;
        }
        if state().lock().unwrap().as_ref().is_some_and(|s| s.overlay) {
            toggle_overlay(hwnd);
        }
        let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
            show(hwnd, "USERPROFILE was not set; cannot open settings.");
            return;
        };
        let dir = home.join(".config\\ceaser-nix");
        let path = dir.join("config.toml");
        if let Some(s) = state().lock().unwrap().as_mut() {
            unsafe {
                let _ = GetWindowRect(hwnd, &mut s.normal_rect);
            }
            s.settings_visible = true;
        }
        let provider = current_provider_spec(&path);
        unsafe {
            for id in [
                INPUT,
                RUN,
                STOP,
                SETTINGS,
                HISTORY,
                OVERLAY,
                RESTART_BRAIN,
                VOICE_DEMO,
                VOICE_CANCEL,
                PRIVACY,
                MEMORY,
                OUTPUT,
            ] {
                let _ = ShowWindow(dialog_item(hwnd, id), SW_HIDE);
            }
            if dialog_item(hwnd, SETTINGS_LABEL).0.is_null() {
                let _ = control(
                    hwnd,
                    w!("STATIC"),
                    w!("Provider and model (vendor:model)"),
                    0,
                    SETTINGS_LABEL,
                    16,
                    32,
                    472,
                    24,
                );
                let _ = control(
                    hwnd,
                    w!("EDIT"),
                    w!(""),
                    0x0080_0000 | 0x0000_0080,
                    PROVIDER_SPEC,
                    16,
                    64,
                    472,
                    34,
                );
                let _ = control(
                    hwnd,
                    w!("STATIC"),
                    w!(
                        "Supported vendors include Gemini, OpenAI, Anthropic, OpenRouter, DeepSeek, Ollama, ChatGPT and fake. No provider request is made here."
                    ),
                    0x0000_0100,
                    SETTINGS_HELP,
                    16,
                    110,
                    472,
                    68,
                );
                let _ = control(
                    hwnd,
                    w!("BUTTON"),
                    w!("Save and restart brain"),
                    0,
                    SETTINGS_SAVE,
                    16,
                    278,
                    170,
                    32,
                );
                let _ = control(hwnd, w!("BUTTON"), w!("Cancel"), 0, SETTINGS_CANCEL, 200, 278, 90, 32);
            }
            let field = dialog_item(hwnd, PROVIDER_SPEC);
            let encoded: Vec<u16> = provider.encode_utf16().chain(Some(0)).collect();
            let _ = SetWindowTextW(field, PCWSTR(encoded.as_ptr()));
            let env_override = std::env::var_os("CEASER_NIX_PROVIDER").is_some();
            set_status(
                state().lock().unwrap().as_ref().expect("app state"),
                if env_override {
                    "CEASER_NIX_PROVIDER overrides the saved provider. Credentials stay in environment variables."
                } else {
                    "Credentials stay in environment variables and are never written to this file. Provider connectivity is not checked here."
                },
            );
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                scale(hwnd, 520),
                scale(hwnd, 380),
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            for id in [
                SETTINGS_LABEL,
                PROVIDER_SPEC,
                SETTINGS_HELP,
                SETTINGS_SAVE,
                SETTINGS_CANCEL,
            ] {
                let _ = ShowWindow(dialog_item(hwnd, id), SW_SHOW);
            }
            let _ = SetFocus(Some(field));
            let length = GetWindowTextLengthW(field).max(0) as usize;
            let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                field,
                EDIT_SET_SELECTION,
                Some(WPARAM(length)),
                Some(LPARAM(length as isize)),
            );
        }
    }

    fn close_settings(hwnd: HWND) {
        let rect = {
            let mut guard = state().lock().unwrap();
            let Some(s) = guard.as_mut() else { return };
            s.settings_visible = false;
            s.normal_rect
        };
        unsafe {
            for id in [
                SETTINGS_LABEL,
                PROVIDER_SPEC,
                SETTINGS_HELP,
                SETTINGS_SAVE,
                SETTINGS_CANCEL,
            ] {
                let _ = ShowWindow(dialog_item(hwnd, id), SW_HIDE);
            }
            layout_controls(hwnd, false);
            for id in [
                INPUT,
                RUN,
                STOP,
                SETTINGS,
                HISTORY,
                OVERLAY,
                RESTART_BRAIN,
                VOICE_DEMO,
                VOICE_CANCEL,
                PRIVACY,
                MEMORY,
                OUTPUT,
            ] {
                let _ = ShowWindow(dialog_item(hwnd, id), SW_SHOW);
            }
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_NOTOPMOST),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        if let Some(s) = state().lock().unwrap().as_ref() {
            set_status(
                s,
                if s.brain_ready {
                    "Local brain ready."
                } else {
                    "Local brain unavailable."
                },
            );
        }
    }

    fn save_settings(hwnd: HWND) {
        let field = dialog_item(hwnd, PROVIDER_SPEC);
        let length = unsafe { GetWindowTextLengthW(field) }.max(0) as usize;
        let mut chars = vec![0u16; length + 1];
        let count = unsafe { GetWindowTextW(field, &mut chars) }.max(0) as usize;
        let spec = String::from_utf16_lossy(&chars[..count]).trim().to_string();
        match save_provider_spec(&spec) {
            Ok(()) => {
                close_settings(hwnd);
                if std::env::var_os("CEASER_NIX_PROVIDER").is_some() {
                    if let Some(s) = state().lock().unwrap().as_ref() {
                        set_status(
                            s,
                            "Provider saved, but CEASER_NIX_PROVIDER overrides it. Remove that environment variable to use the saved provider.",
                        );
                    }
                } else {
                    restart_brain();
                }
            }
            Err(error) => {
                if let Some(s) = state().lock().unwrap().as_ref() {
                    set_status(s, &error);
                }
            }
        }
    }

    fn current_provider_spec(path: &std::path::Path) -> String {
        if let Some(value) = std::env::var_os("CEASER_NIX_PROVIDER") {
            if let Some(value) = value.to_str() {
                return value.to_string();
            }
        }
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| top_level_provider(&text))
            .unwrap_or_else(|| "openrouter:google/gemini-3.1-flash-lite".into())
    }

    fn top_level_provider(text: &str) -> Option<String> {
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                break;
            }
            if let Some(value) = line.strip_prefix("provider") {
                if let Some(value) = value.trim_start().strip_prefix('=') {
                    let value = value.trim().split('#').next()?.trim();
                    return value.strip_prefix('"')?.strip_suffix('"').map(str::to_string);
                }
            }
        }
        None
    }

    fn validate_provider_spec(spec: &str) -> Result<(), String> {
        let Some((vendor, model)) = spec.split_once(':') else {
            return Err("Enter a provider spec such as gemini:gemini-2.5-flash.".into());
        };
        let vendor = vendor.trim().to_ascii_lowercase();
        let vendors = [
            "openai",
            "openai-responses",
            "openai-realtime",
            "realtime",
            "anthropic",
            "claude",
            "gemini",
            "google",
            "gemini-live",
            "gemini-computer-use",
            "openrouter",
            "deepseek",
            "vercel",
            "openai-compatible",
            "ollama",
            "lmstudio",
            "vllm",
            "chatgpt",
            "codex",
            "fake",
        ];
        if !vendors.contains(&vendor.as_str()) {
            return Err("That provider name is not supported by this brain build.".into());
        }
        let model = model.trim();
        if model.is_empty() && !["fake", "chatgpt", "codex"].contains(&vendor.as_str()) {
            return Err("Enter a model after the provider name.".into());
        }
        if model
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || "._/-:+".contains(c)))
        {
            return Err("Model names may use letters, numbers, dot, underscore, slash, colon, plus and hyphen.".into());
        }
        Ok(())
    }

    #[cfg(test)]
    mod settings_tests {
        use super::{
            InstanceMutex, shortcut_unavailable_status, top_level_provider, update_provider_line,
            validate_provider_spec, write_setup_marker,
        };

        #[test]
        fn duplicate_instance_guard_allows_only_one_owner() {
            let first = InstanceMutex::acquire()
                .expect("create instance mutex")
                .expect("first app instance owns mutex");
            assert!(InstanceMutex::acquire().expect("query instance mutex").is_none());
            drop(first);
            assert!(InstanceMutex::acquire().expect("reacquire released mutex").is_some());
        }

        #[test]
        fn shortcut_conflict_keeps_manual_window_and_tray_paths_available() {
            let status = shortcut_unavailable_status();
            assert!(status.contains("Global shortcut unavailable"));
            assert!(status.contains("window"));
            assert!(status.contains("system tray"));
        }

        #[test]
        fn provider_settings_accept_supported_specs_and_reject_injection() {
            assert!(validate_provider_spec("gemini:gemini-2.5-flash").is_ok());
            assert!(validate_provider_spec("ollama:qwen2.5:7b").is_ok());
            assert!(validate_provider_spec("unknown:model").is_err());
            assert!(validate_provider_spec("gemini:model\"\napi_key='x'").is_err());
        }

        #[test]
        fn reads_only_the_top_level_provider_key() {
            let config = "provider = \"gemini:gemini-2.5-flash\"\n[brain]\nprovider = \"other:model\"";
            assert_eq!(top_level_provider(config).as_deref(), Some("gemini:gemini-2.5-flash"));
        }

        #[test]
        fn onboarding_dismissal_can_be_saved_under_the_app_profile() {
            let dir = std::env::temp_dir().join(format!("ceaser-nix-onboarding-test-{}", std::process::id()));
            let marker = dir.join("onboarding-complete");
            let _ = std::fs::remove_dir_all(&dir);
            write_setup_marker(&marker).expect("save setup dismissal");
            assert_eq!(std::fs::read(&marker).expect("marker exists"), b"version=1\n");
            std::fs::remove_dir_all(dir).expect("remove isolated setup marker");
        }

        #[test]
        fn provider_update_preserves_other_user_configuration() {
            let original = "# preserve this comment\nprovider = \"fake:old\"\n[brain]\nmodel = \"kept\"\n";
            let updated = update_provider_line(original, "fake:demo");
            assert!(updated.contains("# preserve this comment"));
            assert!(updated.contains("provider = \"fake:demo\""));
            assert!(updated.contains("[brain]\nmodel = \"kept\""));
            assert!(!updated.contains("fake:old"));
        }
    }

    fn save_provider_spec(spec: &str) -> Result<(), String> {
        validate_provider_spec(spec)?;
        let home = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .ok_or("USERPROFILE is unavailable")?;
        let dir = home.join(".config\\ceaser-nix");
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).map_err(|error| format!("Could not create config directory: {error}"))?;
        let old = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(_) => return Err("The existing config could not be read; it was not changed.".into()),
        };
        let text = update_provider_line(&old, spec);
        let tmp = dir.join("config.toml.tmp");
        std::fs::write(&tmp, text).map_err(|error| format!("Could not write provider config: {error}"))?;
        let python = find_python().ok_or("Python was not found; the provider setting was not saved")?;
        let output = Command::new(python)
            .args([
                "-I",
                "-c",
                "import sys,tomllib; tomllib.loads(open(sys.argv[1], encoding='utf-8-sig').read())",
            ])
            .arg(&tmp)
            .output()
            .map_err(|_| "Could not validate config with the existing Python runtime".to_string())?;
        if !output.status.success() {
            let _ = std::fs::remove_file(&tmp);
            return Err(
                "Existing config is invalid TOML. It was not replaced; correct it in the config file first.".into(),
            );
        }
        replace_file(&tmp, &path).map_err(|error| format!("Could not replace provider config: {error}"))?;
        Ok(())
    }

    fn update_provider_line(old: &str, spec: &str) -> String {
        let new_line = format!("provider = \"{spec}\"");
        let mut lines = Vec::new();
        let mut replaced = false;
        let mut in_table = false;
        for line in old.lines() {
            if line.trim_start().starts_with('[') {
                in_table = true;
            }
            let is_provider =
                !in_table && line.split('=').next().is_some_and(|key| key.trim() == "provider") && line.contains('=');
            if is_provider {
                if !replaced {
                    lines.push(new_line.trim_end().to_string());
                    replaced = true;
                }
            } else {
                lines.push(line.to_string());
            }
        }
        if !replaced {
            lines.insert(0, new_line);
        }
        format!("{}\n", lines.join("\n"))
    }
    fn poll_events() {
        let mut g = state().lock().unwrap();
        let Some(s) = g.as_mut() else {
            return;
        };
        while let Ok(line) = s.events.try_recv() {
            if let Some(outcome) = line.strip_prefix("!done:") {
                s.task_running = false;
                if s.current_task.take().is_some() {
                    finish_history(s, outcome);
                }
                unsafe {
                    let _ = EnableWindow(HWND(s.run as *mut c_void), true);
                    let _ = EnableWindow(HWND(s.stop as *mut c_void), false);
                }
                continue;
            }
            if let Some(t) = line.strip_prefix("!ready: ") {
                s.brain_ready = true;
                unsafe {
                    let _ = EnableWindow(HWND(s.run as *mut c_void), true);
                }
                set_status(s, t);
                continue;
            }
            if let Some(t) = line.strip_prefix("!error: ") {
                s.brain_ready = false;
                unsafe {
                    let _ = EnableWindow(HWND(s.run as *mut c_void), false);
                }
                set_status(s, t);
                continue;
            }
            if line == "Task completed." || line.starts_with("Task ended") {
                set_status(s, &line);
                continue;
            }
            if line == "Task stopped." {
                set_status(s, &line);
                continue;
            }
            if line.starts_with("Brain:") {
                continue;
            }
            record_history_output(s, &line);
            append(s, &line);
        }
        let exited = {
            let mut child = s.brain.lock().unwrap();
            child.as_mut().and_then(|c| c.try_wait().ok()).flatten().is_some()
        };
        if exited {
            *s.brain.lock().unwrap() = None;
            s.brain_ready = false;
            unsafe {
                let _ = EnableWindow(HWND(s.run as *mut c_void), false);
            }
            set_status(s, "Local brain stopped. Use Restart brain to try again.");
        } else if s.brain_ready && s.brain.lock().unwrap().is_none() {
            let addr: SocketAddr = "127.0.0.1:8765".parse().unwrap();
            if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_err() {
                s.brain_ready = false;
                unsafe {
                    let _ = EnableWindow(HWND(s.run as *mut c_void), false);
                }
                set_status(s, "Local brain connection was lost. Restart the brain to continue.");
            }
        }
    }
    fn set_status(s: &State, text: &str) {
        let b: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = SetWindowTextW(HWND(s.status as *mut c_void), PCWSTR(b.as_ptr()));
        }
    }
    fn append(s: &State, text: &str) {
        let hwnd = HWND(s.output as *mut c_void);
        let mut b = vec![0u16; 32768];
        let n = unsafe { GetWindowTextW(hwnd, &mut b) }.max(0) as usize;
        let mut text_out = String::from_utf16_lossy(&b[..n]);
        text_out.push_str(text);
        text_out.push_str("\r\n");
        if text_out.len() > 24000 {
            text_out = text_out.split_off(text_out.len() - 24000);
        }
        let wide: Vec<u16> = text_out.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
        }
    }
    fn clear(s: &State) -> Result<(), String> {
        unsafe { SetWindowTextW(HWND(s.output as *mut c_void), w!("")) }.map_err(|e| e.to_string())
    }
    fn show(hwnd: HWND, text: &str) {
        let v: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = MessageBoxW(
                Some(hwnd),
                PCWSTR(v.as_ptr()),
                w!("CEASER NIX"),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }
    fn stop_owned(mut child: Child) {
        drop(child.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if child.try_wait().ok().flatten().is_some() {
                return;
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    fn cleanup() {
        let starter = {
            let mut guard = state().lock().unwrap();
            let Some(s) = guard.as_mut() else {
                return;
            };
            s.shutdown.store(true, Ordering::SeqCst);
            s.brain_start.take()
        };
        if let Some(starter) = starter {
            let _ = starter.join();
        }
        if let Some(s) = state().lock().unwrap().as_mut() {
            if let Some(mut c) = s.task.lock().unwrap().take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            if let Some(c) = s.brain.lock().unwrap().take() {
                stop_owned(c);
            }
        }
    }
}

#[cfg(windows)]
fn main() {
    if let Err(e) = app::run() {
        let text: Vec<u16> = e.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                None,
                windows::core::PCWSTR(text.as_ptr()),
                windows::core::w!("CEASER NIX startup error"),
                windows::Win32::UI::WindowsAndMessaging::MB_OK | windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}
