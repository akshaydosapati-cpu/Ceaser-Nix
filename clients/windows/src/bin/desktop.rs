//! Native Windows shell around the existing CEASER NIX brain and client.
//! Dry-run only: Drive mode is not exposed by this UI.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("ceaser-nix-windows-desktop can only run on Windows");
}

#[cfg(windows)]
mod app {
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
            Foundation::{CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
            System::JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JobObjectExtendedLimitInformation, SetInformationJobObject,
            },
            System::LibraryLoader::GetModuleHandleW,
            UI::{
                Input::KeyboardAndMouse::EnableWindow,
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
    const TIMER: usize = 1;
    const TRAY_CALLBACK: u32 = WM_APP + 1;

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
        history: Vec<String>,
        cancelled: Arc<AtomicBool>,
        client: PathBuf,
        tray_added: bool,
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
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let client = exe.with_file_name("ceaser-nix-windows.exe");
        if !client.is_file() {
            return Err(format!("Windows engine missing beside app: {}", client.display()));
        }
        let (tx, events) = mpsc::channel();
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
            history: Vec::new(),
            cancelled: Arc::new(AtomicBool::new(false)),
            client,
            tray_added: false,
        });
        unsafe {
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
            let starter = start_brain(brain, tx, shutdown, job);
            if let Some(s) = state().lock().unwrap().as_mut() {
                s.brain_start = Some(starter);
            }
            add_tray(hwnd);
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
                    control(
                        hwnd,
                        w!("BUTTON"),
                        w!("Restart brain"),
                        0,
                        RESTART_BRAIN,
                        400,
                        112,
                        88,
                        30,
                    );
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
                        TRAY_OPEN => show_window(hwnd),
                        TRAY_HIDE => {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        TRAY_QUIT => {
                            let _ = DestroyWindow(hwnd);
                        }
                        _ => {}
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
                    let tray = state().lock().unwrap().as_ref().is_some_and(|s| s.tray_added);
                    if tray {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        let _ = DestroyWindow(hwnd);
                    }
                    LRESULT(0)
                }
                WM_DESTROY => {
                    remove_tray(hwnd);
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
                let _ = tx.send("!done".into());
                return;
            }
        };
        if let Err(error) = job.assign(&child) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = tx.send(format!("Could not register task process for cleanup: {error}"));
            let _ = tx.send("!done".into());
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
        loop {
            if cancel.load(Ordering::SeqCst) {
                if let Some(c) = slot.lock().unwrap().as_mut() {
                    let _ = c.kill();
                }
            }
            let result = slot.lock().unwrap().as_mut().and_then(|c| c.try_wait().ok()).flatten();
            if let Some(code) = result {
                let _ = tx.send(
                    if code.success() {
                        "Task completed."
                    } else {
                        "Task ended; see the output above."
                    }
                    .into(),
                );
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        for reader in readers {
            let _ = reader.join();
        }
        *slot.lock().unwrap() = None;
        let _ = tx.send("!done".into());
    }
    fn read_lines<R: std::io::Read + Send + 'static>(stream: R, tx: Sender<String>, prefix: &'static str) {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let _ = tx.send(format!("{prefix}{line}"));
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

    fn show_history(hwnd: HWND) {
        let guard = state().lock().unwrap();
        let Some(s) = guard.as_ref() else { return };
        let body = if s.history.is_empty() {
            "No completed tasks in this app session yet. This list is temporary and clears when the app closes."
                .to_string()
        } else {
            format!(
                "Recent tasks from this app session (temporary):\n\n{}",
                s.history
                    .iter()
                    .rev()
                    .take(20)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n\n")
            )
        };
        drop(guard);
        show(hwnd, &body);
    }

    fn restart_brain() {
        let (slot, tx, shutdown, job, previous) = {
            let mut guard = state().lock().unwrap();
            let Some(s) = guard.as_mut() else { return };
            if s.task_running {
                set_status(s, "Stop the active task before restarting the local brain.");
                return;
            }
            if s.brain_ready {
                set_status(s, "Local brain is already ready.");
                return;
            }
            if s.brain_start.as_ref().is_some_and(|worker| !worker.is_finished()) {
                set_status(s, "Local brain startup is still in progress.");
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
            )
        };
        if let Some(previous) = previous {
            let _ = previous.join();
        }
        let starter = start_brain(slot, tx, shutdown, job);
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
            if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                if let Some(s) = state().lock().unwrap().as_mut() {
                    s.tray_added = true;
                }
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
            let _ = AppendMenuW(menu, MF_STRING, TRAY_OPEN, w!("Open CEASER NIX"));
            let _ = AppendMenuW(menu, MF_STRING, TRAY_HIDE, w!("Hide"));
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
                let dead = slot
                    .lock()
                    .unwrap()
                    .as_mut()
                    .is_none_or(|c| c.try_wait().ok().flatten().is_some());
                if dead {
                    let _ = slot.lock().unwrap().take();
                    let _ = tx.send(
                        "!error: Brain exited while starting; inspect provider configuration and dependencies.".into(),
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
        let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
            show(hwnd, "USERPROFILE was not set; cannot open settings.");
            return;
        };
        let dir = home.join(".config\\ceaser-nix");
        let path = dir.join("config.toml");
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| {
            if path.exists() {
                Ok(())
            } else {
                std::fs::write(
                    &path,
                    "# CEASER NIX settings. Keep provider keys in environment variables.\n",
                )
            }
        }) {
            show(hwnd, &format!("Could not create settings file: {e}"));
            return;
        }
        let _ = Command::new("notepad.exe").arg(path).spawn();
    }
    fn poll_events() {
        let mut g = state().lock().unwrap();
        let Some(s) = g.as_mut() else {
            return;
        };
        while let Ok(line) = s.events.try_recv() {
            if line == "!done" {
                s.task_running = false;
                if let Some(task) = s.current_task.take() {
                    s.history.push(format!("ended before completion: {task}"));
                    if s.history.len() > 100 {
                        s.history.remove(0);
                    }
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
                if let Some(task) = s.current_task.take() {
                    let outcome = if line == "Task completed." {
                        "completed"
                    } else {
                        "did not complete"
                    };
                    s.history.push(format!("{outcome}: {task}"));
                    if s.history.len() > 100 {
                        s.history.remove(0);
                    }
                }
            }
            if line.starts_with("Brain:") {
                continue;
            }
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
