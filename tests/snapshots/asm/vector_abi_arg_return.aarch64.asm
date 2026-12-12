
vector_abi_arg_return.aarch64:	file format elf64-littleaarch64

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

<vec_sub>:
               	sub	v0.16b, v1.16b, v0.16b
               	ret

<vec8_sub>:
               	sub	v0.8b, v1.8b, v0.8b
               	ret

<vecf_add>:
               	fadd	v0.4s, v0.4s, v1.4s
               	ret

<wrap_double>:
               	add	v0.16b, v0.16b, v0.16b
               	ret

<nine>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x16, sp
               	ldr	x17, [x29, #0x10]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x18]
               	str	x17, [x16, #0x8]
               	add	v0.16b, v0.16b, v1.16b
               	add	v0.16b, v0.16b, v2.16b
               	add	v0.16b, v0.16b, v3.16b
               	add	v0.16b, v0.16b, v4.16b
               	add	v0.16b, v0.16b, v5.16b
               	add	v0.16b, v0.16b, v6.16b
               	add	v0.16b, v0.16b, v7.16b
               	ldr	q1, [sp]
               	add	v0.16b, v0.16b, v1.16b
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<mixed>:
               	umov	w0, v0.b[0]
               	umov	w1, v2.b[0]
               	sub	x0, x0, x1
               	sxtw	x0, w0
               	scvtf	d0, x0
               	fmadd	d0, d1, d3, d0
               	ret

<wide_sub>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x8, [sp, #0x28]
               	ldr	q0, [x1]
               	ldr	q1, [x0]
               	sub	v0.16b, v0.16b, v1.16b
               	ldr	q1, [x1, #0x10]
               	ldr	q2, [x0, #0x10]
               	sub	v1.16b, v1.16b, v2.16b
               	mov	x0, sp
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	mov	x16, x0
               	ldr	x17, [sp, #0x28]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	mov	x0, x17
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<ramp>:
               	and	x0, x0, #0xff
               	mov	v0.b[0], w0
               	add	x1, x0, #0x1
               	and	x1, x1, #0xff
               	mov	v0.b[1], w1
               	add	x1, x0, #0x2
               	and	x1, x1, #0xff
               	mov	v0.b[2], w1
               	add	x1, x0, #0x3
               	and	x1, x1, #0xff
               	mov	v0.b[3], w1
               	add	x1, x0, #0x4
               	and	x1, x1, #0xff
               	mov	v0.b[4], w1
               	add	x1, x0, #0x5
               	and	x1, x1, #0xff
               	mov	v0.b[5], w1
               	add	x1, x0, #0x6
               	and	x1, x1, #0xff
               	mov	v0.b[6], w1
               	add	x1, x0, #0x7
               	and	x1, x1, #0xff
               	mov	v0.b[7], w1
               	add	x1, x0, #0x8
               	and	x1, x1, #0xff
               	mov	v0.b[8], w1
               	add	x1, x0, #0x9
               	and	x1, x1, #0xff
               	mov	v0.b[9], w1
               	add	x1, x0, #0xa
               	and	x1, x1, #0xff
               	mov	v0.b[10], w1
               	add	x1, x0, #0xb
               	and	x1, x1, #0xff
               	mov	v0.b[11], w1
               	add	x1, x0, #0xc
               	and	x1, x1, #0xff
               	mov	v0.b[12], w1
               	add	x1, x0, #0xd
               	and	x1, x1, #0xff
               	mov	v0.b[13], w1
               	add	x1, x0, #0xe
               	and	x1, x1, #0xff
               	mov	v0.b[14], w1
               	add	x0, x0, #0xf
               	and	x0, x0, #0xff
               	mov	v0.b[15], w0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xe0
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0xd0]
               	mov	x0, #0x64               // =100
               	bl	<addr>
               	ldr	q17, [sp, #0xd0]
               	sub	v0.16b, v0.16b, v17.16b
               	umov	w0, v0.b[0]
               	cmp	w0, #0x63
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[8]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[9]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[10]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[11]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[12]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[13]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[14]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	umov	w0, v0.b[15]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	mov	x16, #0x201             // =513
               	movk	x16, #0x403, lsl #16
               	movk	x16, #0x605, lsl #32
               	movk	x16, #0x807, lsl #48
               	fmov	d0, x16
               	mov	x16, #0x2928            // =10536
               	movk	x16, #0x2b2a, lsl #16
               	movk	x16, #0x2d2c, lsl #32
               	movk	x16, #0x2f2e, lsl #48
               	fmov	d1, x16
               	sub	v0.8b, v1.8b, v0.8b
               	umov	w0, v0.b[0]
               	cmp	w0, #0x27
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	cmp	w0, #0x27
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	fadd	v0.4s, v0.4s, v1.4s
               	fmov	s1, s0
               	fmov	s2, #11.00000000
               	fcmp	s1, s2
               	b.ne	<addr>
               	mov	s1, v0.s[1]
               	fmov	s2, #22.00000000
               	fcmp	s1, s2
               	b.ne	<addr>
               	mov	s1, v0.s[2]
               	mov	x16, #0x42040000        // =1107558400
               	fmov	s2, w16
               	fcmp	s1, s2
               	b.ne	<addr>
               	mov	s0, v0.s[3]
               	mov	x16, #0x42300000        // =1110441984
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	add	v0.16b, v0.16b, v0.16b
               	umov	w0, v0.b[0]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	cmp	x0, #0x6
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	cmp	x0, #0x8
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	cmp	x0, #0xa
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	cmp	x0, #0xc
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	cmp	x0, #0xe
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	cmp	x0, #0x10
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	cmp	x0, #0x12
               	b.ne	<addr>
               	umov	w0, v0.b[8]
               	cmp	x0, #0x14
               	b.ne	<addr>
               	umov	w0, v0.b[9]
               	cmp	x0, #0x16
               	b.ne	<addr>
               	umov	w0, v0.b[10]
               	cmp	x0, #0x18
               	b.ne	<addr>
               	umov	w0, v0.b[11]
               	cmp	x0, #0x1a
               	b.ne	<addr>
               	umov	w0, v0.b[12]
               	cmp	x0, #0x1c
               	b.ne	<addr>
               	umov	w0, v0.b[13]
               	cmp	x0, #0x1e
               	b.ne	<addr>
               	umov	w0, v0.b[14]
               	cmp	x0, #0x20
               	b.ne	<addr>
               	umov	w0, v0.b[15]
               	cmp	x0, #0x22
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	add	v1.16b, v0.16b, v0.16b
               	add	v1.16b, v1.16b, v0.16b
               	add	v1.16b, v1.16b, v0.16b
               	add	v1.16b, v1.16b, v0.16b
               	add	v1.16b, v1.16b, v0.16b
               	add	v1.16b, v1.16b, v0.16b
               	add	v1.16b, v1.16b, v0.16b
               	add	v0.16b, v1.16b, v0.16b
               	mov	x1, sp
               	str	q0, [sp]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	add	x3, x0, #0x1
               	add	x3, x3, x3, lsl #3
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x32               // =50
               	bl	<addr>
               	str	q0, [sp, #0xd0]
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	ldr	q16, [sp, #0xd0]
               	umov	w0, v16.b[0]
               	umov	w1, v0.b[0]
               	sub	x0, x0, x1
               	sxtw	x0, w0
               	scvtf	d0, x0
               	fmov	d1, #12.00000000
               	fadd	d0, d0, d1
               	mov	x16, #0x404a000000000000 // =4632515166703976448
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x20               // =32
               	mov	x2, sp
               	add	x3, sp, #0x20
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x4, #0x1                // =1
               	mov	v0.b[1], w4
               	mov	x4, #0x2                // =2
               	mov	v0.b[2], w4
               	mov	x4, #0x3                // =3
               	mov	v0.b[3], w4
               	mov	x4, #0x4                // =4
               	mov	v0.b[4], w4
               	mov	x4, #0x5                // =5
               	mov	v0.b[5], w4
               	mov	x4, #0x6                // =6
               	mov	v0.b[6], w4
               	mov	x4, #0x7                // =7
               	mov	v0.b[7], w4
               	mov	x4, #0x8                // =8
               	mov	v0.b[8], w4
               	mov	x4, #0x9                // =9
               	mov	v0.b[9], w4
               	mov	x4, #0xa                // =10
               	mov	v0.b[10], w4
               	mov	x4, #0xb                // =11
               	mov	v0.b[11], w4
               	mov	x4, #0xc                // =12
               	mov	v0.b[12], w4
               	mov	x4, #0xd                // =13
               	mov	v0.b[13], w4
               	mov	x4, #0xe                // =14
               	mov	v0.b[14], w4
               	mov	x4, #0xf                // =15
               	mov	v0.b[15], w4
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x1
               	movi	v3.16b, #0x46
               	add	v4.16b, v0.16b, v2.16b
               	add	x4, x2, x0
               	str	q4, [x4]
               	add	v4.16b, v0.16b, v3.16b
               	add	x4, x3, x0
               	str	q4, [x4]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x0, sp
               	add	x1, sp, #0x20
               	add	x2, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	mov	x0, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x40]
               	sub	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [sp, #0x50]
               	sub	v1.16b, v1.16b, v2.16b
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	umov	w0, v0.b[0]
               	umov	w1, v0.b[1]
               	umov	w2, v0.b[2]
               	umov	w3, v0.b[3]
               	umov	w4, v0.b[4]
               	umov	w5, v0.b[5]
               	umov	w6, v0.b[6]
               	umov	w7, v0.b[7]
               	umov	w8, v0.b[8]
               	umov	w9, v0.b[9]
               	umov	w10, v0.b[10]
               	umov	w11, v0.b[11]
               	umov	w12, v0.b[12]
               	umov	w13, v0.b[13]
               	umov	w14, v0.b[14]
               	ldrb	w15, [sp, #0xf]
               	ldrb	w17, [sp, #0x10]
               	str	x17, [sp, #0xd8]
               	ldrb	w17, [sp, #0x11]
               	str	x17, [sp, #0xd0]
               	ldrb	w17, [sp, #0x12]
               	str	x17, [sp, #0xc8]
               	ldrb	w17, [sp, #0x13]
               	str	x17, [sp, #0xc0]
               	ldrb	w17, [sp, #0x14]
               	str	x17, [sp, #0xb8]
               	ldrb	w17, [sp, #0x15]
               	str	x17, [sp, #0xb0]
               	ldrb	w17, [sp, #0x16]
               	str	x17, [sp, #0xa8]
               	ldrb	w17, [sp, #0x17]
               	str	x17, [sp, #0xa0]
               	ldrb	w17, [sp, #0x18]
               	str	x17, [sp, #0x98]
               	ldrb	w17, [sp, #0x19]
               	str	x17, [sp, #0x90]
               	ldrb	w17, [sp, #0x1a]
               	str	x17, [sp, #0x88]
               	ldrb	w17, [sp, #0x1b]
               	str	x17, [sp, #0x80]
               	ldrb	w17, [sp, #0x1c]
               	str	x17, [sp, #0x78]
               	ldrb	w17, [sp, #0x1d]
               	str	x17, [sp, #0x70]
               	ldrb	w17, [sp, #0x1e]
               	str	x17, [sp, #0x68]
               	ldrb	w17, [sp, #0x1f]
               	str	x17, [sp, #0x60]
               	strb	w0, [sp, #0x40]
               	strb	w1, [sp, #0x41]
               	strb	w2, [sp, #0x42]
               	strb	w3, [sp, #0x43]
               	strb	w4, [sp, #0x44]
               	strb	w5, [sp, #0x45]
               	strb	w6, [sp, #0x46]
               	strb	w7, [sp, #0x47]
               	strb	w8, [sp, #0x48]
               	strb	w9, [sp, #0x49]
               	strb	w10, [sp, #0x4a]
               	strb	w11, [sp, #0x4b]
               	strb	w12, [sp, #0x4c]
               	strb	w13, [sp, #0x4d]
               	strb	w14, [sp, #0x4e]
               	strb	w15, [sp, #0x4f]
               	ldr	x16, [sp, #0xd8]
               	strb	w16, [sp, #0x50]
               	ldr	x16, [sp, #0xd0]
               	strb	w16, [sp, #0x51]
               	ldr	x16, [sp, #0xc8]
               	strb	w16, [sp, #0x52]
               	ldr	x16, [sp, #0xc0]
               	strb	w16, [sp, #0x53]
               	ldr	x16, [sp, #0xb8]
               	strb	w16, [sp, #0x54]
               	ldr	x16, [sp, #0xb0]
               	strb	w16, [sp, #0x55]
               	ldr	x16, [sp, #0xa8]
               	strb	w16, [sp, #0x56]
               	ldr	x16, [sp, #0xa0]
               	strb	w16, [sp, #0x57]
               	ldr	x16, [sp, #0x98]
               	strb	w16, [sp, #0x58]
               	ldr	x16, [sp, #0x90]
               	strb	w16, [sp, #0x59]
               	ldr	x16, [sp, #0x88]
               	strb	w16, [sp, #0x5a]
               	ldr	x16, [sp, #0x80]
               	strb	w16, [sp, #0x5b]
               	ldr	x16, [sp, #0x78]
               	strb	w16, [sp, #0x5c]
               	ldr	x16, [sp, #0x70]
               	strb	w16, [sp, #0x5d]
               	ldr	x16, [sp, #0x68]
               	strb	w16, [sp, #0x5e]
               	ldr	x16, [sp, #0x60]
               	strb	w16, [sp, #0x5f]
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x40
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x45
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
