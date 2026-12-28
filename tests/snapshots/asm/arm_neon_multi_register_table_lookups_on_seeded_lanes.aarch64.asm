
arm_neon_multi_register_table_lookups_on_seeded_lanes.aarch64:	file format elf64-littleaarch64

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

<u8v>:
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[0], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[1], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[2], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[3], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[4], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[5], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[6], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[7], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	and	x0, x0, #0xff
               	mov	v0.b[8], w0
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[9], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[10], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[11], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[12], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[13], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	and	x2, x0, #0xff
               	mov	v0.b[14], w2
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	and	x0, x0, #0xff
               	mov	v0.b[15], w0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x8b0
               	stp	d8, d9, [sp]
               	stp	d10, d11, [sp, #0x10]
               	stp	x20, x21, [sp, #0x20]
               	stp	x22, x23, [sp, #0x30]
               	stp	x24, x25, [sp, #0x40]
               	stp	x26, x27, [sp, #0x50]
               	str	x28, [sp, #0x60]
               	mov	x20, #0x0               // =0
               	add	x0, sp, #0x70
               	add	x21, x0, #0x10
               	add	x1, sp, #0xb0
               	add	x22, x1, #0x10
               	add	x1, sp, #0xd0
               	add	x23, x1, #0x10
               	add	x24, x0, #0x20
               	add	x25, x1, #0x20
               	add	x0, sp, #0x1c0
               	add	x26, x0, #0x10
               	add	x0, sp, #0x1f0
               	add	x27, x0, #0x10
               	add	x0, sp, #0x210
               	add	x28, x0, #0x10
               	movi	v8.8b, #0x10
               	movi	v10.8b, #0x20
               	movi	d9, #0000000000000000
               	movi	v11.8b, #0x18
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	bl	<addr>
               	str	q0, [sp, #0x80]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	bl	<addr>
               	str	q0, [sp, #0xa0]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x2, #0x10]
               	add	x2, sp, #0x190
               	and	x3, x1, #0x3
               	cbnz	w3, <addr>
               	ubfx	x1, x1, #8, #8
               	b	<addr>
               	lsr	x1, x1, #8
               	mov	x3, #0x83a9             // =33705
               	movk	x3, #0xa83a, lsl #16
               	movk	x3, #0x3a83, lsl #32
               	movk	x3, #0x3a8, lsl #48
               	umulh	x3, x1, x3
               	mov	x4, #0x46               // =70
               	msub	x1, x3, x4, x1
               	b	<addr>
               	ldr	q2, [sp, #0x190]
               	str	q2, [sp, #0x6f0]
               	bl	<addr>
               	ldr	q2, [sp, #0x6f0]
               	add	x0, sp, #0x70
               	add	x1, sp, #0xb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x21]
               	stp	x16, x17, [x22]
               	add	x2, sp, #0xd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x21]
               	stp	x16, x17, [x23]
               	ldp	x16, x17, [x24]
               	stp	x16, x17, [x25]
               	add	x0, sp, #0x1a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0xb0]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v4.16b, v2.16b, v3.16b
               	ldr	q5, [sp, #0xc0]
               	tbx	v1.16b, { v5.16b }, v4.16b
               	str	q1, [sp, #0x100]
               	add	x0, sp, #0x1c0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1f0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x26]
               	stp	x16, x17, [x27]
               	add	x0, sp, #0x4f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1f0]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x200]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x1e0]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	str	q1, [sp, #0x110]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x210
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x250
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x28]
               	stp	x16, x17, [x2]
               	add	x2, sp, #0x510
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldr	q1, [sp, #0x250]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x260]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	add	x2, x0, #0x20
               	add	x1, sp, #0x270
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x30
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	add	x0, sp, #0x530
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q4, [sp, #0x270]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v4.16b, #0x10
               	sub	v3.16b, v3.16b, v4.16b
               	ldr	q5, [sp, #0x280]
               	tbx	v1.16b, { v5.16b }, v3.16b
               	str	q1, [sp, #0x120]
               	add	x0, sp, #0xb0
               	add	x1, sp, #0x290
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q3, [sp, #0xb0]
               	mov	v1.16b, v0.16b
               	tbx	v1.16b, { v3.16b }, v2.16b
               	sub	v3.16b, v2.16b, v4.16b
               	ldr	q4, [sp, #0xc0]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	str	q1, [sp, #0x130]
               	add	x1, sp, #0xd0
               	add	x0, sp, #0x2b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x10
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0x550
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q3, [sp, #0x2e0]
               	mov	v1.16b, v0.16b
               	tbx	v1.16b, { v3.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x2f0]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x2d0]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	str	q1, [sp, #0x140]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x300
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x340
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x10
               	add	x3, x1, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x3]
               	add	x2, sp, #0x570
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldr	q3, [sp, #0x340]
               	mov	v1.16b, v0.16b
               	tbx	v1.16b, { v3.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x350]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	add	x2, x0, #0x20
               	add	x1, sp, #0x360
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x30
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	add	x0, sp, #0x590
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q4, [sp, #0x360]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v4.16b, #0x10
               	sub	v3.16b, v3.16b, v4.16b
               	ldr	q4, [sp, #0x370]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	str	q1, [sp, #0x150]
               	fmov	d1, d2
               	fmov	d3, d0
               	add	x0, sp, #0xb0
               	add	x1, sp, #0x380
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q4, [sp, #0xb0]
               	tbl	v4.8b, { v4.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	ldr	q6, [sp, #0xc0]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	mov	x0, v4.d[0]
               	str	x0, [sp, #0x710]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x3a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x3e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x10
               	add	x3, x1, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x3]
               	add	x2, sp, #0x5b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldr	q4, [sp, #0x3e0]
               	tbl	v4.8b, { v4.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	ldr	q6, [sp, #0x3f0]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	add	x2, x0, #0x20
               	add	x1, sp, #0x400
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x30
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	v5.8b, v1.8b, v10.8b
               	add	x0, sp, #0x5d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q6, [sp, #0x400]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	sub	v5.8b, v5.8b, v8.8b
               	ldr	q6, [sp, #0x410]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	mov	x0, v4.d[0]
               	str	x0, [sp, #0x718]
               	add	x1, sp, #0xd0
               	add	x0, sp, #0x420
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x450
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x10
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0x5f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q5, [sp, #0x450]
               	mov	v4.16b, v3.16b
               	tbx	v4.8b, { v5.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	ldr	q6, [sp, #0x460]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	sub	v5.8b, v1.8b, v10.8b
               	ldr	q6, [sp, #0x440]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	mov	x0, v4.d[0]
               	str	x0, [sp, #0x720]
               	ldr	q4, [sp, #0x70]
               	add	x0, sp, #0x160
               	str	q4, [sp, #0x160]
               	ldr	q4, [sp, #0xa0]
               	str	q4, [sp, #0x170]
               	add	x1, sp, #0x470
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q4, [sp, #0x160]
               	tbx	v0.16b, { v4.16b }, v2.16b
               	movi	v4.16b, #0x10
               	sub	v2.16b, v2.16b, v4.16b
               	ldr	q4, [sp, #0x170]
               	tbx	v0.16b, { v4.16b }, v2.16b
               	str	q0, [sp, #0x180]
               	ldr	d0, [sp, #0x70]
               	str	d0, [sp, #0x850]
               	ldr	d2, [sp, #0x88]
               	str	d2, [sp, #0x858]
               	ldr	d4, [sp, #0x90]
               	str	d4, [sp, #0x860]
               	ldr	d5, [sp, #0xa8]
               	str	d5, [sp, #0x868]
               	add	x1, sp, #0x778
               	str	d0, [x1]
               	add	x0, x1, #0x8
               	str	d2, [x0]
               	add	x0, sp, #0x7a8
               	str	d0, [x0]
               	add	x2, x0, #0x8
               	str	d2, [x2]
               	add	x2, x0, #0x10
               	str	d4, [x2]
               	ldr	d0, [sp, #0x850]
               	mov	v0.d[1], v9.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	mov	x2, v0.d[0]
               	str	x2, [sp, #0x728]
               	add	x2, sp, #0x788
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	d0, d2, [x29, #-0x138]
               	mov	v0.d[1], v2.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	mov	x1, v0.d[0]
               	str	x1, [sp, #0x730]
               	add	x1, sp, #0x7d8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldp	d0, d2, [x29, #-0x108]
               	mov	v0.d[1], v2.d[0]
               	add	x0, sp, #0x490
               	str	q0, [sp, #0x490]
               	ldr	d0, [sp, #0x7e8]
               	mov	v0.d[1], v9.d[0]
               	str	q0, [sp, #0x4a0]
               	add	x1, sp, #0x610
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp, #0x490]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v2.8b, v1.8b, v8.8b
               	ldr	q4, [sp, #0x4a0]
               	tbx	v0.8b, { v4.16b }, v2.8b
               	mov	x0, v0.d[0]
               	str	x0, [sp, #0x738]
               	add	x0, sp, #0x850
               	add	x1, sp, #0x870
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	d0, d2, [x29, #-0x60]
               	mov	v0.d[1], v2.d[0]
               	add	x0, sp, #0x4b0
               	str	q0, [sp, #0x4b0]
               	ldp	d0, d2, [x29, #-0x30]
               	mov	v0.d[1], v2.d[0]
               	str	q0, [sp, #0x4c0]
               	add	x1, sp, #0x630
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp, #0x4b0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v2.8b, v1.8b, v8.8b
               	ldr	q4, [sp, #0x4c0]
               	tbx	v0.8b, { v4.16b }, v2.8b
               	mov	x0, v0.d[0]
               	str	x0, [sp, #0x740]
               	ldr	d2, [sp, #0x858]
               	movi	v0.8b, #0x8
               	cmhi	v0.8b, v0.8b, v1.8b
               	mov	v2.d[1], v9.d[0]
               	tbl	v2.8b, { v2.16b }, v1.8b
               	bsl	v0.8b, v2.8b, v3.8b
               	mov	x0, v0.d[0]
               	str	x0, [sp, #0x748]
               	add	x0, sp, #0x778
               	add	x1, sp, #0x798
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [x29, #-0x138]
               	mov	v0.d[1], v2.d[0]
               	mov	v2.16b, v3.16b
               	tbx	v2.8b, { v0.16b }, v1.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x750]
               	add	x1, sp, #0x7a8
               	add	x0, sp, #0x7f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	cmhi	v2.8b, v11.8b, v1.8b
               	add	x1, sp, #0x820
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldp	d0, d4, [x29, #-0xc0]
               	mov	v0.d[1], v4.d[0]
               	add	x0, sp, #0x650
               	str	q0, [sp, #0x650]
               	ldr	d0, [sp, #0x830]
               	mov	v0.d[1], v9.d[0]
               	str	q0, [sp, #0x660]
               	add	x1, sp, #0x6b0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp, #0x650]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v4.8b, v1.8b, v8.8b
               	ldr	q5, [sp, #0x660]
               	tbx	v0.8b, { v5.16b }, v4.8b
               	bsl	v2.8b, v0.8b, v3.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x758]
               	add	x0, sp, #0x850
               	add	x1, sp, #0x890
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	d0, d2, [x29, #-0x60]
               	mov	v0.d[1], v2.d[0]
               	add	x0, sp, #0x4d0
               	str	q0, [sp, #0x4d0]
               	ldp	d0, d2, [x29, #-0x10]
               	mov	v0.d[1], v2.d[0]
               	str	q0, [sp, #0x4e0]
               	add	x1, sp, #0x670
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q2, [sp, #0x4d0]
               	mov	v0.16b, v3.16b
               	tbx	v0.8b, { v2.16b }, v1.8b
               	sub	v2.8b, v1.8b, v8.8b
               	ldr	q4, [sp, #0x4e0]
               	tbx	v0.8b, { v4.16b }, v2.8b
               	mov	x0, v0.d[0]
               	str	x0, [sp, #0x760]
               	ldr	x0, [sp, #0x850]
               	add	x1, sp, #0x7c0
               	str	x0, [sp, #0x7c0]
               	ldr	x0, [sp, #0x858]
               	str	x0, [sp, #0x7c8]
               	ldr	x0, [sp, #0x860]
               	str	x0, [sp, #0x7d0]
               	add	x0, sp, #0x808
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	cmhi	v2.8b, v11.8b, v1.8b
               	add	x1, sp, #0x838
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldp	d0, d4, [x29, #-0xa8]
               	mov	v0.d[1], v4.d[0]
               	add	x0, sp, #0x690
               	str	q0, [sp, #0x690]
               	ldr	d0, [sp, #0x848]
               	mov	v0.d[1], v9.d[0]
               	str	q0, [sp, #0x6a0]
               	add	x1, sp, #0x6d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp, #0x690]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v4.8b, v1.8b, v8.8b
               	ldr	q5, [sp, #0x6a0]
               	tbx	v0.8b, { v5.16b }, v4.8b
               	bsl	v2.8b, v0.8b, v3.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x768]
               	ldr	x0, [sp, #0x860]
               	ldr	q0, [sp, #0x700]
               	mov	v0.d[0], x0
               	ldr	x0, [sp, #0x868]
               	mov	v0.d[1], x0
               	fmov	d2, d0
               	mov	d3, v0.d[1]
               	mov	v2.d[1], v3.d[0]
               	tbl	v1.8b, { v2.16b }, v1.8b
               	mov	x0, v1.d[0]
               	str	x0, [sp, #0x770]
               	add	x2, sp, #0x100
               	str	q0, [sp, #0x700]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x110
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x120
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x130
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x140
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x150
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x710
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x718
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x720
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x180
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x728
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x730
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x738
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x740
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x748
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x750
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x758
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x760
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x768
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x2, sp, #0x770
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lo	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x3e8
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x535b            // =21339
               	movk	x17, #0xf1b8, lsl #16
               	movk	x17, #0xe23, lsl #32
               	movk	x17, #0x2d53, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldr	x28, [sp, #0x60]
               	ldp	x26, x27, [sp, #0x50]
               	ldp	x24, x25, [sp, #0x40]
               	ldp	x22, x23, [sp, #0x30]
               	ldp	x20, x21, [sp, #0x20]
               	ldp	d10, d11, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x8b0
               	ldp	x29, x30, [sp], #0x10
               	ret
