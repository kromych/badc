
arm_neon_reductions_and_reversals.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<check_u8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x8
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	uaddlv	h0, v0.8b
               	smov	x0, v0.h[0]
               	and	x0, x0, #0xffff
               	and	x1, x4, #0xffff
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, sp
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	and	x0, x4, #0xffff
               	cmp	w0, #0x740
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x8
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	saddlv	s0, v0.4h
               	smov	x0, v0.s[0]
               	cmp	w0, w4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, sp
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x2320            // =8992
               	movk	x17, #0x1, lsl #16
               	cmp	w4, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x8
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	uaddlv	s0, v0.4h
               	smov	x0, v0.s[0]
               	cmp	w0, w4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, sp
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x2320            // =8992
               	movk	x17, #0x4, lsl #16
               	cmp	w4, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x8
               	ldr	x16, [x0]
               	str	x16, [x5]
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
               	cmp	w0, #0x2
               	b.lt	<addr>
               	addp	v1.2s, v0.2s, v0.2s
               	smov	x0, v1.s[0]
               	cmp	w0, w4
               	b.ne	<addr>
               	smaxp	v1.2s, v0.2s, v0.2s
               	smov	x0, v1.s[0]
               	cmp	w0, w2
               	b.ne	<addr>
               	sminp	v1.2s, v0.2s, v0.2s
               	smov	x0, v1.s[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	saddlp	v0.1d, v0.2s
               	mov	x0, v0.d[0]
               	cmp	x0, x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, sp
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0xcfb6            // =53174
               	movk	x17, #0x536c, lsl #16
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x8
               	ldr	x16, [x0]
               	str	x16, [x5]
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
               	cmp	w0, #0x2
               	b.lt	<addr>
               	addp	v1.2s, v0.2s, v0.2s
               	smov	x0, v1.s[0]
               	cmp	w0, w4
               	b.ne	<addr>
               	umaxp	v1.2s, v0.2s, v0.2s
               	smov	x0, v1.s[0]
               	cmp	w0, w2
               	b.ne	<addr>
               	uminp	v1.2s, v0.2s, v0.2s
               	smov	x0, v1.s[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	uaddlp	v0.1d, v0.2s
               	mov	x0, v0.d[0]
               	cmp	x0, x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, sp
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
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
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0xcfb6            // =53174
               	movk	x17, #0x536c, lsl #16
               	movk	x17, #0x1, lsl #32
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_pairs>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	add	x2, sp, #0x18
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x3, sp, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	add	x5, sp, #0x38
               	ldr	x16, [x0]
               	str	x16, [x5]
               	add	x1, sp, #0x30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [x0]
               	ldr	q1, [x0]
               	saddlp	v2.4h, v0.8b
               	str	d2, [sp, #0x38]
               	uaddlp	v1.4s, v1.8h
               	mov	x6, sp
               	str	q1, [sp]
               	saddlp	v0.1d, v0.2s
               	mov	x0, #0x0                // =0
               	ldrsh	x7, [x5, x0, lsl #1]
               	lsl	x1, x0, #1
               	ldrsb	x8, [x2, x1]
               	add	x4, x1, #0x1
               	ldrsb	x9, [x2, x4]
               	add	x8, x8, x9
               	cmp	w7, w8
               	b.ne	<addr>
               	ldr	w7, [x6, x0, lsl #2]
               	ldrh	w1, [x3, x1, lsl #1]
               	ldrh	w4, [x3, x4, lsl #1]
               	add	x1, x1, x4
               	cmp	w7, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, v0.d[0]
               	mov	x17, #0xd480            // =54400
               	movk	x17, #0x14a9, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_rev>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	mov	x1, sp
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x7, sp, #0x60
               	ldr	x16, [x0]
               	str	x16, [x7]
               	add	x8, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x8]
               	ldr	q0, [sp]
               	rev16	v1.16b, v0.16b
               	add	x2, sp, #0x20
               	str	q1, [sp, #0x20]
               	rev32	v1.16b, v0.16b
               	add	x3, sp, #0x30
               	str	q1, [sp, #0x30]
               	rev64	v0.16b, v0.16b
               	add	x4, sp, #0x40
               	str	q0, [sp, #0x40]
               	ldr	d0, [sp, #0x60]
               	rev32	v0.4h, v0.4h
               	add	x9, sp, #0x68
               	str	d0, [sp, #0x68]
               	ldr	q0, [sp, #0x10]
               	rev64	v0.4s, v0.4s
               	add	x10, sp, #0x50
               	str	q0, [sp, #0x50]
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
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x9, x0, lsl #1]
               	eor	x1, x0, #0x1
               	ldrsh	x3, [x7, x1, lsl #1]
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrsw	x2, [x10, x0, lsl #2]
               	ldrsw	x1, [x8, x1, lsl #2]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	add	x5, sp, #0x18
               	ldr	x16, [x0]
               	str	x16, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x80              // =-128
               	mov	x2, x1
               	mov	x4, x0
               	ldrsb	x3, [x5, x0]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsb	x3, [x5, x0]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	addv	b1, v0.8b
               	umov	w0, v1.b[0]
               	sxtb	x0, w0
               	sxtb	x3, w4
               	cmp	w0, w3
               	b.ne	<addr>
               	smaxv	b1, v0.8b
               	umov	w0, v1.b[0]
               	sxtb	x0, w0
               	cmp	w0, w2
               	b.ne	<addr>
               	sminv	b1, v0.8b
               	umov	w0, v1.b[0]
               	sxtb	x0, w0
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	bl	<addr>
               	orr	x20, x20, x0, lsl #1
               	bl	<addr>
               	orr	x20, x20, x0, lsl #2
               	bl	<addr>
               	orr	x20, x20, x0, lsl #3
               	bl	<addr>
               	orr	x20, x20, x0, lsl #4
               	bl	<addr>
               	orr	x20, x20, x0, lsl #5
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	bl	<addr>
               	orr	x20, x20, x0, lsl #7
               	bl	<addr>
               	orr	x0, x20, x0, lsl #8
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	saddlv	h0, v0.8b
               	smov	x0, v0.h[0]
               	sxth	x0, w0
               	sxth	x1, w4
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	b	<addr>
               	add	x5, sp, #0x10
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x80              // =-128
               	mov	x2, x1
               	mov	x4, x0
               	ldrsb	x3, [x5, x0]
               	add	x4, x4, x3
               	cmp	w3, w2
               	csel	x2, x3, x2, gt
               	ldrsb	x3, [x5, x0]
               	cmp	w3, w1
               	csel	x1, x3, x1, lt
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	sxtb	x0, w4
               	cmp	w0, #0x40
               	b.ne	<addr>
               	cmp	w2, #0x7f
               	b.ne	<addr>
               	cmn	w1, #0x80
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	b	<addr>
               	sxth	x0, w4
               	cmp	w0, #0x40
               	b.eq	<addr>
               	mov	x20, #0x1               // =1
               	b	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
