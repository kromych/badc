
vector_lanes_in_registers.aarch64:	file format elf64-littleaarch64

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

<put_c>:
               	sxtb	x0, w0
               	mov	v0.b[3], w0
               	sub	x0, x0, #0x1
               	mov	v0.b[15], w0
               	add	v0.16b, v0.16b, v0.16b
               	ret

<get_c>:
               	add	v1.16b, v0.16b, v0.16b
               	smov	x0, v1.b[5]
               	mov	x1, #0x3e8              // =1000
               	smov	x2, v0.b[15]
               	madd	x0, x0, x1, x2
               	ret

<get_uc>:
               	add	v0.16b, v0.16b, v0.16b
               	umov	w0, v0.b[9]
               	ret

<put_s>:
               	sxth	x0, w0
               	mov	v0.h[0], w0
               	mov	v0.h[7], w0
               	sub	v1.8h, v0.8h, v0.8h
               	add	v0.8h, v1.8h, v0.8h
               	ret

<get_s>:
               	mov	v0.16b, v0.16b
               	smov	x0, v0.h[6]
               	ret

<get_us>:
               	mov	v0.16b, v0.16b
               	umov	w0, v0.h[1]
               	ret

<put_i>:
               	mov	v0.s[2], w0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	eor	v0.16b, v0.16b, v1.16b
               	ret

<get_i>:
               	add	v0.4s, v0.4s, v0.4s
               	smov	x0, v0.s[3]
               	ret

<get_u>:
               	add	v0.4s, v0.4s, v0.4s
               	mov	w0, v0.s[3]
               	ret

<mk_l>:
               	fmov	d0, x0
               	mov	v0.d[1], x1
               	add	v0.2d, v0.2d, v0.2d
               	ret

<get_l>:
               	mov	x0, #0x3                // =3
               	mov	x1, v0.d[1]
               	mul	x0, x1, x0
               	ret

<put_f>:
               	fmov	s2, #2.00000000
               	fmov	s3, s0
               	fmul	s3, s3, s2
               	fmul	s1, s1, s2
               	mov	v16.16b, v3.16b
               	mov	v16.s[1], v1.s[0]
               	mov	v1.16b, v16.16b
               	mov	s3, v0.s[2]
               	fmul	s3, s3, s2
               	mov	v1.s[2], v3.s[0]
               	mov	s0, v0.s[3]
               	fmul	s0, s0, s2
               	mov	v16.16b, v1.16b
               	mov	v16.s[3], v0.s[0]
               	mov	v0.16b, v16.16b
               	ret

<get_f>:
               	fmov	s1, #1.00000000
               	mov	s0, v0.s[3]
               	fadd	s0, s0, s1
               	ret

<put_d>:
               	fmov	d2, #0.50000000
               	fsub	d0, d0, d2
               	fsub	d1, d1, d2
               	mov	v0.d[1], v1.d[0]
               	ret

<get_d>:
               	fmul	v1.2d, v0.2d, v0.2d
               	fmul	v0.2d, v0.2d, v0.2d
               	mov	d0, v0.d[1]
               	fadd	d0, d1, d0
               	ret

