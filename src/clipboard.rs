//! Copying text to the system clipboard from inside the terminal.
//!
//! Two ways at once, since neither works everywhere: the system's own tool
//! where one is found (`clip.exe` under WSL, `pbcopy` on macOS, `wl-copy`,
//! `xclip` or `xsel` on Linux), and the OSC 52 escape, which terminals that
//! support it (Windows Terminal, iTerm2, kitty, WezTerm and others, over SSH
//! as well) turn into a clipboard write.

use std::{
    io::Write,
    process::{Command, Stdio},
};

pub fn copy(text: &str) {
    native(text);
    let mut out = std::io::stdout();
    let _ = write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()));
    let _ = out.flush();
}

/// Hands `text` to the first clipboard tool that takes it.
fn native(text: &str) -> bool {
    let wsl = std::env::var_os("WSL_DISTRO_NAME").is_some()
        || std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .is_ok_and(|release| release.to_lowercase().contains("microsoft"));
    let mut tools: Vec<(&str, &[&str])> = Vec::new();
    if cfg!(target_os = "macos") {
        tools.push(("pbcopy", &[]));
    }
    if wsl {
        tools.push(("clip.exe", &[]));
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        tools.push(("wl-copy", &[]));
    }
    if std::env::var_os("DISPLAY").is_some() {
        tools.push(("xclip", &["-selection", "clipboard"]));
        tools.push(("xsel", &["--clipboard", "--input"]));
    }
    tools.into_iter().any(|(program, args)| {
        let input = if program == "clip.exe" {
            windows_text(text)
        } else {
            text.as_bytes().to_vec()
        };
        run(program, args, &input)
    })
}

/// `clip.exe` reads UTF-16 when the text starts with its byte order mark,
/// and Windows lines end in CR LF.
fn windows_text(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
    {
        bytes.extend(unit.to_le_bytes());
    }
    bytes
}

fn run(program: &str, args: &[&str], input: &[u8]) -> bool {
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    // Dropping the pipe closes it, so the tool sees the end of the text.
    let written = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(input).is_ok());
    child.wait().is_ok_and(|status| status.success()) && written
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let get = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (get(0) << 16) | (get(1) << 8) | get(2);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads_as_it_should() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64("日本".as_bytes()), "5pel5pys");
    }

    #[test]
    fn windows_gets_utf16_and_crlf() {
        assert_eq!(
            windows_text("a\nb"),
            [0xFF, 0xFE, b'a', 0, b'\r', 0, b'\n', 0, b'b', 0]
        );
    }
}
