
arm_neon_word_lanes_and_structure_loads.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0xd0
               	add	x1, sp, #0x90
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x40]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x25
               	movi	v3.16b, #0xb
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v4.16b, v3.16b
               	str	q4, [x1, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x40
               	b.ne	<addr>
               	add	x0, sp, #0x90
               	ldur	d0, [sp, #0x93]
               	str	d0, [sp, #0x68]
               	add	x1, x0, #0x3
               	add	x0, sp, #0x68
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q4, [x0]
               	fmov	d1, d0
               	mov	d2, v0.d[1]
               	mov	w0, v1.s[0]
               	mov	x17, #0xffffffff        // =4294967295
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	w0, v1.s[1]
               	cmp	x0, #0x3
               	b.ne	<addr>
               	mov	w0, v2.s[0]
               	cmp	x0, #0x10, lsl #12      // =0x10000
               	b.ne	<addr>
               	mov	w0, v2.s[1]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x26               // =38
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	fmov	d5, d4
               	mov	v3.16b, v2.16b
               	umlal	v3.2d, v1.2s, v5.2s
               	mov	x0, v3.d[0]
               	mov	x17, #0x3               // =3
               	movk	x17, #0x2, lsl #32
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, v3.d[1]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x8000, lsl #16
               	movk	x17, #0x1, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umlal2	v2.2d, v0.4s, v4.4s
               	mov	x0, v2.d[0]
               	mov	x17, #0x5               // =5
               	movk	x17, #0x1, lsl #32
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, v2.d[1]
               	cmp	x0, #0x45
               	b.eq	<addr>
               	mov	x0, #0x2c               // =44
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	xtn	v1.2s, v0.2d
               	mov	w0, v1.s[0]
               	mov	x17, #0x7788            // =30600
               	movk	x17, #0x5566, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	w0, v1.s[1]
               	mov	x17, #0xff00            // =65280
               	movk	x17, #0xddee, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x30               // =48
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	shrn	v0.2s, v0.2d, #0x20
               	mov	w0, v0.s[0]
               	mov	x17, #0x3344            // =13124
               	movk	x17, #0x1122, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	w0, v0.s[1]
               	mov	x17, #0xbbcc            // =48076
               	movk	x17, #0x99aa, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x32               // =50
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf00f             // =61455
               	movk	x0, #0xcc33, lsl #16
               	movk	x0, #0xaa55, lsl #32
               	movk	x0, #0xff00, lsl #48
               	mov	x1, #0x201              // =513
               	movk	x1, #0x403, lsl #16
               	movk	x1, #0x605, lsl #32
               	movk	x1, #0x807, lsl #48
               	fmov	d16, x0
               	fmov	d17, x1
               	mov	v0.16b, v16.16b
               	sli	v0.8b, v17.8b, #0x4
               	fmov	x0, d0
               	and	x1, x0, #0xff
               	cmp	w1, #0x1f
               	b.eq	<addr>
               	mov	x0, #0x3a               // =58
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ubfx	x1, x0, #8, #8
               	cmp	w1, #0x20
               	b.ne	<addr>
               	ubfx	x1, x0, #16, #8
               	cmp	w1, #0x33
               	b.ne	<addr>
               	ubfx	x1, x0, #24, #8
               	cmp	w1, #0x4c
               	b.ne	<addr>
               	ubfx	x1, x0, #32, #8
               	cmp	w1, #0x55
               	b.ne	<addr>
               	ubfx	x1, x0, #40, #8
               	cmp	w1, #0x6a
               	b.ne	<addr>
               	ubfx	x1, x0, #48, #8
               	cmp	w1, #0x70
               	b.ne	<addr>
               	lsr	x0, x0, #56
               	cmp	w0, #0x8f
               	b.ne	<addr>
               	ldr	q0, [sp, #0x90]
               	mov	x1, sp
               	str	q0, [sp]
               	ldr	q0, [sp, #0xa0]
               	add	x2, sp, #0x10
               	str	q0, [sp, #0x10]
               	ldr	q1, [sp]
               	mov	v16.16b, v1.16b
               	sri	v16.16b, v0.16b, #0x3
               	mov	v0.16b, v16.16b
               	add	x3, sp, #0x20
               	str	q0, [sp, #0x20]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x2, x0]
               	ldrb	w6, [x1, x0]
               	and	x6, x6, #0xe0
               	orr	x5, x6, x5, lsr #3
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x50]
               	adrp	x16, <page>
               	ldr	q1, [x16, #0x60]
               	stp	q0, q1, [sp, #0x20]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	q1, q2, [sp, #0x70]
               	uzp1	v0.8h, v1.8h, v2.8h
               	uzp2	v1.8h, v1.8h, v2.8h
               	add	x3, sp, #0x20
               	stp	q0, q1, [sp, #0x20]
               	mov	x0, #0x0                // =0
               	add	x4, x3, #0x10
               	ldrh	w5, [x3, x0, lsl #1]
               	lsl	x2, x0, #1
               	ldrh	w6, [x1, x2, lsl #1]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrh	w5, [x4, x0, lsl #1]
               	add	x2, x2, #0x1
               	ldrh	w2, [x1, x2, lsl #1]
               	cmp	w5, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x1, sp, #0x90
               	ldp	q1, q2, [sp, #0x90]
               	ldp	q3, q4, [sp, #0xb0]
               	uzp1	v5.16b, v1.16b, v2.16b
               	uzp2	v1.16b, v1.16b, v2.16b
               	uzp1	v2.16b, v3.16b, v4.16b
               	uzp2	v3.16b, v3.16b, v4.16b
               	uzp1	v4.16b, v5.16b, v2.16b
               	uzp1	v6.16b, v1.16b, v3.16b
               	uzp2	v2.16b, v5.16b, v2.16b
               	uzp2	v1.16b, v1.16b, v3.16b
               	add	x3, sp, #0x20
               	stp	q4, q6, [sp, #0x20]
               	stp	q2, q1, [sp, #0x40]
               	mov	x0, #0x0                // =0
               	add	x4, x3, #0x10
               	add	x5, x3, #0x20
               	add	x6, x3, #0x30
               	ldrb	w7, [x3, x0]
               	lsl	x2, x0, #2
               	ldrb	w8, [x1, x2]
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x4, x0]
               	add	x8, x2, #0x1
               	ldrb	w8, [x1, x8]
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x5, x0]
               	add	x8, x2, #0x2
               	ldrb	w8, [x1, x8]
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x6, x0]
               	add	x2, x2, #0x3
               	ldrb	w2, [x1, x2]
               	cmp	w7, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	umov	w0, v0.b[0]
               	ldrb	w1, [sp, #0x90]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[1]
               	ldrb	w1, [sp, #0x91]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	ldrb	w1, [sp, #0x94]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x55               // =85
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4e               // =78
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4a               // =74
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3e               // =62
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
