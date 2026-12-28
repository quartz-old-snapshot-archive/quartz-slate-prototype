//! slate owns the editor buffer, key bindings and display. The only writable
//! document is the one supplied at launch.
use core::fmt::{self, Write};
use quartz::{App, Result, Screen, Terminal, status};

fn gui() -> bool {
    !crate::VIEW.is_empty()
}
pub const FILE_BYTES: usize = 4096;

pub fn run(app: App) -> Result<i32> {
    let mut screen = app.terminal()?;
    let document = app.document()?;
    let path = core::str::from_utf8(document.name()).map_err(|_| status::INVALID_ARGUMENT)?;
    let input = app.input()?;
    let mut bytes = [0; FILE_BYTES];
    let mut len = 0;
    while len < bytes.len() {
        let n = input.read_at(len as u64, &mut bytes[len..])?;
        if n == 0 {
            break;
        }
        len += n;
    }

    screen.write(b"\x1b[?1049h")?;
    if gui() {
        screen.write(quartz_ui::EDITOR)?;
    }
    let result = edit(
        &app,
        &mut screen,
        path,
        &mut bytes,
        len,
        document.is_new,
        document.resume,
    );
    screen.write(b"\x1b[?25h\x1b[?1049l\n")?;
    result
}

fn previous(text: &str, pos: usize) -> usize {
    text[..pos].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn next(text: &str, pos: usize) -> usize {
    pos + text[pos..].chars().next().map_or(0, char::len_utf8)
}

fn line(text: &str, pos: usize) -> usize {
    text[..pos].rfind('\n').map_or(0, |i| i + 1)
}

fn end(text: &str, pos: usize) -> usize {
    text[pos..].find('\n').map_or(text.len(), |i| pos + i)
}

fn draw(
    out: &mut Screen,
    text: &str,
    pos: usize,
    path: &str,
    dirty: bool,
    status: &str,
    confirm: bool,
) -> fmt::Result {
    let start = line(text, pos);
    let column = text[start..pos].chars().count();
    let left = column.saturating_sub(71);
    let mut first = start;
    let mut row = 2;
    while first > 0 && row < 19 {
        first = line(text, first - 1);
        row += 1;
    }
    use quartz_ui::Node;
    let cli = &[
        Node::Slot("document"),
        Node::Slot("buffer"),
        Node::Slot("help"),
    ];
    let mut offset = 0;
    for node in if gui() { crate::VIEW } else { cli } {
        match *node {
            Node::Slot("document") => {
                let title = if gui() { "Text Editor" } else { "slate" };
                if gui() {
                    quartz_ui::widget(out, quartz_ui::Widget::Heading)?;
                }
                writeln!(out, "{title}  {path}{}", if dirty { " *" } else { "" })?;
                offset += 1;
            }
            Node::Slot("buffer") => {
                out.cursor(offset + row - 1, column - left + 1);
                let mut lines = text[first..].split('\n');
                for _ in 0..20 {
                    if gui() {
                        quartz_ui::widget(out, quartz_ui::Widget::Editor)?;
                    }
                    for c in lines.next().unwrap_or("").chars().skip(left).take(72) {
                        out.write_char(if c.is_control() { ' ' } else { c })?;
                    }
                    out.write_char('\n')?;
                }
                offset += 20;
            }
            Node::Actions { cancel, accept, .. } => {
                quartz_ui::widget(out, quartz_ui::Widget::Toolbar)?;
                let (cancel, accept) = if confirm {
                    ("Cancel", "Discard")
                } else {
                    (cancel, accept)
                };
                let mark = if dirty { " *" } else { "" };
                writeln!(out, "{cancel}|{accept}|{path}{mark}")?;
                offset += 1;
            }
            Node::Slot("status") => {
                quartz_ui::widget(out, quartz_ui::Widget::Status)?;
                let number = 1 + text.as_bytes()[..pos].iter().filter(|&&v| v == 10).count();
                let state = if !status.is_empty() {
                    status
                } else if dirty {
                    "Unsaved changes"
                } else {
                    "Plain Text"
                };
                write!(out, "{state}|Ln {number}    Col {}", column + 1)?;
            }
            Node::Slot("help") => writeln!(out, "^O Save   ^X Exit   {status}")?,
            _ => return Err(fmt::Error),
        }
    }
    Ok(())
}

fn edit(
    app: &App,
    screen: &mut Terminal,
    path: &str,
    bytes: &mut [u8],
    mut len: usize,
    fresh: bool,
    resume: u16,
) -> Result<i32> {
    let mut history = crate::History::new(app);
    let mut frame = Screen::new();
    let output = app.output()?;
    let mut pos = usize::from(resume & 8191).min(len);
    let mut dirty = resume & 8192 != 0;
    let mut confirm = false;
    let mut escape = 0;
    let mut status = if dirty {
        "Unsaved"
    } else if fresh {
        "New file"
    } else {
        ""
    };
    loop {
        let text = core::str::from_utf8(&bytes[..len]).map_err(|_| status::INVALID_ARGUMENT)?;
        if escape == 0 {
            draw(&mut frame, text, pos, path, dirty, status, confirm)
                .map_err(|_| status::IO_ERROR)?;
            frame.present(screen)?;
        }
        let key = match screen.key()? {
            quartz_ui::SUSPEND if gui() => {
                output.write_all(&bytes[..len])?;
                return Ok(quartz_ui::suspend(
                    pos as u16 | if dirty { 8192 } else { 0 },
                ));
            }
            quartz_ui::ACCEPT if gui() && confirm => b'y',
            quartz_ui::ACCEPT if gui() => 15,
            quartz_ui::CANCEL if gui() => 24,
            key => key,
        };
        if gui()
            && let Some(row) = quartz_ui::clicked(key)
        {
            let col = screen.key()?.saturating_sub(185) as usize;
            let start = line(text, pos);
            let left = text[start..pos].chars().count().saturating_sub(71);
            let mut base = start;
            for _ in 0..17 {
                if base == 0 {
                    break;
                }
                base = line(text, base - 1);
            }
            for _ in 1..row {
                base = (end(text, base) + 1).min(len);
            }
            let last = end(text, base);
            pos = text[base..last]
                .char_indices()
                .nth(left + col)
                .map_or(last, |(i, _)| base + i);
            confirm = false;
            status = "";
            continue;
        }
        status = "";
        if confirm {
            confirm = false;
            if matches!(key, b'y' | b'Y') {
                return Ok(0);
            }
            continue;
        }
        if key == 27 {
            escape = 1;
            continue;
        }
        if escape == 1 {
            escape = if key == b'[' { 2 } else { 0 };
            continue;
        }
        if escape == 2 {
            escape = 0;
            let start = line(text, pos);
            let col = text[start..pos].chars().count();
            match key {
                b'D' => pos = previous(text, pos),
                b'C' => pos = next(text, pos),
                b'A' | b'B' => {
                    let to = if key == b'A' {
                        if start == 0 {
                            continue;
                        }
                        line(text, start - 1)
                    } else {
                        let e = end(text, pos);
                        if e == text.len() {
                            continue;
                        }
                        e + 1
                    };
                    let last = end(text, to);
                    pos = text[to..last]
                        .char_indices()
                        .nth(col)
                        .map_or(last, |(i, _)| to + i);
                }
                _ => (),
            }
            continue;
        }
        let changes = match key {
            8 => pos > 0,
            b'\n' | b'\t' | 32..=126 => len < FILE_BYTES,
            _ => false,
        };
        if changes {
            history.remember(&bytes[..len], pos, dirty);
        }
        match key {
            26 if gui() => match history.undo(bytes) {
                Ok(previous) => {
                    (len, pos, dirty) = previous;
                    status = "Undone";
                }
                Err(reason) => status = reason,
            },
            24 if !dirty => return Ok(0),
            24 => {
                confirm = true;
                status = if gui() {
                    "Discard unsaved changes?"
                } else {
                    "Discard changes? y/N"
                };
            }
            15 | 19 => {
                if output
                    .write_all(&bytes[..len])
                    .and_then(|_| app.commit())
                    .is_ok()
                {
                    history.clear();
                    dirty = false;
                    status = "Saved";
                } else {
                    status = "Save failed";
                }
            }
            1 => pos = line(text, pos),
            5 => pos = end(text, pos),
            8 if pos > 0 => {
                let old = pos;
                pos = previous(text, pos);
                bytes.copy_within(old..len, pos);
                len -= old - pos;
                dirty = true;
            }
            b'\n' | b'\t' | 32..=126 => {
                if text.len() == FILE_BYTES {
                    status = "File full";
                    continue;
                }
                bytes.copy_within(pos..len, pos + 1);
                bytes[pos] = key;
                len += 1;
                pos += 1;
                dirty = true;
            }
            _ => (),
        }
    }
}
