
variadic_hfa_va_arg.aarch64:	file format elf64-littleaarch64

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

<sum_d2>:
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
               	add	x2, sp, #0x10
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
               	fmov	d1, #10.00000000
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d2, x16
               	mov	x3, sp
               	add	x4, sp, #0x30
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
               	str	x17, [x4]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x4, #0x8]
               	mov	x16, x4
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldr	d3, [x1]
               	fmul	d3, d3, d1
               	fmadd	d0, d0, d2, d3
               	ldr	d3, [x1, #0x8]
               	fadd	d0, d0, d3
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x0, sp, #0x10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<sum_f4>:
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
               	add	x2, sp, #0x10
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
               	ldr	d1, [x16, #0xf8]
               	fmov	s2, #10.00000000
               	mov	x16, #0x42c80000        // =1120403456
               	fmov	s3, w16
               	mov	x16, #0x447a0000        // =1148846080
               	fmov	s4, w16
               	mov	x3, sp
               	add	x4, sp, #0x30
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
               	add	x16, x16, #0x40
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	ldr	w17, [x9]
               	str	w17, [x4]
               	ldr	w17, [x9, #0x10]
               	str	w17, [x4, #0x4]
               	ldr	w17, [x9, #0x20]
               	str	w17, [x4, #0x8]
               	ldr	w17, [x9, #0x30]
               	str	w17, [x4, #0xc]
               	mov	x16, x4
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldr	s5, [x1]
               	fmul	s5, s5, s4
               	fcvt	d5, s5
               	fmadd	d0, d0, d1, d5
               	ldr	s5, [x1, #0x4]
               	fmul	s5, s5, s3
               	fcvt	d5, s5
               	fadd	d0, d0, d5
               	ldr	s5, [x1, #0x8]
               	fmul	s5, s5, s2
               	fcvt	d5, s5
               	fadd	d0, d0, d5
               	ldr	s5, [sp, #0xc]
               	fcvt	d5, s5
               	fadd	d0, d0, d5
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x0, sp, #0x10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<straddle>:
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
               	add	x0, sp, #0x18
               	add	x1, x29, #0x10
               	mov	x16, x0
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
               	add	x2, sp, #0x18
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
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	d0, [x0]
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x100]
               	fmov	d2, #10.00000000
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d3, x16
               	mov	x3, sp
               	add	x4, sp, #0x38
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
               	ldr	d4, [x1]
               	fmul	d4, d4, d3
               	fmadd	d0, d0, d1, d4
               	ldr	d4, [x1, #0x8]
               	fmadd	d0, d4, d2, d0
               	ldr	d4, [x1, #0x10]
               	fadd	d0, d0, d4
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	fmov	d1, #10.00000000
               	add	x0, sp, #0x18
               	mov	x17, x0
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
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	d2, [x0]
               	fmadd	d0, d0, d1, d2
               	add	x0, sp, #0x18
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<last_ld>:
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
               	mov	x1, sp
               	stp	xzr, xzr, [x1]
               	add	x2, sp, #0x20
               	add	x0, x29, #0x10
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
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x10
               	ldrsw	x4, [x29, #0x10]
               	cmp	w0, w4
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
               	str	x17, [x3]
               	ldr	x17, [x9, #0x8]
               	str	x17, [x3, #0x8]
               	mov	x16, x3
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x4, x16
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	add	x0, x0, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w0, w4
               	b.lt	<addr>
               	add	x0, sp, #0x20
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<mixed>:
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
               	sub	sp, sp, #0x30
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x8
               	add	x2, x29, #0x10
               	mov	x16, x1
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
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d1, x16
               	mov	x4, sp
               	add	x5, sp, #0x28
               	movi	d0, #0000000000000000
               	ldrsw	x2, [x29, #0x10]
               	cmp	w0, w2
               	b.ge	<addr>
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x8
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldrsw	x6, [x2]
               	mov	x17, x1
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
               	str	x17, [x5]
               	mov	x16, x5
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldr	x16, [x2]
               	str	x16, [x4]
               	mul	x6, x6, x3
               	sxtw	x6, w6
               	scvtf	d2, x6
               	fmadd	d0, d0, d1, d2
               	ldr	d2, [x2]
               	fadd	d0, d0, d2
               	add	x0, x0, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w0, w2
               	b.lt	<addr>
               	add	x0, sp, #0x8
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<twice>:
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
               	sub	sp, sp, #0x70
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x10
               	add	x2, x29, #0x10
               	mov	x16, x1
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
               	add	x2, sp, #0x30
               	add	x1, sp, #0x10
               	str	x9, [sp, #-0x10]!
               	ldr	x9, [x1]
               	str	x9, [x2]
               	ldr	x9, [x1, #0x8]
               	str	x9, [x2, #0x8]
               	ldr	x9, [x1, #0x10]
               	str	x9, [x2, #0x10]
               	ldr	x9, [x1, #0x18]
               	str	x9, [x2, #0x18]
               	ldr	x9, [sp], #0x10
               	fmov	d1, #10.00000000
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d2, x16
               	mov	x3, sp
               	add	x4, sp, #0x10
               	add	x5, sp, #0x50
               	movi	d0, #0000000000000000
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.ge	<addr>
               	mov	x17, x4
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
               	ldr	x17, [x9, #0x10]
               	str	x17, [x5, #0x8]
               	mov	x16, x5
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldr	d3, [x1]
               	fmul	d3, d3, d1
               	fmadd	d0, d0, d2, d3
               	ldr	d3, [x1, #0x8]
               	fadd	d0, d0, d3
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	fmov	d2, #10.00000000
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d3, x16
               	mov	x3, sp
               	add	x4, sp, #0x60
               	movi	d1, #0000000000000000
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
               	str	x17, [x4]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x4, #0x8]
               	mov	x16, x4
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldr	d4, [x1]
               	fmul	d4, d4, d2
               	fmadd	d1, d1, d3, d4
               	ldr	d4, [x1, #0x8]
               	fadd	d1, d1, d4
               	add	x0, x0, #0x1
               	ldrsw	x1, [x29, #0x10]
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x0, sp, #0x30
               	add	x0, sp, #0x10
               	fmov	d2, #-1.00000000
               	fcmp	d0, d1
               	fcsel	d0, d0, d2, eq
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x110
               	add	x7, sp, #0x78
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	add	x0, sp, #0x88
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x98
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xa8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xb8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xd0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xe8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x100
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x0, sp, #0x70
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [x7]
               	ldr	d1, [x7, #0x8]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	fmov	d1, #12.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x78
               	add	x0, sp, #0x88
               	ldr	d0, [x7]
               	ldr	d1, [x7, #0x8]
               	ldr	d2, [x0]
               	ldr	d3, [x0, #0x8]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x108]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x78
               	add	x0, sp, #0x88
               	add	x1, sp, #0x98
               	add	x2, sp, #0xa8
               	add	x3, sp, #0xb8
               	mov	x16, x3
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	d0, [x7]
               	ldr	d1, [x7, #0x8]
               	ldr	d2, [x0]
               	ldr	d3, [x0, #0x8]
               	ldr	d4, [x1]
               	ldr	d5, [x1, #0x8]
               	ldr	d6, [x2]
               	ldr	d7, [x2, #0x8]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x110]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xd0
               	ldr	s0, [x7]
               	ldr	s1, [x7, #0x4]
               	ldr	s2, [x7, #0x8]
               	ldr	s3, [x7, #0xc]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x108]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xd0
               	add	x0, sp, #0xe8
               	add	x1, sp, #0x100
               	mov	x16, x1
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	s0, [x7]
               	ldr	s1, [x7, #0x4]
               	ldr	s2, [x7, #0x8]
               	ldr	s3, [x7, #0xc]
               	ldr	s4, [x0]
               	ldr	s5, [x0, #0x4]
               	ldr	s6, [x0, #0x8]
               	ldr	s7, [x0, #0xc]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x118]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xc8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x7, #0x10]
               	add	x0, sp, #0xe0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0xf8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	fmov	d0, #0.50000000
               	fmov	d1, #2.00000000
               	str	d1, [sp, #0x18]
               	mov	x16, x1
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	x17, [x16, #0x10]
               	str	x17, [sp, #0x10]
               	ldr	d1, [x7]
               	ldr	d2, [x7, #0x8]
               	ldr	d3, [x7, #0x10]
               	ldr	d4, [x0]
               	ldr	d5, [x0, #0x8]
               	ldr	d6, [x0, #0x10]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x120]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0xd00000000000     // =228698418577408
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	mov	x16, x0
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	ldr	q2, [x7]
               	ldr	q3, [x7]
               	ldr	q4, [x7]
               	ldr	q5, [x7]
               	ldr	q6, [x7]
               	ldr	q7, [x7]
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	mov	x1, #0xd00000000000     // =228698418577408
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x68
               	add	x0, sp, #0x70
               	ldr	d0, [x7]
               	ldr	d1, [x0]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x128]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x78
               	add	x0, sp, #0x88
               	add	x1, sp, #0x98
               	add	x2, sp, #0xa8
               	add	x3, sp, #0xb8
               	mov	x16, x3
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	d0, [x7]
               	ldr	d1, [x7, #0x8]
               	ldr	d2, [x0]
               	ldr	d3, [x0, #0x8]
               	ldr	d4, [x1]
               	ldr	d5, [x1, #0x8]
               	ldr	d6, [x2]
               	ldr	d7, [x2, #0x8]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x110]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
