ENTRY(_start)
PHDRS { code PT_LOAD FLAGS(5); }
SECTIONS {
    . = 0x8000002000;
    .text : { *(.text .text.* .ltext .ltext.*) *(.rodata .rodata.* .lrodata .lrodata.*) *(.data.rel.ro .data.rel.ro.*) *(.got .got.*) } :code
    /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) }
}
