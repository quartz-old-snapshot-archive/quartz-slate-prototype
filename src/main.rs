#![no_std]
#![no_main]
const VIEW: &[quartz_ui::Node<'static>] = &[];
mod editor;
use editor::run;
quartz::entry!(run);
