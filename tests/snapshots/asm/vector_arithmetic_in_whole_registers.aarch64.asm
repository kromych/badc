
vector_arithmetic_in_whole_registers.aarch64:	file format elf64-littleaarch64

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

<c_ops>:
               	add	v2.16b, v0.16b, v1.16b
               	sub	v3.16b, v0.16b, v1.16b
               	eor	v2.16b, v2.16b, v3.16b
               	and	v0.16b, v0.16b, v1.16b
               	orr	v0.16b, v2.16b, v0.16b
               	ret

<s_ops>:
               	mul	v2.8h, v0.8h, v1.8h
               	sub	v0.8h, v0.8h, v1.8h
               	add	v0.8h, v2.8h, v0.8h
               	ret

<i_ops>:
               	add	v2.4s, v0.4s, v1.4s
               	sub	v0.4s, v0.4s, v1.4s
               	mul	v0.4s, v2.4s, v0.4s
               	ret

<u_ops>:
               	sub	v2.4s, v0.4s, v1.4s
               	orr	v0.16b, v0.16b, v1.16b
               	eor	v0.16b, v2.16b, v0.16b
               	ret

<l_ops>:
               	add	v2.2d, v0.2d, v1.2d
               	and	v0.16b, v0.16b, v1.16b
               	sub	v0.2d, v2.2d, v0.2d
               	ret

<f_ops>:
               	fmul	v2.4s, v0.4s, v1.4s
               	fadd	v2.4s, v2.4s, v0.4s
               	fsub	v0.4s, v1.4s, v0.4s
               	fdiv	v0.4s, v2.4s, v0.4s
               	ret

<d_ops>:
               	fsub	v2.2d, v0.2d, v1.2d
               	fadd	v0.2d, v0.2d, v1.2d
               	fmul	v0.2d, v2.2d, v0.2d
               	fdiv	v0.2d, v0.2d, v1.2d
               	ret

<b8_ops>:
               	add	v2.8b, v0.8b, v1.8b
               	mov	x0, v0.d[0]
               	mov	x1, v1.d[0]
               	orr	x0, x0, x1
               	mov	x1, v2.d[0]
               	eor	x0, x1, x0
               	fmov	d0, x0
               	ret

<h8_ops>:
               	mul	v1.4h, v0.4h, v1.4h
               	sub	v0.4h, v1.4h, v0.4h
               	ret

<i8_ops>:
               	sub	v2.2s, v0.2s, v1.2s
               	add	v0.2s, v0.2s, v1.2s
               	mov	x0, v2.d[0]
               	mov	x1, v0.d[0]
               	and	x0, x0, x1
               	fmov	d0, x0
               	ret

