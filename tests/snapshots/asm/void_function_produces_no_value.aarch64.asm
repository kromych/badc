
void_function_produces_no_value.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<no_value_void>:
               	ret

<early_return_void>:
               	tbz	w0, #0x1f, <addr>
               	ret
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
