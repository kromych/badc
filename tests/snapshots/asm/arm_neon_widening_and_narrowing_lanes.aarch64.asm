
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
               	sub	sp, sp, #0x1b0
               	add	x0, sp, #0x130
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x2, sp, #0x138
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x2, sp, #0x148
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x158
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x168
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x178
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [sp, #0x130]
               	ldur	q3, [x29, #-0x68]
               	ldur	q1, [x29, #-0x58]
               	ldur	q5, [x29, #-0x48]
               	ldr	q4, [x0]
               	mov	x3, sp
               	saddl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp]
               	saddl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x10]
               	ssubl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x20]
               	ssubl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x30]
               	smull	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x40]
               	smull2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x50]
               	sabdl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x60]
               	sabdl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x70]
               	saddw	v6.8h, v5.8h, v0.8b
               	str	q6, [sp, #0x80]
               	saddw2	v6.8h, v5.8h, v1.16b
               	str	q6, [sp, #0x90]
               	ssubw	v6.8h, v5.8h, v0.8b
               	str	q6, [sp, #0xa0]
               	ssubw2	v6.8h, v5.8h, v1.16b
               	str	q6, [sp, #0xb0]
               	mov	v6.16b, v4.16b
               	smlal	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0xc0]
               	mov	v6.16b, v4.16b
               	smlal2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0xd0]
               	mov	v6.16b, v4.16b
               	smlsl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0xe0]
               	mov	v6.16b, v4.16b
               	smlsl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0xf0]
               	mov	v6.16b, v4.16b
               	sabal	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x100]
               	sabal2	v4.8h, v3.16b, v1.16b
               	str	q4, [sp, #0x110]
               	sshll	v0.8h, v0.8b, #0x0
               	str	q0, [sp, #0x120]
               	mov	x1, #0x0                // =0
               	add	x7, sp, #0x130
               	ldrsb	x0, [x7, x1]
               	and	x0, x0, #0xffff
               	add	x8, sp, #0x138
               	ldrsb	x2, [x8, x1]
               	and	x9, x2, #0xffff
               	add	x10, sp, #0x148
               	add	x2, x1, #0x8
               	ldrsb	x4, [x10, x2]
               	and	x11, x4, #0xffff
               	add	x12, sp, #0x158
               	ldrsb	x4, [x12, x2]
               	and	x5, x4, #0xffff
               	add	x4, sp, #0x178
               	ldrh	w4, [x4, x1, lsl #1]
               	add	x6, sp, #0x168
               	ldrh	w6, [x6, x1, lsl #1]
               	add	x13, x0, x9
               	strh	w13, [sp, #0x188]
               	add	x13, x11, x5
               	strh	w13, [sp, #0x18a]
               	sub	x13, x0, x9
               	strh	w13, [sp, #0x18c]
               	sub	x13, x11, x5
               	strh	w13, [sp, #0x18e]
               	mul	x9, x0, x9
               	strh	w9, [sp, #0x190]
               	mul	x11, x11, x5
               	strh	w11, [sp, #0x192]
               	ldrsb	x13, [x7, x1]
               	ldrsb	x14, [x8, x1]
               	cmp	w13, w14
               	b.le	<addr>
               	and	x13, x13, #0xffff
               	and	x14, x14, #0xffff
               	sub	x13, x13, x14
               	strh	w13, [sp, #0x194]
               	ldrsb	x13, [x10, x2]
               	ldrsb	x14, [x12, x2]
               	cmp	w13, w14
               	b.le	<addr>
               	and	x13, x13, #0xffff
               	and	x14, x14, #0xffff
               	sub	x13, x13, x14
               	strh	w13, [sp, #0x196]
               	add	x13, x6, x0
               	strh	w13, [sp, #0x198]
               	add	x13, x6, x5
               	strh	w13, [sp, #0x19a]
               	sub	x13, x6, x0
               	strh	w13, [sp, #0x19c]
               	sub	x5, x6, x5
               	strh	w5, [sp, #0x19e]
               	add	x5, x4, x9
               	strh	w5, [sp, #0x1a0]
               	add	x5, x4, x11
               	strh	w5, [sp, #0x1a2]
               	sub	x5, x4, x9
               	strh	w5, [sp, #0x1a4]
               	sub	x5, x4, x11
               	strh	w5, [sp, #0x1a6]
               	ldrsb	x5, [x7, x1]
               	ldrsb	x6, [x8, x1]
               	cmp	w5, w6
               	b.le	<addr>
               	and	x5, x5, #0xffff
               	and	x6, x6, #0xffff
               	sub	x5, x5, x6
               	and	x5, x5, #0xffff
               	add	x5, x4, x5
               	strh	w5, [sp, #0x1a8]
               	ldrsb	x5, [x10, x2]
               	ldrsb	x2, [x12, x2]
               	cmp	w5, w2
               	b.le	<addr>
               	and	x5, x5, #0xffff
               	and	x2, x2, #0xffff
               	sub	x2, x5, x2
               	and	x2, x2, #0xffff
               	add	x2, x4, x2
               	strh	w2, [sp, #0x1aa]
               	strh	w0, [sp, #0x1ac]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x140
               	add	x2, x3, x0, lsl #4
               	add	x2, x2, x1, lsl #1
               	ldrh	w16, [x2]
               	strh	w16, [x4]
               	ldrh	w2, [x2]
               	add	x4, sp, #0x188
               	ldrh	w4, [x4, x0, lsl #1]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	b	<addr>
               	and	x2, x2, #0xffff
               	and	x5, x5, #0xffff
               	sub	x2, x2, x5
               	b	<addr>
               	and	x6, x6, #0xffff
               	and	x5, x5, #0xffff
               	sub	x5, x6, x5
               	b	<addr>
               	and	x14, x14, #0xffff
               	and	x13, x13, #0xffff
               	sub	x13, x14, x13
               	b	<addr>
               	and	x14, x14, #0xffff
               	and	x13, x13, #0xffff
               	sub	x13, x14, x13
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	xtn	v0.8b, v5.8h
               	sqxtn	v1.8b, v5.8h
               	add	x3, sp, #0x180
               	str	d0, [sp, #0x180]
               	add	x4, sp, #0x1a8
               	str	d1, [sp, #0x1a8]
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x168
               	ldrsh	x1, [x1, x0, lsl #1]
               	cmn	w1, #0x80
               	b.ge	<addr>
               	mov	x2, #-0x80              // =-128
               	ldrsb	x5, [x3, x0]
               	and	x1, x1, #0xffff
               	sxtb	x1, w1
               	cmp	w5, w1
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
               	sqxtun	v0.8b, v5.8h
               	add	x3, sp, #0x1a8
               	str	d0, [sp, #0x1a8]
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	add	x1, sp, #0x168
               	ldrsh	x1, [x1, x0, lsl #1]
               	tbz	w1, #0x1f, <addr>
               	mov	x1, x2
               	ldrb	w4, [x3, x0]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, #0xff
               	mov	x16, #0xff              // =255
               	csel	x1, x16, x1, gt
               	ldrb	w4, [x3, x0]
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1c0
               	str	x20, [sp]
               	add	x0, sp, #0x140
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x2, sp, #0x148
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x2, sp, #0x158
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x168
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x178
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x188
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [sp, #0x140]
               	ldur	q3, [x29, #-0x68]
               	ldur	q1, [x29, #-0x58]
               	ldur	q5, [x29, #-0x48]
               	ldr	q4, [x0]
               	add	x3, sp, #0x10
               	uaddl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x10]
               	uaddl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x20]
               	usubl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x30]
               	usubl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x40]
               	umull	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x50]
               	umull2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x60]
               	uabdl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x70]
               	uabdl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x80]
               	uaddw	v6.8h, v5.8h, v0.8b
               	str	q6, [sp, #0x90]
               	uaddw2	v6.8h, v5.8h, v1.16b
               	str	q6, [sp, #0xa0]
               	usubw	v6.8h, v5.8h, v0.8b
               	str	q6, [sp, #0xb0]
               	usubw2	v6.8h, v5.8h, v1.16b
               	str	q6, [sp, #0xc0]
               	mov	v6.16b, v4.16b
               	umlal	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0xd0]
               	mov	v6.16b, v4.16b
               	umlal2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0xe0]
               	mov	v6.16b, v4.16b
               	umlsl	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0xf0]
               	mov	v6.16b, v4.16b
               	umlsl2	v6.8h, v3.16b, v1.16b
               	str	q6, [sp, #0x100]
               	mov	v6.16b, v4.16b
               	uabal	v6.8h, v0.8b, v2.8b
               	str	q6, [sp, #0x110]
               	uabal2	v4.8h, v3.16b, v1.16b
               	str	q4, [sp, #0x120]
               	ushll	v0.8h, v0.8b, #0x0
               	str	q0, [sp, #0x130]
               	mov	x1, #0x0                // =0
               	add	x7, sp, #0x140
               	ldrb	w0, [x7, x1]
               	add	x8, sp, #0x148
               	ldrb	w9, [x8, x1]
               	add	x10, sp, #0x158
               	add	x2, x1, #0x8
               	ldrb	w11, [x10, x2]
               	add	x12, sp, #0x168
               	ldrb	w5, [x12, x2]
               	add	x4, sp, #0x188
               	ldrh	w4, [x4, x1, lsl #1]
               	add	x6, sp, #0x178
               	ldrh	w6, [x6, x1, lsl #1]
               	add	x13, x0, x9
               	strh	w13, [sp, #0x198]
               	add	x13, x11, x5
               	strh	w13, [sp, #0x19a]
               	sub	x13, x0, x9
               	strh	w13, [sp, #0x19c]
               	sub	x13, x11, x5
               	strh	w13, [sp, #0x19e]
               	mul	x9, x0, x9
               	strh	w9, [sp, #0x1a0]
               	mul	x11, x11, x5
               	strh	w11, [sp, #0x1a2]
               	ldrb	w13, [x7, x1]
               	ldrb	w14, [x8, x1]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	strh	w13, [sp, #0x1a4]
               	ldrb	w13, [x10, x2]
               	ldrb	w14, [x12, x2]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	strh	w13, [sp, #0x1a6]
               	add	x13, x6, x0
               	strh	w13, [sp, #0x1a8]
               	add	x13, x6, x5
               	strh	w13, [sp, #0x1aa]
               	sub	x13, x6, x0
               	strh	w13, [sp, #0x1ac]
               	sub	x5, x6, x5
               	strh	w5, [sp, #0x1ae]
               	add	x5, x4, x9
               	strh	w5, [sp, #0x1b0]
               	add	x5, x4, x11
               	strh	w5, [sp, #0x1b2]
               	sub	x5, x4, x9
               	strh	w5, [sp, #0x1b4]
               	sub	x5, x4, x11
               	strh	w5, [sp, #0x1b6]
               	ldrb	w5, [x7, x1]
               	ldrb	w6, [x8, x1]
               	sub	x7, x5, x6
               	sub	x8, x6, x5
               	cmp	w5, w6
               	csel	x5, x7, x8, gt
               	and	x5, x5, #0xffff
               	add	x5, x4, x5
               	strh	w5, [sp, #0x1b8]
               	ldrb	w5, [x10, x2]
               	ldrb	w2, [x12, x2]
               	sub	x6, x5, x2
               	sub	x7, x2, x5
               	cmp	w5, w2
               	csel	x2, x6, x7, gt
               	and	x2, x2, #0xffff
               	add	x2, x4, x2
               	strh	w2, [sp, #0x1ba]
               	strh	w0, [sp, #0x1bc]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x150
               	add	x2, x3, x0, lsl #4
               	add	x2, x2, x1, lsl #1
               	ldrh	w16, [x2]
               	strh	w16, [x4]
               	ldrh	w2, [x2]
               	add	x4, sp, #0x198
               	ldrh	w4, [x4, x0, lsl #1]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	xtn	v0.8b, v5.8h
               	uqxtn	v1.8b, v5.8h
               	add	x2, sp, #0x190
               	str	d0, [sp, #0x190]
               	add	x3, sp, #0x1b8
               	str	d1, [sp, #0x1b8]
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x178
               	ldrh	w1, [x1, x0, lsl #1]
               	cmp	w1, #0xff
               	mov	x16, #0xff              // =255
               	csel	x4, x16, x1, gt
               	ldrb	w5, [x2, x0]
               	and	x1, x1, #0xff
               	cmp	w5, w1
               	b.ne	<addr>
               	ldrb	w1, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1c0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1f0
               	str	x20, [sp]
               	add	x0, sp, #0x148
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x2, sp, #0x150
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x2, sp, #0x160
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x170
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x180
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x190
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [sp, #0x148]
               	ldp	q3, q1, [sp, #0x160]
               	ldr	q5, [sp, #0x180]
               	ldr	q4, [x0]
               	add	x3, sp, #0x10
               	saddl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x10]
               	saddl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x20]
               	ssubl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x30]
               	ssubl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x40]
               	smull	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x50]
               	smull2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x60]
               	sabdl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x70]
               	sabdl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x80]
               	saddw	v6.4s, v5.4s, v0.4h
               	str	q6, [sp, #0x90]
               	saddw2	v6.4s, v5.4s, v1.8h
               	str	q6, [sp, #0xa0]
               	ssubw	v6.4s, v5.4s, v0.4h
               	str	q6, [sp, #0xb0]
               	ssubw2	v6.4s, v5.4s, v1.8h
               	str	q6, [sp, #0xc0]
               	mov	v6.16b, v4.16b
               	smlal	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0xd0]
               	mov	v6.16b, v4.16b
               	smlal2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0xe0]
               	mov	v6.16b, v4.16b
               	smlsl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0xf0]
               	mov	v6.16b, v4.16b
               	smlsl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x100]
               	mov	v6.16b, v4.16b
               	sabal	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x110]
               	sabal2	v4.4s, v3.8h, v1.8h
               	str	q4, [sp, #0x120]
               	sshll	v0.4s, v0.4h, #0x0
               	str	q0, [sp, #0x130]
               	mov	x1, #0x0                // =0
               	add	x7, sp, #0x148
               	ldrsh	x0, [x7, x1, lsl #1]
               	add	x8, sp, #0x150
               	ldrsh	x9, [x8, x1, lsl #1]
               	add	x10, sp, #0x160
               	add	x2, x1, #0x4
               	ldrsh	x11, [x10, x2, lsl #1]
               	add	x12, sp, #0x170
               	ldrsh	x5, [x12, x2, lsl #1]
               	add	x4, sp, #0x190
               	ldrsw	x4, [x4, x1, lsl #2]
               	add	x6, sp, #0x180
               	ldrsw	x6, [x6, x1, lsl #2]
               	add	x13, x0, x9
               	str	w13, [sp, #0x1a0]
               	add	x13, x11, x5
               	str	w13, [sp, #0x1a4]
               	sub	x13, x0, x9
               	str	w13, [sp, #0x1a8]
               	sub	x13, x11, x5
               	mul	x9, x0, x9
               	stp	w13, w9, [x29, #-0x44]
               	mul	x11, x11, x5
               	str	w11, [sp, #0x1b4]
               	ldrsh	x13, [x7, x1, lsl #1]
               	ldrsh	x14, [x8, x1, lsl #1]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	w13, [sp, #0x1b8]
               	ldrsh	x13, [x10, x2, lsl #1]
               	ldrsh	x14, [x12, x2, lsl #1]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	w13, [sp, #0x1bc]
               	add	x13, x6, x0
               	str	w13, [sp, #0x1c0]
               	add	x13, x6, x5
               	str	w13, [sp, #0x1c4]
               	sub	x13, x6, x0
               	sub	x5, x6, x5
               	stp	w13, w5, [x29, #-0x28]
               	add	x5, x4, x9
               	str	w5, [sp, #0x1d0]
               	add	x5, x4, x11
               	str	w5, [sp, #0x1d4]
               	sub	x5, x4, x9
               	str	w5, [sp, #0x1d8]
               	sub	x5, x4, x11
               	str	w5, [sp, #0x1dc]
               	ldrsh	x5, [x7, x1, lsl #1]
               	ldrsh	x6, [x8, x1, lsl #1]
               	sub	x7, x5, x6
               	sub	x8, x6, x5
               	cmp	w5, w6
               	csel	x5, x7, x8, gt
               	add	x5, x4, x5
               	str	w5, [sp, #0x1e0]
               	ldrsh	x5, [x10, x2, lsl #1]
               	ldrsh	x2, [x12, x2, lsl #1]
               	sub	x6, x5, x2
               	sub	x7, x2, x5
               	cmp	w5, w2
               	csel	x2, x6, x7, gt
               	add	x2, x4, x2
               	stp	w2, w0, [x29, #-0xc]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x158
               	add	x2, x3, x0, lsl #4
               	add	x2, x2, x1, lsl #2
               	ldr	w16, [x2]
               	str	w16, [x4]
               	ldr	w2, [x2]
               	add	x4, sp, #0x1a0
               	ldr	w4, [x4, x0, lsl #2]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	xtn	v0.4h, v5.4s
               	sqxtn	v1.4h, v5.4s
               	add	x3, sp, #0x198
               	str	d0, [sp, #0x198]
               	add	x4, sp, #0x1e8
               	str	d1, [sp, #0x1e8]
               	mov	x0, #0x0                // =0
               	mov	x6, #0x7fff             // =32767
               	add	x1, sp, #0x180
               	ldrsw	x1, [x1, x0, lsl #2]
               	cmn	w1, #0x8, lsl #12       // =0x8000
               	b.ge	<addr>
               	mov	x2, #-0x8000            // =-32768
               	ldrsh	x5, [x3, x0, lsl #1]
               	sxth	x1, w1
               	cmp	w5, w1
               	b.ne	<addr>
               	ldrsh	x1, [x4, x0, lsl #1]
               	cmp	w1, w2
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, w6
               	mov	x16, #0x7fff            // =32767
               	csel	x2, x16, x1, gt
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sqxtun	v0.4h, v5.4s
               	add	x3, sp, #0x1e8
               	str	d0, [sp, #0x1e8]
               	mov	x2, #0x0                // =0
               	mov	x5, #0xffff             // =65535
               	mov	x0, x2
               	add	x1, sp, #0x180
               	ldrsw	x1, [x1, x0, lsl #2]
               	tbz	w1, #0x1f, <addr>
               	mov	x1, x2
               	ldrh	w4, [x3, x0, lsl #1]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	w1, w5
               	mov	x16, #0xffff            // =65535
               	csel	x1, x16, x1, gt
               	ldrh	w4, [x3, x0, lsl #1]
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1f0
               	str	x20, [sp]
               	add	x0, sp, #0x148
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x2, sp, #0x150
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x2, sp, #0x160
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x170
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x180
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x190
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [sp, #0x148]
               	ldp	q3, q1, [sp, #0x160]
               	ldr	q5, [sp, #0x180]
               	ldr	q4, [x0]
               	add	x3, sp, #0x10
               	uaddl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x10]
               	uaddl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x20]
               	usubl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x30]
               	usubl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x40]
               	umull	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x50]
               	umull2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x60]
               	uabdl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x70]
               	uabdl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x80]
               	uaddw	v6.4s, v5.4s, v0.4h
               	str	q6, [sp, #0x90]
               	uaddw2	v6.4s, v5.4s, v1.8h
               	str	q6, [sp, #0xa0]
               	usubw	v6.4s, v5.4s, v0.4h
               	str	q6, [sp, #0xb0]
               	usubw2	v6.4s, v5.4s, v1.8h
               	str	q6, [sp, #0xc0]
               	mov	v6.16b, v4.16b
               	umlal	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0xd0]
               	mov	v6.16b, v4.16b
               	umlal2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0xe0]
               	mov	v6.16b, v4.16b
               	umlsl	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0xf0]
               	mov	v6.16b, v4.16b
               	umlsl2	v6.4s, v3.8h, v1.8h
               	str	q6, [sp, #0x100]
               	mov	v6.16b, v4.16b
               	uabal	v6.4s, v0.4h, v2.4h
               	str	q6, [sp, #0x110]
               	uabal2	v4.4s, v3.8h, v1.8h
               	str	q4, [sp, #0x120]
               	ushll	v0.4s, v0.4h, #0x0
               	str	q0, [sp, #0x130]
               	mov	x1, #0x0                // =0
               	add	x7, sp, #0x148
               	ldrh	w0, [x7, x1, lsl #1]
               	add	x8, sp, #0x150
               	ldrh	w9, [x8, x1, lsl #1]
               	add	x10, sp, #0x160
               	add	x2, x1, #0x4
               	ldrh	w11, [x10, x2, lsl #1]
               	add	x12, sp, #0x170
               	ldrh	w5, [x12, x2, lsl #1]
               	add	x4, sp, #0x190
               	ldr	w4, [x4, x1, lsl #2]
               	add	x6, sp, #0x180
               	ldr	w6, [x6, x1, lsl #2]
               	add	x13, x0, x9
               	str	w13, [sp, #0x1a0]
               	add	x13, x11, x5
               	str	w13, [sp, #0x1a4]
               	sub	x13, x0, x9
               	str	w13, [sp, #0x1a8]
               	sub	x13, x11, x5
               	mul	x9, x0, x9
               	stp	w13, w9, [x29, #-0x44]
               	mul	x11, x11, x5
               	str	w11, [sp, #0x1b4]
               	ldrh	w13, [x7, x1, lsl #1]
               	ldrh	w14, [x8, x1, lsl #1]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	w13, [sp, #0x1b8]
               	ldrh	w13, [x10, x2, lsl #1]
               	ldrh	w14, [x12, x2, lsl #1]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	w13, [sp, #0x1bc]
               	add	x13, x6, x0
               	str	w13, [sp, #0x1c0]
               	add	x13, x6, x5
               	str	w13, [sp, #0x1c4]
               	sub	x13, x6, x0
               	sub	x5, x6, x5
               	stp	w13, w5, [x29, #-0x28]
               	add	x5, x4, x9
               	str	w5, [sp, #0x1d0]
               	add	x5, x4, x11
               	str	w5, [sp, #0x1d4]
               	sub	x5, x4, x9
               	str	w5, [sp, #0x1d8]
               	sub	x5, x4, x11
               	str	w5, [sp, #0x1dc]
               	ldrh	w5, [x7, x1, lsl #1]
               	ldrh	w6, [x8, x1, lsl #1]
               	sub	x7, x5, x6
               	sub	x8, x6, x5
               	cmp	w5, w6
               	csel	x5, x7, x8, hi
               	add	x5, x4, x5
               	str	w5, [sp, #0x1e0]
               	ldrh	w5, [x10, x2, lsl #1]
               	ldrh	w2, [x12, x2, lsl #1]
               	sub	x6, x5, x2
               	sub	x7, x2, x5
               	cmp	w5, w2
               	csel	x2, x6, x7, hi
               	add	x2, x4, x2
               	stp	w2, w0, [x29, #-0xc]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x158
               	add	x2, x3, x0, lsl #4
               	add	x2, x2, x1, lsl #2
               	ldr	w16, [x2]
               	str	w16, [x4]
               	ldr	w2, [x2]
               	add	x4, sp, #0x1a0
               	ldr	w4, [x4, x0, lsl #2]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	xtn	v0.4h, v5.4s
               	uqxtn	v1.4h, v5.4s
               	add	x2, sp, #0x198
               	str	d0, [sp, #0x198]
               	add	x3, sp, #0x1e8
               	str	d1, [sp, #0x1e8]
               	mov	x0, #0x0                // =0
               	mov	x4, #0xffff             // =65535
               	add	x1, sp, #0x180
               	ldr	w1, [x1, x0, lsl #2]
               	cmp	w1, w4
               	mov	x16, #0xffff            // =65535
               	csel	x5, x16, x1, hi
               	ldrh	w6, [x2, x0, lsl #1]
               	and	x1, x1, #0xffff
               	cmp	w6, w1
               	b.ne	<addr>
               	ldrh	w1, [x3, x0, lsl #1]
               	cmp	w1, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1f0
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x230
               	str	x20, [sp]
               	add	x0, sp, #0x140
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x2, sp, #0x148
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x2, sp, #0x158
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x168
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x178
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x188
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [sp, #0x140]
               	ldur	q3, [x29, #-0xd8]
               	ldur	q1, [x29, #-0xc8]
               	ldur	q5, [x29, #-0xb8]
               	ldr	q4, [x0]
               	add	x3, sp, #0x10
               	saddl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x10]
               	saddl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x20]
               	ssubl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x30]
               	ssubl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x40]
               	smull	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x50]
               	smull2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x60]
               	sabdl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x70]
               	sabdl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x80]
               	saddw	v6.2d, v5.2d, v0.2s
               	str	q6, [sp, #0x90]
               	saddw2	v6.2d, v5.2d, v1.4s
               	str	q6, [sp, #0xa0]
               	ssubw	v6.2d, v5.2d, v0.2s
               	str	q6, [sp, #0xb0]
               	ssubw2	v6.2d, v5.2d, v1.4s
               	str	q6, [sp, #0xc0]
               	mov	v6.16b, v4.16b
               	smlal	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0xd0]
               	mov	v6.16b, v4.16b
               	smlal2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0xe0]
               	mov	v6.16b, v4.16b
               	smlsl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0xf0]
               	mov	v6.16b, v4.16b
               	smlsl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x100]
               	mov	v6.16b, v4.16b
               	sabal	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x110]
               	sabal2	v4.2d, v3.4s, v1.4s
               	str	q4, [sp, #0x120]
               	sshll	v0.2d, v0.2s, #0x0
               	str	q0, [sp, #0x130]
               	mov	x1, #0x0                // =0
               	add	x7, sp, #0x140
               	ldrsw	x0, [x7, x1, lsl #2]
               	add	x8, sp, #0x148
               	ldrsw	x9, [x8, x1, lsl #2]
               	add	x10, sp, #0x158
               	add	x2, x1, #0x2
               	ldrsw	x11, [x10, x2, lsl #2]
               	add	x12, sp, #0x168
               	ldrsw	x5, [x12, x2, lsl #2]
               	add	x4, sp, #0x188
               	ldr	x4, [x4, x1, lsl #3]
               	add	x6, sp, #0x178
               	ldr	x6, [x6, x1, lsl #3]
               	add	x13, x0, x9
               	str	x13, [sp, #0x198]
               	add	x13, x11, x5
               	str	x13, [sp, #0x1a0]
               	sub	x13, x0, x9
               	str	x13, [sp, #0x1a8]
               	sub	x13, x11, x5
               	mul	x9, x0, x9
               	stp	x13, x9, [sp, #0x1b0]
               	mul	x11, x11, x5
               	str	x11, [sp, #0x1c0]
               	ldrsw	x13, [x7, x1, lsl #2]
               	ldrsw	x14, [x8, x1, lsl #2]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	x13, [sp, #0x1c8]
               	ldrsw	x13, [x10, x2, lsl #2]
               	ldrsw	x14, [x12, x2, lsl #2]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, gt
               	str	x13, [sp, #0x1d0]
               	add	x13, x6, x0
               	str	x13, [sp, #0x1d8]
               	add	x13, x6, x5
               	str	x13, [sp, #0x1e0]
               	sub	x13, x6, x0
               	sub	x5, x6, x5
               	stp	x13, x5, [sp, #0x1e8]
               	add	x5, x4, x9
               	str	x5, [sp, #0x1f8]
               	add	x5, x4, x11
               	str	x5, [sp, #0x200]
               	sub	x5, x4, x9
               	str	x5, [sp, #0x208]
               	sub	x5, x4, x11
               	str	x5, [sp, #0x210]
               	ldrsw	x5, [x7, x1, lsl #2]
               	ldrsw	x6, [x8, x1, lsl #2]
               	sub	x7, x5, x6
               	sub	x8, x6, x5
               	cmp	w5, w6
               	csel	x5, x7, x8, gt
               	add	x5, x4, x5
               	str	x5, [sp, #0x218]
               	ldrsw	x5, [x10, x2, lsl #2]
               	ldrsw	x2, [x12, x2, lsl #2]
               	sub	x6, x5, x2
               	sub	x7, x2, x5
               	cmp	w5, w2
               	csel	x2, x6, x7, gt
               	add	x2, x4, x2
               	stp	x2, x0, [x29, #-0x10]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x150
               	add	x2, x3, x0, lsl #4
               	add	x2, x2, x1, lsl #3
               	ldr	x16, [x2]
               	str	x16, [x4]
               	ldr	x2, [x2]
               	add	x4, sp, #0x198
               	ldr	x4, [x4, x0, lsl #3]
               	cmp	x2, x4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	xtn	v0.2s, v5.2d
               	sqxtn	v1.2s, v5.2d
               	add	x3, sp, #0x190
               	str	d0, [sp, #0x190]
               	add	x4, sp, #0x228
               	str	d1, [sp, #0x228]
               	mov	x0, #0x0                // =0
               	mov	x5, #-0x80000000        // =-2147483648
               	mov	x7, #0x7fffffff         // =2147483647
               	add	x1, sp, #0x178
               	ldr	x1, [x1, x0, lsl #3]
               	cmp	x1, x5
               	b.ge	<addr>
               	mov	x2, #-0x80000000        // =-2147483648
               	ldrsw	x6, [x3, x0, lsl #2]
               	cmp	w6, w1
               	b.ne	<addr>
               	ldrsw	x1, [x4, x0, lsl #2]
               	cmp	w1, w2
               	b.eq	<addr>
               	b	<addr>
               	cmp	x1, x7
               	mov	x16, #0x7fffffff        // =2147483647
               	csel	x2, x16, x1, gt
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	sqxtun	v0.2s, v5.2d
               	add	x3, sp, #0x228
               	str	d0, [sp, #0x228]
               	mov	x2, #0x0                // =0
               	mov	x5, #0xffffffff         // =4294967295
               	mov	x0, x2
               	add	x1, sp, #0x178
               	ldr	x1, [x1, x0, lsl #3]
               	tbz	x1, #0x3f, <addr>
               	mov	x1, x2
               	ldr	w4, [x3, x0, lsl #2]
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	x1, x5
               	mov	x16, #0xffffffff        // =4294967295
               	csel	x1, x16, x1, gt
               	ldr	w4, [x3, x0, lsl #2]
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x230
               	str	x20, [sp]
               	add	x0, sp, #0x140
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x2, sp, #0x148
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x2, sp, #0x158
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x168
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x178
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x188
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	d0, d2, [sp, #0x140]
               	ldur	q3, [x29, #-0xd8]
               	ldur	q1, [x29, #-0xc8]
               	ldur	q5, [x29, #-0xb8]
               	ldr	q4, [x0]
               	add	x3, sp, #0x10
               	uaddl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x10]
               	uaddl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x20]
               	usubl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x30]
               	usubl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x40]
               	umull	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x50]
               	umull2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x60]
               	uabdl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x70]
               	uabdl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x80]
               	uaddw	v6.2d, v5.2d, v0.2s
               	str	q6, [sp, #0x90]
               	uaddw2	v6.2d, v5.2d, v1.4s
               	str	q6, [sp, #0xa0]
               	usubw	v6.2d, v5.2d, v0.2s
               	str	q6, [sp, #0xb0]
               	usubw2	v6.2d, v5.2d, v1.4s
               	str	q6, [sp, #0xc0]
               	mov	v6.16b, v4.16b
               	umlal	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0xd0]
               	mov	v6.16b, v4.16b
               	umlal2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0xe0]
               	mov	v6.16b, v4.16b
               	umlsl	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0xf0]
               	mov	v6.16b, v4.16b
               	umlsl2	v6.2d, v3.4s, v1.4s
               	str	q6, [sp, #0x100]
               	mov	v6.16b, v4.16b
               	uabal	v6.2d, v0.2s, v2.2s
               	str	q6, [sp, #0x110]
               	uabal2	v4.2d, v3.4s, v1.4s
               	str	q4, [sp, #0x120]
               	ushll	v0.2d, v0.2s, #0x0
               	str	q0, [sp, #0x130]
               	mov	x1, #0x0                // =0
               	add	x7, sp, #0x140
               	ldr	w0, [x7, x1, lsl #2]
               	add	x8, sp, #0x148
               	ldr	w9, [x8, x1, lsl #2]
               	add	x10, sp, #0x158
               	add	x2, x1, #0x2
               	ldr	w11, [x10, x2, lsl #2]
               	add	x12, sp, #0x168
               	ldr	w5, [x12, x2, lsl #2]
               	add	x4, sp, #0x188
               	ldr	x4, [x4, x1, lsl #3]
               	add	x6, sp, #0x178
               	ldr	x6, [x6, x1, lsl #3]
               	add	x13, x0, x9
               	str	x13, [sp, #0x198]
               	add	x13, x11, x5
               	str	x13, [sp, #0x1a0]
               	sub	x13, x0, x9
               	str	x13, [sp, #0x1a8]
               	sub	x13, x11, x5
               	mul	x9, x0, x9
               	stp	x13, x9, [sp, #0x1b0]
               	mul	x11, x11, x5
               	str	x11, [sp, #0x1c0]
               	ldr	w13, [x7, x1, lsl #2]
               	ldr	w14, [x8, x1, lsl #2]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	x13, [sp, #0x1c8]
               	ldr	w13, [x10, x2, lsl #2]
               	ldr	w14, [x12, x2, lsl #2]
               	sub	x15, x13, x14
               	sub	x20, x14, x13
               	cmp	w13, w14
               	csel	x13, x15, x20, hi
               	str	x13, [sp, #0x1d0]
               	add	x13, x6, x0
               	str	x13, [sp, #0x1d8]
               	add	x13, x6, x5
               	str	x13, [sp, #0x1e0]
               	sub	x13, x6, x0
               	sub	x5, x6, x5
               	stp	x13, x5, [sp, #0x1e8]
               	add	x5, x4, x9
               	str	x5, [sp, #0x1f8]
               	add	x5, x4, x11
               	str	x5, [sp, #0x200]
               	sub	x5, x4, x9
               	str	x5, [sp, #0x208]
               	sub	x5, x4, x11
               	str	x5, [sp, #0x210]
               	ldr	w5, [x7, x1, lsl #2]
               	ldr	w6, [x8, x1, lsl #2]
               	sub	x7, x5, x6
               	sub	x8, x6, x5
               	cmp	w5, w6
               	csel	x5, x7, x8, hi
               	add	x5, x4, x5
               	str	x5, [sp, #0x218]
               	ldr	w5, [x10, x2, lsl #2]
               	ldr	w2, [x12, x2, lsl #2]
               	sub	x6, x5, x2
               	sub	x7, x2, x5
               	cmp	w5, w2
               	csel	x2, x6, x7, hi
               	add	x2, x4, x2
               	stp	x2, x0, [x29, #-0x10]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x150
               	add	x2, x3, x0, lsl #4
               	add	x2, x2, x1, lsl #3
               	ldr	x16, [x2]
               	str	x16, [x4]
               	ldr	x2, [x2]
               	add	x4, sp, #0x198
               	ldr	x4, [x4, x0, lsl #3]
               	cmp	x2, x4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x13
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	xtn	v0.2s, v5.2d
               	uqxtn	v1.2s, v5.2d
               	add	x2, sp, #0x190
               	str	d0, [sp, #0x190]
               	add	x3, sp, #0x228
               	str	d1, [sp, #0x228]
               	mov	x0, #0x0                // =0
               	mov	x4, #0xffffffff         // =4294967295
               	add	x1, sp, #0x178
               	ldr	x1, [x1, x0, lsl #3]
               	cmp	x1, x4
               	mov	x16, #0xffffffff        // =4294967295
               	csel	x5, x16, x1, hi
               	ldr	w6, [x2, x0, lsl #2]
               	cmp	w6, w1
               	b.ne	<addr>
               	ldr	w1, [x3, x0, lsl #2]
               	cmp	w1, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x230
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