<put_i8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x8, [sp, #0x28]
               	ldr	x2, [sp, #0x28]
               	mov	x3, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	str	w1, [sp, #0x4]
               	neg	x0, x1
               	str	w0, [sp, #0x18]
               	ldr	q0, [sp]
               	add	v1.4s, v0.4s, v0.4s
               	ldr	q0, [sp, #0x10]
               	add	v0.4s, v0.4s, v0.4s
               	stp	q1, q0, [x2]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<get_i8>:
               	ldr	q0, [x0, #0x10]
               	add	v0.4s, v0.4s, v0.4s
               	smov	x1, v0.s[3]
               	ldr	q0, [x0]
               	add	v0.4s, v0.4s, v0.4s
               	smov	x0, v0.s[2]
               	sub	x0, x1, x0
               	ret

<put_d4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x8, [sp, #0x28]
               	ldr	x1, [sp, #0x28]
               	mov	x2, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	str	d0, [sp, #0x18]
               	ldr	q0, [sp]
               	fmul	v1.2d, v0.2d, v0.2d
               	ldr	q0, [sp, #0x10]
               	fmul	v0.2d, v0.2d, v0.2d
               	stp	q1, q0, [x1]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<get_d4>:
               	ldr	q0, [x0, #0x10]
               	fadd	v0.2d, v0.2d, v0.2d
               	ret

<get_s16>:
               	ldr	q0, [x0, #0x10]
               	add	v0.8h, v0.8h, v0.8h
               	smov	x0, v0.h[5]
               	ret

<put_i16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	str	x8, [sp, #0x48]
               	ldr	x2, [sp, #0x48]
               	mov	x3, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	str	w1, [sp, #0x34]
               	ldr	q0, [sp]
               	add	v1.4s, v0.4s, v0.4s
               	ldr	q0, [sp, #0x10]
               	add	v2.4s, v0.4s, v0.4s
               	ldr	q0, [sp, #0x20]
               	add	v3.4s, v0.4s, v0.4s
               	ldr	q0, [sp, #0x30]
               	add	v0.4s, v0.4s, v0.4s
               	stp	q1, q2, [x2]
               	stp	q3, q0, [x2, #0x20]
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret

<get_i16>:
               	ldr	q0, [x0, #0x30]
               	add	v0.4s, v0.4s, v0.4s
               	smov	x0, v0.s[2]
               	ret

<get_l8>:
               	ldr	x0, [x0, #0x28]
               	sub	x0, x0, #0x1
               	ret

<three>:
               	mov	x0, #0x0                // =0
               	fmov	s0, s0
               	fmov	d16, x0
               	mov	v16.s[1], v1.s[0]
               	fmov	d1, d16
               	fmov	s2, s2
               	ret

<first_v2f_0>:
               	mov	v16.16b, v1.16b
               	mov	v16.s[0], v0.s[0]
               	fmov	d0, d16
               	ret

<first_v2f_1>:
               	mov	v16.16b, v1.16b
               	mov	v16.s[1], v0.s[0]
               	fmov	d0, d16
               	ret

<first_v4f_0>:
               	mov	v16.16b, v1.16b
               	mov	v16.s[0], v0.s[0]
               	mov	v0.16b, v16.16b
               	ret

<first_v4f_1>:
               	mov	v16.16b, v1.16b
               	mov	v16.s[1], v0.s[0]
               	mov	v0.16b, v16.16b
               	ret

<first_v2d_0>:
               	mov	v0.d[1], v1.d[1]
               	ret

<first_v2d_1>:
               	zip1	v0.2d, v1.2d, v0.2d
               	ret

<first_v4i_0>:
               	mov	v0.s[0], w0
               	ret

<first_v8f_0>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	str	s0, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<first_v8f_4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	str	s0, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<first_v8f_5>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	str	s0, [x0, #0x14]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<first_v4d_0>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	str	d0, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<first_v4d_2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	str	d0, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<first_v8i_0>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x2, [sp, #0x8]
               	str	w0, [x1]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<first_v8i_4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x2, [sp, #0x8]
               	str	w0, [x1, #0x10]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<turned>:
               	mov	x1, v0.d[1]
               	fmov	d2, x1
               	mov	x1, v0.d[0]
               	mov	v0.16b, v2.16b
               	mov	v0.d[1], x1
               	str	q0, [x0]
               	mov	x0, v1.d[1]
               	ret

<see>:
               	ldr	s0, [x0]
               	fmov	s1, #1.00000000
               	fadd	s0, s0, s1
               	str	s0, [x0]
               	ret

<upper_lane>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	ldr	q0, [x0]
               	fadd	v2.4s, v0.4s, v0.4s
               	ldr	q0, [x0, #0x10]
               	fadd	v0.4s, v0.4s, v0.4s
               	stp	q2, q0, [sp]
               	str	s1, [sp, #0xc]
               	ldr	s0, [sp, #0x1c]
               	str	s0, [sp, #0x10]
               	mov	x0, sp
               	bl	<addr>
               	ldr	s0, [sp, #0x10]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x280
               	str	x20, [sp]
               	adrp	x16, <page>
               	ldr	q1, [x16, #0xc0]
               	str	q1, [sp, #0x250]
               	mov	v0.16b, v1.16b
               	mov	x0, #-0x3c              // =-60
               	bl	<addr>
               	ldr	q1, [sp, #0x250]
               	add	x1, sp, #0x10
               	str	q0, [sp, #0x10]
               	add	x2, sp, #0x270
               	str	q1, [sp, #0x270]
               	mov	x0, #-0x3c              // =-60
               	strb	w0, [sp, #0x273]
               	mov	x0, #-0x3d              // =-61
               	strb	w0, [sp, #0x27f]
               	mov	x0, #0x0                // =0
               	ldrsb	x3, [x1, x0]
               	ldrsb	x4, [x2, x0]
               	lsl	x4, x4, #1
               	sxtb	x4, w4
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	v0.16b, v1.16b
               	bl	<addr>
               	mov	x17, #0x74f9            // =29945
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	q0, [x16, #0xd0]
               	bl	<addr>
               	cmp	x0, #0xa2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x50
               	mov	x0, #0x8ad0             // =35536
               	movk	x0, #0xa628, lsl #16
               	str	w0, [sp, #0x50]
               	mov	x0, #0xc180             // =49536
               	movk	x0, #0xdcd8, lsl #16
               	str	w0, [sp, #0x54]
               	mov	x0, #0xf830             // =63536
               	movk	x0, #0x1388, lsl #16
               	str	w0, [sp, #0x58]
               	mov	x0, #0x2ee0             // =12000
               	movk	x0, #0x4a38, lsl #16
               	str	w0, [sp, #0x5c]
               	mov	x2, #-0x3039            // =-12345
               	ldr	q0, [sp, #0x50]
               	str	x2, [sp, #0x258]
               	mov	x0, x2
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x3, sp, #0x10
               	str	q0, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	ldrsh	x4, [x3, x0, lsl #1]
               	cbz	w0, <addr>
               	cmp	w0, #0x7
               	b.ne	<addr>
               	mov	x1, x2
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	ldrsh	x1, [x20, x0, lsl #1]
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x50]
               	bl	<addr>
               	ldrsh	x1, [sp, #0x5c]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	q0, [x16, #0xe0]
               	bl	<addr>
               	mov	x17, #0xfffe            // =65534
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	str	q1, [sp, #0x250]
               	mov	v0.16b, v1.16b
               	mov	x0, #0xcd15             // =52501
               	movk	x0, #0x75b, lsl #16
               	bl	<addr>
               	ldr	q1, [sp, #0x250]
               	smov	x0, v0.s[0]
               	cmn	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x8
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	mov	x17, #0xcd15            // =52501
               	movk	x17, #0x75b, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	mov	x17, #-0xca08           // =-51720
               	movk	x17, #0xc465, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	v0.16b, v1.16b
               	bl	<addr>
               	mov	x17, #-0x940e           // =-37902
               	movk	x17, #0x88ca, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	bl	<addr>
               	mov	x17, #0x2               // =2
               	movk	x17, #0x8000, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x5               // =-5
               	mov	x1, #0x789a             // =30874
               	movk	x1, #0x3456, lsl #16
               	movk	x1, #0x12, lsl #32
               	bl	<addr>
               	mov	x0, v0.d[0]
               	cmn	x0, #0xa
               	b.ne	<addr>
               	mov	x0, v0.d[1]
               	mov	x17, #0xf134            // =61748
               	movk	x17, #0x68ac, lsl #16
               	movk	x17, #0x24, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	mov	x17, #0xd39c            // =54172
               	movk	x17, #0x3a06, lsl #16
               	movk	x17, #0x6d, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	fmov	s1, #10.00000000
               	str	q2, [sp, #0x250]
               	mov	v0.16b, v2.16b
               	bl	<addr>
               	ldr	q2, [sp, #0x250]
               	fmov	s1, s0
               	fmov	s3, #3.00000000
               	fcmp	s1, s3
               	b.ne	<addr>
               	mov	s1, v0.s[1]
               	fmov	s3, #20.00000000
               	fcmp	s1, s3
               	b.ne	<addr>
               	mov	s1, v0.s[2]
               	fmov	s3, #-7.00000000
               	fcmp	s1, s3
               	b.ne	<addr>
               	mov	s0, v0.s[3]
               	fmov	s1, #8.50000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	v0.16b, v2.16b
               	bl	<addr>
               	fmov	s1, #5.25000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0xb0]
               	str	q2, [sp, #0x250]
               	mov	v0.16b, v2.16b
               	bl	<addr>
               	ldr	q2, [sp, #0x250]
               	fmov	d1, d0
               	fmov	d3, #2.50000000
               	fcmp	d1, d3
               	b.ne	<addr>
               	mov	d0, v0.d[1]
               	fmov	d1, #7.75000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	v0.16b, v2.16b
               	bl	<addr>
               	fmov	d1, #25.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x90
               	mov	x0, #0xf700             // =63232
               	movk	x0, #0xffc2, lsl #16
               	movk	x0, #0x3943, lsl #32
               	movk	x0, #0xffd2, lsl #48
               	str	x0, [sp, #0x90]
               	mov	x0, #0x7b86             // =31622
               	movk	x0, #0xffe1, lsl #16
               	movk	x0, #0xbdc9, lsl #32
               	movk	x0, #0xfff0, lsl #48
               	str	x0, [sp, #0x98]
               	mov	x0, #0xc                // =12
               	movk	x0, #0x424f, lsl #32
               	movk	x0, #0xf, lsl #48
               	str	x0, [sp, #0xa0]
               	mov	x0, #0x8492             // =33938
               	movk	x0, #0x1e, lsl #16
               	movk	x0, #0xc6d5, lsl #32
               	movk	x0, #0x2d, lsl #48
               	str	x0, [sp, #0xa8]
               	mov	x2, #0x4d               // =77
               	add	x0, sp, #0xd0
               	ldp	x16, x17, [x20]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x20, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	str	x2, [sp, #0x258]
               	mov	x1, x2
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x0, sp, #0x10
               	add	x3, sp, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	mov	x0, #0x0                // =0
               	ldrsw	x4, [x3, x0, lsl #2]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x1, x2
               	lsl	x1, x1, #1
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	w0, #0x6
               	b.ne	<addr>
               	mov	x1, #-0x4d              // =-77
               	b	<addr>
               	ldrsw	x1, [x20, x0, lsl #2]
               	lsl	x1, x1, #1
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x1, sp, #0x90
               	add	x0, sp, #0xf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	ldrsw	x1, [sp, #0xac]
               	lsl	x1, x1, #1
               	sxtw	x1, w1
               	ldrsw	x2, [sp, #0x98]
               	lsl	x2, x2, #1
               	sxtw	x2, w2
               	sub	x1, x1, x2
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x90
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	fmov	d0, #-6.00000000
               	add	x0, sp, #0x110
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x8, sp, #0x10
               	bl	<addr>
               	add	x0, sp, #0x10
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x10]
               	fmov	d1, #1.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x18]
               	fmov	d1, #4.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x20]
               	fmov	d1, #9.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x28]
               	mov	x16, #0x4042000000000000 // =4630263366890291200
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x90
               	add	x0, sp, #0x130
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	fmov	d1, #6.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x10
               	mov	x0, #0xfc180000         // =4229431296
               	str	w0, [sp, #0x10]
               	mov	x0, #0xf830             // =63536
               	movk	x0, #0xf448, lsl #16
               	str	w0, [sp, #0x14]
               	mov	x0, #0xf060             // =61536
               	movk	x0, #0xec78, lsl #16
               	str	w0, [sp, #0x18]
               	mov	x0, #0xe890             // =59536
               	movk	x0, #0xe4a8, lsl #16
               	str	w0, [sp, #0x1c]
               	mov	x0, #0xe0c0             // =57536
               	movk	x0, #0xdcd8, lsl #16
               	str	w0, [sp, #0x20]
               	mov	x0, #0xd8f0             // =55536
               	movk	x0, #0xd508, lsl #16
               	str	w0, [sp, #0x24]
               	mov	x0, #0xd120             // =53536
               	movk	x0, #0xcd38, lsl #16
               	str	w0, [sp, #0x28]
               	mov	x0, #0xc950             // =51536
               	movk	x0, #0xc568, lsl #16
               	str	w0, [sp, #0x2c]
               	add	x0, sp, #0x150
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	mov	x17, #-0x6590           // =-26000
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x90
               	mov	x0, #-0x32              // =-50
               	movk	x0, #0xffcf, lsl #32
               	str	x0, [sp, #0x90]
               	mov	x0, #-0x2e              // =-46
               	movk	x0, #0xffd7, lsl #32
               	str	x0, [sp, #0x98]
               	mov	x0, #-0x22              // =-34
               	movk	x0, #0xffe7, lsl #32
               	str	x0, [sp, #0xa0]
               	mov	x0, #-0xe               // =-14
               	str	x0, [sp, #0xa8]
               	mov	x0, #0xe                // =14
               	movk	x0, #0x1f, lsl #32
               	str	x0, [sp, #0xb0]
               	mov	x0, #0x32               // =50
               	movk	x0, #0x47, lsl #32
               	str	x0, [sp, #0xb8]
               	mov	x0, #0x5e               // =94
               	movk	x0, #0x77, lsl #32
               	str	x0, [sp, #0xc0]
               	mov	x0, #0x92               // =146
               	movk	x0, #0xaf, lsl #32
               	str	x0, [sp, #0xc8]
               	mov	x2, #-0x1f              // =-31
               	add	x0, sp, #0x170
               	ldp	x16, x17, [x20]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x20, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x20, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x20, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	str	x2, [sp, #0x258]
               	mov	x1, x2
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x0, sp, #0x10
               	add	x3, sp, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	mov	x0, #0x0                // =0
               	ldrsw	x4, [x3, x0, lsl #2]
               	cmp	w0, #0xd
               	b.ne	<addr>
               	mov	x1, x2
               	lsl	x1, x1, #1
               	cmp	w4, w1
               	b.eq	<addr>
               	b	<addr>
               	ldrsw	x1, [x20, x0, lsl #2]
               	lsl	x1, x1, #1
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x90
               	add	x0, sp, #0x1b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	bl	<addr>
               	cmp	x0, #0x124
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x10
               	str	xzr, [sp, #0x10]
               	mov	x0, #-0x100000000       // =-4294967296
               	str	x0, [sp, #0x18]
               	mov	x0, #-0x200000000       // =-8589934592
               	str	x0, [sp, #0x20]
               	mov	x0, #0xfffd00000000     // =281462091808768
               	movk	x0, #0xffff, lsl #48
               	str	x0, [sp, #0x28]
               	mov	x0, #-0x400000000       // =-17179869184
               	str	x0, [sp, #0x30]
               	mov	x0, #0xfffb00000000     // =281453501874176
               	movk	x0, #0xffff, lsl #48
               	str	x0, [sp, #0x38]
               	mov	x0, #0xfffa00000000     // =281449206906880
               	movk	x0, #0xffff, lsl #48
               	str	x0, [sp, #0x40]
               	mov	x0, #0xfff900000000     // =281444911939584
               	movk	x0, #0xffff, lsl #48
               	str	x0, [sp, #0x48]
               	add	x0, sp, #0x1f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	bl	<addr>
               	mov	x17, #-0x500000001      // =-21474836481
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #1.00000000
               	fmov	s1, #2.00000000
               	fmov	s2, #3.00000000
               	bl	<addr>
               	stp	d0, d1, [x29, #-0x18]
               	str	d2, [sp, #0x278]
               	ldr	s0, [sp, #0x268]
               	mov	x0, #0x3f800000         // =1065353216
               	fmov	s17, w0
               	fcmp	s0, s17
               	b.ne	<addr>
               	ldr	s1, [sp, #0x26c]
               	movi	d0, #0000000000000000
               	fcmp	s1, s0
               	b.ne	<addr>
               	ldr	s1, [sp, #0x270]
               	fcmp	s1, s0
               	b.ne	<addr>
               	ldr	s1, [sp, #0x274]
               	mov	x1, #0x40000000         // =1073741824
               	fmov	s17, w1
               	fcmp	s1, s17
               	b.ne	<addr>
               	ldr	s1, [sp, #0x278]
               	fmov	s2, #3.00000000
               	fcmp	s1, s2
               	b.ne	<addr>
               	ldr	s1, [sp, #0x27c]
               	fcmp	s1, s0
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d17, x0
               	fmov	s0, s17
               	fmov	d17, x1
               	mov	v1.16b, v0.16b
               	mov	v1.s[1], v17.s[0]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	bl	<addr>
               	fmov	s1, s0
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s2, w16
               	fcmp	s1, s2
               	cset	x1, ne
               	mov	s0, v0.s[1]
               	mov	x0, #0x40000000         // =1073741824
               	fmov	s17, w0
               	fcmp	s0, s17
               	cset	x2, ne
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	mov	x1, #0x3f800000         // =1065353216
               	fmov	d17, x1
               	fmov	s0, s17
               	fmov	d17, x0
               	mov	v1.16b, v0.16b
               	mov	v1.s[1], v17.s[0]
               	fmov	d0, d2
               	bl	<addr>
               	fmov	s1, s0
               	fmov	s2, #1.00000000
               	fcmp	s1, s2
               	cset	x0, ne
               	mov	s1, v0.s[1]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	fcmp	s1, s0
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbnz	w0, <addr>
               	adrp	x16, <page>
               	ldr	q1, [x16, #0xf0]
               	bl	<addr>
               	fmov	s1, s0
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s2, w16
               	fcmp	s1, s2
               	cset	x0, ne
               	mov	s1, v0.s[1]
               	fmov	s3, #2.00000000
               	fcmp	s1, s3
               	cset	x1, ne
               	orr	x0, x0, x1
               	mov	s1, v0.s[2]
               	fmov	s3, #3.00000000
               	fcmp	s1, s3
               	cset	x1, ne
               	orr	x0, x0, x1
               	mov	s0, v0.s[3]
               	fmov	s1, #4.00000000
               	fcmp	s0, s1
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbnz	w0, <addr>
               	adrp	x16, <page>
               	ldr	q1, [x16, #0xf0]
               	fmov	d0, d2
               	bl	<addr>
               	fmov	s1, s0
               	fmov	s2, #1.00000000
               	fcmp	s1, s2
               	cset	x0, ne
               	mov	s1, v0.s[1]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s2, w16
               	fcmp	s1, s2
               	cset	x1, ne
               	orr	x0, x0, x1
               	mov	s1, v0.s[2]
               	fmov	s2, #3.00000000
               	fcmp	s1, s2
               	cset	x1, ne
               	orr	x0, x0, x1
               	mov	s0, v0.s[3]
               	fmov	s1, #4.00000000
               	fcmp	s0, s1
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbz	w0, <addr>
               	mov	x0, #0x19               // =25
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	q1, [x16, #0x100]
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d0, x16
               	bl	<addr>
               	fmov	d1, d0
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d2, x16
               	fcmp	d1, d2
               	cset	x0, ne
               	mov	d0, v0.d[1]
               	fmov	d1, #2.00000000
               	fcmp	d0, d1
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbnz	w0, <addr>
               	adrp	x16, <page>
               	ldr	q1, [x16, #0x100]
               	fmov	d0, d2
               	bl	<addr>
               	fmov	d1, d0
               	fmov	d2, #1.00000000
               	fcmp	d1, d2
               	cset	x0, ne
               	mov	d0, v0.d[1]
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d1, x16
               	fcmp	d0, d1
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbnz	w0, <addr>
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x110]
               	mov	x20, #0x64              // =100
               	mov	x0, x20
               	bl	<addr>
               	smov	x0, v0.s[0]
               	cmp	x0, #0x64
               	cset	x0, ne
               	smov	x1, v0.s[1]
               	cmp	x1, #0x2
               	cset	x1, ne
               	orr	x0, x0, x1
               	smov	x1, v0.s[2]
               	cmp	x1, #0x3
               	cset	x1, ne
               	orr	x0, x0, x1
               	smov	x1, v0.s[3]
               	cmp	x1, #0x4
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x1a               // =26
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x90
               	fmov	s0, #1.00000000
               	str	s0, [sp, #0x90]
               	fmov	s0, #2.00000000
               	str	s0, [sp, #0x94]
               	fmov	s0, #3.00000000
               	str	s0, [sp, #0x98]
               	fmov	s0, #4.00000000
               	str	s0, [sp, #0x9c]
               	fmov	s0, #5.00000000
               	str	s0, [sp, #0xa0]
               	fmov	s0, #6.00000000
               	str	s0, [sp, #0xa4]
               	fmov	s0, #7.00000000
               	str	s0, [sp, #0xa8]
               	fmov	s0, #8.00000000
               	str	s0, [sp, #0xac]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x8, sp, #0x10
               	bl	<addr>
               	add	x0, sp, #0x10
               	add	x1, sp, #0x90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x90
               	mov	x1, #0x0                // =0
               	ldr	s0, [x2, x0, lsl #2]
               	add	x3, x0, #0x1
               	cmp	w0, #0x0
               	csel	x3, x3, x20, ne
               	scvtf	s1, x3
               	fcmp	s0, s1
               	cset	x3, ne
               	orr	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	cbnz	w1, <addr>
               	add	x2, sp, #0x90
               	fmov	s0, #1.00000000
               	str	s0, [sp, #0x90]
               	fmov	s0, #2.00000000
               	str	s0, [sp, #0x94]
               	fmov	s0, #3.00000000
               	str	s0, [sp, #0x98]
               	fmov	s0, #4.00000000
               	str	s0, [sp, #0x9c]
               	fmov	s0, #5.00000000
               	str	s0, [sp, #0xa0]
               	fmov	s0, #6.00000000
               	str	s0, [sp, #0xa4]
               	fmov	s0, #7.00000000
               	str	s0, [sp, #0xa8]
               	fmov	s0, #8.00000000
               	str	s0, [sp, #0xac]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	str	x2, [sp, #0x258]
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x0, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	ldr	s0, [x2, x0, lsl #2]
               	add	x3, x0, #0x1
               	cmp	w0, #0x4
               	csel	x3, x20, x3, eq
               	scvtf	s1, x3
               	fcmp	s0, s1
               	cset	x3, ne
               	orr	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	cbnz	w1, <addr>
               	add	x2, sp, #0x90
               	fmov	s0, #1.00000000
               	fmov	s1, #2.00000000
               	stp	s0, s1, [sp, #0x90]
               	fmov	s0, #3.00000000
               	fmov	s1, #4.00000000
               	stp	s0, s1, [sp, #0x98]
               	fmov	s0, #5.00000000
               	fmov	s1, #6.00000000
               	stp	s0, s1, [sp, #0xa0]
               	fmov	s0, #7.00000000
               	fmov	s1, #8.00000000
               	stp	s0, s1, [sp, #0xa8]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	str	x2, [sp, #0x258]
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x0, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	ldr	s0, [x2, x0, lsl #2]
               	add	x3, x0, #0x1
               	cmp	w0, #0x5
               	csel	x3, x20, x3, eq
               	scvtf	s1, x3
               	fcmp	s0, s1
               	cset	x3, ne
               	orr	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	cbz	w1, <addr>
               	mov	x0, #0x1b               // =27
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x90
               	fmov	d0, #1.00000000
               	str	d0, [sp, #0x90]
               	fmov	d0, #2.00000000
               	str	d0, [sp, #0x98]
               	fmov	d0, #3.00000000
               	str	d0, [sp, #0xa0]
               	fmov	d0, #4.00000000
               	str	d0, [sp, #0xa8]
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x8, sp, #0x10
               	bl	<addr>
               	add	x0, sp, #0x10
               	add	x1, sp, #0x90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d1, [sp, #0x10]
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d0, x16
               	fcmp	d1, d0
               	cset	x0, ne
               	ldr	d2, [sp, #0x18]
               	fmov	d1, #2.00000000
               	fcmp	d2, d1
               	cset	x1, ne
               	orr	x0, x0, x1
               	ldr	d3, [sp, #0x20]
               	fmov	d2, #3.00000000
               	fcmp	d3, d2
               	cset	x1, ne
               	orr	x0, x0, x1
               	ldr	d4, [sp, #0x28]
               	fmov	d3, #4.00000000
               	fcmp	d4, d3
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbnz	w0, <addr>
               	add	x1, sp, #0x90
               	fmov	d4, #1.00000000
               	stp	d4, d1, [sp, #0x90]
               	stp	d2, d3, [sp, #0xa0]
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x8, sp, #0x10
               	bl	<addr>
               	add	x0, sp, #0x10
               	add	x1, sp, #0x90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x10]
               	fmov	d1, #1.00000000
               	fcmp	d0, d1
               	cset	x0, ne
               	ldr	d0, [sp, #0x18]
               	fmov	d1, #2.00000000
               	fcmp	d0, d1
               	cset	x1, ne
               	orr	x0, x0, x1
               	ldr	d0, [sp, #0x20]
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d1, x16
               	fcmp	d0, d1
               	cset	x1, ne
               	orr	x0, x0, x1
               	ldr	d0, [sp, #0x28]
               	fmov	d1, #4.00000000
               	fcmp	d0, d1
               	cset	x1, ne
               	orr	x0, x0, x1
               	cbnz	w0, <addr>
               	add	x20, sp, #0x90
               	mov	x0, #0x1                // =1
               	movk	x0, #0x2, lsl #32
               	str	x0, [sp, #0x90]
               	mov	x0, #0x3                // =3
               	movk	x0, #0x4, lsl #32
               	str	x0, [sp, #0x98]
               	mov	x0, #0x5                // =5
               	movk	x0, #0x6, lsl #32
               	str	x0, [sp, #0xa0]
               	mov	x0, #0x7                // =7
               	movk	x0, #0x8, lsl #32
               	str	x0, [sp, #0xa8]
               	mov	x2, #0x64               // =100
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x20]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x20, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	str	x2, [sp, #0x258]
               	mov	x0, x2
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x0, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x20]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x20, #0x10]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	ldrsw	x3, [x20, x0, lsl #2]
               	add	x4, x0, #0x1
               	cmp	w0, #0x0
               	csel	x4, x4, x2, ne
               	cmp	w3, w4
               	cset	x3, ne
               	orr	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	cbnz	w1, <addr>
               	add	x20, sp, #0x90
               	mov	x0, #0x1                // =1
               	movk	x0, #0x2, lsl #32
               	str	x0, [sp, #0x90]
               	mov	x0, #0x3                // =3
               	movk	x0, #0x4, lsl #32
               	str	x0, [sp, #0x98]
               	mov	x0, #0x5                // =5
               	movk	x0, #0x6, lsl #32
               	str	x0, [sp, #0xa0]
               	mov	x0, #0x7                // =7
               	movk	x0, #0x8, lsl #32
               	str	x0, [sp, #0xa8]
               	mov	x2, #0x64               // =100
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x20]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x20, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	str	x2, [sp, #0x258]
               	mov	x0, x2
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x2, [sp, #0x258]
               	add	x0, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x20]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x20, #0x10]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	ldrsw	x3, [x20, x0, lsl #2]
               	add	x4, x0, #0x1
               	cmp	w0, #0x4
               	csel	x4, x2, x4, eq
               	cmp	w3, w4
               	cset	x3, ne
               	orr	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	cbz	x1, <addr>
               	mov	x0, #0x1c               // =28
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s0, w16
               	mov	x16, #0x43480000        // =1128792064
               	fmov	s1, w16
               	add	x0, sp, #0x230
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	fmov	s1, #16.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x1e               // =30
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	add	x0, sp, #0x10
               	bl	<addr>
               	cmp	x0, #0x8
               	b.ne	<addr>
               	ldr	x0, [sp, #0x10]
               	cmp	x0, #0x6
               	b.ne	<addr>
               	ldr	x0, [sp, #0x18]
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x1d               // =29
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x10               // =16
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x280
               	ldp	x29, x30, [sp], #0x10
               	ret
