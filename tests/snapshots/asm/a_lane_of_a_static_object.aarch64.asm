
a_lane_of_a_static_object.aarch64:	file format elf64-littleaarch64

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

<insert>:
               	ldr	q0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ld1	{ v0.s }[1], [x1]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ld1	{ v0.s }[2], [x1]
               	str	q0, [x0]
               	ret

<insert_double>:
               	ldr	q0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ld1	{ v0.d }[1], [x1]
               	str	q0, [x0]
               	ret

<insert_bytes>:
               	ldr	q0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ld1	{ v0.b }[3], [x1]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ld1	{ v0.b }[9], [x1]
               	str	q0, [x0]
               	ret

<extract>:
               	add	v0.4s, v1.4s, v0.4s
               	fadd	v1.2d, v2.2d, v2.2d
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	st1	{ v0.s }[2], [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	st1	{ v0.s }[3], [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	st1	{ v1.d }[1], [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	st1	{ v1.d }[1], [x0]
               	ret

<add_one_object>:
               	ldr	q0, [x1]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x10]
               	dup	v1.4s, w1
               	add	v0.4s, v0.4s, v1.4s
               	str	q0, [x0]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x10
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x20
               	stp	xzr, xzr, [x1]
               	add	x1, sp, #0x30
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	bl	<addr>
               	ldrsw	x0, [sp]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x4]
               	cmp	w0, #0x28
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x8]
               	cmp	w0, #0x32
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0xc]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	bl	<addr>
               	ldr	d0, [sp, #0x10]
               	fmov	d1, #8.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x18]
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	bl	<addr>
               	ldrb	w0, [sp, #0x22]
               	cbnz	w0, <addr>
               	ldrb	w0, [sp, #0x23]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	cmp	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	q0, q2, [sp]
               	mov	v1.16b, v0.16b
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x40]
               	cmp	w0, #0x64
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x44]
               	cmp	w0, #0x8
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x48]
               	fmov	d0, #5.00000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x50]
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x40
               	add	x1, sp, #0x30
               	bl	<addr>
               	ldrsw	x0, [sp, #0x40]
               	cmp	w0, #0x33
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x44]
               	cmp	w0, #0x34
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x48]
               	cmp	w0, #0x35
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x4c]
               	cmp	w0, #0x36
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
