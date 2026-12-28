
sve_parameters_by_value.aarch64:	file format elf64-littleaarch64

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

<pick>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<scale>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	addvl	sp, sp, #-0xf
               	str	xzr, [sp]
               	addvl	sp, sp, #-0x4
               	str	xzr, [sp]
               	sub	x16, x29, #0x10
               	str	z8, [x16, #-0x4, mul vl]
               	str	z9, [x16, #-0x5, mul vl]
               	str	z10, [x16, #-0x6, mul vl]
               	str	z11, [x16, #-0x7, mul vl]
               	str	z12, [x16, #-0x8, mul vl]
               	str	z13, [x16, #-0x9, mul vl]
               	str	z14, [x16, #-0xa, mul vl]
               	str	z15, [x16, #-0xb, mul vl]
               	str	z16, [x16, #-0xc, mul vl]
               	str	z17, [x16, #-0xd, mul vl]
               	str	z18, [x16, #-0xe, mul vl]
               	str	z19, [x16, #-0xf, mul vl]
               	str	z20, [x16, #-0x10, mul vl]
               	str	z21, [x16, #-0x11, mul vl]
               	str	z22, [x16, #-0x12, mul vl]
               	str	z23, [x16, #-0x13, mul vl]
               	str	p4, [x16, #-0x2, mul vl]
               	str	p5, [x16, #-0x3, mul vl]
               	str	p6, [x16, #-0x4, mul vl]
               	str	p7, [x16, #-0x5, mul vl]
               	str	p8, [x16, #-0x6, mul vl]
               	str	p9, [x16, #-0x7, mul vl]
               	str	p10, [x16, #-0x8, mul vl]
               	str	p11, [x16, #-0x9, mul vl]
               	str	p12, [x16, #-0xa, mul vl]
               	str	p13, [x16, #-0xb, mul vl]
               	str	p14, [x16, #-0xc, mul vl]
               	str	p15, [x16, #-0xd, mul vl]
               	sub	x16, x29, #0x10
               	str	z0, [x16, #-0x3, mul vl]
               	sub	x16, x29, #0x10
               	str	p0, [x16, #-0x1, mul vl]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	mov	x20, x0
               	add	x0, x20, #0x1
               	bl	<addr>
               	add	x0, x20, x0
               	add	x1, x0, #0x3
               	and	x1, x1, #0xff
               	mov	z0.s, w1
               	sub	x16, x29, #0x10
               	ldr	z16, [x16, #-0x3, mul vl]
               	sub	x16, x29, #0x10
               	ldr	p7, [x16, #-0x1, mul vl]
               	mul	z16.s, p7/m, z16.s, z0.s
               	sub	x16, x29, #0x10
               	str	z16, [x16, #-0x3, mul vl]
               	bl	<addr>
               	mov	z0.s, w0
               	sub	x16, x29, #0x10
               	ldr	z16, [x16, #-0x3, mul vl]
               	add	z0.s, z16.s, z0.s
               	sub	x16, x29, #0x10
               	ldr	z8, [x16, #-0x4, mul vl]
               	ldr	z9, [x16, #-0x5, mul vl]
               	ldr	z10, [x16, #-0x6, mul vl]
               	ldr	z11, [x16, #-0x7, mul vl]
               	ldr	z12, [x16, #-0x8, mul vl]
               	ldr	z13, [x16, #-0x9, mul vl]
               	ldr	z14, [x16, #-0xa, mul vl]
               	ldr	z15, [x16, #-0xb, mul vl]
               	ldr	z16, [x16, #-0xc, mul vl]
               	ldr	z17, [x16, #-0xd, mul vl]
               	ldr	z18, [x16, #-0xe, mul vl]
               	ldr	z19, [x16, #-0xf, mul vl]
               	ldr	z20, [x16, #-0x10, mul vl]
               	ldr	z21, [x16, #-0x11, mul vl]
               	ldr	z22, [x16, #-0x12, mul vl]
               	ldr	z23, [x16, #-0x13, mul vl]
               	ldr	p4, [x16, #-0x2, mul vl]
               	ldr	p5, [x16, #-0x3, mul vl]
               	ldr	p6, [x16, #-0x4, mul vl]
               	ldr	p7, [x16, #-0x5, mul vl]
               	ldr	p8, [x16, #-0x6, mul vl]
               	ldr	p9, [x16, #-0x7, mul vl]
               	ldr	p10, [x16, #-0x8, mul vl]
               	ldr	p11, [x16, #-0x9, mul vl]
               	ldr	p12, [x16, #-0xa, mul vl]
               	ldr	p13, [x16, #-0xb, mul vl]
               	ldr	p14, [x16, #-0xc, mul vl]
               	ldr	p15, [x16, #-0xd, mul vl]
               	sub	sp, x29, #0x10
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	addvl	sp, sp, #-0x1
               	ptrue	p14.s
               	add	x16, x29, #0x0
               	str	p14, [x16, #-0x1, mul vl]
               	index	z0.s, #0x1, #0x1
               	add	x16, x29, #0x0
               	ldr	p0, [x16, #-0x1, mul vl]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	add	x16, x29, #0x0
               	ldr	p7, [x16, #-0x1, mul vl]
               	saddv	d17, p7, z0.s
               	fmov	x0, d17
               	and	x0, x0, #0x7f
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
