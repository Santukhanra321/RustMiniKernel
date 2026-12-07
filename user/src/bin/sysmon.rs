//! MiniKernel System Monitor — a live dashboard built entirely from
//! existing system calls.
//!
//! Showcases:
//!   * get_time / getpid / gettid          (identity + uptime)
//!   * fork / waitpid_nb / exit / sleep    (process lifecycle)
//!   * open / write / close                (persistent log file)
//!   * heap allocation                     (user-space allocator)
//!   * ANSI colours + animated meters      (terminal output)
//!
//! Press any key in the terminal to stop.

#![no_std]
#![no_main]

extern crate alloc;

#[macro_use]
extern crate user_lib;

use alloc::format;
use alloc::vec::Vec;
use user_lib::console::getchar;
use user_lib::{
    OpenFlags, close, exit, fork, get_time, getpid, gettid, key_pressed, open, sleep, waitpid_nb,
    write,
};

const MAX_CHILDREN: usize = 6;
const LOG_PATH: &str = "sysmon.log\0";

fn print_bar(pct: u32, width: usize) {
    let filled = (pct as usize * width) / 100;
    print!("[");
    for i in 0..width {
        if i < filled {
            print!("#");
        } else {
            print!(".");
        }
    }
    print!("]");
}

#[unsafe(no_mangle)]
pub fn main() -> i32 {
    // --- heap demo: allocate 8 KiB from the 32 KiB user arena ------------
    let mut heap_buf: Vec<u8> = Vec::with_capacity(8 * 1024);
    for i in 0..8 * 1024 {
        heap_buf.push((i & 0xff) as u8);
    }

    // --- open (and truncate) the log file --------------------------------
    let log_fd = open(LOG_PATH, OpenFlags::CREATE | OpenFlags::WRONLY | OpenFlags::TRUNC);
    let log_fd = if log_fd >= 0 {
        Some(log_fd as usize)
    } else {
        None
    };

    let mut log_bytes = 0usize;
    let mut last_log = [0u8; 80];
    let mut last_log_len = 0usize;

    let start = get_time() as usize;
    let mut children = [0isize; MAX_CHILDREN];
    let mut spawned = 0usize;
    let mut reaped = 0usize;
    let mut tick = 0usize;
    let mut compute_ms = 0usize;

    print!("\x1b[2J\x1b[H");

    loop {
        let now = get_time() as usize;
        let uptime = now - start;

        // --- fork a short-lived child every ~2 seconds -------------------
        if tick % 8 == 0 && spawned - reaped < MAX_CHILDREN {
            if let Some(slot) = children.iter_mut().find(|p| **p == 0) {
                let pid = fork();
                if pid == 0 {
                    // Child: burn a little CPU, sleep, then exit with a code.
                    let mut acc = 0u64;
                    for i in 0..25_000u64 {
                        acc = acc.wrapping_mul(1664525).wrapping_add(i);
                    }
                    sleep(120 + (acc % 200) as usize);
                    exit(((acc >> 8) % 7) as i32);
                } else if pid > 0 {
                    *slot = pid;
                    spawned += 1;
                }
            }
        }

        // --- reap finished children without blocking ---------------------
        for slot in children.iter_mut() {
            if *slot > 0 {
                let mut code = 0i32;
                let r = waitpid_nb(*slot as usize, &mut code);
                if r == *slot {
                    *slot = 0;
                    reaped += 1;
                }
            }
        }

        // --- measure a small compute loop --------------------------------
        if tick % 4 == 0 {
            let t0 = get_time() as usize;
            let mut acc = 0u64;
            for i in 0..80_000u64 {
                acc = acc.wrapping_mul(1103515245).wrapping_add(i ^ 0x5deece66d);
            }
            let t1 = get_time() as usize;
            compute_ms = t1.saturating_sub(t0);
            core::hint::black_box(acc);
        }

        // --- append one line per second to the log file ------------------
        if tick % 4 == 0 {
            if let Some(fd) = log_fd {
                let live = spawned - reaped;
                let line = format!(
                    "t={}ms pid={} live={} reaped={}\n",
                    uptime,
                    getpid(),
                    live,
                    reaped
                );
                let n = write(fd, line.as_bytes());
                if n > 0 {
                    log_bytes += n as usize;
                }
                last_log_len = line.len().min(last_log.len());
                last_log[..last_log_len].copy_from_slice(&line.as_bytes()[..last_log_len]);
            }
        }

        let pct = (compute_ms * 8 + 12).min(100) as u32;
        let spinner = [b'|', b'/', b'-', b'\\'][tick % 4] as char;
        let live = spawned - reaped;

        // --- draw the dashboard in place --------------------------------
        print!("\x1b[H");
        println!("  +--------------------------------------------------------------+");
        println!("  |      M I N I K E R N E L  ·  S Y S T E M   M O N I T O R      |");
        println!("  |      IIT2024161  ·  DTI Project  ·  RISC-V 64                |");
        println!("  +--------------------------------------------------------------+");
        println!(
            "   Uptime        : {}.{:03} s",
            uptime / 1000,
            uptime % 1000
        );
        println!("   PID / TID     : {} / {}", getpid(), gettid());
        println!("   Clock         : {} ms", now);
        println!(
            "   Processes     : spawned {}  reaped {}  live {}",
            spawned, reaped, live
        );
        println!("   Heap demo     : 8 KiB allocated from a 32 KiB arena");
        println!("   Compute test  : 80k ops in {} ms", compute_ms);
        println!("   Log file      : {} bytes", log_bytes);
        println!("   CPU activity  :");
        print!("     ");
        print_bar(pct, 36);
        println!("  {}%  {}", pct, spinner);
        println!("  +--------------------------------------------------------------+");
        print!("   Last log      : ");
        if last_log_len > 0 {
            print!(
                "{}",
                core::str::from_utf8(&last_log[..last_log_len]).unwrap_or("?")
            );
        } else {
            println!("(none)");
        }
        println!("  +--------------------------------------------------------------+");
        println!("   Press any key in the terminal to stop...");
        println!("");

        if key_pressed() {
            getchar();
            break;
        }

        tick += 1;
        sleep(250);
    }

    if let Some(fd) = log_fd {
        close(fd);
    }

    let uptime = get_time() as usize - start;
    println!("\n  \x1b[1;32mSystem monitor session finished.\x1b[0m");
    println!(
        "   uptime {} ms · spawned {} · reaped {} · log {} bytes",
        uptime, spawned, reaped, log_bytes
    );
    println!("   log file written to: sysmon.log");
    0
}
