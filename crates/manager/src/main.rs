//! `grimoire-mods`: installs, configures and updates the Grimoire mod loader. One program for
//! both the command line and the desktop app.
//!
//! Started with a command (`grimoire-mods status`), it runs that command. Started
//! with none, it opens the app, unless it was started from a terminal, where
//! it prints help instead (`grimoire-mods gui` opens the app from a terminal). On
//! Windows a double-click opens a console window for a moment before the app
//! hides it: the program is a console program so that commands typed in
//! `cmd` or PowerShell print their output.

mod bottle;
mod cli;
mod config;
mod gametext;
mod gog;
mod gui;
mod i18n;
mod install;
mod launch;
mod mods;
mod music;
mod pages;
mod paths;
mod play;
mod process;
mod report;
mod status;
mod update;
mod vdf;

use std::process::ExitCode;

/// Started by double-click (Explorer) rather than from a terminal: the
/// console window was created for this process alone. Hides it.
#[cfg(windows)]
fn detach_own_console() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
        fn SetStdHandle(id: u32, handle: *mut core::ffi::c_void) -> i32;
    }
    let mut pids = [0u32; 2];
    // SAFETY: the buffer is valid for `count` entries.
    let n = unsafe { GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) };
    if n == 1 {
        // SAFETY: plain Win32 call without arguments.
        unsafe { FreeConsole() };
        // The std handles still name the closed console, and a program started with them fails ("The request is
        // not supported", "The handle is invalid"): none instead.
        for id in [-10i32, -11, -12] {
            // SAFETY: plain Win32 call; NULL means no handle.
            unsafe { SetStdHandle(id as u32, core::ptr::null_mut()) };
        }
        true
    } else {
        false
    }
}

fn main() -> ExitCode {
    update::cleanup_leftovers();
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match argv.first().map(String::as_str) {
        None => {
            // Windows: always the app (user s58); a console of its own (double-click) is closed first.
            #[cfg(windows)]
            let gui = {
                detach_own_console();
                true
            };
            // macOS: a double-click in Finder runs the program in a new
            // Terminal window, so a terminal says nothing there; always the
            // app (`--help` shows the commands) `[?]` not tried on a Mac.
            #[cfg(target_os = "macos")]
            let gui = true;
            #[cfg(all(unix, not(target_os = "macos")))]
            // Linux: the app whenever there is a screen to show it on, also from a terminal (user s58);
            // without one (SSH, a console) the commands (`--help` shows them too).
            let gui = ["DISPLAY", "WAYLAND_DISPLAY"]
                .iter()
                .any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()));
            if gui {
                return gui::run(None);
            }
            print!("{}", cli::usage());
            ExitCode::SUCCESS
        }
        Some("-h" | "--help" | "help") => {
            print!("{}", cli::usage());
            ExitCode::SUCCESS
        }
        Some("-V" | "--version") => {
            println!("grimoire-mods {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(_) => match cli::parse(&argv) {
            Ok(a) if a.cmd == "gui" => gui::run(a.game),
            Ok(a) => cli::run(a),
            Err(e) => {
                eprint!("grimoire-mods: {e}\n\n{}", cli::usage());
                ExitCode::from(2)
            }
        },
    }
}
