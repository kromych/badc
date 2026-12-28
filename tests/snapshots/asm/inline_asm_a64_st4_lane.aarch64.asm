
inline_asm_a64_st4_lane.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x60
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x40
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	mov	x16, x0
               	mov	x17, x1
               	ld4	{ v0.s, v1.s, v2.s, v3.s }[0], [x16], #16
               	ld4	{ v0.s, v1.s, v2.s, v3.s }[3], [x16]
               	st4	{ v0.s, v1.s, v2.s, v3.s }[0], [x17], #16
               	st4	{ v0.s, v1.s, v2.s, v3.s }[3], [x17]
               	ldr	w0, [sp, #0x40]
               	ldr	w1, [sp, #0x20]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w0, [sp, #0x44]
               	ldr	w1, [sp, #0x24]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x48]
               	ldr	w1, [sp, #0x28]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x4c]
               	ldr	w1, [sp, #0x2c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x50]
               	ldr	w1, [sp, #0x30]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x54]
               	ldr	w1, [sp, #0x34]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x58]
               	ldr	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x5c]
               	ldr	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x1, sp, #0x58
               	str	xzr, [x1]
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	mov	x16, #0x4               // =4
               	str	x16, [sp, #0x10]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x8]
               	ldr	x2, [sp, #0x10]
               	ld2	{ v4.h, v5.h }[0], [x0], x2
               	ld2	{ v4.h, v5.h }[7], [x0]
               	st2	{ v4.h, v5.h }[0], [x1], x2
               	st2	{ v4.h, v5.h }[7], [x1]
               	ldrh	w0, [sp, #0x58]
               	ldrh	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x5a]
               	ldrh	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x5c]
               	ldrh	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x5e]
               	ldrh	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x0, sp, #0x28
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x48
               	stp	xzr, xzr, [x1]
               	str	xzr, [x1, #0x10]
               	mov	x16, x0
               	mov	x17, x1
               	ld3	{ v5.d, v6.d, v7.d }[1], [x16], #24
               	st3	{ v5.d, v6.d, v7.d }[1], [x17]
               	ldr	x0, [sp, #0x48]
               	ldr	x1, [sp, #0x28]
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x50]
               	ldr	x1, [sp, #0x30]
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x58]
               	ldr	x1, [sp, #0x38]
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, sp, #0x58
               	str	xzr, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	q0, [x1]
               	mov	x16, x0
               	st1	{ v0.s }[1], [x16]
               	add	x16, x16, #0x4
               	st1	{ v0.s }[3], [x16]
               	ldr	w0, [sp, #0x58]
               	cmp	w0, #0x9
               	b.ne	<addr>
               	ldr	w0, [sp, #0x5c]
               	cmp	w0, #0xd
               	b.ne	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
