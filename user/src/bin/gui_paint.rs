//! MiniPaint — a mouse-driven paint program for the MiniKernel framebuffer.
//!
//! Demonstrates the framebuffer syscalls plus the virtio mouse/keyboard
//! event queue (with a UART fallback for the terminal).
//!
//! Controls:
//!   Mouse left button : draw
//!   Mouse wheel       : cycle brush colour
//!   1..8              : pick brush colour
//!   0 / C             : clear the canvas
//!   Esc / Q           : quit

#![no_std]
#![no_main]

extern crate alloc;
extern crate user_lib;

use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use user_lib::console::getchar;
use user_lib::{
    DecodeType, Display, Key, KeyType, Mouse, VIRTGPU_XRES, VIRTGPU_YRES, event_get, key_pressed,
    sleep,
};

const TOOLBAR_H: i32 = 96;
const SWATCH: u32 = 64;
const SWATCH_Y: i32 = 16;
const SWATCH_GAP: i32 = 72;
const BRUSH_RADIUS: i32 = 6;

const COLORS: [Rgb888; 8] = [
    Rgb888::RED,
    Rgb888::new(255, 140, 0),
    Rgb888::YELLOW,
    Rgb888::GREEN,
    Rgb888::CYAN,
    Rgb888::BLUE,
    Rgb888::MAGENTA,
    Rgb888::WHITE,
];

fn draw_toolbar(disp: &mut Display, selected: usize) {
    Rectangle::new(
        Point::new(0, 0),
        Size::new(VIRTGPU_XRES, TOOLBAR_H as u32),
    )
    .into_styled(PrimitiveStyle::with_fill(Rgb888::new(16, 16, 24)))
    .draw(disp)
    .ok();

    for (i, color) in COLORS.iter().enumerate() {
        let x = 16 + i as i32 * SWATCH_GAP;
        Rectangle::new(Point::new(x, SWATCH_Y), Size::new(SWATCH, SWATCH))
            .into_styled(PrimitiveStyle::with_fill(*color))
            .draw(disp)
            .ok();
        if i == selected {
            Rectangle::new(
                Point::new(x - 4, SWATCH_Y - 4),
                Size::new(SWATCH + 8, SWATCH + 8),
            )
            .into_styled(PrimitiveStyle::with_stroke(Rgb888::WHITE, 3))
            .draw(disp)
            .ok();
        }
    }
}

fn clear_canvas(disp: &mut Display, selected: usize) {
    disp.framebuffer().fill(0);
    draw_toolbar(disp, selected);
}

#[inline]
fn disc(fb: &mut [u8], cx: i32, cy: i32, radius: i32, color: Rgb888) {
    let (r, g, b) = (color.r(), color.g(), color.b());
    let r2 = radius * radius;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy > r2 {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 || x >= VIRTGPU_XRES as i32 || y >= VIRTGPU_YRES as i32 {
                continue;
            }
            let idx = (y as usize * VIRTGPU_XRES as usize + x as usize) * 4;
            if idx + 2 < fb.len() {
                fb[idx] = b;
                fb[idx + 1] = g;
                fb[idx + 2] = r;
            }
        }
    }
}

fn stroke(fb: &mut [u8], from: (i32, i32), to: (i32, i32), color: Rgb888) {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs());
    if steps == 0 {
        disc(fb, x1, y1, BRUSH_RADIUS, color);
        return;
    }
    for i in 0..=steps {
        let x = x0 + dx * i / steps;
        let y = y0 + dy * i / steps;
        disc(fb, x, y, BRUSH_RADIUS, color);
    }
}

fn clamp_pos(x: i32, y: i32) -> (i32, i32) {
    let margin = BRUSH_RADIUS + 1;
    (
        x.clamp(margin, VIRTGPU_XRES as i32 - margin),
        y.clamp(TOOLBAR_H + margin, VIRTGPU_YRES as i32 - margin),
    )
}

#[unsafe(no_mangle)]
pub fn main() -> i32 {
    let mut disp = Display::new(Size::new(VIRTGPU_XRES, VIRTGPU_YRES));
    let mut selected = 0usize;
    let mut cursor = (VIRTGPU_XRES as i32 / 2, VIRTGPU_YRES as i32 / 2);
    let mut last = cursor;
    let mut drawing = false;

    clear_canvas(&mut disp, selected);
    disp.flush();

    loop {
        let mut dx = 0i32;
        let mut dy = 0i32;
        let mut need_flush = false;
        let mut quit = false;

        while let Some(event) = event_get() {
            // Only decode event kinds the virtio decoder understands.
            let safe = event.event_type == 1
                || (event.event_type == 2 && matches!(event.code, 0 | 1 | 8));
            if !safe {
                continue;
            }
            match event.decode() {
                Some(DecodeType::Mouse(Mouse::X(v))) => dx += v as i32,
                Some(DecodeType::Mouse(Mouse::Y(v))) => dy += v as i32,
                Some(DecodeType::Mouse(Mouse::ScrollUp)) => {
                    selected = (selected + 1) % COLORS.len();
                    draw_toolbar(&mut disp, selected);
                    need_flush = true;
                }
                Some(DecodeType::Mouse(Mouse::ScrollDown)) => {
                    selected = (selected + COLORS.len() - 1) % COLORS.len();
                    draw_toolbar(&mut disp, selected);
                    need_flush = true;
                }
                Some(DecodeType::Key(Key::MouseLeft, KeyType::Press)) => {
                    drawing = true;
                    last = cursor;
                    disc(
                        disp.framebuffer(),
                        cursor.0,
                        cursor.1,
                        BRUSH_RADIUS,
                        COLORS[selected],
                    );
                    need_flush = true;
                }
                Some(DecodeType::Key(Key::MouseLeft, KeyType::Release)) => {
                    drawing = false;
                }
                Some(DecodeType::Key(key, KeyType::Press)) => match key {
                    Key::ESC | Key::Q => quit = true,
                    Key::One => {
                        selected = 0;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Two => {
                        selected = 1;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Three => {
                        selected = 2;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Four => {
                        selected = 3;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Five => {
                        selected = 4;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Six => {
                        selected = 5;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Seven => {
                        selected = 6;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Eight => {
                        selected = 7;
                        draw_toolbar(&mut disp, selected);
                        need_flush = true;
                    }
                    Key::Zero | Key::C => {
                        clear_canvas(&mut disp, selected);
                        need_flush = true;
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        // UART fallback (terminal focus).
        if key_pressed() {
            match getchar() {
                b'q' | b'Q' | 0x1b => quit = true,
                c @ b'1'..=b'8' => {
                    selected = (c - b'1') as usize;
                    draw_toolbar(&mut disp, selected);
                    need_flush = true;
                }
                b'0' | b'c' | b'C' => {
                    clear_canvas(&mut disp, selected);
                    need_flush = true;
                }
                _ => {}
            }
        }

        if quit {
            return 0;
        }

        if dx != 0 || dy != 0 {
            let next = clamp_pos(cursor.0 + dx, cursor.1 + dy);
            if drawing {
                stroke(disp.framebuffer(), last, next, COLORS[selected]);
                need_flush = true;
            }
            last = next;
            cursor = next;
        }

        if need_flush {
            disp.flush();
        }
        sleep(10);
    }
}
