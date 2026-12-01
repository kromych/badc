
local_array_partial_init_zero.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	mov	x1, #0xbeef             // =48879
               	movk	x1, #0xdead, lsl #16
               	sub	x2, x29, #0xb0
               	mov	x0, #0x0                // =0
               	str	w1, [x2, x0, lsl #2]
               	add	x3, x0, #0x1
               	str	w1, [x2, x3, lsl #2]
               	add	x3, x0, #0x2
               	str	w1, [x2, x3, lsl #2]
               	add	x3, x0, #0x3
               	str	w1, [x2, x3, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x1, x29, #0xb0
               	ldur	w0, [x29, #-0xb0]
               	ldur	w2, [x29, #-0x14]
               	add	x0, x0, x2
               	stur	w0, [x29, #-0x10]
               	ldur	w0, [x29, #-0x10]
               	sub	x2, x29, #0x78
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	str	wzr, [x2, #0x60]
               	mov	x0, #0x0                // =0
               	mov	x3, x0
               	ldr	w4, [x2, x0, lsl #2]
               	add	x3, x3, x4
               	add	x0, x0, #0x1
               	cmp	w0, #0x19
               	b.lt	<addr>
               	mov	x2, #0x5678             // =22136
               	movk	x2, #0x1234, lsl #16
               	mov	x0, #0x0                // =0
               	str	w2, [x1, x0, lsl #2]
               	add	x4, x0, #0x1
               	str	w2, [x1, x4, lsl #2]
               	add	x4, x0, #0x2
               	str	w2, [x1, x4, lsl #2]
               	add	x4, x0, #0x3
               	str	w2, [x1, x4, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	ldur	w0, [x29, #-0xb0]
               	ldur	w1, [x29, #-0x14]
               	add	x0, x0, x1
               	stur	w0, [x29, #-0x8]
               	ldur	w0, [x29, #-0x8]
               	sub	x2, x29, #0x78
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	str	wzr, [x2, #0x60]
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	ldr	w4, [x2, x0, lsl #2]
               	add	x1, x1, x4
               	add	x0, x0, #0x1
               	cmp	w0, #0x19
               	b.lt	<addr>
               	cbz	w3, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cbz	w1, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
