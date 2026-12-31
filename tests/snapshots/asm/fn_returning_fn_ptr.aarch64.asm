
fn_returning_fn_ptr.aarch64:	file format elf64-littleaarch64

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

<sub>:
               	sub	x0, x0, x1
               	ret

<pick>:
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ret
               	mov	x0, #0x0                // =0
               	b	<addr>

<main>:
               	mov	x0, #0x0                // =0
               	ret
