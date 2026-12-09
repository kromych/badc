
homogeneous_vector_aggregates.aarch64:	file format elf64-littleaarch64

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

<take_v1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	q0, [sp]
               	ldr	s0, [sp]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s2, w16
               	ldr	s3, [sp, #0xc]
               	fmov	s4, #10.00000000
               	fmul	s3, s3, s4
               	fmadd	s0, s0, s2, s3
               	fcvt	d0, s0
               	fadd	d0, d0, d1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<take_s2>:
               	mov	s0, v0.s[3]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s3, w16
               	smov	x0, v1.s[2]
               	mov	x17, #0xa               // =10
               	mul	x0, x0, x17
               	sxtw	x0, w0
               	scvtf	s1, x0
               	fmadd	s0, s0, s3, s1
               	fcvt	d0, s0
               	fadd	d0, d0, d2
               	ret

<take_d3>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	d0, [sp, #0x8]
               	str	d1, [sp, #0x10]
               	str	d2, [sp, #0x18]
               	ldr	s0, [sp, #0x8]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s1, w16
               	ldr	s2, [sp, #0x10]
               	fmov	s4, #10.00000000
               	fmul	s2, s2, s4
               	fmadd	s0, s0, s1, s2
               	ldr	s1, [sp, #0x1c]
               	fadd	s0, s0, s1
               	fcvt	d0, s0
               	fadd	d0, d0, d3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<after_v1>:
               	fmov	d0, d1
               	ret

<after_s2>:
               	fmov	d0, d2
               	ret

<after_d3>:
               	fmov	d0, d3
               	ret

<after_x2>:
               	ret

<ret_v1>:
               	fmov	s0, #1.00000000
               	fmov	s1, #2.00000000
               	mov	v0.s[3], v1.s[0]
               	fmov	s1, #-1.00000000
               	ret

<ret_s2>:
               	fmov	s0, #1.00000000
               	fmov	s1, #2.00000000
               	mov	v0.s[3], v1.s[0]
               	movi	v1.4s, #0x3
               	fmov	s2, #-1.00000000
               	ret

<ret_d3>:
               	fmov	s0, #1.00000000
               	fmov	s1, #2.00000000
               	fmov	s2, #3.00000000
               	fmov	s3, #-1.00000000
               	ret

<via_v1>:
               	mov	x16, x0
               	fmov	s0, #3.00000000
               	fmov	s1, #4.00000000
               	mov	v0.s[3], v1.s[0]
               	fmov	d1, #0.50000000
               	br	x16

<via_s2>:
               	mov	x16, x0
               	fmov	s0, #3.00000000
               	fmov	s1, #4.00000000
               	mov	v0.s[3], v1.s[0]
               	movi	v1.4s, #0x5
               	fmov	d2, #0.50000000
               	br	x16

<via_d3>:
               	mov	x16, x0
               	fmov	s0, #3.00000000
               	fmov	s1, #4.00000000
               	movi	v2.2s, #0x0
               	fmov	s3, #5.00000000
               	mov	v2.s[1], v3.s[0]
               	fmov	d3, #0.50000000
               	br	x16

<sum_v1>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x20
               	add	x1, x29, #0x10
               	mov	x16, x2
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	fmov	s1, #10.00000000
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d2, x16
               	add	x3, sp, #0x10
               	mov	x4, sp
               	movi	d0, #0000000000000000
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	ldr	x17, [x9]
               	str	x17, [x4]
               	ldr	x17, [x9, #0x8]
               	str	x17, [x4, #0x8]
               	mov	x16, x4
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldr	s3, [x1]
               	fmul	s3, s3, s1
               	fcvt	d3, s3
               	fmadd	d0, d0, d2, d3
               	ldr	s3, [x1, #0xc]
               	fcvt	d3, s3
               	fadd	d0, d0, d3
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x0, sp, #0x20
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<sum_s2>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x40
               	add	x1, x29, #0x10
               	mov	x16, x2
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	mov	x3, #0xa                // =10
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x50]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s2, w16
               	add	x4, sp, #0x20
               	mov	x5, sp
               	movi	d0, #0000000000000000
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x20
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	ldr	x17, [x9]
               	str	x17, [x5]
               	ldr	x17, [x9, #0x8]
               	str	x17, [x5, #0x8]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x5, #0x10]
               	ldr	x17, [x9, #0x18]
               	str	x17, [x5, #0x18]
               	mov	x16, x5
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x20
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x4]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x4, #0x10]
               	ldr	s3, [x1, #0xc]
               	fmul	s3, s3, s2
               	fcvt	d3, s3
               	fmadd	d0, d0, d1, d3
               	ldrsw	x6, [x1, #0x14]
               	mul	x6, x6, x3
               	sxtw	x6, w6
               	scvtf	d3, x6
               	fadd	d0, d0, d3
               	ldr	s3, [x1]
               	fcvt	d3, s3
               	fadd	d0, d0, d3
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x0, sp, #0x40
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<sum_d3>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x18
               	add	x1, x29, #0x10
               	mov	x16, x2
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x50]
               	fmov	s2, #10.00000000
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s3, w16
               	mov	x3, sp
               	add	x4, sp, #0x38
               	movi	d0, #0000000000000000
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x30
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	ldr	x17, [x9]
               	str	x17, [x4]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x4, #0x8]
               	ldr	x17, [x9, #0x20]
               	str	x17, [x4, #0x10]
               	mov	x16, x4
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x18
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x3, #0x10]
               	ldr	s4, [x1]
               	fmul	s4, s4, s3
               	fcvt	d4, s4
               	fmadd	d0, d0, d1, d4
               	ldr	s4, [x1, #0xc]
               	fmul	s4, s4, s2
               	fcvt	d4, s4
               	fadd	d0, d0, d4
               	ldr	s4, [x1, #0x10]
               	fcvt	d4, s4
               	fadd	d0, d0, d4
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x0, sp, #0x18
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xf0
               	add	x7, sp, #0x50
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	str	q0, [sp, #0x50]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	str	q0, [sp, #0x60]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	str	q0, [sp, #0x70]
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x30]
               	str	d0, [sp, #0xc0]
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x38]
               	str	d0, [sp, #0xc8]
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x40]
               	str	d0, [sp, #0xd0]
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x48]
               	str	d0, [sp, #0xb0]
               	fmov	d0, #3.00000000
               	str	d0, [sp, #0xb8]
               	fmov	d1, #0.50000000
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d2, #0.50000000
               	fcmp	d0, d2
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	ldr	q0, [x7]
               	ldr	q1, [x7, #0x10]
               	bl	<addr>
               	fmov	d3, #0.50000000
               	fcmp	d0, d3
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0xc0]
               	ldr	d1, [sp, #0xc8]
               	ldr	d2, [sp, #0xd0]
               	bl	<addr>
               	fmov	d1, d0
               	fmov	d0, #0.50000000
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0xb0]
               	ldr	x1, [sp, #0xb8]
               	bl	<addr>
               	fmov	d1, #0.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	add	x0, sp, #0x90
               	add	x1, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	s0, [sp, #0x80]
               	fmov	s1, #1.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x8c]
               	fmov	s1, #2.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	str	q1, [sp, #0xa0]
               	fmov	s2, s0
               	fmov	s3, #1.00000000
               	fcmp	s2, s3
               	b.ne	<addr>
               	mov	s0, v0.s[3]
               	fmov	s2, #2.00000000
               	fcmp	s0, s2
               	b.ne	<addr>
               	smov	x0, v1.s[2]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	d0, [sp, #0xd8]
               	str	d1, [sp, #0xe0]
               	str	d2, [sp, #0xe8]
               	ldr	s0, [sp, #0xd8]
               	fmov	s1, #1.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [sp, #0xe0]
               	fmov	s1, #2.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [sp, #0xe8]
               	fmov	s1, #3.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x58]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x60]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x68]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	ldr	s1, [sp, #0xb4]
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s2, w16
               	fmul	s1, s1, s2
               	ldr	d2, [sp, #0xb8]
               	fmov	d3, #10.00000000
               	fcvt	d1, s1
               	fmadd	d1, d2, d3, d1
               	fadd	d0, d1, d0
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x70]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x50
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	ldr	q2, [x7]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x78]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	ldr	q0, [x7]
               	ldr	q1, [x7, #0x10]
               	ldr	q2, [x7]
               	ldr	q3, [x7, #0x10]
               	ldr	q4, [x7]
               	ldr	q5, [x7, #0x10]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x80]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xc0
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	x17, [x16, #0x10]
               	str	x17, [sp, #0x10]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp, #0x18]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x20]
               	ldr	x17, [x16, #0x10]
               	str	x17, [sp, #0x28]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp, #0x30]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x38]
               	ldr	x17, [x16, #0x10]
               	str	x17, [sp, #0x40]
               	ldr	d0, [x7]
               	ldr	d1, [x7, #0x8]
               	ldr	d2, [x7, #0x10]
               	ldr	d3, [x7]
               	ldr	d4, [x7, #0x8]
               	ldr	d5, [x7, #0x10]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x88]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
