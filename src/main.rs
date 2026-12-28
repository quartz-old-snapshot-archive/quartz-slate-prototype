#![no_std]
#![no_main]
const VIEW: &[quartz_ui::Node<'static>] = &[];
mod editor;
use editor::run;
quartz::entry!(run);

// The terminal profile keeps no undo buffer.
struct History;
impl History {
    fn new(_: &quartz::App) -> Self {
        Self
    }
    fn remember(&mut self, _: &[u8], _: usize, _: bool) {}
    fn clear(&mut self) {}
    fn undo(&mut self, _: &mut [u8]) -> Result<(usize, usize, bool), &'static str> {
        Err("Undo unavailable")
    }
}
