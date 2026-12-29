
over_aligned_stack_arguments.aarch64:	file format elf64-littleaarch64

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

<ninth>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	ldr	x1, [x29, #0x10]
               	mov	x2, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	movi	d1, #0000000000000000
               	ldr	s2, [x1]
               	fadd	s2, s1, s2
               	fmov	s1, #2.00000000
               	ldr	s3, [x1, #0x4]
               	fmadd	s2, s2, s1, s3
               	ldr	s3, [x1, #0x8]
               	fmadd	s2, s2, s1, s3
               	ldr	s3, [x1, #0xc]
               	fmadd	s2, s2, s1, s3
               	ldr	s3, [x1, #0x10]
               	fmadd	s2, s2, s1, s3
               	ldr	s3, [x1, #0x14]
               	fmadd	s2, s2, s1, s3
               	ldr	s3, [x1, #0x18]
               	fmadd	s2, s2, s1, s3
               	ldr	s3, [sp, #0x1c]
               	fmadd	s1, s2, s1, s3
               	ldr	s2, [x0]
               	fadd	s1, s1, s2
               	ldr	s2, [x7, #0x1c]
               	fadd	s1, s1, s2
               	fcvt	s0, d0
               	fadd	s0, s1, s0
               	and	x0, x1, #0xf
               	mov	x17, #0x3e8             // =1000
               	mul	x0, x0, x17
               	scvtf	s1, x0
               	fadd	s0, s0, s1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<first>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffe0
               	mov	x2, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x3, x4, [x0]
               	ldp	x5, x0, [x0, #0x10]
               	mov	x6, #0xa                // =10
               	madd	x3, x3, x6, x4
               	mov	x4, #0xa                // =10
               	madd	x3, x3, x4, x5
               	mov	x4, #0xa                // =10
               	madd	x0, x3, x4, x0
               	mov	x3, #0xa                // =10
               	madd	x0, x0, x3, x1
               	and	x1, x2, #0x1f
               	mov	x2, #0x86a0             // =34464
               	movk	x2, #0x1, lsl #16
               	madd	x0, x1, x2, x0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<between>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffc0
               	add	x8, sp, #0x40
               	ldp	x16, x17, [x7]
               	stp	x16, x17, [x8]
               	ldp	x16, x17, [x7, #0x10]
               	stp	x16, x17, [x8, #0x10]
               	mov	x7, sp
               	ldr	x9, [x29, #0x18]
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x7]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x7, #0x10]
               	ldp	x16, x17, [x9, #0x20]
               	stp	x16, x17, [x7, #0x20]
               	ldp	x16, x17, [x9, #0x30]
               	stp	x16, x17, [x7, #0x30]
               	add	x9, sp, #0x60
               	ldr	x10, [x29, #0x20]
               	ldp	x16, x17, [x10]
               	stp	x16, x17, [x9]
               	ldp	x16, x17, [x10, #0x10]
               	stp	x16, x17, [x9, #0x10]
               	ldp	x16, x17, [x10, #0x20]
               	stp	x16, x17, [x9, #0x20]
               	ldp	x16, x17, [x10, #0x30]
               	stp	x16, x17, [x9, #0x30]
               	ldp	x16, x17, [x10, #0x40]
               	stp	x16, x17, [x9, #0x40]
               	ldp	x16, x17, [x10, #0x50]
               	stp	x16, x17, [x9, #0x50]
               	and	x8, x8, #0x1f
               	and	x7, x7, #0x3f
               	add	x7, x8, x7
               	and	x8, x9, #0x1f
               	add	x7, x7, x8
               	cmp	x0, #0x1
               	cset	x0, ne
               	add	x0, x7, x0
               	cmp	x1, #0x2
               	cset	x1, ne
               	add	x0, x0, x1
               	cmp	x2, #0x3
               	cset	x1, ne
               	add	x0, x0, x1
               	cmp	x3, #0x4
               	cset	x1, ne
               	add	x0, x0, x1
               	cmp	x4, #0x5
               	cset	x1, ne
               	add	x0, x0, x1
               	cmp	x5, #0x6
               	cset	x1, ne
               	add	x0, x0, x1
               	cbz	x0, <addr>
               	neg	x0, x0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x3c]
               	ldrsw	x0, [sp]
               	add	x2, x0, #0xf
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsh	x2, [sp, #0xa6]
               	ldrb	w1, [sp, #0x60]
               	mov	x17, #0x13              // =19
               	mul	x3, x1, x17
               	cmp	w2, w3
               	b.eq	<addr>
               	mov	x0, #-0x64              // =-100
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x2, x3, [sp, #0x40]
               	ldp	x4, x5, [sp, #0x50]
               	mov	x7, #0xa                // =10
               	madd	x2, x2, x7, x3
               	mov	x3, #0xa                // =10
               	madd	x2, x2, x3, x4
               	mov	x3, #0xa                // =10
               	madd	x2, x2, x3, x5
               	and	x3, x6, #0xff
               	add	x2, x2, x3
               	ldrsw	x3, [x29, #0x10]
               	add	x3, x3, x3, lsl #2
               	lsl	x3, x3, #1
               	add	x2, x2, w3, sxtw
               	mov	x17, #0x64              // =100
               	mul	x0, x0, x17
               	add	x0, x2, w0, sxtw
               	mov	x2, #0x3e8              // =1000
               	madd	x0, x1, x2, x0
               	ldrsh	x1, [x29, #0x28]
               	mov	x2, #0x2710             // =10000
               	madd	x0, x1, x2, x0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<unnamed>:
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
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x40
               	add	x2, x29, #0x10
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
               	mov	x6, #0x7                // =7
               	mov	x3, #0xa                // =10
               	movi	d1, #0000000000000000
               	fmov	s0, #2.00000000
               	add	x7, sp, #0x20
               	mov	x5, sp
               	add	x0, sp, #0x40
               	mov	x4, x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w1, w2
               	b.ge	<addr>
               	mov	x17, x0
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
               	ldr	x16, [x16]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldp	x8, x9, [x2]
               	ldp	x10, x11, [x2, #0x10]
               	mov	x17, x0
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
               	ldrsw	x12, [x2]
               	mov	x17, x0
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
               	ldr	x16, [x16]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x5]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x5, #0x10]
               	mov	x17, x0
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
               	ldr	x16, [x16]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldr	w13, [x2]
               	ldr	w14, [x2, #0x3c]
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
               	mov	x2, x16
               	ldr	d2, [x2]
               	mov	x17, x0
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
               	ldr	x16, [x16]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldrb	w15, [x2]
               	ldrh	w2, [x2, #0x46]
               	madd	x8, x8, x3, x9
               	madd	x8, x8, x3, x10
               	madd	x8, x8, x3, x11
               	madd	x4, x4, x6, x8
               	add	x4, x4, x12
               	ldp	x16, x17, [x5]
               	stp	x16, x17, [x7]
               	ldp	x16, x17, [x5, #0x10]
               	stp	x16, x17, [x7, #0x10]
               	ldr	s3, [sp]
               	fadd	s3, s1, s3
               	ldr	s4, [sp, #0x4]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x8]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0xc]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x10]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x14]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x18]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x1c]
               	fmadd	s3, s3, s0, s4
               	fcvtzs	x8, s3
               	add	x4, x4, x8
               	sxtw	x8, w13
               	add	x4, x4, x8
               	sxtw	x8, w14
               	add	x4, x4, x8
               	fcvtzs	x8, d2
               	add	x4, x4, x8
               	add	x4, x4, x15
               	sxth	x2, w2
               	add	x4, x4, x2
               	add	x1, x1, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w1, w2
               	b.lt	<addr>
               	mov	x0, #0xa                // =10
               	add	x1, sp, #0x40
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
               	mov	x1, x16
               	ldrsw	x1, [x1]
               	madd	x0, x4, x0, x1
               	add	x1, sp, #0x40
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<deeper>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x20, [sp]
               	sub	sp, sp, #0x60
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffe0
               	sxtw	x20, w0
               	mov	x2, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x0, x29, #0x18
               	add	x0, x0, x20
               	strb	w20, [x0]
               	cbz	w20, <addr>
               	sub	x0, x20, #0x1
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	bl	<addr>
               	sub	x1, x29, #0x18
               	add	x1, x1, x20
               	ldrb	w1, [x1]
               	add	x0, x0, x1
               	sub	sp, x29, #0x30
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	sub	sp, x29, #0x30
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<after_alloca>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	stp	x21, x22, [sp]
               	stp	x23, x20, [sp, #0x10]
               	sub	sp, sp, #0x60
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffe0
               	mov	x20, sp
               	sxtw	x22, w0
               	add	x0, x20, #0x0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x17, x22, #0xf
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
               	mov	x1, #0x0                // =0
               	cmp	w22, #0x20
               	b.lt	<addr>
               	and	x1, x22, #0xfffffffffffffff0
               	mov	x2, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	str	q0, [x21, x2]
               	add	v0.16b, v0.16b, v1.16b
               	add	x2, x2, #0x10
               	cmp	x2, x1
               	b.ne	<addr>
               	cmp	w1, w22
               	b.ge	<addr>
               	strb	w1, [x21, x1]
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x2, x20, #0x0
               	sub	x0, x22, #0x1
               	ldrb	w1, [x21, w0, sxtw]
               	add	x0, x20, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	mov	x23, x0
               	add	x0, x22, #0x9
               	sxtw	x0, w0
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x1, sp
               	sub	x1, x1, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x1
               	mov	x0, #0x3                // =3
               	strb	w0, [x1]
               	mov	x2, #0x4                // =4
               	mov	x3, #0x5                // =5
               	mov	x4, #0x6                // =6
               	ldrb	w1, [x21]
               	stp	x0, x2, [x20, #0x40]
               	stp	x3, x4, [x20, #0x50]
               	add	x0, x20, #0x40
               	bl	<addr>
               	mov	x1, #0xa                // =10
               	madd	x0, x23, x1, x0
               	sub	sp, x29, #0x30
               	ldp	x23, x20, [sp, #0x10]
               	ldp	x21, x22, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<last>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffe0
               	sxtw	x0, w0
               	mov	x8, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x8]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x8, #0x10]
               	add	x9, sp, #0x20
               	ldr	x1, [x29, #0x10]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x9]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x9, #0x10]
               	ldp	x10, x11, [sp]
               	ldp	x12, x13, [sp, #0x10]
               	mov	x14, #0xa               // =10
               	madd	x10, x10, x14, x11
               	mov	x11, #0xa               // =10
               	madd	x10, x10, x11, x12
               	mov	x11, #0xa               // =10
               	madd	x10, x10, x11, x13
               	mov	x11, #0x2710            // =10000
               	ldp	x12, x13, [x1]
               	ldp	x14, x1, [x1, #0x10]
               	mov	x15, #0xa               // =10
               	madd	x12, x12, x15, x13
               	mov	x13, #0xa               // =10
               	madd	x12, x12, x13, x14
               	mov	x13, #0xa               // =10
               	madd	x1, x12, x13, x1
               	madd	x1, x10, x11, x1
               	add	x0, x1, x0
               	add	x0, x0, x2
               	add	x0, x0, x3
               	add	x0, x0, x4
               	add	x0, x0, x5
               	add	x0, x0, x6
               	add	x0, x0, x7
               	and	x1, x8, #0x1f
               	and	x2, x9, #0x1f
               	add	x1, x1, x2
               	mov	x17, #0xe100            // =57600
               	movk	x17, #0x5f5, lsl #16
               	mul	x1, x1, x17
               	add	x0, x0, w1, sxtw
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<tail>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffe0
               	mov	x8, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x8]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x8, #0x10]
               	add	x9, sp, #0x20
               	ldr	x1, [x29, #0x10]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x9]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x9, #0x10]
               	ldr	x1, [sp]
               	add	x1, x1, #0x1
               	str	x1, [sp]
               	cbz	w0, <addr>
               	sub	x0, x0, #0x1
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x9, sp, #0x60
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x9]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x9, #0x10]
               	sub	sp, sp, #0x10
               	str	x9, [sp]
               	bl	<addr>
               	add	sp, sp, #0x10
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x80
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x8, sp, #0xa0
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x8]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x8, #0x10]
               	sub	sp, sp, #0x10
               	str	x8, [sp]
               	bl	<addr>
               	add	sp, sp, #0x10
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	str	d8, [sp]
               	sub	sp, sp, #0x900
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffc0
               	fmov	s2, #1.00000000
               	fmov	s0, #2.00000000
               	fmov	s3, #3.00000000
               	fmov	s4, #4.00000000
               	fmov	s5, #5.00000000
               	fmov	s6, #6.00000000
               	fmov	s7, #7.00000000
               	fmov	s1, #8.00000000
               	add	x9, sp, #0x640
               	str	s2, [sp, #0x640]
               	str	s0, [sp, #0x644]
               	str	s3, [sp, #0x648]
               	str	s4, [sp, #0x64c]
               	str	s5, [sp, #0x650]
               	str	s6, [sp, #0x654]
               	str	s7, [sp, #0x658]
               	str	s1, [sp, #0x65c]
               	fmov	s19, #9.00000000
               	fmov	s20, #10.00000000
               	mov	x8, sp
               	stp	s3, s4, [sp]
               	stp	s5, s6, [sp, #0x8]
               	stp	s7, s1, [sp, #0x10]
               	stp	s19, s20, [sp, #0x18]
               	add	x0, sp, #0x5e0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	movi	d3, #0000000000000000
               	ldr	s4, [sp]
               	fadd	s3, s3, s4
               	ldr	s4, [sp, #0x4]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x8]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0xc]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x10]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x14]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x18]
               	fmadd	s3, s3, s0, s4
               	ldr	s4, [sp, #0x1c]
               	fmadd	s3, s3, s0, s4
               	fadd	s2, s3, s2
               	fadd	s1, s2, s1
               	fadd	s8, s1, s0
               	fmov	d0, #2.00000000
               	add	x0, sp, #0x660
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x680
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, sp, #0x6a0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x3, sp, #0x6c0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x4, sp, #0x6e0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x4]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x4, #0x10]
               	add	x5, sp, #0x700
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x5]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x5, #0x10]
               	add	x6, sp, #0x720
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x6]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x6, #0x10]
               	add	x7, sp, #0x740
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x7]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x7, #0x10]
               	add	x9, sp, #0x760
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x9]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x9, #0x10]
               	sub	sp, sp, #0x10
               	str	x9, [sp]
               	bl	<addr>
               	add	sp, sp, #0x10
               	fcmp	s0, s8
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	sub	x17, x29, #0x140
               	str	x0, [x17]
               	add	x9, sp, #0x640
               	mov	x8, sp
               	fmov	d0, #2.00000000
               	sub	x16, x29, #0x140
               	ldr	x10, [x16]
               	add	x0, sp, #0x780
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x7a0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, sp, #0x7c0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x3, sp, #0x7e0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x4, sp, #0x800
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x4]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x4, #0x10]
               	add	x5, sp, #0x820
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x5]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x5, #0x10]
               	add	x6, sp, #0x840
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x6]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x6, #0x10]
               	add	x7, sp, #0x860
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x7]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x7, #0x10]
               	add	x9, sp, #0x880
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x9]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x9, #0x10]
               	sub	sp, sp, #0x10
               	str	x9, [sp]
               	blr	x10
               	add	sp, sp, #0x10
               	fcmp	s0, s8
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	stp	x0, x1, [sp, #0x1c0]
               	mov	x0, #0x3                // =3
               	mov	x1, #0x4                // =4
               	stp	x0, x1, [sp, #0x1d0]
               	add	x0, sp, #0x1c0
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	mov	x17, #0x3039            // =12345
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x1e0]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x1e8]
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0x1f0]
               	mov	x0, #0x4                // =4
               	str	x0, [sp, #0x1f8]
               	add	x0, sp, #0x1e0
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	mov	x17, #0x3038            // =12344
               	sub	x1, x0, x17
               	str	x1, [sp, #0x200]
               	mov	x17, #-0x3037           // =-12343
               	add	x1, x0, x17
               	str	x1, [sp, #0x208]
               	mov	x17, #-0x3036           // =-12342
               	add	x1, x0, x17
               	str	x1, [sp, #0x210]
               	mov	x17, #-0x3035           // =-12341
               	add	x0, x0, x17
               	str	x0, [sp, #0x218]
               	add	x0, sp, #0x200
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	mov	x17, #0x3039            // =12345
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x5, #0x1                // =1
               	mov	x6, #0x2                // =2
               	mov	x7, #0x3                // =3
               	mov	x8, #0x4                // =4
               	mov	x0, #0x8                // =8
               	movk	x0, #0x9, lsl #32
               	str	x0, [sp]
               	mov	x0, #0xa                // =10
               	movk	x0, #0xb, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x10]
               	mov	x0, #0xe                // =14
               	movk	x0, #0xf, lsl #32
               	str	x0, [sp, #0x18]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x11, lsl #32
               	str	x0, [sp, #0x20]
               	mov	x0, #0x12               // =18
               	movk	x0, #0x13, lsl #32
               	str	x0, [sp, #0x28]
               	mov	x0, #0x14               // =20
               	movk	x0, #0x15, lsl #32
               	str	x0, [sp, #0x30]
               	mov	x0, #0x16               // =22
               	movk	x0, #0x17, lsl #32
               	str	x0, [sp, #0x38]
               	mov	x9, sp
               	add	x2, sp, #0x5e0
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	mov	x0, #0x3                // =3
               	strb	w0, [sp, #0x5e0]
               	mov	x0, #0x10               // =16
               	add	x3, x2, #0x20
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x10]
               	movi	v1.8h, #0x8
               	movi	v2.8h, #0x3
               	mul	v3.8h, v0.8h, v2.8h
               	str	q3, [x3, x1]
               	add	v0.8h, v0.8h, v1.8h
               	add	x1, x1, #0x10
               	cmp	x1, #0x20
               	b.ne	<addr>
               	cmp	w0, #0x14
               	b.ge	<addr>
               	add	x1, x2, #0x20
               	add	x3, x0, x0, lsl #1
               	strh	w3, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	ldr	x1, [sp, #0x5e0]
               	ldr	x2, [sp, #0x5e8]
               	ldr	x3, [sp, #0x5f0]
               	ldr	x4, [sp, #0x5f8]
               	ldr	x10, [sp, #0x600]
               	ldr	x11, [sp, #0x608]
               	ldr	x12, [sp, #0x610]
               	ldr	x13, [sp, #0x618]
               	ldr	x14, [sp, #0x620]
               	ldr	x15, [sp, #0x628]
               	ldr	x17, [sp, #0x630]
               	sub	x16, x29, #0x148
               	str	x17, [x16]
               	ldr	x17, [sp, #0x638]
               	sub	x16, x29, #0x150
               	str	x17, [x16]
               	str	x5, [sp, #0x220]
               	str	x6, [sp, #0x228]
               	str	x7, [sp, #0x230]
               	str	x8, [sp, #0x238]
               	add	x0, sp, #0x40
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x9, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x9, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	str	x1, [sp, #0x240]
               	str	x2, [sp, #0x248]
               	str	x3, [sp, #0x250]
               	str	x4, [sp, #0x258]
               	str	x10, [sp, #0x260]
               	str	x11, [sp, #0x268]
               	str	x12, [sp, #0x270]
               	str	x13, [sp, #0x278]
               	str	x14, [sp, #0x280]
               	str	x15, [sp, #0x288]
               	sub	x16, x29, #0x148
               	ldr	x16, [x16]
               	str	x16, [sp, #0x290]
               	sub	x16, x29, #0x150
               	ldr	x16, [x16]
               	str	x16, [sp, #0x298]
               	sub	sp, sp, #0x20
               	mov	x16, #0x9               // =9
               	str	x16, [sp]
               	str	x0, [sp, #0x8]
               	add	x16, sp, #0x260
               	str	x16, [sp, #0x10]
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x18]
               	mov	x0, x5
               	mov	x3, x8
               	mov	x2, x7
               	mov	x1, x6
               	mov	x4, #0x5                // =5
               	mov	x5, #0x6                // =6
               	mov	x6, #0x7                // =7
               	add	x7, sp, #0x240
               	bl	<addr>
               	add	sp, sp, #0x20
               	mov	x17, #0x622b            // =25131
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	sub	x17, x29, #0x138
               	str	x0, [x17]
               	mov	x3, #0x1                // =1
               	mov	x4, #0x2                // =2
               	mov	x5, #0x3                // =3
               	mov	x6, #0x4                // =4
               	mov	x0, #0x8                // =8
               	movk	x0, #0x9, lsl #32
               	mov	x1, #0xa                // =10
               	movk	x1, #0xb, lsl #32
               	stp	x0, x1, [sp]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	mov	x1, #0xe                // =14
               	movk	x1, #0xf, lsl #32
               	stp	x0, x1, [sp, #0x10]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x11, lsl #32
               	mov	x1, #0x12               // =18
               	movk	x1, #0x13, lsl #32
               	stp	x0, x1, [sp, #0x20]
               	mov	x0, #0x14               // =20
               	movk	x0, #0x15, lsl #32
               	mov	x1, #0x16               // =22
               	movk	x1, #0x17, lsl #32
               	stp	x0, x1, [sp, #0x30]
               	mov	x9, sp
               	add	x2, sp, #0x5e0
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	mov	x0, #0x3                // =3
               	strb	w0, [sp, #0x5e0]
               	mov	x0, #0x10               // =16
               	add	x7, x2, #0x20
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x10]
               	movi	v1.8h, #0x8
               	movi	v2.8h, #0x3
               	mul	v3.8h, v0.8h, v2.8h
               	str	q3, [x7, x1]
               	add	v0.8h, v0.8h, v1.8h
               	add	x1, x1, #0x10
               	cmp	x1, #0x20
               	b.ne	<addr>
               	cmp	w0, #0x14
               	b.ge	<addr>
               	add	x1, x2, #0x20
               	add	x7, x0, x0, lsl #1
               	strh	w7, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	ldr	x0, [sp, #0x5e0]
               	ldr	x1, [sp, #0x5e8]
               	ldr	x2, [sp, #0x5f0]
               	ldr	x7, [sp, #0x5f8]
               	ldr	x8, [sp, #0x600]
               	ldr	x10, [sp, #0x608]
               	ldr	x11, [sp, #0x610]
               	ldr	x12, [sp, #0x618]
               	ldr	x13, [sp, #0x620]
               	ldr	x14, [sp, #0x628]
               	ldr	x15, [sp, #0x630]
               	ldr	x17, [sp, #0x638]
               	sub	x16, x29, #0x148
               	str	x17, [x16]
               	sub	x16, x29, #0x138
               	ldr	x17, [x16]
               	sub	x16, x29, #0x150
               	str	x17, [x16]
               	str	x3, [sp, #0x2a0]
               	str	x4, [sp, #0x2a8]
               	str	x5, [sp, #0x2b0]
               	str	x6, [sp, #0x2b8]
               	add	x16, sp, #0x80
               	sub	x17, x29, #0x158
               	str	x16, [x17]
               	ldr	x17, [x9]
               	str	x17, [x16]
               	ldr	x17, [x9, #0x8]
               	str	x17, [x16, #0x8]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x16, #0x10]
               	ldr	x17, [x9, #0x18]
               	str	x17, [x16, #0x18]
               	ldr	x17, [x9, #0x20]
               	str	x17, [x16, #0x20]
               	ldr	x17, [x9, #0x28]
               	str	x17, [x16, #0x28]
               	ldr	x17, [x9, #0x30]
               	str	x17, [x16, #0x30]
               	ldr	x17, [x9, #0x38]
               	str	x17, [x16, #0x38]
               	str	x0, [sp, #0x2c0]
               	str	x1, [sp, #0x2c8]
               	str	x2, [sp, #0x2d0]
               	str	x7, [sp, #0x2d8]
               	str	x8, [sp, #0x2e0]
               	str	x10, [sp, #0x2e8]
               	str	x11, [sp, #0x2f0]
               	str	x12, [sp, #0x2f8]
               	str	x13, [sp, #0x300]
               	str	x14, [sp, #0x308]
               	str	x15, [sp, #0x310]
               	sub	x16, x29, #0x148
               	ldr	x16, [x16]
               	str	x16, [sp, #0x318]
               	sub	x16, x29, #0x150
               	ldr	x16, [x16]
               	mov	x9, x16
               	sub	sp, sp, #0x20
               	mov	x16, #0x9               // =9
               	str	x16, [sp]
               	add	x16, sp, #0xa0
               	str	x16, [sp, #0x8]
               	add	x16, sp, #0x2e0
               	str	x16, [sp, #0x10]
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x18]
               	mov	x0, x3
               	mov	x3, x6
               	mov	x2, x5
               	mov	x1, x4
               	mov	x4, #0x5                // =5
               	mov	x5, #0x6                // =6
               	mov	x6, #0x7                // =7
               	add	x7, sp, #0x2c0
               	blr	x9
               	add	sp, sp, #0x20
               	mov	x17, #0x622b            // =25131
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x4, sp, #0x640
               	add	x0, sp, #0x5e0
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x4, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	movi	d0, #0000000000000000
               	ldr	s1, [sp, #0x640]
               	fadd	s1, s0, s1
               	fmov	s0, #2.00000000
               	ldr	s2, [sp, #0x644]
               	fmadd	s1, s1, s0, s2
               	ldr	s2, [sp, #0x648]
               	fmadd	s1, s1, s0, s2
               	ldr	s2, [sp, #0x64c]
               	fmadd	s1, s1, s0, s2
               	ldr	s2, [sp, #0x650]
               	fmadd	s1, s1, s0, s2
               	ldr	s2, [sp, #0x654]
               	fmadd	s1, s1, s0, s2
               	ldr	s2, [sp, #0x658]
               	fmadd	s1, s1, s0, s2
               	ldr	s2, [sp, #0x65c]
               	fmadd	s0, s1, s0, s2
               	fcvtzs	x0, s0
               	add	x16, x0, #0x540
               	sub	x17, x29, #0x148
               	str	x16, [x17]
               	mov	x5, #0x1                // =1
               	mov	x7, #0x2                // =2
               	mov	x8, #0x3                // =3
               	mov	x9, #0x4                // =4
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #32
               	str	x0, [sp]
               	mov	x0, #0x4                // =4
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0x6                // =6
               	movk	x0, #0x7, lsl #32
               	str	x0, [sp, #0x10]
               	mov	x0, #0x8                // =8
               	movk	x0, #0x9, lsl #32
               	str	x0, [sp, #0x18]
               	mov	x0, #0xa                // =10
               	movk	x0, #0xb, lsl #32
               	str	x0, [sp, #0x20]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x28]
               	mov	x0, #0xe                // =14
               	movk	x0, #0xf, lsl #32
               	str	x0, [sp, #0x30]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x11, lsl #32
               	str	x0, [sp, #0x38]
               	mov	x10, sp
               	fmov	d3, #6.00000000
               	add	x2, sp, #0x5e0
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	mov	x0, #0x4                // =4
               	strb	w0, [sp, #0x5e0]
               	mov	x0, #0x10               // =16
               	add	x3, x2, #0x20
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x10]
               	movi	v1.8h, #0x8
               	shl	v2.8h, v0.8h, #0x2
               	str	q2, [x3, x1]
               	add	v0.8h, v0.8h, v1.8h
               	add	x1, x1, #0x10
               	cmp	x1, #0x20
               	b.ne	<addr>
               	cmp	w0, #0x14
               	b.ge	<addr>
               	add	x1, x2, #0x20
               	lsl	x3, x0, #2
               	strh	w3, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	ldr	x0, [sp, #0x5e0]
               	ldr	x1, [sp, #0x5e8]
               	ldr	x2, [sp, #0x5f0]
               	ldr	x6, [sp, #0x5f8]
               	ldr	x11, [sp, #0x600]
               	ldr	x12, [sp, #0x608]
               	ldr	x13, [sp, #0x610]
               	ldr	x14, [sp, #0x618]
               	ldr	x15, [sp, #0x620]
               	ldr	x17, [sp, #0x628]
               	sub	x16, x29, #0x150
               	str	x17, [x16]
               	ldr	x17, [sp, #0x630]
               	sub	x16, x29, #0x158
               	str	x17, [x16]
               	ldr	x17, [sp, #0x638]
               	sub	x16, x29, #0x160
               	str	x17, [x16]
               	str	x5, [sp, #0x320]
               	str	x7, [sp, #0x328]
               	str	x8, [sp, #0x330]
               	str	x9, [sp, #0x338]
               	add	x3, sp, #0x8a0
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x4, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x4, sp, #0xc0
               	ldp	x16, x17, [x10]
               	stp	x16, x17, [x4]
               	ldp	x16, x17, [x10, #0x10]
               	stp	x16, x17, [x4, #0x10]
               	ldp	x16, x17, [x10, #0x20]
               	stp	x16, x17, [x4, #0x20]
               	ldp	x16, x17, [x10, #0x30]
               	stp	x16, x17, [x4, #0x30]
               	str	x0, [sp, #0x340]
               	str	x1, [sp, #0x348]
               	str	x2, [sp, #0x350]
               	str	x6, [sp, #0x358]
               	str	x11, [sp, #0x360]
               	str	x12, [sp, #0x368]
               	str	x13, [sp, #0x370]
               	str	x14, [sp, #0x378]
               	str	x15, [sp, #0x380]
               	sub	x16, x29, #0x150
               	ldr	x16, [x16]
               	str	x16, [sp, #0x388]
               	sub	x16, x29, #0x158
               	ldr	x16, [x16]
               	str	x16, [sp, #0x390]
               	sub	x16, x29, #0x160
               	ldr	x16, [x16]
               	str	x16, [sp, #0x398]
               	fmov	d0, d3
               	mov	x0, x5
               	add	x1, sp, #0x320
               	mov	x2, #0x5                // =5
               	add	x5, sp, #0x340
               	mov	x6, #0x9                // =9
               	bl	<addr>
               	sub	x16, x29, #0x148
               	ldr	x16, [x16]
               	add	x1, x16, x16, lsl #2
               	lsl	x1, x1, #1
               	add	x1, x1, #0x9
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	stur	x0, [x29, #-0x10]
               	mov	x3, #0x2                // =2
               	mov	x6, #0x1                // =1
               	mov	x7, #0x3                // =3
               	mov	x8, #0x4                // =4
               	add	x9, sp, #0x640
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #32
               	str	x0, [sp, #0x100]
               	mov	x0, #0x4                // =4
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x108]
               	mov	x0, #0x6                // =6
               	movk	x0, #0x7, lsl #32
               	str	x0, [sp, #0x110]
               	mov	x0, #0x8                // =8
               	movk	x0, #0x9, lsl #32
               	str	x0, [sp, #0x118]
               	mov	x0, #0xa                // =10
               	movk	x0, #0xb, lsl #32
               	str	x0, [sp, #0x120]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x128]
               	mov	x0, #0xe                // =14
               	movk	x0, #0xf, lsl #32
               	str	x0, [sp, #0x130]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x11, lsl #32
               	str	x0, [sp, #0x138]
               	add	x10, sp, #0x100
               	fmov	d3, #6.00000000
               	add	x2, sp, #0x5e0
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	mov	x0, #0x4                // =4
               	strb	w0, [sp, #0x5e0]
               	mov	x0, #0x10               // =16
               	add	x4, x2, #0x20
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x10]
               	movi	v1.8h, #0x8
               	shl	v2.8h, v0.8h, #0x2
               	str	q2, [x4, x1]
               	add	v0.8h, v0.8h, v1.8h
               	add	x1, x1, #0x10
               	cmp	x1, #0x20
               	b.ne	<addr>
               	cmp	w0, #0x14
               	b.ge	<addr>
               	add	x1, x2, #0x20
               	lsl	x4, x0, #2
               	strh	w4, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	ldr	x5, [sp, #0x5e0]
               	ldr	x11, [sp, #0x5e8]
               	ldr	x12, [sp, #0x5f0]
               	ldr	x13, [sp, #0x5f8]
               	ldr	x14, [sp, #0x600]
               	ldr	x15, [sp, #0x608]
               	ldr	x17, [sp, #0x610]
               	sub	x16, x29, #0x150
               	str	x17, [x16]
               	ldr	x17, [sp, #0x618]
               	sub	x16, x29, #0x158
               	str	x17, [x16]
               	ldr	x17, [sp, #0x620]
               	sub	x16, x29, #0x160
               	str	x17, [x16]
               	ldr	x17, [sp, #0x628]
               	sub	x16, x29, #0x168
               	str	x17, [x16]
               	ldr	x17, [sp, #0x630]
               	sub	x16, x29, #0x170
               	str	x17, [x16]
               	ldr	x17, [sp, #0x638]
               	sub	x16, x29, #0x178
               	str	x17, [x16]
               	mov	x16, #0x1               // =1
               	sub	x17, x29, #0x180
               	str	x16, [x17]
               	mov	x16, #0x2               // =2
               	sub	x17, x29, #0x188
               	str	x16, [x17]
               	mov	x16, #0x3               // =3
               	sub	x17, x29, #0x190
               	str	x16, [x17]
               	mov	x16, #0x4               // =4
               	sub	x17, x29, #0x198
               	str	x16, [x17]
               	add	x16, sp, #0x640
               	sub	x17, x29, #0x1a0
               	str	x16, [x17]
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #32
               	str	x0, [sp]
               	mov	x0, #0x4                // =4
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0x6                // =6
               	movk	x0, #0x7, lsl #32
               	str	x0, [sp, #0x10]
               	mov	x0, #0x8                // =8
               	movk	x0, #0x9, lsl #32
               	str	x0, [sp, #0x18]
               	mov	x0, #0xa                // =10
               	movk	x0, #0xb, lsl #32
               	str	x0, [sp, #0x20]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x28]
               	mov	x0, #0xe                // =14
               	movk	x0, #0xf, lsl #32
               	str	x0, [sp, #0x30]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x11, lsl #32
               	str	x0, [sp, #0x38]
               	mov	x16, sp
               	sub	x17, x29, #0x1a8
               	str	x16, [x17]
               	fmov	d4, #6.00000000
               	add	x0, sp, #0x5e0
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	stp	xzr, xzr, [x0, #0x30]
               	stp	xzr, xzr, [x0, #0x40]
               	stp	xzr, xzr, [x0, #0x50]
               	mov	x0, #0x4                // =4
               	strb	w0, [sp, #0x5e0]
               	mov	x0, #0x10               // =16
               	add	x1, sp, #0x5e0
               	add	x2, x1, #0x20
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x10]
               	movi	v1.8h, #0x8
               	shl	v2.8h, v0.8h, #0x2
               	str	q2, [x2, x1]
               	add	v0.8h, v0.8h, v1.8h
               	add	x1, x1, #0x10
               	cmp	x1, #0x20
               	b.ne	<addr>
               	cmp	w0, #0x14
               	b.ge	<addr>
               	add	x1, sp, #0x5e0
               	add	x1, x1, #0x20
               	lsl	x2, x0, #2
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	ldr	x0, [sp, #0x5e0]
               	ldr	x1, [sp, #0x5e8]
               	ldr	x2, [sp, #0x5f0]
               	ldr	x4, [sp, #0x5f8]
               	ldr	x17, [sp, #0x600]
               	sub	x16, x29, #0x1b0
               	str	x17, [x16]
               	ldr	x17, [sp, #0x608]
               	sub	x16, x29, #0x1b8
               	str	x17, [x16]
               	ldr	x17, [sp, #0x610]
               	sub	x16, x29, #0x1c0
               	str	x17, [x16]
               	ldr	x17, [sp, #0x618]
               	sub	x16, x29, #0x1c8
               	str	x17, [x16]
               	ldr	x17, [sp, #0x620]
               	sub	x16, x29, #0x1d0
               	str	x17, [x16]
               	ldr	x17, [sp, #0x628]
               	sub	x16, x29, #0x1d8
               	str	x17, [x16]
               	ldr	x17, [sp, #0x630]
               	sub	x16, x29, #0x1e0
               	str	x17, [x16]
               	ldr	x17, [sp, #0x638]
               	sub	x16, x29, #0x1e8
               	str	x17, [x16]
               	ldur	x17, [x29, #-0x10]
               	sub	x16, x29, #0x1f0
               	str	x17, [x16]
               	str	x6, [sp, #0x3a0]
               	str	x3, [sp, #0x3a8]
               	str	x7, [sp, #0x3b0]
               	str	x8, [sp, #0x3b8]
               	add	x6, sp, #0x8c0
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x6]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x6, #0x10]
               	add	x6, sp, #0x140
               	ldp	x16, x17, [x10]
               	stp	x16, x17, [x6]
               	ldp	x16, x17, [x10, #0x10]
               	stp	x16, x17, [x6, #0x10]
               	ldp	x16, x17, [x10, #0x20]
               	stp	x16, x17, [x6, #0x20]
               	ldp	x16, x17, [x10, #0x30]
               	stp	x16, x17, [x6, #0x30]
               	str	x5, [sp, #0x3c0]
               	str	x11, [sp, #0x3c8]
               	str	x12, [sp, #0x3d0]
               	str	x13, [sp, #0x3d8]
               	str	x14, [sp, #0x3e0]
               	str	x15, [sp, #0x3e8]
               	sub	x16, x29, #0x150
               	ldr	x16, [x16]
               	str	x16, [sp, #0x3f0]
               	sub	x16, x29, #0x158
               	ldr	x16, [x16]
               	str	x16, [sp, #0x3f8]
               	sub	x16, x29, #0x160
               	ldr	x16, [x16]
               	str	x16, [sp, #0x400]
               	sub	x16, x29, #0x168
               	ldr	x16, [x16]
               	str	x16, [sp, #0x408]
               	sub	x16, x29, #0x170
               	ldr	x16, [x16]
               	str	x16, [sp, #0x410]
               	sub	x16, x29, #0x178
               	ldr	x16, [x16]
               	str	x16, [sp, #0x418]
               	sub	x16, x29, #0x180
               	ldr	x16, [x16]
               	str	x16, [sp, #0x420]
               	sub	x16, x29, #0x188
               	ldr	x16, [x16]
               	str	x16, [sp, #0x428]
               	sub	x16, x29, #0x190
               	ldr	x16, [x16]
               	str	x16, [sp, #0x430]
               	sub	x16, x29, #0x198
               	ldr	x16, [x16]
               	str	x16, [sp, #0x438]
               	add	x5, sp, #0x8e0
               	sub	x17, x29, #0x1a0
               	ldr	x17, [x17]
               	ldp	x16, x9, [x17]
               	stp	x16, x9, [x5]
               	ldp	x16, x9, [x17, #0x10]
               	stp	x16, x9, [x5, #0x10]
               	add	x5, sp, #0x180
               	sub	x17, x29, #0x1a8
               	ldr	x17, [x17]
               	ldp	x16, x9, [x17]
               	stp	x16, x9, [x5]
               	ldp	x16, x9, [x17, #0x10]
               	stp	x16, x9, [x5, #0x10]
               	ldp	x16, x9, [x17, #0x20]
               	stp	x16, x9, [x5, #0x20]
               	ldp	x16, x9, [x17, #0x30]
               	stp	x16, x9, [x5, #0x30]
               	str	x0, [sp, #0x440]
               	str	x1, [sp, #0x448]
               	str	x2, [sp, #0x450]
               	str	x4, [sp, #0x458]
               	sub	x16, x29, #0x1b0
               	ldr	x16, [x16]
               	str	x16, [sp, #0x460]
               	sub	x16, x29, #0x1b8
               	ldr	x16, [x16]
               	str	x16, [sp, #0x468]
               	sub	x16, x29, #0x1c0
               	ldr	x16, [x16]
               	str	x16, [sp, #0x470]
               	sub	x16, x29, #0x1c8
               	ldr	x16, [x16]
               	str	x16, [sp, #0x478]
               	sub	x16, x29, #0x1d0
               	ldr	x16, [x16]
               	str	x16, [sp, #0x480]
               	sub	x16, x29, #0x1d8
               	ldr	x16, [x16]
               	str	x16, [sp, #0x488]
               	sub	x16, x29, #0x1e0
               	ldr	x16, [x16]
               	str	x16, [sp, #0x490]
               	sub	x16, x29, #0x1e8
               	ldr	x16, [x16]
               	str	x16, [sp, #0x498]
               	sub	x16, x29, #0x1f0
               	ldr	x16, [x16]
               	mov	x9, x16
               	sub	sp, sp, #0x20
               	add	x16, sp, #0x900
               	str	x16, [sp]
               	add	x16, sp, #0x1a0
               	str	x16, [sp, #0x8]
               	add	x16, sp, #0x460
               	str	x16, [sp, #0x10]
               	mov	x16, #0x8               // =8
               	str	x16, [sp, #0x18]
               	fmov	d0, d3
               	fmov	d1, d4
               	mov	x0, x3
               	add	x1, sp, #0x3c0
               	mov	x2, #0x5                // =5
               	add	x3, sp, #0x8e0
               	add	x4, sp, #0x160
               	add	x5, sp, #0x3e0
               	add	x6, sp, #0x440
               	mov	x7, #0x5                // =5
               	blr	x9
               	add	sp, sp, #0x20
               	sub	x16, x29, #0x148
               	ldr	x16, [x16]
               	add	x1, x16, x16, lsl #2
               	lsl	x1, x1, #4
               	add	x1, x1, #0x8
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x4a0]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x4a8]
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0x4b0]
               	mov	x0, #0x4                // =4
               	str	x0, [sp, #0x4b8]
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x4a0
               	bl	<addr>
               	mov	x17, #0x303b            // =12347
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x4a0]
               	mov	x1, #0x2                // =2
               	str	x1, [sp, #0x4a8]
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x4b0]
               	mov	x1, #0x4                // =4
               	str	x1, [sp, #0x4b8]
               	add	x1, sp, #0x4a0
               	bl	<addr>
               	mov	x17, #0x303c            // =12348
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x4a0]
               	str	x0, [sp, #0x4a8]
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x4b0]
               	mov	x1, #0x4                // =4
               	str	x1, [sp, #0x4b8]
               	add	x1, sp, #0x4a0
               	bl	<addr>
               	mov	x17, #0x303e            // =12350
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0x3                // =3
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x4a0]
               	mov	x1, #0x2                // =2
               	str	x1, [sp, #0x4a8]
               	str	x0, [sp, #0x4b0]
               	mov	x1, #0x4                // =4
               	str	x1, [sp, #0x4b8]
               	add	x1, sp, #0x4a0
               	bl	<addr>
               	mov	x17, #0x3041            // =12353
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0x4                // =4
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x4a0]
               	mov	x1, #0x2                // =2
               	str	x1, [sp, #0x4a8]
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x4b0]
               	str	x0, [sp, #0x4b8]
               	add	x1, sp, #0x4a0
               	bl	<addr>
               	mov	x17, #0x3045            // =12357
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x4a0]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x4a8]
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0x4b0]
               	mov	x0, #0x4                // =4
               	str	x0, [sp, #0x4b8]
               	mov	x16, #0x4               // =4
               	sub	x17, x29, #0x148
               	str	x16, [x17]
               	mov	x0, #0x5                // =5
               	add	x1, sp, #0x4a0
               	bl	<addr>
               	mov	x17, #0x304a            // =12362
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x1, #0x1                // =1
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x4c0]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x4c8]
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0x4d0]
               	sub	x16, x29, #0x148
               	ldr	x16, [x16]
               	str	x16, [sp, #0x4d8]
               	sub	x16, x29, #0x1f8
               	str	x1, [x16]
               	mov	x0, x1
               	add	x1, sp, #0x4c0
               	bl	<addr>
               	sub	x1, x29, #0x1f8
               	ldr	x1, [x1]
               	mov	x17, #0x3033            // =12339
               	add	x2, x1, x17
               	add	x2, x2, x2, lsl #2
               	lsl	x2, x2, #1
               	mov	x17, #0x8700            // =34560
               	add	x2, x2, x17
               	cmp	x0, x2
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x28
               	b.lt	<addr>
               	mov	x5, #0x0                // =0
               	mov	x2, #0x1                // =1
               	str	x2, [sp, #0x4e0]
               	mov	x3, #0x2                // =2
               	str	x3, [sp, #0x4e8]
               	mov	x4, #0x3                // =3
               	str	x4, [sp, #0x4f0]
               	mov	x0, #0x4                // =4
               	str	x0, [sp, #0x4f8]
               	mov	x6, #0x5                // =5
               	mov	x7, #0x6                // =6
               	str	x4, [sp, #0x500]
               	str	x0, [sp, #0x508]
               	str	x6, [sp, #0x510]
               	str	x7, [sp, #0x518]
               	sub	x16, x29, #0x1f8
               	str	x5, [x16]
               	sub	x16, x29, #0x200
               	str	x0, [x16]
               	sub	x16, x29, #0x208
               	str	x6, [x16]
               	sub	x16, x29, #0x210
               	str	x7, [x16]
               	sub	sp, sp, #0x10
               	add	x16, sp, #0x510
               	str	x16, [sp]
               	mov	x16, x5
               	mov	x5, x0
               	mov	x0, x16
               	add	x1, sp, #0x4f0
               	bl	<addr>
               	add	sp, sp, #0x10
               	sub	x16, x29, #0x148
               	str	x0, [x16]
               	sub	x5, x29, #0x1f8
               	ldr	x5, [x5]
               	sub	x0, x29, #0x200
               	ldr	x0, [x0]
               	sub	x6, x29, #0x208
               	ldr	x6, [x6]
               	sub	x7, x29, #0x210
               	ldr	x7, [x7]
               	and	x1, x5, #0x1
               	cbz	x1, <addr>
               	mov	x2, #0x3                // =3
               	add	x8, sp, #0x520
               	str	x2, [sp, #0x520]
               	mov	x2, #0x4                // =4
               	str	x2, [sp, #0x528]
               	mov	x2, #0x5                // =5
               	str	x2, [sp, #0x530]
               	mov	x2, #0x6                // =6
               	str	x2, [sp, #0x538]
               	mov	x2, #0x1                // =1
               	mov	x3, #0x2                // =2
               	mov	x4, #0x3                // =3
               	cbz	x1, <addr>
               	add	x9, sp, #0x560
               	str	x2, [sp, #0x560]
               	str	x3, [sp, #0x568]
               	str	x4, [sp, #0x570]
               	str	x0, [sp, #0x578]
               	add	x1, sp, #0x5a0
               	ldp	x16, x17, [x8]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x8, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x8, sp, #0x5c0
               	ldp	x16, x17, [x9]
               	stp	x16, x17, [x8]
               	ldp	x16, x17, [x9, #0x10]
               	stp	x16, x17, [x8, #0x10]
               	sub	x16, x29, #0x1f8
               	str	x5, [x16]
               	sub	sp, sp, #0x10
               	str	x8, [sp]
               	mov	x5, x0
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	add	sp, sp, #0x10
               	sub	x5, x29, #0x1f8
               	ldr	x5, [x5]
               	add	x1, x5, #0x2
               	lsr	x1, x1, #1
               	mov	x2, #0x9680             // =38528
               	movk	x2, #0x98, lsl #16
               	madd	x1, x1, x2, x0
               	add	x0, x5, #0x1
               	lsr	x2, x0, #1
               	mov	x3, #0x3e8              // =1000
               	madd	x1, x2, x3, x1
               	sub	x16, x29, #0x148
               	ldr	x16, [x16]
               	cmp	x16, x1
               	b.eq	<addr>
               	b	<addr>
               	add	x9, sp, #0x580
               	str	x4, [sp, #0x580]
               	str	x0, [sp, #0x588]
               	str	x6, [sp, #0x590]
               	str	x7, [sp, #0x598]
               	b	<addr>
               	mov	x2, #0x1                // =1
               	add	x8, sp, #0x540
               	str	x2, [sp, #0x540]
               	mov	x2, #0x2                // =2
               	str	x2, [sp, #0x548]
               	mov	x2, #0x3                // =3
               	str	x2, [sp, #0x550]
               	mov	x2, #0x4                // =4
               	str	x2, [sp, #0x558]
               	b	<addr>
               	mov	x5, x0
               	cmp	w5, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x5, #0x14
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	sub	sp, x29, #0x220
               	ldr	d8, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
