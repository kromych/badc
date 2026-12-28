
callee_save_pair_large_frame.aarch64:	file format elf64-littleaarch64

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

<sink>:
               	mov	x1, #0x0                // =0
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x2, x0, #0x1
               	add	x1, x1, x0
               	mov	x0, x2
               	cmp	w0, #0x0
               	b.gt	<addr>
               	add	x0, x1, #0x1
               	ret

<bigframe>:
               	mov	x3, x0
               	mov	x2, #0x0                // =0
               	mov	x0, x3
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x4, x0, #0x1
               	add	x2, x2, x0
               	mov	x0, x4
               	cmp	w0, #0x0
               	b.gt	<addr>
               	add	x0, x2, #0x1
               	add	x0, x0, x1
               	add	x0, x0, x3
               	add	x0, x0, x1
               	ret

<main>:
               	mov	x0, #0x12               // =18
               	ret
