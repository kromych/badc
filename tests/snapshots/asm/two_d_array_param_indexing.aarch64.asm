
two_d_array_param_indexing.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x400
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x1, x0, lsl #2
               	str	wzr, [x2]
               	add	x2, x0, #0x1
               	add	x2, x1, x2, lsl #2
               	str	wzr, [x2]
               	add	x2, x0, #0x2
               	add	x2, x1, x2, lsl #2
               	str	wzr, [x2]
               	add	x2, x0, #0x3
               	add	x2, x1, x2, lsl #2
               	str	wzr, [x2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x100
               	b.lt	<addr>
               	mov	x0, #0x1234             // =4660
               	movk	x0, #0x10, lsl #16
               	str	w0, [sp, #0x14]
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
