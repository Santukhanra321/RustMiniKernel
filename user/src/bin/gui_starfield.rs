//! Hyperspace — an animated 3D starfield for the MiniKernel framebuffer.
//!
//! Demonstrates the framebuffer + flush syscalls together with the virtio
//! keyboard event queue (and a UART fallback). Integer-only math, because the
//! user mode of this kernel does not enable the FPU.
//!
//! Controls (QEMU window or terminal):
//!   1 / 2 / 3 : slow / normal / fast
//!   Space     : toggle warp speed
//!   Esc / Q   : quit

#![no_std]
#![no_main]

extern crate alloc;
extern crate user_lib;

use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::{RgbColor, Size};
use oorandom::Rand32;
use user_lib::console::getchar;
use user_lib::{
    DecodeType, Display, Key, KeyType, VIRTGPU_XRES, VIRTGPU_YRES, event_get, get_time,
    key_pressed, sleep,
};

const STAR_COUNT: usize = 260;
const CX: i32 = VIRTGPU_XRES as i32 / 2;
const CY: i32 = VIRTGPU_YRES as i32 / 2;
const FOV: i32 = 620;

#[derive(Clone, Copy)]
struct Star {
    x: i32,
    y: i32,
    z: i32,
}

fn spawn_star(rng: &mut Rand32, far: bool) -> Star {
    let x = rng.rand_range(0..2001) as i32 - 1000;
    let y = rng.rand_range(0..1201) as i32 - 600;
    let z = if far {
        1000
    } else {
        rng.rand_range(8..1000) as i32
    };
    Star { x, y, z }
}

#[inline]
fn plot(fb: &mut [u8], x: i32, y: i32, color: Rgb888, size: i32) {
    let (r, g, b) = (color.r(), color.g(), color.b());
    for dy in 0..size {
        for dx in 0..size {
            let px = x + dx;
            let py = y + dy;
            if px < 0 || py < 0 || px >= VIRTGPU_XRES as i32 || py >= VIRTGPU_YRES as i32 {
                continue;
            }
            let idx = (py as usize * VIRTGPU_XRES as usize + px as usize) * 4;
            if idx + 2 < fb.len() {
                fb[idx] = b;
                fb[idx + 1] = g;
                fb[idx + 2] = r;
            }
        }
    }
}

fn handle_uart(speed: &mut i32, warp: &mut bool) -> bool {
    if !key_pressed() {
        return false;
    }
    match getchar() {
        b'q' | b'Q' | 0x1b => return true,
        b'1' => *speed = 10,
        b'2' => *speed = 20,
        b'3' => *speed = 40,
        b' ' => *warp = !*warp,
        _ => {}
    }
    false
}

#[unsafe(no_mangle)]
pub fn main() -> i32 {
    let mut disp = Display::new(Size::new(VIRTGPU_XRES, VIRTGPU_YRES));
    let mut rng = Rand32::new(get_time() as u64 ^ 0x9e37_79b9_7f4a_7c15);

    let mut stars = [Star { x: 0, y: 0, z: 0 }; STAR_COUNT];
    for star in stars.iter_mut() {
        *star = spawn_star(&mut rng, false);
    }

    let mut speed = 20i32;
    let mut warp = false;

    loop {
        // Virtio keyboard / mouse queue (used when the QEMU window has focus).
        while let Some(event) = event_get() {
            // Only decode event kinds the virtio decoder understands.
            let safe = event.event_type == 1
                || (event.event_type == 2 && matches!(event.code, 0 | 1 | 8));
            if !safe {
                continue;
            }
            if let Some(DecodeType::Key(key, KeyType::Press)) = event.decode() {
                match key {
                    Key::ESC | Key::Q => return 0,
                    Key::One => speed = 10,
                    Key::Two => speed = 20,
                    Key::Three => speed = 40,
                    Key::Space => warp = !warp,
                    _ => {}
                }
            }
        }
        // UART fallback (used when the terminal has focus).
        if handle_uart(&mut speed, &mut warp) {
            return 0;
        }

        let step = if warp { 120 } else { speed };

        let fb = disp.framebuffer();
        fb.fill(0);

        for star in stars.iter_mut() {
            star.z -= step;
            if star.z < 4 {
                *star = spawn_star(&mut rng, true);
            }

            let sx = star.x * FOV / star.z + CX;
            let sy = star.y * FOV / star.z + CY;

            // Brighter and larger as the star gets closer.
            let t = (1000 - star.z).clamp(0, 1000) as u32; // 0..1000
            let color = Rgb888::new(
                (90 + 165 * t / 1000) as u8,
                (130 + 125 * t / 1000) as u8,
                (210 + 45 * t / 1000) as u8,
            );
            let size = if star.z < 120 {
                3
            } else if star.z < 400 {
                2
            } else {
                1
            };
            plot(fb, sx, sy, color, size);
        }

        disp.flush();
        sleep(16);
    }
}
