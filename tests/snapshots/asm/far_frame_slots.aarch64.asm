
far_frame_slots.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	mov	x3, #0x0                // =0
               	cmp	x1, #0x20
               	b.lo	<addr>
               	and	x3, x1, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x5, #0x1                // =1
               	mov	v0.b[1], w5
               	mov	x5, #0x2                // =2
               	mov	v0.b[2], w5
               	mov	x5, #0x3                // =3
               	mov	v0.b[3], w5
               	mov	x5, #0x4                // =4
               	mov	v0.b[4], w5
               	mov	x5, #0x5                // =5
               	mov	v0.b[5], w5
               	mov	x5, #0x6                // =6
               	mov	v0.b[6], w5
               	mov	x5, #0x7                // =7
               	mov	v0.b[7], w5
               	mov	x5, #0x8                // =8
               	mov	v0.b[8], w5
               	mov	x5, #0x9                // =9
               	mov	v0.b[9], w5
               	mov	x5, #0xa                // =10
               	mov	v0.b[10], w5
               	mov	x5, #0xb                // =11
               	mov	v0.b[11], w5
               	mov	x5, #0xc                // =12
               	mov	v0.b[12], w5
               	mov	x5, #0xd                // =13
               	mov	v0.b[13], w5
               	mov	x5, #0xe                // =14
               	mov	v0.b[14], w5
               	mov	x5, #0xf                // =15
               	mov	v0.b[15], w5
               	movi	v1.16b, #0x10
               	dup	v2.16b, w2
               	movi	v3.2d, #0xffffffffffffffff
               	add	v4.16b, v2.16b, v0.16b
               	and	v4.16b, v4.16b, v3.16b
               	add	x5, x0, x4
               	str	q4, [x5]
               	add	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	cmp	x3, x1
               	b.hs	<addr>
               	add	x4, x2, x3
               	and	x4, x4, #0xff
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	x3, x1
               	b.lo	<addr>
               	ret

<bump>:
               	ldr	x1, [x0]
               	add	x1, x1, #0xb
               	str	x1, [x0]
               	ret

