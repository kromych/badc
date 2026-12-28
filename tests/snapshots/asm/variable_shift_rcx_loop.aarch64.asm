
variable_shift_rcx_loop.aarch64:	file format elf64-littleaarch64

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

<g>:
               	mov	x4, x0
               	mov	x0, x3
               	mov	x3, #0x0                // =0
               	lsl	x2, x1, x2
               	mov	x1, x3
               	cmp	x1, x4
               	b.ge	<addr>
               	add	x1, x3, x0
               	add	x3, x3, x2
               	cmp	x1, x4
               	b.lt	<addr>
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	add	x1, x0, #0x1
               	add	x0, x0, #0x10
               	cmp	x1, #0x64
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ret
