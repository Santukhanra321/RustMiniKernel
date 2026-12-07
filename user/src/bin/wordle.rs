//! Wordle — a terminal word game for MiniKernel.
//!
//! Demonstrates blocking UART reads, ANSI colours, `get_time` for timing,
//! and `sleep` for the tile reveal animation.
//!
//! Type a 5-letter word and press Enter. Six guesses per round.
//!   green  = right letter, right place
//!   yellow = right letter, wrong place
//!   grey   = letter not in the word

#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

use user_lib::console::getchar;
use user_lib::{get_time, sleep};

const WORDS: [&str; 24] = [
    "crane", "slate", "audio", "pizza", "robot", "rusty", "codes", "linux", "debug", "stack",
    "tiger", "mango", "queen", "water", "flame", "ghost", "light", "pixel", "cloud", "brain",
    "stone", "bread", "dream", "mouse",
];

const MAX_GUESSES: usize = 6;

fn read_guess(buf: &mut [u8; 5]) -> usize {
    let mut len = 0usize;
    loop {
        let c = getchar();
        match c {
            b'\r' | b'\n' => {
                println!("");
                return len;
            }
            0x7f | 0x08 => {
                if len > 0 {
                    len -= 1;
                    print!("\x08 \x08");
                }
            }
            b'a'..=b'z' | b'A'..=b'Z' => {
                if len < 5 {
                    let lower = c.to_ascii_lowercase();
                    buf[len] = lower;
                    len += 1;
                    print!("{}", lower as char);
                }
            }
            _ => {}
        }
    }
}

/// 0 = absent, 1 = present, 2 = correct. Handles repeated letters properly.
fn evaluate(guess: &[u8; 5], secret: &[u8; 5]) -> [u8; 5] {
    let mut marks = [0u8; 5];
    let mut used = [false; 5];

    for i in 0..5 {
        if guess[i] == secret[i] {
            marks[i] = 2;
            used[i] = true;
        }
    }
    for i in 0..5 {
        if marks[i] == 2 {
            continue;
        }
        for j in 0..5 {
            if !used[j] && guess[i] == secret[j] {
                marks[i] = 1;
                used[j] = true;
                break;
            }
        }
    }
    marks
}

fn render_row(guess: &[u8; 5], marks: &[u8; 5]) {
    for i in 0..5 {
        let (bg, fg) = match marks[i] {
            2 => (42, 30), // green background, black text
            1 => (43, 30), // yellow background, black text
            _ => (100, 97), // grey background, bright white text
        };
        print!(
            "\x1b[{}m\x1b[{}m {} \x1b[0m",
            bg,
            fg,
            (guess[i] as char).to_ascii_uppercase()
        );
    }
    println!("");
}

fn pick_word() -> &'static str {
    let seed = get_time() as u64 ^ 0x9e37_79b9_7f4a_7c15;
    let mixed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    WORDS[((mixed >> 33) as usize) % WORDS.len()]
}

#[unsafe(no_mangle)]
pub fn main() -> i32 {
    let start = get_time();
    let secret_word = pick_word();
    let mut secret = [0u8; 5];
    secret.copy_from_slice(secret_word.as_bytes());

    println!("\x1b[2J\x1b[H");
    println!("\x1b[1;36m");
    println!("  +--------------------------------------------------+");
    println!("  |        M I N I K E R N E L   W O R D L E         |");
    println!("  |        IIT2024161  ·  DTI Project                |");
    println!("  +--------------------------------------------------+");
    println!("\x1b[0m");
    println!("  Guess the 5-letter word. You get 6 tries.");
    println!("  \x1b[42m\x1b[30m A \x1b[0m right letter, right place   \x1b[43m\x1b[30m B \x1b[0m right letter, wrong place   \x1b[100m\x1b[97m C \x1b[0m absent");
    println!("");

    let mut won = false;
    let mut tries = 0usize;

    while tries < MAX_GUESSES {
        let mut guess = [0u8; 5];
        loop {
            print!("  {:>2}/6  > ", tries + 1);
            let len = read_guess(&mut guess);
            if len == 5 {
                break;
            }
            println!("  \x1b[31mPlease enter exactly 5 letters.\x1b[0m");
        }

        let marks = evaluate(&guess, &secret);
        print!("        ");
        render_row(&guess, &marks);
        sleep(60);
        tries += 1;

        if marks == [2u8; 5] {
            won = true;
            break;
        }
    }

    let elapsed = get_time() - start;
    println!("");
    if won {
        println!(
            "  \x1b[1;32mYou got it in {}/6!  ({}.{}s)\x1b[0m",
            tries,
            elapsed / 1000,
            (elapsed % 1000) / 100
        );
    } else {
        println!("  \x1b[1;31mOut of tries. The word was \"{}\".\x1b[0m", secret_word);
        println!("  ({}.{}s)", elapsed / 1000, (elapsed % 1000) / 100);
    }
    println!("  Thanks for playing!\n");
    0
}
