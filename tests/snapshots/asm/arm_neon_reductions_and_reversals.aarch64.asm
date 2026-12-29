
arm_neon_reductions_and_reversals.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x50
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x4, sp, #0x48
               	ldr	x16, [x0]
               	str	x16, [x4]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x80              // =-128
               	mov	x1, x2
               	mov	x3, x0
               	ldrsb	x2, [x4, x0]
               	add	x3, x3, x2
               	cmp	w2, w1
               	csel	x1, x2, x1, gt
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	addv	b1, v0.8b
               	umov	w0, v1.b[0]
               	sxtb	x0, w0
               	sxtb	x2, w3
               	cmp	w0, w2
               	b.ne	<addr>
               	smaxv	b1, v0.8b
               	umov	w0, v1.b[0]
               	sxtb	x0, w0
               	cmp	w0, w1
               	b.ne	<addr>
               	sminv	b1, v0.8b
               	umov	w0, v1.b[0]
               	sxtb	x0, w0
               	cmn	w0, #0x80
               	b.eq	<addr>
               	mov	x7, #0x1                // =1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x48
               	ldr	x16, [x0]
               	str	x16, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x80               // =128
               	mov	x2, x1
               	mov	x4, x0
               	ldrb	w3, [x5, x0]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrb	w3, [x5, x0]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	addv	b1, v0.8b
               	umov	w0, v1.b[0]
               	and	x0, x0, #0xff
               	and	x3, x4, #0xff
               	cmp	w0, w3
               	b.ne	<addr>
               	umaxv	b1, v0.8b
               	umov	w0, v1.b[0]
               	and	x0, x0, #0xff
               	cmp	w0, w2
               	b.ne	<addr>
               	uminv	b1, v0.8b
               	umov	w0, v1.b[0]
               	and	x0, x0, #0xff
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	orr	x7, x7, x0, lsl #1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x48
               	ldr	x16, [x0]
               	str	x16, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7f80             // =32640
               	mov	x2, x1
               	mov	x4, x0
               	ldrsh	x3, [x5, x0, lsl #1]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsh	x3, [x5, x0, lsl #1]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	addv	h1, v0.4h
               	smov	x0, v1.h[0]
               	sxth	x0, w0
               	sxth	x3, w4
               	cmp	w0, w3
               	b.ne	<addr>
               	smaxv	h1, v0.4h
               	smov	x0, v1.h[0]
               	sxth	x0, w0
               	cmp	w0, w2
               	b.ne	<addr>
               	sminv	h1, v0.4h
               	smov	x0, v1.h[0]
               	sxth	x0, w0
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	orr	x7, x7, x0, lsl #2
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x48
               	ldr	x16, [x0]
               	str	x16, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7f80             // =32640
               	mov	x2, x1
               	mov	x4, x0
               	ldrh	w3, [x5, x0, lsl #1]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrh	w3, [x5, x0, lsl #1]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	addv	h1, v0.4h
               	smov	x0, v1.h[0]
               	and	x0, x0, #0xffff
               	and	x3, x4, #0xffff
               	cmp	w0, w3
               	b.ne	<addr>
               	umaxv	h1, v0.4h
               	smov	x0, v1.h[0]
               	and	x0, x0, #0xffff
               	cmp	w0, w2
               	b.ne	<addr>
               	uminv	h1, v0.4h
               	smov	x0, v1.h[0]
               	and	x0, x0, #0xffff
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	orr	x6, x7, x0, lsl #3
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	addp	v1.2s, v0.2s, v0.2s
               	smov	x1, v1.s[0]
               	mov	x17, #0xd480            // =54400
               	movk	x17, #0x14a9, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	smaxp	v1.2s, v0.2s, v0.2s
               	smov	x1, v1.s[0]
               	mov	x17, #0x5500            // =21760
               	movk	x17, #0x12aa, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	sminp	v1.2s, v0.2s, v0.2s
               	smov	x1, v1.s[0]
               	mov	x17, #0x7f80            // =32640
               	movk	x17, #0x1ff, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	orr	x6, x6, x0, lsl #4
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	addp	v1.2s, v0.2s, v0.2s
               	smov	x1, v1.s[0]
               	mov	x17, #0xd480            // =54400
               	movk	x17, #0x14a9, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	umaxp	v1.2s, v0.2s, v0.2s
               	smov	x1, v1.s[0]
               	mov	x17, #0x5500            // =21760
               	movk	x17, #0x12aa, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	uminp	v1.2s, v0.2s, v0.2s
               	smov	x1, v1.s[0]
               	mov	x17, #0x7f80            // =32640
               	movk	x17, #0x1ff, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	orr	x1, x6, x0, lsl #5
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldr	d0, [x2]
               	saddlp	v1.4h, v0.8b
               	fmov	x0, d1
               	saddlp	v0.1d, v0.2s
               	sxth	x3, w0
               	cmn	w3, #0x1
               	b.ne	<addr>
               	lsr	x3, x0, #16
               	sxth	x3, w3
               	cbnz	w3, <addr>
               	lsr	x3, x0, #32
               	sxth	x3, w3
               	cmp	w3, #0x55
               	b.ne	<addr>
               	lsr	x0, x0, #48
               	sxth	x0, w0
               	cmn	w0, #0x44
               	b.ne	<addr>
               	mov	x0, v0.d[0]
               	mov	x17, #0xd480            // =54400
               	movk	x17, #0x14a9, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	orr	x8, x1, x0, lsl #7
               	mov	x1, sp
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	q0, [x2]
               	rev16	v0.16b, v0.16b
               	add	x2, sp, #0x10
               	str	q0, [sp, #0x10]
               	ldr	q0, [sp]
               	rev32	v1.16b, v0.16b
               	add	x3, sp, #0x20
               	str	q1, [sp, #0x20]
               	rev64	v0.16b, v0.16b
               	add	x4, sp, #0x30
               	str	q0, [sp, #0x30]
               	mov	x0, #0x7f80             // =32640
               	movk	x0, #0x1ff, lsl #16
               	movk	x0, #0x5500, lsl #32
               	movk	x0, #0x12aa, lsl #48
               	fmov	d16, x0
               	rev32	v0.4h, v16.4h
               	fmov	x7, d0
               	mov	x0, #0x0                // =0
               	ldrsb	x5, [x2, x0]
               	eor	x6, x0, #0x1
               	ldrsb	x6, [x1, x6]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsb	x5, [x3, x0]
               	eor	x6, x0, #0x3
               	ldrsb	x6, [x1, x6]
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsb	x5, [x4, x0]
               	eor	x6, x0, #0x7
               	ldrsb	x6, [x1, x6]
               	cmp	w5, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	sxth	x0, w7
               	cmp	w0, #0x1ff
               	b.ne	<addr>
               	lsr	x0, x7, #16
               	sxth	x0, w0
               	mov	x17, #0x7f80            // =32640
               	cmp	w0, w17
               	b.ne	<addr>
               	lsr	x0, x7, #32
               	sxth	x0, w0
               	mov	x17, #0x12aa            // =4778
               	cmp	w0, w17
               	b.ne	<addr>
               	lsr	x0, x7, #48
               	sxth	x0, w0
               	mov	x17, #0x5500            // =21760
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	orr	x0, x8, x0, lsl #8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	uaddlp	v0.1d, v0.2s
               	mov	x1, v0.d[0]
               	mov	x17, #0xd480            // =54400
               	movk	x17, #0x14a9, lsl #16
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	add	x5, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7f80             // =32640
               	movk	x1, #0x1ff, lsl #16
               	mov	x2, x1
               	mov	x4, x0
               	ldr	w3, [x5, x0, lsl #2]
               	add	x4, x4, x3
               	cmp	x3, x2
               	csel	x2, x3, x2, gt
               	ldr	w3, [x5, x0, lsl #2]
               	cmp	x3, x1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x17, #0xcfb6            // =53174
               	movk	x17, #0x536c, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	mov	x17, #0xfd02            // =64770
               	movk	x17, #0xc040, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	mov	x17, #0x7f80            // =32640
               	movk	x17, #0x1ff, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x17, #0xcfb6            // =53174
               	movk	x17, #0x536c, lsl #16
               	movk	x17, #0x1, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	saddlp	v0.1d, v0.2s
               	mov	x1, v0.d[0]
               	mov	x17, #0xd480            // =54400
               	movk	x17, #0x14a9, lsl #16
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	add	x5, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7f80             // =32640
               	movk	x1, #0x1ff, lsl #16
               	mov	x2, x1
               	mov	x4, x0
               	ldrsw	x3, [x5, x0, lsl #2]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsw	x3, [x5, x0, lsl #2]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x17, #0xcfb6            // =53174
               	movk	x17, #0x536c, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	mov	x17, #0xfe34            // =65076
               	movk	x17, #0x7e81, lsl #16
               	cmp	w2, w17
               	b.ne	<addr>
               	mov	x17, #-0x2fe            // =-766
               	movk	x17, #0xc040, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x17, #0xcfb6            // =53174
               	movk	x17, #0x536c, lsl #16
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	uaddlv	s0, v0.4h
               	smov	x0, v0.s[0]
               	cmp	w0, w4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	add	x5, sp, #0x40
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7f80             // =32640
               	mov	x2, x1
               	mov	x4, x0
               	ldrh	w3, [x5, x0, lsl #1]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrh	w3, [x5, x0, lsl #1]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	and	x0, x4, #0xffff
               	mov	x17, #0x2320            // =8992
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x17, #0xfe34            // =65076
               	cmp	w2, w17
               	b.ne	<addr>
               	cmp	w1, #0x1ff
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x17, #0x2320            // =8992
               	movk	x17, #0x4, lsl #16
               	cmp	w4, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	saddlv	s0, v0.4h
               	smov	x0, v0.s[0]
               	cmp	w0, w4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	add	x5, sp, #0x40
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7f80             // =32640
               	mov	x2, x1
               	mov	x4, x0
               	ldrsh	x3, [x5, x0, lsl #1]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsh	x3, [x5, x0, lsl #1]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	sxth	x0, w4
               	mov	x17, #0x2320            // =8992
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x17, #0x7f80            // =32640
               	cmp	w2, w17
               	b.ne	<addr>
               	mov	x17, #-0x3fc0           // =-16320
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x17, #0x2320            // =8992
               	movk	x17, #0x1, lsl #16
               	cmp	w4, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	uaddlv	h0, v0.8b
               	smov	x0, v0.h[0]
               	and	x0, x0, #0xffff
               	and	x1, x4, #0xffff
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	add	x5, sp, #0x40
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x80               // =128
               	mov	x2, x1
               	mov	x4, x0
               	ldrb	w3, [x5, x0]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrb	w3, [x5, x0]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	and	x0, x4, #0xff
               	cmp	w0, #0x40
               	b.ne	<addr>
               	cmp	w2, #0xff
               	b.ne	<addr>
               	cbz	w1, <addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	and	x0, x4, #0xffff
               	cmp	w0, #0x740
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	saddlv	h0, v0.8b
               	smov	x0, v0.h[0]
               	sxth	x0, w0
               	sxth	x1, w3
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x7, #0x1                // =1
               	b	<addr>
               	add	x4, sp, #0x40
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x4]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x80              // =-128
               	mov	x1, x2
               	mov	x3, x0
               	ldrsb	x2, [x4, x0]
               	add	x3, x3, x2
               	cmp	w2, w1
               	csel	x1, x2, x1, gt
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	sxtb	x0, w3
               	cmp	w0, #0x40
               	b.ne	<addr>
               	cmp	w1, #0x7f
               	b.ne	<addr>
               	sxth	x0, w3
               	cmp	w0, #0x40
               	b.eq	<addr>
               	mov	x7, #0x1                // =1
               	b	<addr>
               	mov	x7, #0x0                // =0
               	b	<addr>
               	mov	x7, #0x1                // =1
               	b	<addr>
