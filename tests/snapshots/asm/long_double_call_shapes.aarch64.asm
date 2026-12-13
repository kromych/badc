
long_double_call_shapes.aarch64:	file format elf64-littleaarch64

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

<ret_ld>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	q0, [sp]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<ret_int>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x7                // =7
               	bl	<addr>
               	str	q0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<ret_float>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	bl	<addr>
               	str	q0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<mk1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [x0]
               	ldr	x1, [sp]
               	str	x1, [sp, #0x10]
               	ldr	x1, [sp, #0x8]
               	str	x1, [sp, #0x18]
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<mk2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	add	x0, sp, #0x20
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	ldr	x1, [sp]
               	str	x1, [sp, #0x20]
               	ldr	x1, [sp, #0x8]
               	str	x1, [sp, #0x28]
               	ldr	x1, [sp, #0x10]
               	str	x1, [sp, #0x30]
               	ldr	x1, [sp, #0x18]
               	str	x1, [sp, #0x38]
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldr	q1, [x16, #0x10]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<mkn>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [x0]
               	ldr	x1, [sp]
               	str	x1, [sp, #0x10]
               	ldr	x1, [sp, #0x8]
               	str	x1, [sp, #0x18]
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<mku>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	add	x0, sp, #0x10
               	ldr	x1, [sp]
               	str	x1, [sp, #0x10]
               	ldr	x1, [sp, #0x8]
               	str	x1, [sp, #0x18]
               	mov	x16, x0
               	ldr	x1, [x16, #0x8]
               	ldr	x0, [x16]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<take1>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	q0, [sp]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<take2>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	mov	x7, sp
               	add	x0, x7, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<many>:
               	str	d8, [sp, #-0x90]!
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	str	q0, [sp, #0x10]
               	str	q2, [sp, #0x20]
               	str	q3, [sp, #0x30]
               	fmov	d8, d1
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	fmov	d0, d8
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x0, sp, #0x70
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0x80]
               	ldr	d8, [sp], #0x90
               	ret

<past>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	mov	x16, sp
               	ldr	x17, [x29, #0x20]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x28]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x10
               	ldr	x17, [x29, #0x30]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x38]
               	str	x17, [x16, #0x8]
               	fadd	d0, d0, d1
               	fadd	d0, d0, d2
               	fadd	d0, d0, d3
               	fadd	d0, d0, d4
               	fadd	d0, d0, d5
               	fadd	d0, d0, d6
               	fadd	d0, d0, d7
               	ldr	d1, [x29, #0x10]
               	fadd	d0, d0, d1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	mov	x0, sp
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x10
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x0, sp, #0x50
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret

<vsum>:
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
               	stp	x20, x21, [sp, #-0x70]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	add	x21, sp, #0x40
               	add	x0, x29, #0x10
               	mov	x16, x21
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
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x22, sp, #0x20
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	mov	x20, #0x0               // =0
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.ge	<addr>
               	mov	x17, x21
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
               	ldr	q0, [x22]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	add	x20, x20, #0x1
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.lt	<addr>
               	add	x0, sp, #0x40
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	add	sp, sp, #0xc0
               	ret

<vmix>:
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
               	stp	x20, x21, [sp, #-0xc0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	str	q0, [sp, #0x20]
               	add	x21, sp, #0x90
               	add	x0, sp, #0x20
               	mov	x16, x21
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x70             // =-112
               	str	w17, [x16, #0x1c]
               	add	x22, sp, #0x30
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x38]
               	mov	x20, #0x0               // =0
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.ge	<addr>
               	mov	x17, x21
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
               	ldrsw	x0, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	ldr	q0, [x22]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	ldr	x0, [sp, #0x50]
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x58]
               	str	x0, [sp, #0x38]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x90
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
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldr	x0, [sp, #0x60]
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x68]
               	str	x0, [sp, #0x38]
               	add	x23, sp, #0x30
               	add	x0, sp, #0x90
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
               	ldr	d0, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	ldr	q0, [x23]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x80]
               	ldr	x0, [sp, #0x80]
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x88]
               	str	x0, [sp, #0x38]
               	add	x20, x20, #0x1
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.lt	<addr>
               	add	x0, sp, #0x90
               	add	x0, sp, #0x30
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0xb0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	add	sp, sp, #0xc0
               	ret

<first>:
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
               	add	x0, sp, #0x30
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
               	add	x0, sp, #0x30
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
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	x1, [x0]
               	str	x1, [sp]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x8]
               	add	x0, sp, #0x30
               	ldrsw	x0, [x29, #0x10]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<rec>:
               	str	x20, [sp, #-0x70]!
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	str	q0, [sp, #0x10]
               	cbz	w0, <addr>
               	sub	x0, x0, #0x1
               	sxtw	x20, w0
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x10
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	cbz	x20, <addr>
               	sub	x0, x20, #0x1
               	sxtw	x20, w0
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	add	x1, sp, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	cbz	x20, <addr>
               	sub	x20, x20, #0x1
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldp	x2, x1, [sp, #0x30]
               	add	x0, sp, #0x40
               	stp	x2, x1, [sp, #0x40]
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x20, [sp], #0x70
               	ret
               	ldp	x2, x1, [sp, #0x30]
               	b	<addr>
               	ldp	x2, x1, [sp, #0x30]
               	b	<addr>
               	add	x0, sp, #0x10
               	b	<addr>

<halve>:
               	fmov	d1, #2.00000000
               	fdiv	d0, d0, d1
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x150
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4000, lsl #48
               	add	x7, sp, #0x30
               	stp	xzr, x0, [sp, #0x30]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #1.50000000
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x3fff800000000000 // =4611545280939032576
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x4000, lsl #48
               	stp	xzr, x0, [sp, #0x60]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x90
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x3fff, lsl #48
               	stp	xzr, x0, [sp, #0x90]
               	add	x0, sp, #0x40
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	str	q1, [sp, #0x70]
               	add	x0, sp, #0x60
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x7, #0x10]
               	add	x0, sp, #0x60
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x3fff, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x40
               	add	x7, x0, #0x10
               	add	x0, sp, #0x60
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x0, [sp, #0x60]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	add	x7, sp, #0x90
               	add	x0, sp, #0x60
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x0, [sp, #0x60]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	x0, [sp, #0x90]
               	str	x1, [sp, #0x98]
               	add	x7, sp, #0x90
               	add	x0, sp, #0x60
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	add	x7, sp, #0x90
               	add	x0, sp, #0x60
               	mov	x1, #0x600000000000     // =105553116266496
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x40
               	ldr	q0, [x7]
               	ldr	q1, [x7, #0x10]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	add	x7, sp, #0x90
               	add	x0, sp, #0x60
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x3ffe, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xa0
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x0, [sp, #0xa0]
               	fmov	d1, #3.00000000
               	add	x0, sp, #0x90
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x90]
               	add	x1, sp, #0x60
               	mov	x2, #0x800000000000     // =140737488355328
               	movk	x2, #0x4001, lsl #48
               	stp	xzr, x2, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q2, [x0]
               	ldr	q3, [x1]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x500000000000     // =87960930222080
               	movk	x1, #0x4003, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	fmov	d2, #3.00000000
               	fmov	d3, #4.00000000
               	fmov	d4, #5.00000000
               	fmov	d5, #6.00000000
               	fmov	d6, #7.00000000
               	fmov	d7, #8.00000000
               	fmov	d19, #9.00000000
               	add	x7, sp, #0x90
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x4002, lsl #48
               	stp	xzr, x0, [sp, #0x90]
               	add	x0, sp, #0x60
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x60]
               	str	d19, [sp]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp, #0x10]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x18]
               	mov	x16, x0
               	ldr	x17, [x16]
               	str	x17, [sp, #0x20]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x28]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x1                // =1
               	mov	x2, #0x1                // =1
               	mov	x3, #0x1                // =1
               	mov	x4, #0x1                // =1
               	mov	x5, #0x1                // =1
               	mov	x6, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0xf40000000000     // =268280837177344
               	movk	x1, #0x4004, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xa0
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0xa0]
               	add	x0, sp, #0x90
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x90]
               	add	x1, sp, #0x60
               	mov	x2, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x2, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	ldr	q2, [x1]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xa0
               	mov	x0, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x0, [sp, #0xa0]
               	add	x0, sp, #0x90
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x90]
               	fmov	d2, #3.00000000
               	add	x1, sp, #0x60
               	mov	x2, #0x400000000000     // =70368744177664
               	movk	x2, #0x4001, lsl #48
               	stp	xzr, x2, [sp, #0x60]
               	fmov	d4, #6.00000000
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	ldr	q3, [x1]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x1                // =1
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x580000000000     // =96757023244288
               	movk	x1, #0x4003, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x3fff800000000000 // =4611545280939032576
               	stp	xzr, x0, [sp, #0x60]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x200000000000     // =35184372088832
               	movk	x0, #0x4002, lsl #48
               	stp	xzr, x0, [sp, #0x60]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x200000000000     // =35184372088832
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xb0
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0xb0]
               	add	x1, sp, #0xc0
               	stp	xzr, x0, [sp, #0xc0]
               	add	x2, sp, #0xd0
               	stp	xzr, x0, [sp, #0xd0]
               	add	x3, sp, #0xe0
               	stp	xzr, x0, [sp, #0xe0]
               	add	x4, sp, #0xf0
               	stp	xzr, x0, [sp, #0xf0]
               	add	x5, sp, #0x100
               	stp	xzr, x0, [sp, #0x100]
               	add	x6, sp, #0xa0
               	stp	xzr, x0, [sp, #0xa0]
               	add	x8, sp, #0x90
               	stp	xzr, x0, [sp, #0x90]
               	add	x0, sp, #0x60
               	mov	x9, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x9, [sp, #0x60]
               	adrp	x9, <page>
               	ldr	x9, [x9, <lo12>]
               	mov	x16, x0
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	ldr	q2, [x2]
               	ldr	q3, [x3]
               	ldr	q4, [x4]
               	ldr	q5, [x5]
               	ldr	q6, [x6]
               	ldr	q7, [x8]
               	mov	x0, #0x9                // =9
               	blr	x9
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x100000000000     // =17592186044416
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x120]
               	add	x0, sp, #0x30
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0x40]
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x0, x1, [sp, #0x30]
               	stp	x0, x1, [sp, #0x40]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldr	x0, [sp, #0x60]
               	str	x0, [sp, #0x80]
               	ldr	x0, [sp, #0x68]
               	str	x0, [sp, #0x88]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x100]
               	add	x0, sp, #0x100
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0xa0
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0xa0]
               	add	x0, sp, #0x80
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	ldr	x0, [sp, #0x90]
               	str	x0, [sp, #0x80]
               	ldr	x0, [sp, #0x98]
               	str	x0, [sp, #0x88]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x100]
               	add	x0, sp, #0x100
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0xa0
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0xa0]
               	add	x0, sp, #0x80
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	ldr	x0, [sp, #0x90]
               	str	x0, [sp, #0x80]
               	ldr	x0, [sp, #0x98]
               	str	x0, [sp, #0x88]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x100]
               	add	x0, sp, #0x100
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0xa0
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0xa0]
               	add	x0, sp, #0x80
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	ldr	x0, [sp, #0x90]
               	str	x0, [sp, #0x80]
               	ldr	x0, [sp, #0x98]
               	str	x0, [sp, #0x88]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x100]
               	add	x0, sp, #0x100
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0xa0
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0xa0]
               	add	x0, sp, #0x80
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	ldr	x0, [sp, #0x90]
               	str	x0, [sp, #0x80]
               	ldr	x0, [sp, #0x98]
               	str	x0, [sp, #0x88]
               	mov	x0, #0xe                // =14
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x80
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x17, [sp, #0x120]
               	str	x17, [sp, #0x118]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldr	x16, [sp, #0x118]
               	cbz	x16, <addr>
               	ldp	x1, x0, [sp, #0x30]
               	stp	x1, x0, [sp, #0x40]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldrsw	x17, [sp, #0x120]
               	str	x17, [sp, #0x118]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldr	x16, [sp, #0x118]
               	cbnz	w16, <addr>
               	ldp	x1, x0, [sp, #0x30]
               	stp	x1, x0, [sp, #0x40]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x18               // =24
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x30
               	add	x7, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0x90]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldp	x0, x1, [sp, #0x60]
               	add	x7, sp, #0x40
               	stp	x0, x1, [sp, #0x40]
               	add	x0, sp, #0x90
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	ldp	x0, x1, [sp, #0x60]
               	stp	x0, x1, [sp, #0x40]
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.50000000
               	str	d0, [sp, #0x128]
               	fmov	s0, #0.50000000
               	str	s0, [sp, #0x130]
               	ldr	d0, [sp, #0x128]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	s0, [sp, #0x130]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	blr	x0
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x128]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x60
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x60]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	bl	<addr>
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x1, x0, [sp, #0x60]
               	b	<addr>
               	ldp	x1, x0, [sp, #0x60]
               	b	<addr>