<f8_ops>:
               	fsub	v0.2s, v0.2s, v1.2s
               	fdiv	v0.2s, v0.2s, v1.2s
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xf0
               	mov	x0, #0xc19c             // =49564
               	mov	x1, #0x6c7f             // =27775
               	strh	w0, [sp]
               	strh	w1, [sp, #0x10]
               	mov	x0, #0xbe6              // =3046
               	mov	x1, #0x4659             // =18009
               	strh	w0, [sp, #0x2]
               	strh	w1, [sp, #0x12]
               	mov	x0, #0x5530             // =21808
               	mov	x1, #0x2033             // =8243
               	strh	w0, [sp, #0x4]
               	strh	w1, [sp, #0x14]
               	mov	x0, #0x9f7a             // =40826
               	mov	x1, #0xfa0d             // =64013
               	strh	w0, [sp, #0x6]
               	strh	w1, [sp, #0x16]
               	mov	x0, #0xe9c4             // =59844
               	mov	x1, #0xd4e7             // =54503
               	strh	w0, [sp, #0x8]
               	strh	w1, [sp, #0x18]
               	mov	x0, #0x330e             // =13070
               	mov	x1, #0xaec1             // =44737
               	strh	w0, [sp, #0xa]
               	strh	w1, [sp, #0x1a]
               	mov	x0, #0x7d58             // =32088
               	mov	x1, #0x889b             // =34971
               	strh	w0, [sp, #0xc]
               	strh	w1, [sp, #0x1c]
               	mov	x0, #0xc7a2             // =51106
               	mov	x1, #0x6275             // =25205
               	strh	w0, [sp, #0xe]
               	strh	w1, [sp, #0x1e]
               	mov	x0, #0x8ad0             // =35536
               	movk	x0, #0xadf9, lsl #16
               	mov	x1, #0x3                // =3
               	movk	x1, #0xa, lsl #16
               	str	w0, [sp, #0x20]
               	str	w1, [sp, #0x30]
               	mov	x0, #0xd122             // =53538
               	movk	x0, #0xf44b, lsl #16
               	mov	x1, #0x11               // =17
               	movk	x1, #0x18, lsl #16
               	str	w0, [sp, #0x24]
               	str	w1, [sp, #0x34]
               	mov	x0, #0x1774             // =6004
               	movk	x0, #0x3a9d, lsl #16
               	mov	x1, #0x1f               // =31
               	movk	x1, #0x26, lsl #16
               	str	w0, [sp, #0x28]
               	str	w1, [sp, #0x38]
               	mov	x0, #0x5dc6             // =24006
               	movk	x0, #0x80ef, lsl #16
               	mov	x1, #0x2d               // =45
               	movk	x1, #0x34, lsl #16
               	str	w0, [sp, #0x2c]
               	str	w1, [sp, #0x3c]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x30]
               	str	q16, [sp, #0xe0]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x40]
               	str	q16, [sp, #0xd0]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x50]
               	str	q16, [sp, #0xc0]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x60]
               	str	q16, [sp, #0xb0]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x70]
               	str	q16, [sp, #0xa0]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x80]
               	str	q16, [sp, #0x90]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0x90]
               	str	q16, [sp, #0x80]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0xa0]
               	str	q16, [sp, #0x70]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0xb0]
               	str	q16, [sp, #0x60]
               	adrp	x16, <page>
               	ldr	q16, [x16, #0xc0]
               	str	q16, [sp, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	bl	<addr>
               	add	x3, sp, #0x40
               	str	q0, [sp, #0x40]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x10
               	mov	x5, sp
               	ldrsb	x1, [x5, x0]
               	ldrsb	x2, [x4, x0]
               	add	x6, x1, x2
               	sxtb	x6, w6
               	sub	x7, x1, x2
               	sxtb	x7, w7
               	eor	x6, x6, x7
               	and	x1, x1, x2
               	orr	x1, x6, x1
               	ldrsb	x2, [x3, x0]
               	sxtb	x1, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x30]
               	bl	<addr>
               	add	x3, sp, #0x40
               	str	q0, [sp, #0x40]
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x30
               	add	x5, sp, #0x20
               	ldrsh	x6, [x3, x0, lsl #1]
               	ldrsh	x1, [x5, x0, lsl #1]
               	ldrsh	x2, [x4, x0, lsl #1]
               	mul	x7, x1, x2
               	sxth	x7, w7
               	sub	x1, x1, x2
               	sxth	x1, w1
               	add	x1, x7, x1
               	sxth	x1, w1
               	cmp	w6, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0xe0]
               	ldr	q1, [sp, #0xd0]
               	bl	<addr>
               	smov	x0, v0.s[0]
               	mov	x17, #0xf000            // =61440
               	movk	x17, #0x3e31, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	smov	x0, v0.s[1]
               	mov	x17, #-0x22f8           // =-8952
               	movk	x17, #0xb4d5, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	mov	x17, #-0xfae0           // =-64224
               	movk	x17, #0xd57b, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	mov	x17, #-0x97b8           // =-38840
               	movk	x17, #0xa021, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	q0, [sp, #0xc0]
               	ldr	q1, [sp, #0xb0]
               	bl	<addr>
               	mov	w0, v0.s[0]
               	mov	x17, #0xfff0            // =65520
               	movk	x17, #0x2fff, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w0, v0.s[1]
               	mov	x17, #0x3fffffe0        // =1073741792
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	w0, v0.s[2]
               	mov	x17, #0xfff0            // =65520
               	movk	x17, #0x4fff, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	w0, v0.s[3]
               	mov	x17, #0xffc0            // =65472
               	movk	x17, #0x5fff, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x70]
               	bl	<addr>
               	mov	x0, v0.d[0]
               	mov	x17, #0x7ffffffffffffff0 // =9223372036854775792
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, v0.d[1]
               	mov	x17, #-0xf              // =-15
               	movk	x17, #0x7fff, lsl #48
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	q0, [sp, #0xa0]
               	ldr	q1, [sp, #0x90]
               	bl	<addr>
               	fmov	s1, #1.50000000
               	fmov	d3, d1
               	fmov	s2, #0.50000000
               	fmov	d4, d2
               	fmul	s3, s3, s4
               	fmov	d4, d1
               	fadd	s3, s3, s4
               	fmov	s4, s0
               	fsub	s1, s2, s1
               	fdiv	s1, s3, s1
               	fcmp	s4, s1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s1, #2.50000000
               	fmov	d3, d1
               	fmov	s2, #0.75000000
               	fmov	d4, d2
               	fmul	s3, s3, s4
               	fmov	d4, d1
               	fadd	s3, s3, s4
               	mov	s4, v0.s[1]
               	fsub	s1, s2, s1
               	fdiv	s1, s3, s1
               	fcmp	s4, s1
               	b.ne	<addr>
               	fmov	s1, #3.50000000
               	fmov	d3, d1
               	fmov	s2, #1.00000000
               	fmov	d4, d2
               	fmul	s3, s3, s4
               	fmov	d4, d1
               	fadd	s3, s3, s4
               	mov	s4, v0.s[2]
               	fsub	s1, s2, s1
               	fdiv	s1, s3, s1
               	fcmp	s4, s1
               	b.ne	<addr>
               	fmov	s1, #4.50000000
               	fmov	d3, d1
               	fmov	s2, #1.25000000
               	fmov	d4, d2
               	fmul	s3, s3, s4
               	fmov	d4, d1
               	fadd	s3, s3, s4
               	mov	s0, v0.s[3]
               	fsub	s1, s2, s1
               	fdiv	s1, s3, s1
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x50]
               	bl	<addr>
               	fmov	d2, #3.00000000
               	fmov	d3, d2
               	fmov	d1, #0.50000000
               	fmov	d4, d1
               	fsub	d3, d3, d4
               	fmov	d4, d1
               	fadd	d2, d2, d4
               	fmul	d2, d3, d2
               	fmov	d3, d0
               	fdiv	d1, d2, d1
               	fcmp	d3, d1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d2, #4.00000000
               	fmov	d3, d2
               	fmov	d1, #1.50000000
               	fmov	d4, d1
               	fsub	d3, d3, d4
               	fmov	d4, d1
               	fadd	d2, d2, d4
               	fmul	d2, d3, d2
               	mov	d0, v0.d[1]
               	fdiv	d1, d2, d1
               	fcmp	d0, d1
               	b.ne	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	adrp	x16, <page>
               	ldr	d16, [x16, #0x10]
               	str	d16, [sp, #0xe8]
               	adrp	x16, <page>
               	ldr	d16, [x16, #0x18]
               	str	d16, [sp, #0xe0]
               	mov	x0, #0x40200000         // =1075838976
               	fmov	d17, x0
               	fmov	s2, s17
               	mov	x0, #0x3f000000         // =1056964608
               	fmov	d17, x0
               	fmov	s3, s17
               	adrp	x16, <page>
               	ldr	d16, [x16, #0x20]
               	str	d16, [sp, #0xd8]
               	adrp	x16, <page>
               	ldr	d16, [x16, #0x28]
               	str	d16, [sp, #0xd0]
               	mov	x0, #0x40600000         // =1080033280
               	fmov	d17, x0
               	mov	v16.16b, v2.16b
               	mov	v16.s[1], v17.s[0]
               	str	d16, [sp, #0xc8]
               	mov	x0, #0x3fc00000         // =1069547520
               	fmov	d17, x0
               	mov	v16.16b, v3.16b
               	mov	v16.s[1], v17.s[0]
               	str	d16, [sp, #0xc0]
               	bl	<addr>
               	umov	w0, v0.b[0]
               	cmp	x0, #0xc0
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	cmp	x0, #0x90
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	cmp	x0, #0xe8
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	cmp	x0, #0x6
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	cmp	x0, #0xfc
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	cmp	x0, #0x8c
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	cmp	x0, #0xd0
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	cmp	x0, #0x5a
               	b.ne	<addr>
               	ldr	d0, [sp, #0xe8]
               	ldr	d1, [sp, #0xe0]
               	bl	<addr>
               	smov	x0, v0.h[0]
               	mov	x17, #0x2b40            // =11072
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	smov	x0, v0.h[1]
               	mov	x17, #0x2eaf            // =11951
               	cmp	x0, x17
               	b.ne	<addr>
               	smov	x0, v0.h[2]
               	mov	x17, #-0x6d70           // =-28016
               	cmp	x0, x17
               	b.ne	<addr>
               	smov	x0, v0.h[3]
               	mov	x17, #0x56e3            // =22243
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0xd8]
               	ldr	d1, [sp, #0xd0]
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	smov	x0, v0.s[1]
               	cbnz	x0, <addr>
               	ldr	d0, [sp, #0xc8]
               	ldr	d1, [sp, #0xc0]
               	bl	<addr>
               	fmov	s1, #2.50000000
               	fmov	d2, d1
               	fmov	s1, #0.50000000
               	fmov	d3, d1
               	fsub	s2, s2, s3
               	fmov	s3, s0
               	fdiv	s1, s2, s1
               	fcmp	s3, s1
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s1, #3.50000000
               	fmov	d2, d1
               	fmov	s1, #1.50000000
               	fmov	d3, d1
               	fsub	s2, s2, s3
               	mov	s0, v0.s[1]
               	fdiv	s1, s2, s1
               	fcmp	s0, s1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
