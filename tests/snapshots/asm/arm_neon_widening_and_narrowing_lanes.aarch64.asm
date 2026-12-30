
arm_neon_widening_and_narrowing_lanes.aarch64:	file format elf64-littleaarch64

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

<check_s8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x160
               	adrp	x8, <addr>
               	add	x8, x8, <lo12>
               	ldr	d0, [x8]
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	ldr	d2, [x7]
               	ldr	q4, [x8]
               	ldr	q1, [x7]
               	adrp	x15, <addr>
               	add	x15, x15, <lo12>
               	ldr	q3, [x15]
               	mov	x4, sp
               	saddl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp]
               	adrp	x16, <addr>
               	ldr	d5, [x16, #0x30]
               	str	q5, [sp, #0x10]
               	ssubl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x20]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x40]
               	str	q5, [sp, #0x30]
               	smull	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x40]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x50]
               	str	q5, [sp, #0x50]
               	sabdl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x60]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x60]
               	str	q5, [sp, #0x70]
               	saddw	v5.8h, v3.8h, v0.8b
               	str	q5, [sp, #0x80]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x70]
               	str	q5, [sp, #0x90]
               	ssubw	v5.8h, v3.8h, v0.8b
               	str	q5, [sp, #0xa0]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x80]
               	str	q5, [sp, #0xb0]
               	mov	v5.16b, v1.16b
               	smlal	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0xc0]
               	mov	v5.16b, v1.16b
               	smlal2	v5.8h, v4.16b, v1.16b
               	str	q5, [sp, #0xd0]
               	mov	v5.16b, v1.16b
               	smlsl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0xe0]
               	mov	v5.16b, v1.16b
               	smlsl2	v5.8h, v4.16b, v1.16b
               	str	q5, [sp, #0xf0]
               	mov	v5.16b, v1.16b
               	sabal	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x100]
               	mov	v16.16b, v1.16b
               	sabal2	v16.8h, v4.16b, v1.16b
               	mov	v1.16b, v16.16b
               	str	q1, [sp, #0x110]
               	sshll	v0.8h, v0.8b, #0x0
               	str	q0, [sp, #0x120]
               	mov	x3, #0x0                // =0
               	add	x5, sp, #0x130
               	ldrsb	x0, [x8, x3]
               	and	x0, x0, #0xffff
               	ldrsb	x1, [x7, x3]
               	and	x11, x1, #0xffff
               	add	x1, x3, #0x8
               	ldrsb	x2, [x8, x1]
               	and	x12, x2, #0xffff
               	ldrsb	x2, [x7, x1]
               	and	x9, x2, #0xffff
               	lsl	x2, x3, #1
               	add	x6, x7, x2
               	ldrh	w6, [x6]
               	add	x10, x15, x2
               	ldrh	w10, [x10]
               	add	x13, x0, x11
               	strh	w13, [sp, #0x138]
               	add	x13, x12, x9
               	strh	w13, [sp, #0x13a]
               	sub	x13, x0, x11
               	strh	w13, [sp, #0x13c]
               	sub	x13, x12, x9
               	strh	w13, [sp, #0x13e]
               	mul	x11, x0, x11
               	strh	w11, [sp, #0x140]
               	mul	x12, x12, x9
               	strh	w12, [sp, #0x142]
               	ldrsb	x13, [x8, x3]
               	ldrsb	x14, [x7, x3]
               	cmp	w13, w14
               	b.le	<addr>
               	and	x13, x13, #0xffff
               	and	x14, x14, #0xffff
               	sub	x13, x13, x14
               	strh	w13, [sp, #0x144]
               	ldrsb	x13, [x8, x1]
               	ldrsb	x14, [x7, x1]
               	cmp	w13, w14
               	b.le	<addr>
               	and	x13, x13, #0xffff
               	and	x14, x14, #0xffff
               	sub	x13, x13, x14
               	strh	w13, [sp, #0x146]
               	add	x13, x10, x0
               	strh	w13, [sp, #0x148]
               	add	x13, x10, x9
               	strh	w13, [sp, #0x14a]
               	sub	x13, x10, x0
               	strh	w13, [sp, #0x14c]
               	sub	x9, x10, x9
               	strh	w9, [sp, #0x14e]
               	add	x9, x6, x11
               	strh	w9, [sp, #0x150]
               	add	x9, x6, x12
               	strh	w9, [sp, #0x152]
               	sub	x9, x6, x11
               	strh	w9, [sp, #0x154]
               	sub	x9, x6, x12
               	strh	w9, [sp, #0x156]
               	ldrsb	x9, [x8, x3]
               	ldrsb	x10, [x7, x3]
               	cmp	w9, w10
               	b.le	<addr>
               	and	x9, x9, #0xffff
               	and	x10, x10, #0xffff
               	sub	x9, x9, x10
               	and	x9, x9, #0xffff
               	add	x9, x6, x9
               	strh	w9, [sp, #0x158]
               	ldrsb	x9, [x8, x1]
               	ldrsb	x1, [x7, x1]
               	cmp	w9, w1
               	b.le	<addr>
               	and	x9, x9, #0xffff
               	and	x1, x1, #0xffff
               	sub	x1, x9, x1
               	and	x1, x1, #0xffff
               	add	x1, x6, x1
               	strh	w1, [sp, #0x15a]
               	strh	w0, [sp, #0x15c]
               	mov	x0, #0x0                // =0
               	add	x1, x4, x0, lsl #4
               	add	x1, x1, x2
               	ldrh	w16, [x1]
               	strh	w16, [x5]
               	ldrh	w1, [x1]
               	add	x6, sp, #0x138
               	ldrh	w6, [x6, x0, lsl #1]
               	cmp	w1, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	b	<addr>
               	and	x1, x1, #0xffff
               	and	x9, x9, #0xffff
               	sub	x1, x1, x9
               	b	<addr>
               	and	x10, x10, #0xffff
               	and	x9, x9, #0xffff
               	sub	x9, x10, x9
               	b	<addr>
               	and	x14, x14, #0xffff
               	and	x13, x13, #0xffff
               	sub	x13, x14, x13
               	b	<addr>
               	and	x14, x14, #0xffff
               	and	x13, x13, #0xffff
               	sub	x13, x14, x13
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lt	<addr>
               	xtn	v0.8b, v3.8h
               	sqxtn	v1.8b, v3.8h
               	add	x3, sp, #0x130
               	str	d0, [sp, #0x130]
               	add	x4, sp, #0x158
               	str	d1, [sp, #0x158]
               	mov	x0, #0x0                // =0
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	add	x1, x5, x0, lsl #1
               	ldrsh	x1, [x1]
               	cmn	w1, #0x80
               	b.ge	<addr>
               	mov	x2, #-0x80              // =-128
               	ldrsb	x6, [x3, x0]
               	and	x1, x1, #0xffff
               	sxtb	x1, w1
               	cmp	w6, w1
               	b.ne	<addr>
               	ldrsb	x1, [x4, x0]
               	cmp	w1, w2
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, #0x7f
               	mov	x16, #0x7f              // =127
               	csel	x2, x16, x1, gt
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	sqxtun	v0.8b, v3.8h
               	add	x3, sp, #0x158
               	str	d0, [sp, #0x158]
               	mov	x2, #0x0                // =0
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	mov	x0, x2
               	add	x1, x4, x0, lsl #1
               	ldrsh	x1, [x1]
               	tbz	w1, #0x1f, <addr>
               	mov	x1, x2
               	ldrb	w5, [x3, x0]
               	cmp	w5, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, #0xff
               	mov	x16, #0xff              // =255
               	csel	x1, x16, x1, gt
               	ldrb	w5, [x3, x0]
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x160
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	ldr	d0, [x7]
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	ldr	d2, [x6]
               	ldr	q4, [x7]
               	ldr	q1, [x6]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	mov	x4, sp
               	uaddl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x90]
               	str	q5, [sp, #0x10]
               	usubl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x20]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0xa0]
               	str	q5, [sp, #0x30]
               	umull	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x40]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0xb0]
               	str	q5, [sp, #0x50]
               	uabdl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x60]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0xc0]
               	str	q5, [sp, #0x70]
               	uaddw	v5.8h, v3.8h, v0.8b
               	str	q5, [sp, #0x80]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0xd0]
               	str	q5, [sp, #0x90]
               	usubw	v5.8h, v3.8h, v0.8b
               	str	q5, [sp, #0xa0]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0xe0]
               	str	q5, [sp, #0xb0]
               	mov	v5.16b, v1.16b
               	umlal	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0xc0]
               	mov	v5.16b, v1.16b
               	umlal2	v5.8h, v4.16b, v1.16b
               	str	q5, [sp, #0xd0]
               	mov	v5.16b, v1.16b
               	umlsl	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0xe0]
               	mov	v5.16b, v1.16b
               	umlsl2	v5.8h, v4.16b, v1.16b
               	str	q5, [sp, #0xf0]
               	mov	v5.16b, v1.16b
               	uabal	v5.8h, v0.8b, v2.8b
               	str	q5, [sp, #0x100]
               	mov	v16.16b, v1.16b
               	uabal2	v16.8h, v4.16b, v1.16b
               	mov	v1.16b, v16.16b
               	str	q1, [sp, #0x110]
               	ushll	v0.8h, v0.8b, #0x0
               	str	q0, [sp, #0x120]
               	mov	x3, #0x0                // =0
               	ldrb	w0, [x7, x3]
               	ldrb	w10, [x6, x3]
               	add	x1, x3, #0x8
               	ldrb	w11, [x7, x1]
               	ldrb	w8, [x6, x1]
               	lsl	x2, x3, #1
               	add	x5, x6, x2
               	ldrh	w5, [x5]
               	adrp	x9, <addr>
               	add	x9, x9, <lo12>
               	add	x9, x9, x2
               	ldrh	w9, [x9]
               	add	x12, x0, x10
               	strh	w12, [sp, #0x138]
               	add	x12, x11, x8
               	strh	w12, [sp, #0x13a]
               	sub	x12, x0, x10
               	strh	w12, [sp, #0x13c]
               	sub	x12, x11, x8
               	strh	w12, [sp, #0x13e]
               	mul	x10, x0, x10
               	strh	w10, [sp, #0x140]
               	mul	x11, x11, x8
               	strh	w11, [sp, #0x142]
               	ldrb	w12, [x7, x3]
               	ldrb	w13, [x6, x3]
               	sub	x14, x12, x13
               	sub	x15, x13, x12
               	cmp	w12, w13
               	csel	x12, x14, x15, gt
               	strh	w12, [sp, #0x144]
               	ldrb	w12, [x7, x1]
               	ldrb	w13, [x6, x1]
               	sub	x14, x12, x13
               	sub	x15, x13, x12
               	cmp	w12, w13
               	csel	x12, x14, x15, gt
               	strh	w12, [sp, #0x146]
               	add	x12, x9, x0
               	strh	w12, [sp, #0x148]
               	add	x12, x9, x8
               	strh	w12, [sp, #0x14a]
               	sub	x12, x9, x0
               	strh	w12, [sp, #0x14c]
               	sub	x8, x9, x8
               	strh	w8, [sp, #0x14e]
               	add	x8, x5, x10
               	strh	w8, [sp, #0x150]
               	add	x8, x5, x11
               	strh	w8, [sp, #0x152]
               	sub	x8, x5, x10
               	strh	w8, [sp, #0x154]
               	sub	x8, x5, x11
               	strh	w8, [sp, #0x156]
               	ldrb	w8, [x7, x3]
               	ldrb	w9, [x6, x3]
               	sub	x10, x8, x9
               	sub	x11, x9, x8
               	cmp	w8, w9
               	csel	x8, x10, x11, gt
               	and	x8, x8, #0xffff
               	add	x8, x5, x8
               	strh	w8, [sp, #0x158]
               	ldrb	w8, [x7, x1]
               	ldrb	w1, [x6, x1]
               	sub	x9, x8, x1
               	sub	x10, x1, x8
               	cmp	w8, w1
               	csel	x1, x9, x10, gt
               	and	x1, x1, #0xffff
               	add	x1, x5, x1
               	strh	w1, [sp, #0x15a]
               	strh	w0, [sp, #0x15c]
               	mov	x0, #0x0                // =0
               	add	x5, sp, #0x130
               	add	x1, x4, x0, lsl #4
               	add	x1, x1, x2
               	ldrh	w16, [x1]
               	strh	w16, [x5]
               	ldrh	w1, [x1]
               	add	x5, sp, #0x138
               	ldrh	w5, [x5, x0, lsl #1]
               	cmp	w1, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, #0x8
               	b.lt	<addr>
               	xtn	v0.8b, v3.8h
               	uqxtn	v1.8b, v3.8h
               	add	x2, sp, #0x130
               	str	d0, [sp, #0x130]
               	add	x3, sp, #0x158
               	str	d1, [sp, #0x158]
               	mov	x0, #0x0                // =0
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	add	x1, x4, x0, lsl #1
               	ldrh	w1, [x1]
               	cmp	w1, #0xff
               	mov	x16, #0xff              // =255
               	csel	x5, x16, x1, gt
               	ldrb	w6, [x2, x0]
               	and	x1, x1, #0xff
               	cmp	w6, w1
               	b.ne	<addr>
               	ldrb	w1, [x3, x0]
               	cmp	w1, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x160
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1a0
               	str	x20, [sp]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	d2, [x1]
               	ldr	q4, [x0]
               	ldr	q1, [x1]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	add	x3, sp, #0x10
               	saddl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x10]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0xf0]
               	str	q5, [sp, #0x20]
               	ssubl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x30]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x100]
               	str	q5, [sp, #0x40]
               	smull	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x50]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x110]
               	str	q5, [sp, #0x60]
               	sabdl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x70]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x120]
               	str	q5, [sp, #0x80]
               	saddw	v5.4s, v3.4s, v0.4h
               	str	q5, [sp, #0x90]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x130]
               	str	q5, [sp, #0xa0]
               	ssubw	v5.4s, v3.4s, v0.4h
               	str	q5, [sp, #0xb0]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x140]
               	str	q5, [sp, #0xc0]
               	mov	v5.16b, v1.16b
               	smlal	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0xd0]
               	mov	v5.16b, v1.16b
               	smlal2	v5.4s, v4.8h, v1.8h
               	str	q5, [sp, #0xe0]
               	mov	v5.16b, v1.16b
               	smlsl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0xf0]
               	mov	v5.16b, v1.16b
               	smlsl2	v5.4s, v4.8h, v1.8h
               	str	q5, [sp, #0x100]
               	mov	v5.16b, v1.16b
               	sabal	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x110]
               	mov	v16.16b, v1.16b
               	sabal2	v16.4s, v4.8h, v1.8h
               	mov	v1.16b, v16.16b
               	str	q1, [sp, #0x120]
               	sshll	v0.4s, v0.4h, #0x0
               	str	q0, [sp, #0x130]
               	mov	x5, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x4, x5, #1
               	add	x7, x2, x4
               	ldrsh	x0, [x7]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x8, x1, x4
               	ldrsh	x9, [x8]
               	add	x4, x5, #0x4
               	lsl	x4, x4, #1
               	add	x10, x2, x4
               	ldrsh	x11, [x10]
               	add	x12, x1, x4
               	ldrsh	x4, [x12]
               	lsl	x2, x5, #2
               	add	x1, x1, x2
               	ldrsw	x1, [x1]
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	add	x6, x6, x2
               	ldrsw	x6, [x6]
               	add	x13, x0, x9
               	str	w13, [sp, #0x150]
               	add	x13, x11, x4
               	str	w13, [sp, #0x154]
               	sub	x13, x0, x9
               	str	w13, [sp, #0x158]
               	sub	x13, x11, x4
               	mul	x9, x0, x9
               	stp	w13, w9, [x29, #-0x44]
               	mul	x11, x11, x4
               	str	w11, [sp, #0x164]
               	ldrsh	x13, [x7]
               	ldrsh	x14, [x8]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	w13, [sp, #0x168]
               	ldrsh	x13, [x10]
               	ldrsh	x14, [x12]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	w13, [sp, #0x16c]
               	add	x13, x6, x0
               	str	w13, [sp, #0x170]
               	add	x13, x6, x4
               	str	w13, [sp, #0x174]
               	sub	x13, x6, x0
               	sub	x4, x6, x4
               	stp	w13, w4, [x29, #-0x28]
               	add	x4, x1, x9
               	str	w4, [sp, #0x180]
               	add	x4, x1, x11
               	str	w4, [sp, #0x184]
               	sub	x4, x1, x9
               	str	w4, [sp, #0x188]
               	sub	x4, x1, x11
               	str	w4, [sp, #0x18c]
               	ldrsh	x4, [x7]
               	ldrsh	x6, [x8]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, gt
               	add	x4, x1, x4
               	str	w4, [sp, #0x190]
               	ldrsh	x4, [x10]
               	ldrsh	x6, [x12]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, gt
               	add	x1, x1, x4
               	stp	w1, w0, [x29, #-0xc]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x148
               	add	x1, x3, x0, lsl #4
               	add	x1, x1, x2
               	ldr	w16, [x1]
               	str	w16, [x4]
               	ldr	w1, [x1]
               	add	x4, sp, #0x150
               	ldr	w4, [x4, x0, lsl #2]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x4
               	b.lt	<addr>
               	xtn	v0.4h, v3.4s
               	sqxtn	v1.4h, v3.4s
               	add	x3, sp, #0x148
               	str	d0, [sp, #0x148]
               	add	x4, sp, #0x198
               	str	d1, [sp, #0x198]
               	mov	x0, #0x0                // =0
               	mov	x7, #0x7fff             // =32767
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	add	x1, x5, x0, lsl #2
               	ldrsw	x1, [x1]
               	cmn	w1, #0x8, lsl #12       // =0x8000
               	b.ge	<addr>
               	mov	x2, #-0x8000            // =-32768
               	ldrsh	x6, [x3, x0, lsl #1]
               	sxth	x1, w1
               	cmp	w6, w1
               	b.ne	<addr>
               	ldrsh	x1, [x4, x0, lsl #1]
               	cmp	w1, w2
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, w7
               	mov	x16, #0x7fff            // =32767
               	csel	x2, x16, x1, gt
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sqxtun	v0.4h, v3.4s
               	add	x3, sp, #0x198
               	str	d0, [sp, #0x198]
               	mov	x2, #0x0                // =0
               	mov	x6, #0xffff             // =65535
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	mov	x0, x2
               	add	x1, x4, x0, lsl #2
               	ldrsw	x1, [x1]
               	tbz	w1, #0x1f, <addr>
               	mov	x1, x2
               	ldrh	w5, [x3, x0, lsl #1]
               	cmp	w5, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, w6
               	mov	x16, #0xffff            // =65535
               	csel	x1, x16, x1, gt
               	ldrh	w5, [x3, x0, lsl #1]
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1a0
               	str	x20, [sp]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	d2, [x1]
               	ldr	q4, [x0]
               	ldr	q1, [x1]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	add	x3, sp, #0x10
               	uaddl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x10]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x150]
               	str	q5, [sp, #0x20]
               	usubl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x30]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x160]
               	str	q5, [sp, #0x40]
               	umull	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x50]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x170]
               	str	q5, [sp, #0x60]
               	uabdl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x70]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x180]
               	str	q5, [sp, #0x80]
               	uaddw	v5.4s, v3.4s, v0.4h
               	str	q5, [sp, #0x90]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x190]
               	str	q5, [sp, #0xa0]
               	usubw	v5.4s, v3.4s, v0.4h
               	str	q5, [sp, #0xb0]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x1a0]
               	str	q5, [sp, #0xc0]
               	mov	v5.16b, v1.16b
               	umlal	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0xd0]
               	mov	v5.16b, v1.16b
               	umlal2	v5.4s, v4.8h, v1.8h
               	str	q5, [sp, #0xe0]
               	mov	v5.16b, v1.16b
               	umlsl	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0xf0]
               	mov	v5.16b, v1.16b
               	umlsl2	v5.4s, v4.8h, v1.8h
               	str	q5, [sp, #0x100]
               	mov	v5.16b, v1.16b
               	uabal	v5.4s, v0.4h, v2.4h
               	str	q5, [sp, #0x110]
               	mov	v16.16b, v1.16b
               	uabal2	v16.4s, v4.8h, v1.8h
               	mov	v1.16b, v16.16b
               	str	q1, [sp, #0x120]
               	ushll	v0.4s, v0.4h, #0x0
               	str	q0, [sp, #0x130]
               	mov	x5, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x4, x5, #1
               	add	x7, x2, x4
               	ldrh	w0, [x7]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x8, x1, x4
               	ldrh	w9, [x8]
               	add	x4, x5, #0x4
               	lsl	x4, x4, #1
               	add	x10, x2, x4
               	ldrh	w11, [x10]
               	add	x12, x1, x4
               	ldrh	w4, [x12]
               	lsl	x2, x5, #2
               	add	x1, x1, x2
               	ldr	w1, [x1]
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	add	x6, x6, x2
               	ldr	w6, [x6]
               	add	x13, x0, x9
               	str	w13, [sp, #0x150]
               	add	x13, x11, x4
               	str	w13, [sp, #0x154]
               	sub	x13, x0, x9
               	str	w13, [sp, #0x158]
               	sub	x13, x11, x4
               	mul	x9, x0, x9
               	stp	w13, w9, [x29, #-0x44]
               	mul	x11, x11, x4
               	str	w11, [sp, #0x164]
               	ldrh	w13, [x7]
               	ldrh	w14, [x8]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	w13, [sp, #0x168]
               	ldrh	w13, [x10]
               	ldrh	w14, [x12]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	w13, [sp, #0x16c]
               	add	x13, x6, x0
               	str	w13, [sp, #0x170]
               	add	x13, x6, x4
               	str	w13, [sp, #0x174]
               	sub	x13, x6, x0
               	sub	x4, x6, x4
               	stp	w13, w4, [x29, #-0x28]
               	add	x4, x1, x9
               	str	w4, [sp, #0x180]
               	add	x4, x1, x11
               	str	w4, [sp, #0x184]
               	sub	x4, x1, x9
               	str	w4, [sp, #0x188]
               	sub	x4, x1, x11
               	str	w4, [sp, #0x18c]
               	ldrh	w4, [x7]
               	ldrh	w6, [x8]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, hi
               	add	x4, x1, x4
               	str	w4, [sp, #0x190]
               	ldrh	w4, [x10]
               	ldrh	w6, [x12]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, hi
               	add	x1, x1, x4
               	stp	w1, w0, [x29, #-0xc]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x148
               	add	x1, x3, x0, lsl #4
               	add	x1, x1, x2
               	ldr	w16, [x1]
               	str	w16, [x4]
               	ldr	w1, [x1]
               	add	x4, sp, #0x150
               	ldr	w4, [x4, x0, lsl #2]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x4
               	b.lt	<addr>
               	xtn	v0.4h, v3.4s
               	uqxtn	v1.4h, v3.4s
               	add	x2, sp, #0x148
               	str	d0, [sp, #0x148]
               	add	x3, sp, #0x198
               	str	d1, [sp, #0x198]
               	mov	x0, #0x0                // =0
               	mov	x4, #0xffff             // =65535
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	add	x1, x5, x0, lsl #2
               	ldr	w1, [x1]
               	cmp	w1, w4
               	mov	x16, #0xffff            // =65535
               	csel	x6, x16, x1, hi
               	ldrh	w7, [x2, x0, lsl #1]
               	and	x1, x1, #0xffff
               	cmp	w7, w1
               	b.ne	<addr>
               	ldrh	w1, [x3, x0, lsl #1]
               	cmp	w1, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1e0
               	str	x20, [sp]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	d2, [x1]
               	ldr	q4, [x0]
               	ldr	q1, [x1]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	add	x3, sp, #0x10
               	saddl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x10]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x1b0]
               	str	q5, [sp, #0x20]
               	ssubl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x30]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x1c0]
               	str	q5, [sp, #0x40]
               	smull	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x50]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x1d0]
               	str	q5, [sp, #0x60]
               	sabdl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x70]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x1e0]
               	str	q5, [sp, #0x80]
               	saddw	v5.2d, v3.2d, v0.2s
               	str	q5, [sp, #0x90]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x1f0]
               	str	q5, [sp, #0xa0]
               	ssubw	v5.2d, v3.2d, v0.2s
               	str	q5, [sp, #0xb0]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x200]
               	str	q5, [sp, #0xc0]
               	mov	v5.16b, v1.16b
               	smlal	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0xd0]
               	mov	v5.16b, v1.16b
               	smlal2	v5.2d, v4.4s, v1.4s
               	str	q5, [sp, #0xe0]
               	mov	v5.16b, v1.16b
               	smlsl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0xf0]
               	mov	v5.16b, v1.16b
               	smlsl2	v5.2d, v4.4s, v1.4s
               	str	q5, [sp, #0x100]
               	mov	v5.16b, v1.16b
               	sabal	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x110]
               	mov	v16.16b, v1.16b
               	sabal2	v16.2d, v4.4s, v1.4s
               	mov	v1.16b, v16.16b
               	str	q1, [sp, #0x120]
               	sshll	v0.2d, v0.2s, #0x0
               	str	q0, [sp, #0x130]
               	mov	x5, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x4, x5, #2
               	add	x7, x2, x4
               	ldrsw	x0, [x7]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x8, x1, x4
               	ldrsw	x9, [x8]
               	add	x4, x5, #0x2
               	lsl	x4, x4, #2
               	add	x10, x2, x4
               	ldrsw	x11, [x10]
               	add	x12, x1, x4
               	ldrsw	x4, [x12]
               	lsl	x2, x5, #3
               	add	x1, x1, x2
               	ldr	x1, [x1]
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	add	x6, x6, x2
               	ldr	x6, [x6]
               	add	x13, x0, x9
               	str	x13, [sp, #0x148]
               	add	x13, x11, x4
               	str	x13, [sp, #0x150]
               	sub	x13, x0, x9
               	str	x13, [sp, #0x158]
               	sub	x13, x11, x4
               	mul	x9, x0, x9
               	stp	x13, x9, [sp, #0x160]
               	mul	x11, x11, x4
               	str	x11, [sp, #0x170]
               	ldrsw	x13, [x7]
               	ldrsw	x14, [x8]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	x13, [sp, #0x178]
               	ldrsw	x13, [x10]
               	ldrsw	x14, [x12]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	x13, [sp, #0x180]
               	add	x13, x6, x0
               	str	x13, [sp, #0x188]
               	add	x13, x6, x4
               	str	x13, [sp, #0x190]
               	sub	x13, x6, x0
               	sub	x4, x6, x4
               	stp	x13, x4, [sp, #0x198]
               	add	x4, x1, x9
               	str	x4, [sp, #0x1a8]
               	add	x4, x1, x11
               	str	x4, [sp, #0x1b0]
               	sub	x4, x1, x9
               	str	x4, [sp, #0x1b8]
               	sub	x4, x1, x11
               	str	x4, [sp, #0x1c0]
               	ldrsw	x4, [x7]
               	ldrsw	x6, [x8]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, gt
               	add	x4, x1, x4
               	str	x4, [sp, #0x1c8]
               	ldrsw	x4, [x10]
               	ldrsw	x6, [x12]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, gt
               	add	x1, x1, x4
               	stp	x1, x0, [sp, #0x1d0]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x140
               	add	x1, x3, x0, lsl #4
               	add	x1, x1, x2
               	ldr	x16, [x1]
               	str	x16, [x4]
               	ldr	x1, [x1]
               	add	x4, sp, #0x148
               	ldr	x4, [x4, x0, lsl #3]
               	cmp	x1, x4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x2
               	b.lt	<addr>
               	xtn	v0.2s, v3.2d
               	sqxtn	v1.2s, v3.2d
               	add	x3, sp, #0x140
               	str	d0, [sp, #0x140]
               	add	x4, sp, #0x1d8
               	str	d1, [sp, #0x1d8]
               	mov	x0, #0x0                // =0
               	mov	x5, #-0x80000000        // =-2147483648
               	mov	x8, #0x7fffffff         // =2147483647
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	add	x1, x6, x0, lsl #3
               	ldr	x1, [x1]
               	cmp	x1, x5
               	b.ge	<addr>
               	mov	x2, #-0x80000000        // =-2147483648
               	ldrsw	x7, [x3, x0, lsl #2]
               	cmp	w7, w1
               	b.ne	<addr>
               	ldrsw	x1, [x4, x0, lsl #2]
               	cmp	w1, w2
               	b.eq	<addr>
               	b	<addr>
               	cmp	x1, x8
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x2, x16, x1, gt
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	sqxtun	v0.2s, v3.2d
               	add	x3, sp, #0x1d8
               	str	d0, [sp, #0x1d8]
               	mov	x2, #0x0                // =0
               	mov	x6, #0xffffffff         // =4294967295
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	mov	x0, x2
               	add	x1, x4, x0, lsl #3
               	ldr	x1, [x1]
               	tbz	x1, #0x3f, <addr>
               	mov	x1, x2
               	ldr	w5, [x3, x0, lsl #2]
               	cmp	w5, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	x1, x6
               	mov	x16, #0xffffffff        // =4294967295
               	csel	x1, x16, x1, gt
               	ldr	w5, [x3, x0, lsl #2]
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1e0
               	str	x20, [sp]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	d2, [x1]
               	ldr	q4, [x0]
               	ldr	q1, [x1]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	add	x3, sp, #0x10
               	uaddl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x10]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x210]
               	str	q5, [sp, #0x20]
               	usubl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x30]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x220]
               	str	q5, [sp, #0x40]
               	umull	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x50]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x230]
               	str	q5, [sp, #0x60]
               	uabdl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x70]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x240]
               	str	q5, [sp, #0x80]
               	uaddw	v5.2d, v3.2d, v0.2s
               	str	q5, [sp, #0x90]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x250]
               	str	q5, [sp, #0xa0]
               	usubw	v5.2d, v3.2d, v0.2s
               	str	q5, [sp, #0xb0]
               	adrp	x16, <addr>
               	ldr	q5, [x16, #0x260]
               	str	q5, [sp, #0xc0]
               	mov	v5.16b, v1.16b
               	umlal	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0xd0]
               	mov	v5.16b, v1.16b
               	umlal2	v5.2d, v4.4s, v1.4s
               	str	q5, [sp, #0xe0]
               	mov	v5.16b, v1.16b
               	umlsl	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0xf0]
               	mov	v5.16b, v1.16b
               	umlsl2	v5.2d, v4.4s, v1.4s
               	str	q5, [sp, #0x100]
               	mov	v5.16b, v1.16b
               	uabal	v5.2d, v0.2s, v2.2s
               	str	q5, [sp, #0x110]
               	mov	v16.16b, v1.16b
               	uabal2	v16.2d, v4.4s, v1.4s
               	mov	v1.16b, v16.16b
               	str	q1, [sp, #0x120]
               	ushll	v0.2d, v0.2s, #0x0
               	str	q0, [sp, #0x130]
               	mov	x5, #0x0                // =0
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	lsl	x4, x5, #2
               	add	x7, x2, x4
               	ldr	w0, [x7]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x8, x1, x4
               	ldr	w9, [x8]
               	add	x4, x5, #0x2
               	lsl	x4, x4, #2
               	add	x10, x2, x4
               	ldr	w11, [x10]
               	add	x12, x1, x4
               	ldr	w4, [x12]
               	lsl	x2, x5, #3
               	add	x1, x1, x2
               	ldr	x1, [x1]
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	add	x6, x6, x2
               	ldr	x6, [x6]
               	add	x13, x0, x9
               	str	x13, [sp, #0x148]
               	add	x13, x11, x4
               	str	x13, [sp, #0x150]
               	sub	x13, x0, x9
               	str	x13, [sp, #0x158]
               	sub	x13, x11, x4
               	mul	x9, x0, x9
               	stp	x13, x9, [sp, #0x160]
               	mul	x11, x11, x4
               	str	x11, [sp, #0x170]
               	ldr	w13, [x7]
               	ldr	w14, [x8]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	x13, [sp, #0x178]
               	ldr	w13, [x10]
               	ldr	w14, [x12]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	x13, [sp, #0x180]
               	add	x13, x6, x0
               	str	x13, [sp, #0x188]
               	add	x13, x6, x4
               	str	x13, [sp, #0x190]
               	sub	x13, x6, x0
               	sub	x4, x6, x4
               	stp	x13, x4, [sp, #0x198]
               	add	x4, x1, x9
               	str	x4, [sp, #0x1a8]
               	add	x4, x1, x11
               	str	x4, [sp, #0x1b0]
               	sub	x4, x1, x9
               	str	x4, [sp, #0x1b8]
               	sub	x4, x1, x11
               	str	x4, [sp, #0x1c0]
               	ldr	w4, [x7]
               	ldr	w6, [x8]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, hi
               	add	x4, x1, x4
               	str	x4, [sp, #0x1c8]
               	ldr	w4, [x10]
               	ldr	w6, [x12]
               	sub	x7, x4, x6
               	sub	x8, x6, x4
               	cmp	w4, w6
               	csel	x4, x7, x8, hi
               	add	x1, x1, x4
               	stp	x1, x0, [sp, #0x1d0]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x140
               	add	x1, x3, x0, lsl #4
               	add	x1, x1, x2
               	ldr	x16, [x1]
               	str	x16, [x4]
               	ldr	x1, [x1]
               	add	x4, sp, #0x148
               	ldr	x4, [x4, x0, lsl #3]
               	cmp	x1, x4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x2
               	b.lt	<addr>
               	xtn	v0.2s, v3.2d
               	uqxtn	v1.2s, v3.2d
               	add	x2, sp, #0x140
               	str	d0, [sp, #0x140]
               	add	x3, sp, #0x1d8
               	str	d1, [sp, #0x1d8]
               	mov	x0, #0x0                // =0
               	mov	x4, #0xffffffff         // =4294967295
               	adrp	x5, <addr>
               	add	x5, x5, <lo12>
               	add	x1, x5, x0, lsl #3
               	ldr	x1, [x1]
               	cmp	x1, x4
               	mov	x16, #0xffffffff        // =4294967295
               	csel	x6, x16, x1, hi
               	ldr	w7, [x2, x0, lsl #2]
               	cmp	w7, w1
               	b.ne	<addr>
               	ldr	w1, [x3, x0, lsl #2]
               	cmp	w1, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1e0
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	orr	x20, x20, x0, lsl #1
               	bl	<addr>
               	orr	x20, x20, x0, lsl #2
               	bl	<addr>
               	orr	x20, x20, x0, lsl #3
               	bl	<addr>
               	orr	x20, x20, x0, lsl #4
               	bl	<addr>
               	orr	x0, x20, x0, lsl #5
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
