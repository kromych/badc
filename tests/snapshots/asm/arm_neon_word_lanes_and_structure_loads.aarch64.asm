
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
               	sub	sp, sp, #0xf0
               	add	x1, sp, #0xb0
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x50]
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
               	add	x0, sp, #0xb0
               	ldur	d0, [sp, #0xb3]
               	str	d0, [sp, #0x78]
               	add	x1, x0, #0x3
               	add	x0, sp, #0x78
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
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
               	mov	x17, #0x10000           // =65536
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	w0, v2.s[1]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x26               // =38
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q4, [x0]
               	fmov	d5, d3
               	mov	v2.16b, v4.16b
               	umlal	v2.2d, v1.2s, v5.2s
               	mov	x0, v2.d[0]
               	mov	x17, #0x3               // =3
               	movk	x17, #0x2, lsl #32
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, v2.d[1]
               	mov	x17, #0x6               // =6
               	movk	x17, #0x8000, lsl #16
               	movk	x17, #0x1, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	v1.16b, v4.16b
               	umlal2	v1.2d, v0.4s, v3.4s
               	mov	x0, v1.d[0]
               	mov	x17, #0x5               // =5
               	movk	x17, #0x1, lsl #32
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, v1.d[1]
               	cmp	x0, #0x45
               	b.eq	<addr>
               	mov	x0, #0x2c               // =44
               	add	sp, sp, #0xf0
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
               	add	sp, sp, #0xf0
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
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x80
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x1]
               	add	x2, sp, #0x88
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	ldr	d0, [sp, #0x80]
               	ldr	d1, [x0]
               	sli	v0.8b, v1.8b, #0x4
               	add	x3, sp, #0xa8
               	str	d0, [sp, #0xa8]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x2, x0]
               	ldrb	w6, [x1, x0]
               	and	x6, x6, #0xf
               	orr	x5, x6, x5, lsl #4
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0xb0]
               	mov	x1, sp
               	str	q0, [sp]
               	ldr	q0, [sp, #0xc0]
               	add	x2, sp, #0x10
               	str	q0, [sp, #0x10]
               	ldr	q1, [sp]
               	mov	v16.16b, v1.16b
               	sri	v16.16b, v0.16b, #0x3
               	mov	v0.16b, v16.16b
               	add	x3, sp, #0x30
               	str	q0, [sp, #0x30]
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
               	ldr	q0, [x16, #0x60]
               	adrp	x16, <page>
               	ldr	q1, [x16, #0x70]
               	str	q0, [sp, #0x30]
               	str	q1, [sp, #0x40]
               	add	x1, sp, #0x90
               	add	x0, sp, #0xb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp, #0x90]
               	ldr	q1, [sp, #0xa0]
               	uzp1	v2.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	add	x3, sp, #0x10
               	str	q2, [sp, #0x10]
               	str	q0, [sp, #0x20]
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
               	add	x2, sp, #0xb0
               	ldr	q0, [sp, #0xb0]
               	ldr	q1, [sp, #0xc0]
               	ldr	q2, [sp, #0xd0]
               	ldr	q3, [sp, #0xe0]
               	uzp1	v4.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	uzp1	v1.16b, v2.16b, v3.16b
               	uzp2	v2.16b, v2.16b, v3.16b
               	uzp1	v3.16b, v4.16b, v1.16b
               	uzp1	v5.16b, v0.16b, v2.16b
               	uzp2	v1.16b, v4.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v2.16b
               	add	x3, sp, #0x30
               	str	q3, [sp, #0x30]
               	str	q5, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, #0x0                // =0
               	add	x4, x3, x0, lsl #4
               	ldrb	w4, [x4, x1]
               	add	x5, x0, x1, lsl #2
               	ldrb	w5, [x2, x5]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x10]
               	umov	w0, v0.b[0]
               	ldrb	w1, [sp, #0xb0]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[1]
               	ldrb	w1, [sp, #0xb1]
               	cmp	x0, x1
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	ldrb	w1, [sp, #0xb4]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x55               // =85
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4e               // =78
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4a               // =74
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3e               // =62
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3a               // =58
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