<make>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x8, [sp]
               	add	x1, x0, x1
               	add	x0, sp, #0x8
               	str	x1, [sp, #0x8]
               	add	x1, x2, x3
               	str	x1, [sp, #0x10]
               	add	x1, x4, x5
               	str	x1, [sp, #0x18]
               	add	x1, x6, x7
               	str	x1, [sp, #0x20]
               	ldp	x1, x2, [x29, #0x10]
               	add	x1, x1, x2
               	str	x1, [sp, #0x28]
               	mov	x16, x0
               	ldr	x17, [sp]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldr	x0, [x16, #0x20]
               	str	x0, [x17, #0x20]
               	mov	x0, x17
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<pair>:
               	add	x1, x0, x0, lsl #1
               	ret

<fixed>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x90
               	str	x20, [sp]
               	sxtw	x20, w0
               	sub	x0, x20, #0x64
               	sxtb	x0, w0
               	sturb	w0, [x29, #-0x30]
               	mov	x17, #-0x12c            // =-300
               	mul	x0, x20, x17
               	sxth	x0, w0
               	strh	w0, [sp, #0x1068]
               	mov	x17, #0x86a0            // =34464
               	movk	x17, #0x1, lsl #16
               	mul	x0, x20, x17
               	str	w0, [sp, #0x1070]
               	add	x0, x20, x20, lsl #32
               	str	x0, [sp, #0x1078]
               	scvtf	s0, x20
               	fmov	s1, #0.50000000
               	fmul	s0, s0, s1
               	str	s0, [sp, #0x1080]
               	scvtf	d0, x20
               	fmov	d1, #0.25000000
               	fmul	d0, d0, d1
               	str	d0, [sp, #0x1088]
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	fmov	d0, #1.50000000
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	ldr	x0, [sp, #0x40]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x48]
               	str	x0, [sp, #0x18]
               	str	x20, [sp, #0x58]
               	mov	x2, x20
               	add	x0, sp, #0x60
               	mov	x1, #0x1000             // =4096
               	bl	<addr>
               	add	x0, sp, #0x58
               	bl	<addr>
               	ldursb	x0, [x29, #-0x30]
               	add	x0, x0, #0x1
               	sturb	w0, [x29, #-0x30]
               	ldrsh	x0, [sp, #0x1068]
               	sub	x0, x0, #0x2
               	strh	w0, [sp, #0x1068]
               	ldrsw	x0, [sp, #0x1070]
               	mov	x17, #0x55              // =85
               	eor	x0, x0, x17
               	str	w0, [sp, #0x1070]
               	ldr	x0, [sp, #0x1078]
               	ldr	x1, [sp, #0x7a0]
               	ldr	x2, [sp, #0x7a8]
               	add	x1, x1, x2
               	ldr	x2, [sp, #0x7b0]
               	add	x1, x1, x2
               	ldr	x2, [sp, #0x7b8]
               	add	x1, x1, x2
               	ldr	x2, [sp, #0x7c0]
               	add	x1, x1, x2
               	ldr	x2, [sp, #0x7c8]
               	add	x1, x1, x2
               	ldr	x2, [sp, #0x7d0]
               	add	x1, x1, x2
               	ldr	x2, [sp, #0x7d8]
               	add	x1, x1, x2
               	add	x0, x0, x1
               	str	x0, [sp, #0x1078]
               	ldr	s0, [sp, #0x1080]
               	fmov	s1, #1.00000000
               	fadd	s0, s0, s1
               	str	s0, [sp, #0x1080]
               	ldr	d0, [sp, #0x1088]
               	fmov	d1, #3.00000000
               	fmul	d0, d0, d1
               	str	d0, [sp, #0x1088]
               	fmov	d0, #0.50000000
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x10
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	ldr	x0, [sp, #0x40]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x48]
               	str	x0, [sp, #0x18]
               	ldursb	x0, [x29, #-0x30]
               	sub	x1, x20, #0x63
               	sxtb	x1, w1
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsh	x0, [sp, #0x1068]
               	mov	x17, #-0x12c            // =-300
               	mul	x1, x20, x17
               	sub	x1, x1, #0x2
               	sxth	x1, w1
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x1070]
               	mov	x17, #0x86a0            // =34464
               	movk	x17, #0x1, lsl #16
               	mul	x1, x20, x17
               	mov	x17, #0x55              // =85
               	eor	x1, x1, x17
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x60
               	add	x0, x0, #0x740
               	mov	x2, #0x0                // =0
               	mov	x3, x2
               	lsl	x1, x2, #3
               	add	x4, x1, #0x7
               	ldrb	w4, [x0, x4]
               	add	x5, x1, #0x6
               	ldrb	w5, [x0, x5]
               	orr	x4, x5, x4, lsl #8
               	add	x5, x1, #0x5
               	ldrb	w5, [x0, x5]
               	orr	x4, x5, x4, lsl #8
               	add	x5, x1, #0x4
               	ldrb	w5, [x0, x5]
               	orr	x4, x5, x4, lsl #8
               	add	x5, x1, #0x3
               	ldrb	w5, [x0, x5]
               	orr	x4, x5, x4, lsl #8
               	add	x5, x1, #0x2
               	ldrb	w5, [x0, x5]
               	orr	x4, x5, x4, lsl #8
               	add	x5, x1, #0x1
               	ldrb	w5, [x0, x5]
               	orr	x4, x5, x4, lsl #8
               	ldrb	w1, [x0, x1]
               	orr	x1, x1, x4, lsl #8
               	add	x3, x3, x1
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lt	<addr>
               	ldr	x0, [sp, #0x1078]
               	add	x1, x20, x20, lsl #32
               	add	x1, x1, x3
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	s0, [sp, #0x1080]
               	scvtf	s1, x20
               	fmov	s2, #0.50000000
               	fmov	s3, #1.00000000
               	fmadd	s1, s1, s2, s3
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x1088]
               	scvtf	d1, x20
               	fmov	d2, #0.75000000
               	fmul	d1, d1, d2
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x58]
               	add	x1, x20, #0xb
               	sxtw	x1, w1
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	fmov	d0, #1.50000000
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	fmov	d0, #0.50000000
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x10
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret

<moving>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x40
               	stp	x20, x21, [sp]
               	sxtw	x20, w0
               	add	x0, x20, x20, lsl #1
               	stur	w0, [x29, #-0x20]
               	lsl	x0, x20, #40
               	stur	x0, [x29, #-0x18]
               	scvtf	d0, x20
               	fmov	d1, #4.00000000
               	fdiv	d0, d0, d1
               	stur	d0, [x29, #-0x10]
               	lsl	x0, x20, #1
               	sxtw	x0, w0
               	sub	x17, x29, #0x1, lsl #12 // =0x1000
               	stur	x0, [x17, #-0x28]
               	lsl	x0, x20, #4
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x21, sp
               	sub	x21, x21, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x21
               	lsl	x1, x20, #4
               	mov	x0, x21
               	mov	x2, x20
               	bl	<addr>
               	add	x2, x20, #0x1
               	sub	x0, x29, #0x1, lsl #12  // =0x1000
               	sub	x0, x0, #0x20
               	mov	x1, #0x1000             // =4096
               	bl	<addr>
               	sub	x0, x29, #0x1, lsl #12  // =0x1000
               	sub	x0, x0, #0x28
               	bl	<addr>
               	ldursw	x0, [x29, #-0x20]
               	ldrb	w1, [x21, #0x3]
               	add	x0, x0, x1
               	stur	w0, [x29, #-0x20]
               	ldur	x1, [x29, #-0x18]
               	ldur	x0, [x29, #-0x28]
               	sub	x1, x1, x0
               	stur	x1, [x29, #-0x18]
               	ldur	d1, [x29, #-0x10]
               	fmov	d0, #2.00000000
               	fadd	d1, d1, d0
               	stur	d1, [x29, #-0x10]
               	ldursw	x1, [x29, #-0x20]
               	add	x2, x20, x20, lsl #1
               	add	x3, x20, #0x3
               	and	x3, x3, #0xff
               	add	x2, x2, x3
               	cmp	w1, w2
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	sub	x16, x29, #0x1, lsl #12 // =0x1000
               	sub	x16, x16, #0x40
               	mov	sp, x16
               	ldp	x20, x21, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	x1, [x29, #-0x18]
               	lsl	x2, x20, #40
               	sub	x0, x2, x0
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	sub	x16, x29, #0x1, lsl #12 // =0x1000
               	sub	x16, x16, #0x40
               	mov	sp, x16
               	ldp	x20, x21, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	d1, [x29, #-0x10]
               	scvtf	d2, x20
               	fmov	d3, #4.00000000
               	fdiv	d2, d2, d3
               	fadd	d0, d2, d0
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	sub	x16, x29, #0x1, lsl #12 // =0x1000
               	sub	x16, x16, #0x40
               	mov	sp, x16
               	ldp	x20, x21, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x16, x29, #0x1, lsl #12 // =0x1000
               	ldur	x0, [x16, #-0x28]
               	lsl	x1, x20, #1
               	add	x1, x1, #0xb
               	sxtw	x1, w1
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	sub	x16, x29, #0x1, lsl #12 // =0x1000
               	sub	x16, x16, #0x40
               	mov	sp, x16
               	ldp	x20, x21, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	sub	x16, x29, #0x1, lsl #12 // =0x1000
               	sub	x16, x16, #0x40
               	mov	sp, x16
               	ldp	x20, x21, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<wide>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x16, #0x19              // =25
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x16, x16, #0x1
               	b.ne	<addr>
               	sub	sp, sp, #0xd90
               	str	x20, [sp]
               	sxtw	x20, w0
               	stur	x20, [x29, #-0x18]
               	neg	x0, x20
               	stur	w0, [x29, #-0x10]
               	scvtf	s0, x20
               	stur	s0, [x29, #-0x8]
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x9c60]
               	add	x7, sp, #0x9, lsl #12   // =0x9000
               	add	x7, x7, #0xc60
               	add	x0, sp, #0x9, lsl #12   // =0x9000
               	add	x0, x0, #0xc70
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	xzr, [x17, #0xc70]
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	x1, [x17, #0xc78]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x18]
               	mov	x2, x20
               	add	x0, sp, #0x11, lsl #12  // =0x11000
               	add	x0, x0, #0xc90
               	mov	x1, #0x80e8             // =33000
               	bl	<addr>
               	add	x2, x20, #0x1
               	add	x0, sp, #0x20
               	mov	x1, #0x9c40             // =40000
               	bl	<addr>
               	add	x2, x20, #0x2
               	add	x0, sp, #0x9, lsl #12   // =0x9000
               	add	x0, x0, #0xc90
               	mov	x1, #0x8000             // =32768
               	bl	<addr>
               	ldur	x0, [x29, #-0x18]
               	add	x1, sp, #0x11, lsl #12  // =0x11000
               	add	x1, x1, #0xc90
               	mov	x17, #0x80e7            // =32999
               	add	x1, x1, x17
               	ldrb	w1, [x1]
               	mul	x0, x0, x1
               	stur	x0, [x29, #-0x18]
               	ldursw	x0, [x29, #-0x10]
               	add	x1, sp, #0x20
               	mov	x17, #0x3039            // =12345
               	add	x1, x1, x17
               	ldrb	w1, [x1]
               	sub	x0, x0, x1
               	stur	w0, [x29, #-0x10]
               	ldur	s0, [x29, #-0x8]
               	fmov	s1, #2.00000000
               	fmul	s0, s0, s1
               	stur	s0, [x29, #-0x8]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x9, lsl #12   // =0x9000
               	add	x0, x0, #0xc60
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	xzr, [x17, #0xc60]
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	x1, [x17, #0xc68]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x9c70]
               	add	x16, sp, #0x9, lsl #12  // =0x9000
               	ldr	x0, [x16, #0xc70]
               	str	x0, [sp, #0x10]
               	add	x16, sp, #0x9, lsl #12  // =0x9000
               	ldr	x0, [x16, #0xc78]
               	str	x0, [sp, #0x18]
               	ldur	x0, [x29, #-0x18]
               	mov	x17, #0x80e7            // =32999
               	add	x1, x20, x17
               	and	x1, x1, #0xff
               	mul	x1, x20, x1
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	ldr	x20, [sp]
               	add	sp, sp, #0x19, lsl #12  // =0x19000
               	add	sp, sp, #0xd90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldursw	x0, [x29, #-0x10]
               	neg	x1, x20
               	add	x2, x20, #0x1
               	mov	x17, #0x3039            // =12345
               	add	x2, x2, x17
               	and	x2, x2, #0xff
               	sub	x1, x1, x2
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	ldr	x20, [sp]
               	add	sp, sp, #0x19, lsl #12  // =0x19000
               	add	sp, sp, #0xd90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	s0, [x29, #-0x8]
               	scvtf	s1, x20
               	fmov	s2, #2.00000000
               	fmul	s1, s1, s2
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	ldr	x20, [sp]
               	add	sp, sp, #0x19, lsl #12  // =0x19000
               	add	sp, sp, #0xd90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x9c60]
               	add	x7, sp, #0x9, lsl #12   // =0x9000
               	add	x7, x7, #0xc60
               	add	x0, sp, #0x9, lsl #12   // =0x9000
               	add	x0, x0, #0xc70
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	xzr, [x17, #0xc70]
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	x1, [x17, #0xc78]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x9c80]
               	add	x7, sp, #0x9, lsl #12   // =0x9000
               	add	x7, x7, #0xc80
               	add	x0, sp, #0x9, lsl #12   // =0x9000
               	add	x0, x0, #0xc60
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	xzr, [x17, #0xc60]
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	add	x17, sp, #0x9, lsl #12  // =0x9000
               	str	x1, [x17, #0xc68]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x9c70]
               	add	x7, sp, #0x9, lsl #12   // =0x9000
               	add	x7, x7, #0xc70
               	add	x0, sp, #0x10
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x18               // =24
               	ldr	x20, [sp]
               	add	sp, sp, #0x19, lsl #12  // =0x19000
               	add	sp, sp, #0xd90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x9, lsl #12   // =0x9000
               	add	x0, x0, #0xc90
               	mov	x17, #0x6458            // =25688
               	add	x1, x0, x17
               	ldrb	w2, [x1]
               	add	x3, x20, #0x2
               	sub	x0, x1, x0
               	add	x0, x3, x0
               	and	x0, x0, #0xff
               	cmp	w2, w0
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	ldr	x20, [sp]
               	add	sp, sp, #0x19, lsl #12  // =0x19000
               	add	sp, sp, #0xd90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x19, lsl #12  // =0x19000
               	add	sp, sp, #0xd90
               	ldp	x29, x30, [sp], #0x10
               	ret

<results>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x70
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	sxtw	x20, w0
               	mov	x2, x20
               	add	x0, sp, #0x70
               	mov	x1, #0x1000             // =4096
               	bl	<addr>
               	add	x1, x20, #0x1
               	add	x2, x20, #0x2
               	add	x3, x20, #0x3
               	add	x4, x20, #0x4
               	add	x5, x20, #0x5
               	add	x6, x20, #0x6
               	add	x7, x20, #0x7
               	add	x0, x20, #0x8
               	add	x8, x20, #0x9
               	str	x0, [sp]
               	str	x8, [sp, #0x8]
               	mov	x0, x20
               	add	x8, sp, #0x48
               	bl	<addr>
               	ldp	x21, x22, [sp, #0x48]
               	ldp	x23, x24, [sp, #0x58]
               	ldr	x25, [sp, #0x68]
               	ldr	x0, [sp, #0x70]
               	add	x0, x20, x0
               	bl	<addr>
               	lsl	x2, x20, #1
               	add	x3, x2, #0x1
               	cmp	x21, x3
               	b.ne	<addr>
               	add	x3, x2, #0x5
               	cmp	x22, x3
               	b.ne	<addr>
               	add	x3, x2, #0x9
               	cmp	x23, x3
               	b.ne	<addr>
               	add	x3, x2, #0xd
               	cmp	x24, x3
               	b.ne	<addr>
               	add	x2, x2, #0x11
               	cmp	x25, x2
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x70]
               	add	x3, x20, x2
               	cmp	x0, x3
               	b.ne	<addr>
               	add	x0, x20, x2
               	add	x0, x0, x0, lsl #1
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x0, <page>
               	ldrsw	x20, [x0, #0xc]
               	mov	x0, x20
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	b	<addr>
