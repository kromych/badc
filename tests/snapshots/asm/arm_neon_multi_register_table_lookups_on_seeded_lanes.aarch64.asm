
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
               	mov	v0.b[0], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[1], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[2], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[3], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[4], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[5], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[6], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[7], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	mov	v0.b[8], w0
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[9], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[10], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[11], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[12], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[13], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	mov	v0.b[14], w0
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x1, #0x10]
               	mov	v0.b[15], w0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x5a0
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
               	add	x0, sp, #0x180
               	add	x26, x0, #0x10
               	add	x0, sp, #0x1b0
               	add	x27, x0, #0x10
               	add	x0, sp, #0x1d0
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
               	add	x2, sp, #0x170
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
               	ldr	q2, [sp, #0x170]
               	str	q2, [sp, #0x3f0]
               	bl	<addr>
               	ldr	q2, [sp, #0x3f0]
               	add	x0, sp, #0x70
               	add	x1, sp, #0xb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x21]
               	stp	x16, x17, [x22]
               	add	x1, sp, #0xd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x21]
               	stp	x16, x17, [x23]
               	ldp	x16, x17, [x24]
               	stp	x16, x17, [x25]
               	ldr	q1, [sp, #0xb0]
               	ldr	q4, [sp, #0xc0]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v5.16b, v2.16b, v3.16b
               	tbx	v1.16b, { v4.16b }, v5.16b
               	str	q1, [sp, #0x100]
               	add	x0, sp, #0x180
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1b0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x26]
               	stp	x16, x17, [x27]
               	ldr	q1, [sp, #0x1b0]
               	ldr	q4, [sp, #0x190]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	sub	v3.16b, v2.16b, v3.16b
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x1a0]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	str	q1, [sp, #0x110]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x1d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x210
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x28]
               	stp	x16, x17, [x1]
               	ldr	q1, [sp, #0x210]
               	ldr	q3, [sp, #0x1e0]
               	tbl	v1.16b, { v1.16b }, v2.16b
               	movi	v4.16b, #0x10
               	sub	v4.16b, v2.16b, v4.16b
               	tbx	v1.16b, { v3.16b }, v4.16b
               	add	x2, x0, #0x20
               	add	x1, sp, #0x230
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x30
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x230]
               	ldr	q5, [sp, #0x200]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v4.16b, #0x10
               	sub	v3.16b, v3.16b, v4.16b
               	tbx	v1.16b, { v5.16b }, v3.16b
               	str	q1, [sp, #0x120]
               	ldr	q3, [sp, #0xb0]
               	ldr	q5, [sp, #0xc0]
               	mov	v1.16b, v0.16b
               	tbx	v1.16b, { v3.16b }, v2.16b
               	sub	v3.16b, v2.16b, v4.16b
               	tbx	v1.16b, { v5.16b }, v3.16b
               	str	q1, [sp, #0x130]
               	add	x1, sp, #0xd0
               	add	x0, sp, #0x250
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x280
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x10
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q3, [sp, #0x280]
               	ldr	q4, [sp, #0x260]
               	mov	v1.16b, v0.16b
               	tbx	v1.16b, { v3.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v3.16b, v2.16b, v3.16b
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x270]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	str	q1, [sp, #0x140]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x2a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x10
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	q3, [sp, #0x2e0]
               	ldr	q4, [sp, #0x2b0]
               	mov	v1.16b, v0.16b
               	tbx	v1.16b, { v3.16b }, v2.16b
               	movi	v3.16b, #0x10
               	sub	v3.16b, v2.16b, v3.16b
               	tbx	v1.16b, { v4.16b }, v3.16b
               	add	x2, x0, #0x20
               	add	x1, sp, #0x300
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x30
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	movi	v3.16b, #0x20
               	sub	v3.16b, v2.16b, v3.16b
               	ldr	q4, [sp, #0x300]
               	ldr	q5, [sp, #0x2d0]
               	tbx	v1.16b, { v4.16b }, v3.16b
               	movi	v4.16b, #0x10
               	sub	v3.16b, v3.16b, v4.16b
               	tbx	v1.16b, { v5.16b }, v3.16b
               	str	q1, [sp, #0x150]
               	fmov	d1, d2
               	fmov	d3, d0
               	ldr	q4, [sp, #0xb0]
               	ldr	q5, [sp, #0xc0]
               	tbl	v4.8b, { v4.16b }, v1.8b
               	sub	v6.8b, v1.8b, v8.8b
               	tbx	v4.8b, { v5.16b }, v6.8b
               	mov	x0, v4.d[0]
               	str	x0, [sp, #0x400]
               	add	x1, sp, #0x70
               	add	x0, sp, #0x320
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x360
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x10
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	q4, [sp, #0x360]
               	ldr	q5, [sp, #0x330]
               	tbl	v4.8b, { v4.16b }, v1.8b
               	sub	v6.8b, v1.8b, v8.8b
               	tbx	v4.8b, { v5.16b }, v6.8b
               	add	x2, x0, #0x20
               	add	x1, sp, #0x380
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x30
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	v5.8b, v1.8b, v10.8b
               	ldr	q6, [sp, #0x380]
               	ldr	q7, [sp, #0x350]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	sub	v5.8b, v5.8b, v8.8b
               	tbx	v4.8b, { v7.16b }, v5.8b
               	mov	x0, v4.d[0]
               	str	x0, [sp, #0x408]
               	add	x1, sp, #0xd0
               	add	x0, sp, #0x3a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x3d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x10
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q5, [sp, #0x3d0]
               	ldr	q6, [sp, #0x3b0]
               	mov	v4.16b, v3.16b
               	tbx	v4.8b, { v5.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	tbx	v4.8b, { v6.16b }, v5.8b
               	sub	v5.8b, v1.8b, v10.8b
               	ldr	q6, [sp, #0x3c0]
               	tbx	v4.8b, { v6.16b }, v5.8b
               	mov	x0, v4.d[0]
               	str	x0, [sp, #0x410]
               	ldr	q4, [sp, #0x70]
               	ldr	q5, [sp, #0xa0]
               	tbx	v0.16b, { v4.16b }, v2.16b
               	movi	v6.16b, #0x10
               	sub	v2.16b, v2.16b, v6.16b
               	tbx	v0.16b, { v5.16b }, v2.16b
               	str	q0, [sp, #0x160]
               	fmov	d0, d4
               	str	d0, [sp, #0x540]
               	ldr	d2, [sp, #0x88]
               	str	d2, [sp, #0x548]
               	ldr	d4, [sp, #0x90]
               	str	d4, [sp, #0x550]
               	mov	d5, v5.d[1]
               	str	d5, [sp, #0x558]
               	add	x1, sp, #0x468
               	str	d0, [x1]
               	add	x0, x1, #0x8
               	str	d2, [x0]
               	add	x0, sp, #0x498
               	str	d0, [x0]
               	add	x2, x0, #0x8
               	str	d2, [x2]
               	add	x2, x0, #0x10
               	str	d4, [x2]
               	ldr	d0, [sp, #0x540]
               	mov	v0.d[1], v9.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	mov	x2, v0.d[0]
               	str	x2, [sp, #0x418]
               	add	x2, sp, #0x478
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	d0, d2, [x29, #-0x138]
               	mov	v0.d[1], v2.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	mov	x1, v0.d[0]
               	str	x1, [sp, #0x420]
               	add	x1, sp, #0x4c8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldp	d0, d2, [x29, #-0x108]
               	mov	v0.d[1], v2.d[0]
               	ldr	d2, [sp, #0x4d8]
               	mov	v2.d[1], v9.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v4.8b, v1.8b, v8.8b
               	tbx	v0.8b, { v2.16b }, v4.8b
               	mov	x0, v0.d[0]
               	str	x0, [sp, #0x428]
               	add	x0, sp, #0x540
               	add	x1, sp, #0x560
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	d2, d0, [x29, #-0x60]
               	mov	v2.d[1], v0.d[0]
               	ldp	d4, d5, [x29, #-0x30]
               	mov	v4.d[1], v5.d[0]
               	tbl	v2.8b, { v2.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	tbx	v2.8b, { v4.16b }, v5.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x430]
               	movi	v2.8b, #0x8
               	cmhi	v2.8b, v2.8b, v1.8b
               	mov	v0.d[1], v9.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	bsl	v2.8b, v0.8b, v3.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x438]
               	add	x0, sp, #0x468
               	add	x1, sp, #0x488
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [x29, #-0x138]
               	mov	v0.d[1], v2.d[0]
               	mov	v2.16b, v3.16b
               	tbx	v2.8b, { v0.16b }, v1.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x440]
               	add	x1, sp, #0x498
               	add	x0, sp, #0x4e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	cmhi	v2.8b, v11.8b, v1.8b
               	add	x1, sp, #0x510
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldp	d0, d4, [x29, #-0xc0]
               	mov	v0.d[1], v4.d[0]
               	ldr	d4, [sp, #0x520]
               	mov	v4.d[1], v9.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	tbx	v0.8b, { v4.16b }, v5.8b
               	bsl	v2.8b, v0.8b, v3.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x448]
               	add	x0, sp, #0x540
               	add	x1, sp, #0x580
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	d0, d2, [x29, #-0x60]
               	fmov	d4, d0
               	mov	v4.d[1], v2.d[0]
               	ldp	d2, d5, [x29, #-0x10]
               	zip1	v5.2d, v2.2d, v5.2d
               	mov	v2.16b, v3.16b
               	tbx	v2.8b, { v4.16b }, v1.8b
               	sub	v4.8b, v1.8b, v8.8b
               	tbx	v2.8b, { v5.16b }, v4.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x450]
               	add	x1, sp, #0x4b0
               	str	d0, [sp, #0x4b0]
               	ldr	x0, [sp, #0x548]
               	str	x0, [sp, #0x4b8]
               	ldr	x0, [sp, #0x550]
               	str	x0, [sp, #0x4c0]
               	add	x0, sp, #0x4f8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	cmhi	v2.8b, v11.8b, v1.8b
               	add	x1, sp, #0x528
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldp	d0, d4, [x29, #-0xa8]
               	mov	v0.d[1], v4.d[0]
               	ldr	d4, [sp, #0x538]
               	mov	v4.d[1], v9.d[0]
               	tbl	v0.8b, { v0.16b }, v1.8b
               	sub	v5.8b, v1.8b, v8.8b
               	tbx	v0.8b, { v4.16b }, v5.8b
               	bsl	v2.8b, v0.8b, v3.8b
               	mov	x0, v2.d[0]
               	str	x0, [sp, #0x458]
               	ldr	x0, [sp, #0x550]
               	fmov	d0, x0
               	ldr	x0, [sp, #0x558]
               	mov	v0.d[1], x0
               	fmov	d2, d0
               	mov	d0, v0.d[1]
               	zip1	v0.2d, v2.2d, v0.2d
               	tbl	v0.8b, { v0.16b }, v1.8b
               	mov	x0, v0.d[0]
               	str	x0, [sp, #0x460]
               	add	x2, sp, #0x100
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
               	add	x2, sp, #0x400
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
               	add	x2, sp, #0x408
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
               	add	x2, sp, #0x410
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
               	add	x2, sp, #0x160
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
               	add	x2, sp, #0x418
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
               	add	x2, sp, #0x420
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
               	add	x2, sp, #0x428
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
               	add	x2, sp, #0x430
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
               	add	x2, sp, #0x438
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
               	add	x2, sp, #0x440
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
               	add	x2, sp, #0x448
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
               	add	x2, sp, #0x450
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
               	add	x2, sp, #0x458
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
               	add	x2, sp, #0x460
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
               	add	sp, sp, #0x5a0
               	ldp	x29, x30, [sp], #0x10
               	ret
