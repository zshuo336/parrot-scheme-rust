ENTRY(Reset)

MEMORY
{
  FLASH (rx) : ORIGIN = 0x00000000, LENGTH = 4M
  SRAM (rwx) : ORIGIN = 0x20000000, LENGTH = 4M
  HEAP (rw) : ORIGIN = 0x60000000, LENGTH = 16M
}

_stack_top = ORIGIN(SRAM) + LENGTH(SRAM);
_stack_bottom = _stack_top - 1M;

SECTIONS
{
  .vector_table ORIGIN(FLASH) : ALIGN(4)
  {
    KEEP(*(.vector_table));
  } > FLASH
  .text : ALIGN(4)
  {
    *(.text .text.*);
    *(.rodata .rodata.*);
  } > FLASH
  .data : ALIGN(4)
  {
    _sdata = .;
    *(.data .data.*);
    . = ALIGN(4);
    _edata = .;
  } > SRAM AT> FLASH
  _sidata = LOADADDR(.data);
  .bss (NOLOAD) : ALIGN(8)
  {
    _sbss = .;
    *(.bss .bss.*);
    *(COMMON);
    . = ALIGN(8);
    _ebss = .;
  } > SRAM
  .heap (NOLOAD) : ALIGN(16)
  {
    _heap_start = .;
    . += DEFINED(_configured_heap_bytes) ? _configured_heap_bytes : LENGTH(HEAP);
    _heap_end = .;
  } > HEAP
  .heap_internal (NOLOAD) : ALIGN(16)
  {
    _internal_heap_start = .;
    . = ABSOLUTE(DEFINED(_use_internal_heap) ? _stack_bottom : .);
    _internal_heap_end = .;
  } > SRAM
  /DISCARD/ : { *(.ARM.exidx .ARM.exidx.* .ARM.extab .ARM.extab.*); }
}

ASSERT(_ebss <= _stack_bottom, "Static data overlaps stack");
ASSERT(_internal_heap_end <= _stack_bottom, "Internal heap overlaps stack");
ASSERT((_stack_bottom & 7) == 0, "Stack must be aligned");
