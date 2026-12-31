
local_array_partial_init_zero.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0xb0
               	mov	x1, sp
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	str	q0, [x1, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0xa0
               	b.ne	<addr>
               	mov	x4, sp
               	ldr	w0, [sp]
               	ldr	w1, [sp, #0x9c]
               	add	x0, x0, x1
               	str	w0, [sp, #0xa0]
               	ldr	w0, [sp, #0xa0]
               	add	x3, sp, #0x38
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	stp	xzr, xzr, [x3, #0x20]
               	stp	xzr, xzr, [x3, #0x30]
               	stp	xzr, xzr, [x3, #0x40]
               	stp	xzr, xzr, [x3, #0x50]
               	str	wzr, [x3, #0x60]
               	mov	x0, #0x18               // =24
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x3, x1]
               	add	v0.4s, v0.4s, v1.4s
               	add	x1, x1, #0x10
               	cmp	x1, #0x60
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x2, v0.s[0]
               	ldr	w1, [x3, x0, lsl #2]
               	add	x2, x2, x1
               	add	x0, x0, #0x1
               	cmp	w0, #0x19
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x10]
               	str	q0, [x4, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0xa0
               	b.ne	<addr>
               	ldr	w0, [sp]
               	ldr	w1, [sp, #0x9c]
               	add	x0, x0, x1
               	str	w0, [sp, #0xa8]
               	ldr	w0, [sp, #0xa8]
               	add	x3, sp, #0x38
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	stp	xzr, xzr, [x3, #0x20]
               	stp	xzr, xzr, [x3, #0x30]
               	stp	xzr, xzr, [x3, #0x40]
               	stp	xzr, xzr, [x3, #0x50]
               	str	wzr, [x3, #0x60]
               	mov	x0, #0x18               // =24
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x3, x1]
               	add	v0.4s, v0.4s, v1.4s
               	add	x1, x1, #0x10
               	cmp	x1, #0x60
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x1, v0.s[0]
               	ldr	w4, [x3, x0, lsl #2]
               	add	x1, x1, x4
               	add	x0, x0, #0x1
               	cmp	w0, #0x19
               	b.lt	<addr>
               	cbz	w2, <addr>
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
