# MiniKernel Demo Applications

Four user-space programs built **only on the existing MiniKernel system calls**
(no kernel changes), written in Rust for `riscv64gc-unknown-none-elf`.

Student: **IIT2024161** · DTI Project · Semester 5

## Build & launch

```bash
cd os
make run GUI=on      # rebuild + boot QEMU with a graphical window
```

Text-only mode (no QEMU window, serial console only):

```bash
cd os
make run
```

The QEMU serial console prints the `Rust user shell >>` prompt. Type the
application name to run it, e.g. `sysmon` or `wordle`.

For the two GUI programs, type the command in the **terminal**; the drawing
appears in the **QEMU window**. Keyboard/mouse input can come from either the
QEMU window (virtio devices) or the terminal (UART fallback).

## The applications

| App | File | Type | What it demonstrates |
|---|---|---|---|
| `sysmon` | `user/src/bin/sysmon.rs` | Live terminal dashboard | `get_time`, `getpid`, `gettid`, `fork`, `waitpid`, `exit`, `sleep`, `open`/`write`/`close`, heap allocation, ANSI colours |
| `wordle` | `user/src/bin/wordle.rs` | Interactive word game | blocking UART `read`, ANSI colours, `get_time` timing, `sleep` reveal animation, string handling with no heap |
| `gui_starfield` | `user/src/bin/gui_starfield.rs` | Animated 3D starfield | `framebuffer`, `framebuffer_flush`, `event_get`, `sleep`, integer 3D projection |
| `gui_paint` | `user/src/bin/gui_paint.rs` | Mouse paint program | `framebuffer`, `framebuffer_flush`, `event_get` (virtio mouse buttons, relative motion, scroll wheel), `sleep` |

### `sysmon` — System Monitor

Shows uptime, PID/TID, process lifecycle (forked children reaped with
`waitpid_nb`), an 8 KiB heap allocation, a compute benchmark, and a persistent
`sysmon.log` file written through the filesystem syscalls.

Press any key in the terminal to stop.

### `wordle` — Wordle

Six guesses at a hidden five-letter word. Green = right letter/right place,
yellow = right letter/wrong place, grey = absent. Duplicate letters are scored
correctly. Type letters, `Backspace` to edit, `Enter` to submit.

### `gui_starfield` — Hyperspace

260 stars projected from 3D onto the 1280×800 framebuffer. Integer-only math is
used because user mode does not enable the FPU.

- `1` / `2` / `3` — slow / normal / fast
- `Space` — toggle warp
- `Esc` or `Q` — quit

### `gui_paint` — MiniPaint

A mouse-driven canvas with an eight-colour palette.

- Left mouse button — draw
- Mouse wheel — cycle colour
- `1`–`8` — pick colour
- `0` or `C` — clear canvas
- `Esc` or `Q` — quit

## Implementation notes

- Framebuffer format is BGRX, 1280×800, 4 bytes per pixel, mapped by the
  `framebuffer` syscall at `0x1000_0000`.
- GUI apps draw directly into the mapped framebuffer for speed and call
  `framebuffer_flush` once per frame.
- Virtio mouse movement is relative (`REL_X` / `REL_Y`); deltas are accumulated
  and drawn as interpolated strokes.
- No floating point is used: the kernel runs user tasks with the FPU disabled,
  so an `f32` instruction traps as an illegal instruction.
- Terminal colours use standard ANSI SGR escape sequences, which the serial
  terminal renders.
