
variadic_other_convention.aarch64:	file format elf64-littleaarch64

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

<read_s1>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x2, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x3, sp
               	mov	x0, x2
               	b	<addr>
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldrsw	x4, [x4]
               	add	x7, x1, #0x64
               	cmp	w4, w7
               	cset	x4, eq
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldr	d1, [x4]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x4, eq
               	and	x0, x0, x4
               	add	x1, x1, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.ge	<addr>
               	mov	x17, x5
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
               	mov	x4, x16
               	ldrb	w4, [x4]
               	mul	x7, x1, x6
               	add	x7, x7, #0x1
               	sxtb	x4, w4
               	cmp	w4, w7
               	b.eq	<addr>
               	mov	x4, #0x0                // =0
               	b	<addr>
               	mov	x4, x2
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s2>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x2, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x3, sp
               	mov	x0, x2
               	b	<addr>
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldrsw	x4, [x4]
               	add	x7, x1, #0x64
               	cmp	w4, w7
               	cset	x4, eq
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldr	d1, [x4]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x4, eq
               	and	x0, x0, x4
               	add	x1, x1, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.ge	<addr>
               	mov	x17, x5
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
               	mov	x4, x16
               	ldrb	w7, [x4]
               	ldrb	w8, [x4, #0x1]
               	mul	x4, x1, x6
               	add	x4, x4, #0x1
               	sxtb	x7, w7
               	cmp	w7, w4
               	b.eq	<addr>
               	mov	x4, #0x0                // =0
               	b	<addr>
               	sxtb	x7, w8
               	add	x4, x4, #0x1
               	cmp	w7, w4
               	b.ne	<addr>
               	mov	x4, x2
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s3>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x3, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x4, sp
               	mov	x0, x3
               	b	<addr>
               	and	x0, x0, x2
               	mov	x17, x4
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
               	ldrsw	x2, [x2]
               	add	x7, x1, #0x64
               	cmp	w2, w7
               	cset	x2, eq
               	and	x0, x0, x2
               	mov	x17, x4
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
               	ldr	d1, [x2]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x2, eq
               	and	x0, x0, x2
               	add	x1, x1, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w1, w2
               	b.ge	<addr>
               	mov	x17, x5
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
               	ldrb	w7, [x2]
               	ldrb	w8, [x2, #0x1]
               	ldrb	w9, [x2, #0x2]
               	mul	x2, x1, x6
               	add	x2, x2, #0x1
               	sxtb	x7, w7
               	cmp	w7, w2
               	b.eq	<addr>
               	mov	x2, #0x0                // =0
               	b	<addr>
               	sxtb	x7, w8
               	add	x8, x2, #0x1
               	cmp	w7, w8
               	b.ne	<addr>
               	sxtb	x7, w9
               	add	x2, x2, #0x2
               	cmp	w7, w2
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s4>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x2, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x3, sp
               	mov	x0, x2
               	b	<addr>
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldrsw	x4, [x4]
               	add	x7, x1, #0x64
               	cmp	w4, w7
               	cset	x4, eq
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldr	d1, [x4]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x4, eq
               	and	x0, x0, x4
               	add	x1, x1, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.ge	<addr>
               	mov	x17, x5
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
               	mov	x4, x16
               	ldrh	w7, [x4]
               	ldrh	w8, [x4, #0x2]
               	mul	x4, x1, x6
               	add	x4, x4, #0x1
               	sxth	x7, w7
               	cmp	w7, w4
               	b.eq	<addr>
               	mov	x4, #0x0                // =0
               	b	<addr>
               	sxth	x7, w8
               	add	x4, x4, #0x1
               	cmp	w7, w4
               	b.ne	<addr>
               	mov	x4, x2
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s8>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x2, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x3, sp
               	mov	x0, x2
               	b	<addr>
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldrsw	x4, [x4]
               	add	x7, x1, #0x64
               	cmp	w4, w7
               	cset	x4, eq
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldr	d1, [x4]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x4, eq
               	and	x0, x0, x4
               	add	x1, x1, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.ge	<addr>
               	mov	x17, x5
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
               	mov	x4, x16
               	ldp	w7, w8, [x4]
               	mul	x4, x1, x6
               	add	x4, x4, #0x1
               	cmp	w7, w4
               	b.eq	<addr>
               	mov	x4, #0x0                // =0
               	b	<addr>
               	add	x4, x4, #0x1
               	cmp	w8, w4
               	b.ne	<addr>
               	mov	x4, x2
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s12>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x3, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x4, sp
               	mov	x0, x3
               	b	<addr>
               	and	x0, x0, x2
               	mov	x17, x4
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
               	ldrsw	x2, [x2]
               	add	x7, x1, #0x64
               	cmp	w2, w7
               	cset	x2, eq
               	and	x0, x0, x2
               	mov	x17, x4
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
               	ldr	d1, [x2]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x2, eq
               	and	x0, x0, x2
               	add	x1, x1, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w1, w2
               	b.ge	<addr>
               	mov	x17, x5
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldp	w7, w8, [x2]
               	ldr	w9, [x2, #0x8]
               	mul	x2, x1, x6
               	add	x2, x2, #0x1
               	cmp	w7, w2
               	b.eq	<addr>
               	mov	x2, #0x0                // =0
               	b	<addr>
               	add	x7, x2, #0x1
               	cmp	w8, w7
               	b.ne	<addr>
               	add	x2, x2, #0x2
               	cmp	w9, w2
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s16>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x2, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x3, sp
               	mov	x0, x2
               	b	<addr>
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldrsw	x4, [x4]
               	add	x7, x1, #0x64
               	cmp	w4, w7
               	cset	x4, eq
               	and	x0, x0, x4
               	mov	x17, x3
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
               	mov	x4, x16
               	ldr	d1, [x4]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x4, eq
               	and	x0, x0, x4
               	add	x1, x1, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.ge	<addr>
               	mov	x17, x5
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x4, x16
               	ldp	x7, x8, [x4]
               	mul	x4, x1, x6
               	add	x4, x4, #0x1
               	sxtw	x4, w4
               	cmp	x7, x4
               	b.eq	<addr>
               	mov	x4, #0x0                // =0
               	b	<addr>
               	add	x4, x4, #0x1
               	sxtw	x4, w4
               	cmp	x8, x4
               	b.ne	<addr>
               	mov	x4, x2
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_s40>:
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
               	sub	sp, sp, #0x20
               	mov	x5, sp
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x3, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x4, sp
               	mov	x0, x3
               	b	<addr>
               	and	x0, x0, x2
               	mov	x17, x4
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
               	ldrsw	x2, [x2]
               	add	x7, x1, #0x64
               	cmp	w2, w7
               	cset	x2, eq
               	and	x0, x0, x2
               	mov	x17, x4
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
               	ldr	d1, [x2]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x2, eq
               	and	x0, x0, x2
               	add	x1, x1, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w1, w2
               	b.ge	<addr>
               	mov	x17, x5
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
               	ldp	x7, x8, [x2]
               	ldp	x9, x10, [x2, #0x10]
               	ldr	x11, [x2, #0x20]
               	mul	x2, x1, x6
               	add	x2, x2, #0x1
               	sxtw	x2, w2
               	cmp	x7, x2
               	b.eq	<addr>
               	mov	x2, #0x0                // =0
               	b	<addr>
               	add	x7, x2, #0x1
               	sxtw	x7, w7
               	cmp	x8, x7
               	b.ne	<addr>
               	add	x7, x2, #0x2
               	sxtw	x7, w7
               	cmp	x9, x7
               	b.ne	<addr>
               	add	x7, x2, #0x3
               	sxtw	x7, w7
               	cmp	x10, x7
               	b.ne	<addr>
               	add	x2, x2, #0x4
               	sxtw	x2, w2
               	cmp	x11, x2
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_d16>:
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
               	add	x5, sp, #0x10
               	add	x0, x29, #0x10
               	mov	x16, x5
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
               	mov	x0, #0x1                // =1
               	mov	x1, #0x0                // =0
               	mov	x6, #0xa                // =10
               	fmov	d0, #0.50000000
               	mov	x7, sp
               	add	x3, sp, #0x10
               	add	x8, sp, #0x30
               	b	<addr>
               	and	x0, x0, x2
               	mov	x17, x3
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
               	ldrsw	x2, [x2]
               	add	x4, x1, #0x64
               	cmp	w2, w4
               	cset	x2, eq
               	and	x0, x0, x2
               	mov	x17, x3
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
               	ldr	d1, [x2]
               	scvtf	d2, x1
               	fadd	d2, d2, d0
               	fcmp	d1, d2
               	cset	x2, eq
               	and	x0, x0, x2
               	add	x1, x1, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w1, w2
               	b.ge	<addr>
               	mov	x17, x5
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
               	str	x17, [x8]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x8, #0x8]
               	mov	x16, x8
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x7]
               	mul	x4, x1, x6
               	add	x4, x4, #0x1
               	sxtw	x4, w4
               	ldr	d1, [x2]
               	scvtf	d2, x4
               	fcmp	d1, d2
               	b.eq	<addr>
               	mov	x2, #0x0                // =0
               	b	<addr>
               	ldr	d1, [x2, #0x8]
               	add	x2, x4, #0x1
               	sxtw	x2, w2
               	scvtf	d2, x2
               	fcmp	d1, d2
               	b.ne	<addr>
               	mov	x2, #0x1                // =1
               	b	<addr>
               	add	x1, sp, #0x10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<read_long_double>:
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
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	add	x23, sp, #0x60
               	add	x0, x29, #0x10
               	mov	x16, x23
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
               	mov	x21, #0x1               // =1
               	mov	x22, #0x0               // =0
               	mov	x20, x22
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.ge	<addr>
               	mov	x17, x23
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
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x24, x16
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	mov	x1, #0x3ffd000000000000 // =4610841593497255936
               	stp	x22, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x7, sp, #0x50
               	ldr	q0, [x24]
               	ldr	q1, [x7]
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, eq
               	and	x0, x21, x0
               	add	x1, sp, #0x60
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
               	add	x2, x20, #0x64
               	cmp	w1, w2
               	cset	x1, eq
               	and	x0, x0, x1
               	add	x1, sp, #0x60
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
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldr	d0, [x1]
               	scvtf	d1, x20
               	fmov	d2, #0.50000000
               	fadd	d1, d1, d2
               	fcmp	d0, d1
               	cset	x1, eq
               	and	x21, x0, x1
               	add	x20, x20, #0x1
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.lt	<addr>
               	add	x0, sp, #0x60
               	mov	x0, x21
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	add	sp, sp, #0xc0
               	ret

<all>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x20, x0
               	mov	x17, x20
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
               	mov	x0, x16
               	ldrsb	x1, [x0]
               	cmp	w1, #0x1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	mov	x17, x20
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
               	mov	x1, x16
               	ldr	d0, [x1]
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	cset	x1, eq
               	and	x1, x0, x1
               	mov	x17, x20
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
               	mov	x0, x16
               	ldp	x2, x3, [x0]
               	ldp	x4, x5, [x0, #0x10]
               	ldr	x6, [x0, #0x20]
               	cmp	x2, #0x3
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x0, x1, x0
               	mov	x17, x20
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
               	ldr	x1, [x1]
               	mov	x17, #0x10000000000     // =1099511627776
               	cmp	x1, x17
               	cset	x1, eq
               	and	x1, x0, x1
               	mov	x17, x20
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
               	mov	x0, x16
               	ldrsb	x0, [x0]
               	cmp	w0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x1, x1, x0
               	mov	x17, x20
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	d0, [x0]
               	fmov	d1, #6.50000000
               	fcmp	d0, d1
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x7
               	cset	x0, eq
               	and	x1, x1, x0
               	mov	x17, x20
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldrsw	x2, [x0]
               	cmp	w2, #0x8
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x21, x1, x0
               	mov	x17, x20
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
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x7, x16
               	add	x0, sp, #0x10
               	mov	x1, #0x380000000000     // =61572651155456
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, eq
               	and	x1, x21, x0
               	mov	x17, x20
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
               	mov	x0, x16
               	ldrsw	x2, [x0]
               	cmp	w2, #0xa
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x1, x1, x0
               	add	x0, sp, #0x30
               	mov	x17, x20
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
               	str	x17, [x0]
               	ldr	x17, [x9, #0x10]
               	str	x17, [x0, #0x8]
               	mov	x16, x0
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	d0, [x0]
               	fmov	d1, #11.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x1, x1, x0
               	mov	x17, x20
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	x2, [x0]
               	cmp	x2, #0xc
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x0, x1, x0
               	mov	x17, x20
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
               	ldr	x1, [x1]
               	ldrb	w1, [x1]
               	cmp	w1, #0x79
               	cset	x1, eq
               	and	x1, x0, x1
               	mov	x17, x20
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
               	mov	x0, x16
               	ldrsb	x2, [x0]
               	cmp	w2, #0xd
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x1, x1, x0
               	mov	x17, x20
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
               	mov	x0, x16
               	ldrsh	x2, [x0]
               	cmp	w2, #0xe
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	and	x0, x1, x0
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	ldrsh	x0, [x0, #0x2]
               	cmp	w0, #0xf
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldrsb	x0, [x0, #0x1]
               	cmp	w0, #0xe
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldr	x0, [x0, #0x8]
               	cmp	x0, #0xd
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldr	d0, [x0, #0x8]
               	fmov	d1, #12.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldrsw	x0, [x0, #0x4]
               	cmp	w0, #0xb
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldrsw	x2, [x0, #0x4]
               	cmp	w2, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x8]
               	cmp	w0, #0xa
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	cmp	x3, #0x4
               	b.ne	<addr>
               	cmp	x4, #0x5
               	b.ne	<addr>
               	cmp	x5, #0x6
               	b.ne	<addr>
               	cmp	x6, #0x7
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldrsb	x1, [x0, #0x1]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ldrsb	x0, [x0, #0x2]
               	cmp	w0, #0x3
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>

<read_all>:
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
               	sub	sp, sp, #0x20
               	mov	x0, sp
               	add	x1, x29, #0x18
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x30             // =-48
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x70             // =-112
               	str	w17, [x16, #0x1c]
               	ldr	d0, [x29, #0x50]
               	fmov	d1, #7.50000000
               	fcmp	d0, d1
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	ldrsw	x1, [x29, #0x10]
               	cmp	w1, #0x9
               	cset	x1, eq
               	cbz	x1, <addr>
               	ldr	x1, [x29, #0x18]
               	ldrb	w1, [x1]
               	cmp	w1, #0x78
               	cset	x1, eq
               	cbz	x1, <addr>
               	mov	x0, sp
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, ne
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret
               	mov	x1, x0
               	b	<addr>
               	mov	x1, x0
               	b	<addr>

<rest>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	mov	x3, x0
               	mov	x2, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	mov	x0, #0x0                // =0
               	add	x2, x2, #0x8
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
               	mov	x4, #0xa                // =10
               	mov	x1, x0
               	cmp	w0, w3
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x5, x16
               	ldrsw	x5, [x5, #0x8]
               	madd	x1, x1, x4, x5
               	add	x0, x0, #0x1
               	cmp	w0, w3
               	b.lt	<addr>
               	mov	x0, sp
               	add	x0, x0, #0x8
               	ldr	x0, [sp]
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x2
               	b.ne	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #-0x1               // =-1
               	b	<addr>

<copied>:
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
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, x0, #0x8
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
               	ldrsw	x0, [x29, #0x10]
               	add	x1, sp, #0x20
               	add	x2, x1, #0x8
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	bl	<addr>
               	mov	x2, sp
               	add	x1, sp, #0x20
               	add	x1, x1, #0x8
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
               	mov	x1, #0x0                // =0
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x4, x16
               	ldrsw	x4, [x4, #0x4]
               	madd	x0, x0, x3, x4
               	add	x1, x1, #0x1
               	ldrsw	x4, [x29, #0x10]
               	cmp	w1, w4
               	b.lt	<addr>
               	mov	x1, sp
               	add	x1, sp, #0x20
               	add	x1, x1, #0x8
               	ldr	x1, [sp, #0x20]
               	cmp	x1, #0x1
               	b.ne	<addr>
               	ldr	x1, [sp, #0x48]
               	cmp	x1, #0x2
               	b.ne	<addr>
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret
               	mov	x0, #-0x1               // =-1
               	b	<addr>

<given>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	mov	x3, x0
               	mov	x0, sp
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x2, #0x0                // =0
               	add	x4, x0, #0x8
               	str	x9, [sp, #-0x10]!
               	ldr	x9, [x1]
               	str	x9, [x4]
               	ldr	x9, [x1, #0x8]
               	str	x9, [x4, #0x8]
               	ldr	x9, [x1, #0x10]
               	str	x9, [x4, #0x10]
               	ldr	x9, [x1, #0x18]
               	str	x9, [x4, #0x18]
               	ldr	x9, [sp], #0x10
               	mov	x1, #0xa                // =10
               	mov	x0, x2
               	cmp	w2, w3
               	b.ge	<addr>
               	mov	x17, x4
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x5, x16
               	ldrsw	x5, [x5, #0x4]
               	madd	x0, x0, x1, x5
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, sp
               	add	x4, x4, #0x8
               	cmp	w1, w3
               	b.ge	<addr>
               	mov	x17, x4
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x5, x16
               	ldr	d0, [x5]
               	fcvtzs	x5, d0
               	madd	x0, x0, x2, x5
               	add	x1, x1, #0x1
               	cmp	w1, w3
               	b.lt	<addr>
               	mov	x1, sp
               	add	x1, x1, #0x8
               	ldr	x1, [sp]
               	cmp	x1, #0x1
               	b.ne	<addr>
               	ldr	x1, [sp, #0x28]
               	cmp	x1, #0x2
               	b.ne	<addr>
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1               // =-1
               	b	<addr>

<give>:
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
               	mov	x0, sp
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
               	ldrsw	x0, [x29, #0x10]
               	mov	x2, sp
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<same>:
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
               	mov	x0, sp
               	add	x1, x29, #0x20
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x28             // =-40
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	add	x0, sp, #0x20
               	mov	x1, sp
               	str	x9, [sp, #-0x10]!
               	ldr	x9, [x1]
               	str	x9, [x0]
               	ldr	x9, [x1, #0x8]
               	str	x9, [x0, #0x8]
               	ldr	x9, [x1, #0x10]
               	str	x9, [x0, #0x10]
               	ldr	x9, [x1, #0x18]
               	str	x9, [x0, #0x18]
               	ldr	x9, [sp], #0x10
               	ldr	x0, [x29, #0x10]
               	ldrsw	x1, [x29, #0x18]
               	ldr	x2, [x29, #0x20]
               	mov	x4, sp
               	add	x3, sp, #0x40
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x4, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	bl	<addr>
               	sxtw	x0, w0
               	add	x1, sp, #0x20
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
               	cmp	w1, #0x7
               	mov	x2, #0x0                // =0
               	b.ne	<addr>
               	add	x1, sp, #0x20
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
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldr	d0, [x1]
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	cset	x2, eq
               	add	x1, sp, #0x20
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldrsw	x3, [x1]
               	cmp	w3, #0x3
               	b.eq	<addr>
               	mov	x3, #0x0                // =0
               	mov	x1, #0x0                // =0
               	cbz	x3, <addr>
               	add	x1, sp, #0x20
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
               	ldr	x16, [x16]
               	ldr	x9, [sp], #0x10
               	mov	x1, x16
               	ldp	x3, x4, [x1]
               	ldp	x5, x6, [x1, #0x10]
               	ldr	x7, [x1, #0x20]
               	cmp	x3, #0x4
               	b.eq	<addr>
               	mov	x1, #0x0                // =0
               	and	x1, x2, x1
               	add	x2, sp, #0x20
               	mov	x2, sp
               	cmp	x1, #0x0
               	mov	x17, #-0x1              // =-1
               	csel	x0, x0, x17, ne
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret
               	cmp	x4, #0x5
               	b.ne	<addr>
               	cmp	x5, #0x6
               	b.ne	<addr>
               	cmp	x6, #0x7
               	b.ne	<addr>
               	cmp	x7, #0x8
               	b.ne	<addr>
               	mov	x1, #0x1                // =1
               	b	<addr>
               	ldrsw	x3, [x1, #0x4]
               	cmp	w3, #0x4
               	b.ne	<addr>
               	ldrsw	x1, [x1, #0x8]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	mov	x3, #0x1                // =1
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x230
               	fmov	d0, #0.50000000
               	fmov	d1, #1.50000000
               	fmov	d2, #2.50000000
               	fmov	d3, #3.50000000
               	mov	x16, #0x67              // =103
               	str	x16, [sp]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x1                // =1
               	mov	x2, #0x64               // =100
               	mov	x3, #0xb                // =11
               	mov	x4, #0x65               // =101
               	mov	x5, #0x15               // =21
               	mov	x6, #0x66               // =102
               	mov	x7, #0x1f               // =31
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	fmov	d1, #1.50000000
               	fmov	d2, #2.50000000
               	fmov	d3, #3.50000000
               	mov	x16, #0x67              // =103
               	str	x16, [sp]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x201              // =513
               	mov	x2, #0x64               // =100
               	mov	x3, #0xc0b              // =3083
               	mov	x4, #0x65               // =101
               	mov	x5, #0x1615             // =5653
               	mov	x6, #0x66               // =102
               	mov	x7, #0x201f             // =8223
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	fmov	d1, #1.50000000
               	fmov	d2, #2.50000000
               	fmov	d3, #3.50000000
               	mov	x16, #0x67              // =103
               	str	x16, [sp]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x201              // =513
               	movk	x1, #0x3, lsl #16
               	mov	x2, #0x64               // =100
               	mov	x3, #0xc0b              // =3083
               	movk	x3, #0xd, lsl #16
               	mov	x4, #0x65               // =101
               	mov	x5, #0x1615             // =5653
               	movk	x5, #0x17, lsl #16
               	mov	x6, #0x66               // =102
               	mov	x7, #0x201f             // =8223
               	movk	x7, #0x21, lsl #16
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	fmov	d1, #1.50000000
               	fmov	d2, #2.50000000
               	fmov	d3, #3.50000000
               	mov	x16, #0x67              // =103
               	str	x16, [sp]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x1                // =1
               	movk	x1, #0x2, lsl #16
               	mov	x2, #0x64               // =100
               	mov	x3, #0xb                // =11
               	movk	x3, #0xc, lsl #16
               	mov	x4, #0x65               // =101
               	mov	x5, #0x15               // =21
               	movk	x5, #0x16, lsl #16
               	mov	x6, #0x66               // =102
               	mov	x7, #0x1f               // =31
               	movk	x7, #0x20, lsl #16
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	fmov	d1, #1.50000000
               	fmov	d2, #2.50000000
               	fmov	d3, #3.50000000
               	mov	x16, #0x67              // =103
               	str	x16, [sp]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x1                // =1
               	movk	x1, #0x2, lsl #32
               	mov	x2, #0x64               // =100
               	mov	x3, #0xb                // =11
               	movk	x3, #0xc, lsl #32
               	mov	x4, #0x65               // =101
               	mov	x5, #0x15               // =21
               	movk	x5, #0x16, lsl #32
               	mov	x6, #0x66               // =102
               	mov	x7, #0x1f               // =31
               	movk	x7, #0x20, lsl #32
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0xa0
               	mov	x0, #0x3                // =3
               	mov	x2, #0x1                // =1
               	movk	x2, #0x2, lsl #32
               	str	x2, [sp, #0xa0]
               	str	w0, [sp, #0xa8]
               	fmov	d0, #0.50000000
               	add	x4, sp, #0xb0
               	mov	x0, #0xd                // =13
               	mov	x2, #0xb                // =11
               	movk	x2, #0xc, lsl #32
               	str	x2, [sp, #0xb0]
               	str	w0, [sp, #0xb8]
               	fmov	d1, #1.50000000
               	add	x7, sp, #0xc0
               	mov	x0, #0x17               // =23
               	mov	x2, #0x15               // =21
               	movk	x2, #0x16, lsl #32
               	str	x2, [sp, #0xc0]
               	str	w0, [sp, #0xc8]
               	fmov	d2, #2.50000000
               	add	x0, sp, #0xd0
               	mov	x2, #0x21               // =33
               	mov	x3, #0x1f               // =31
               	movk	x3, #0x20, lsl #32
               	str	x3, [sp, #0xd0]
               	str	w2, [sp, #0xd8]
               	fmov	d3, #3.50000000
               	mov	x16, #0x66              // =102
               	str	x16, [sp, #0x10]
               	mov	x16, #0x67              // =103
               	str	x16, [sp, #0x28]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	w17, [x16, #0x8]
               	str	w17, [sp, #0x8]
               	mov	x16, x0
               	ldr	x17, [x16]
               	str	x17, [sp, #0x18]
               	ldr	w17, [x16, #0x8]
               	str	w17, [sp, #0x20]
               	mov	x0, #0x4                // =4
               	mov	x3, #0x64               // =100
               	mov	x6, #0x65               // =101
               	ldr	w2, [x1, #0x8]
               	ldr	x1, [x1]
               	ldr	w5, [x4, #0x8]
               	ldr	x4, [x4]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x2, #0x2                // =2
               	add	x1, sp, #0xa0
               	stp	x0, x2, [sp, #0xa0]
               	fmov	d0, #0.50000000
               	mov	x0, #0xb                // =11
               	mov	x2, #0xc                // =12
               	add	x4, sp, #0xb0
               	stp	x0, x2, [sp, #0xb0]
               	fmov	d1, #1.50000000
               	mov	x0, #0x15               // =21
               	mov	x2, #0x16               // =22
               	add	x7, sp, #0xc0
               	stp	x0, x2, [sp, #0xc0]
               	fmov	d2, #2.50000000
               	mov	x0, #0x1f               // =31
               	mov	x2, #0x20               // =32
               	add	x3, sp, #0xd0
               	stp	x0, x2, [sp, #0xd0]
               	fmov	d3, #3.50000000
               	mov	x16, #0x66              // =102
               	str	x16, [sp, #0x10]
               	mov	x16, #0x67              // =103
               	str	x16, [sp, #0x28]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	mov	x16, x3
               	ldr	x17, [x16]
               	str	x17, [sp, #0x18]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x20]
               	mov	x0, #0x4                // =4
               	mov	x3, #0x64               // =100
               	mov	x6, #0x65               // =101
               	ldr	x2, [x1, #0x8]
               	ldr	x1, [x1]
               	ldr	x5, [x4, #0x8]
               	ldr	x4, [x4]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	mov	x3, #0x3                // =3
               	mov	x4, #0x5                // =5
               	fmov	d0, #0.50000000
               	mov	x5, #0xb                // =11
               	mov	x6, #0xc                // =12
               	mov	x7, #0xd                // =13
               	mov	x8, #0xe                // =14
               	mov	x9, #0xf                // =15
               	fmov	d1, #1.50000000
               	mov	x10, #0x15              // =21
               	mov	x11, #0x16              // =22
               	mov	x12, #0x17              // =23
               	mov	x13, #0x18              // =24
               	mov	x14, #0x19              // =25
               	fmov	d2, #2.50000000
               	mov	x15, #0x1f              // =31
               	mov	x16, #0x20              // =32
               	str	x16, [sp, #0x98]
               	mov	x16, #0x21              // =33
               	str	x16, [sp, #0x90]
               	mov	x16, #0x22              // =34
               	str	x16, [sp, #0x88]
               	mov	x16, #0x23              // =35
               	str	x16, [sp, #0x80]
               	fmov	d3, #3.50000000
               	stp	x1, x2, [sp, #0x118]
               	stp	x3, x0, [sp, #0x128]
               	stp	x4, x5, [sp, #0x138]
               	stp	x6, x7, [sp, #0x148]
               	stp	x8, x9, [sp, #0x158]
               	stp	x10, x11, [sp, #0x168]
               	stp	x12, x13, [sp, #0x178]
               	stp	x14, x15, [sp, #0x188]
               	ldr	x16, [sp, #0x98]
               	str	x16, [sp, #0x198]
               	ldr	x16, [sp, #0x90]
               	str	x16, [sp, #0x1a0]
               	ldr	x16, [sp, #0x88]
               	str	x16, [sp, #0x1a8]
               	ldr	x16, [sp, #0x80]
               	str	x16, [sp, #0x1b0]
               	mov	x16, #0x67              // =103
               	str	x16, [sp]
               	mov	x0, #0x4                // =4
               	add	x1, sp, #0x118
               	mov	x2, #0x64               // =100
               	add	x3, sp, #0x140
               	mov	x4, #0x65               // =101
               	add	x5, sp, #0x168
               	mov	x6, #0x66               // =102
               	add	x7, sp, #0x190
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xa0
               	mov	x0, #0x3ff0000000000000 // =4607182418800017408
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	x0, x1, [sp, #0xa0]
               	fmov	d2, #0.50000000
               	add	x0, sp, #0xb0
               	mov	x1, #0x4026000000000000 // =4622382067542392832
               	mov	x2, #0x4028000000000000 // =4622945017495814144
               	stp	x1, x2, [sp, #0xb0]
               	fmov	d5, #1.50000000
               	add	x1, sp, #0xc0
               	mov	x2, #0x4035000000000000 // =4626604192193052672
               	mov	x3, #0x4036000000000000 // =4626885667169763328
               	stp	x2, x3, [sp, #0xc0]
               	fmov	d0, #2.50000000
               	add	x2, sp, #0xd0
               	mov	x3, #0x403f000000000000 // =4629418941960159232
               	mov	x4, #0x4040000000000000 // =4629700416936869888
               	stp	x3, x4, [sp, #0xd0]
               	fmov	d1, #3.50000000
               	str	d0, [sp]
               	str	d1, [sp, #0x18]
               	mov	x16, x2
               	ldr	x17, [x16]
               	str	x17, [sp, #0x8]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x10]
               	ldr	d0, [x7]
               	ldr	d1, [x7, #0x8]
               	ldr	d3, [x0]
               	ldr	d4, [x0, #0x8]
               	ldr	d6, [x1]
               	ldr	d7, [x1, #0x8]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x64               // =100
               	mov	x2, #0x65               // =101
               	mov	x3, #0x66               // =102
               	mov	x4, #0x67               // =103
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x40
               	mov	x0, #0x3ffd000000000000 // =4610841593497255936
               	stp	xzr, x0, [sp, #0x40]
               	fmov	d1, #0.50000000
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x3fff, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	fmov	d3, #1.50000000
               	add	x1, sp, #0x60
               	mov	x2, #0x200000000000     // =35184372088832
               	movk	x2, #0x4000, lsl #48
               	stp	xzr, x2, [sp, #0x60]
               	fmov	d5, #2.50000000
               	add	x2, sp, #0x70
               	mov	x3, #0xa00000000000     // =175921860444160
               	movk	x3, #0x4000, lsl #48
               	stp	xzr, x3, [sp, #0x70]
               	fmov	d7, #3.50000000
               	ldr	q0, [x7]
               	ldr	q2, [x0]
               	ldr	q4, [x1]
               	ldr	q6, [x2]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x64               // =100
               	mov	x2, #0x65               // =101
               	mov	x3, #0x66               // =102
               	mov	x4, #0x67               // =103
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x6, sp, #0xa0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x6]
               	add	x0, sp, #0x108
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	d0, #7.50000000
               	fmov	d1, #2.50000000
               	mov	x0, #0x3                // =3
               	mov	x1, #0x4                // =4
               	mov	x5, #0x5                // =5
               	mov	x2, #0x6                // =6
               	mov	x3, #0x7                // =7
               	add	x4, sp, #0xb0
               	mov	x7, #0xa                // =10
               	mov	x8, #0x8                // =8
               	movk	x8, #0x9, lsl #32
               	str	x8, [sp, #0xb0]
               	str	w7, [sp, #0xb8]
               	add	x7, sp, #0x70
               	mov	x8, #0x380000000000     // =61572651155456
               	movk	x8, #0x4002, lsl #48
               	stp	xzr, x8, [sp, #0x70]
               	add	x8, sp, #0xc0
               	mov	x9, #0x4026000000000000 // =4622382067542392832
               	mov	x10, #0x4028000000000000 // =4622945017495814144
               	stp	x9, x10, [sp, #0xc0]
               	mov	x9, #0xc                // =12
               	mov	x10, #0xd               // =13
               	add	x11, sp, #0xd0
               	stp	x9, x10, [sp, #0xd0]
               	stp	x0, x1, [sp, #0x1b8]
               	stp	x5, x2, [sp, #0x1c8]
               	str	x3, [sp, #0x1d8]
               	mov	x16, #0xa               // =10
               	movk	x16, #0xb, lsl #32
               	str	x16, [sp, #0x10]
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp, #0x28]
               	mov	x16, #0xe0d             // =3597
               	str	x16, [sp, #0x30]
               	mov	x16, #0xe               // =14
               	movk	x16, #0xf, lsl #16
               	str	x16, [sp, #0x38]
               	mov	x16, x4
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	w17, [x16, #0x8]
               	str	w17, [sp, #0x8]
               	mov	x16, x11
               	ldr	x17, [x16]
               	str	x17, [sp, #0x18]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x20]
               	ldr	q2, [x7]
               	ldr	d3, [x8]
               	ldr	d4, [x8, #0x8]
               	mov	x0, #0x9                // =9
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x201              // =513
               	movk	x2, #0x3, lsl #16
               	add	x3, sp, #0x1b8
               	mov	x4, #0x10000000000      // =1099511627776
               	ldr	x7, [x6, #0x8]
               	ldr	x6, [x6]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	x1, sp, #0xb0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x2, lsl #32
               	str	x2, [sp, #0xb0]
               	str	w0, [sp, #0xb8]
               	add	x3, sp, #0xc0
               	mov	x2, #0x5                // =5
               	mov	x4, #0x3                // =3
               	movk	x4, #0x4, lsl #32
               	str	x4, [sp, #0xc0]
               	str	w2, [sp, #0xc8]
               	add	x5, sp, #0xd0
               	mov	x2, #0x7                // =7
               	mov	x4, #0x5                // =5
               	movk	x4, #0x6, lsl #32
               	str	x4, [sp, #0xd0]
               	str	w2, [sp, #0xd8]
               	ldr	w2, [x1, #0x8]
               	ldr	x1, [x1]
               	ldr	w4, [x3, #0x8]
               	ldr	x3, [x3]
               	ldr	w6, [x5, #0x8]
               	ldr	x5, [x5]
               	bl	<addr>
               	mov	x17, #0x737e            // =29566
               	movk	x17, #0x5, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0xc0
               	mov	x0, #0x3                // =3
               	mov	x2, #0x1                // =1
               	movk	x2, #0x2, lsl #32
               	str	x2, [sp, #0xc0]
               	str	w0, [sp, #0xc8]
               	add	x3, sp, #0xd0
               	mov	x0, #0x5                // =5
               	mov	x2, #0x3                // =3
               	movk	x2, #0x4, lsl #32
               	str	x2, [sp, #0xd0]
               	str	w0, [sp, #0xd8]
               	add	x5, sp, #0xa0
               	add	x7, sp, #0x108
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	mov	x0, #0x2                // =2
               	ldr	w2, [x1, #0x8]
               	ldr	x1, [x1]
               	ldr	w4, [x3, #0x8]
               	ldr	x3, [x3]
               	ldr	x6, [x5, #0x8]
               	ldr	x5, [x5]
               	bl	<addr>
               	cmp	x0, #0x9a4
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x7                // =7
               	fmov	d0, #2.50000000
               	add	x4, sp, #0xd0
               	mov	x1, #0x4                // =4
               	mov	x0, #0x5                // =5
               	mov	x2, #0x3                // =3
               	movk	x2, #0x4, lsl #32
               	str	x2, [sp, #0xd0]
               	str	w0, [sp, #0xd8]
               	mov	x2, #0x6                // =6
               	mov	x5, #0x8                // =8
               	stp	x1, x0, [sp, #0x1e0]
               	stp	x2, x3, [sp, #0x1f0]
               	str	x5, [sp, #0x200]
               	add	x0, sp, #0xf8
               	mov	x1, #0x10               // =16
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x6, sp, #0x1e0
               	ldr	w5, [x4, #0x8]
               	ldr	x4, [x4]
               	bl	<addr>
               	cmp	w0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0xf8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0xf0]
               	fmov	d0, #7.50000000
               	fmov	d1, #2.50000000
               	mov	x0, #0x3                // =3
               	mov	x1, #0x4                // =4
               	mov	x5, #0x5                // =5
               	mov	x2, #0x6                // =6
               	mov	x3, #0x7                // =7
               	add	x6, sp, #0xa0
               	add	x4, sp, #0xb0
               	mov	x7, #0xa                // =10
               	mov	x8, #0x8                // =8
               	movk	x8, #0x9, lsl #32
               	str	x8, [sp, #0xb0]
               	str	w7, [sp, #0xb8]
               	add	x7, sp, #0x70
               	mov	x8, #0x380000000000     // =61572651155456
               	movk	x8, #0x4002, lsl #48
               	stp	xzr, x8, [sp, #0x70]
               	add	x8, sp, #0xc0
               	mov	x9, #0x4026000000000000 // =4622382067542392832
               	mov	x10, #0x4028000000000000 // =4622945017495814144
               	stp	x9, x10, [sp, #0xc0]
               	mov	x9, #0xc                // =12
               	mov	x10, #0xd               // =13
               	add	x11, sp, #0xd0
               	stp	x9, x10, [sp, #0xd0]
               	ldr	x9, [sp, #0xf0]
               	stp	x0, x1, [x29, #-0x28]
               	stp	x5, x2, [x29, #-0x18]
               	str	x3, [sp, #0x228]
               	mov	x16, #0xa               // =10
               	movk	x16, #0xb, lsl #32
               	str	x16, [sp, #0x10]
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp, #0x28]
               	mov	x16, #0xe0d             // =3597
               	str	x16, [sp, #0x30]
               	mov	x16, #0xe               // =14
               	movk	x16, #0xf, lsl #16
               	str	x16, [sp, #0x38]
               	mov	x16, x4
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	w17, [x16, #0x8]
               	str	w17, [sp, #0x8]
               	mov	x16, x11
               	ldr	x17, [x16]
               	str	x17, [sp, #0x18]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x20]
               	ldr	q2, [x7]
               	ldr	d3, [x8]
               	ldr	d4, [x8, #0x8]
               	mov	x0, #0x9                // =9
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x201              // =513
               	movk	x2, #0x3, lsl #16
               	add	x3, sp, #0x208
               	mov	x4, #0x10000000000      // =1099511627776
               	ldr	x7, [x6, #0x8]
               	ldr	x6, [x6]
               	blr	x9
               	cbnz	w0, <addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
