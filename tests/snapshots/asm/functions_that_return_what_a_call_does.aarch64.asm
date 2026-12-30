
functions_that_return_what_a_call_does.aarch64:	file format elf64-littleaarch64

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

<pair_of>:
               	ret

<mixed_of>:
               	fmov	x2, d0
               	mov	w1, w0
               	mov	x0, x2
               	ret

<quad_of>:
               	fmov	d1, #1.00000000
               	fadd	d1, d0, d1
               	fmov	d2, #2.00000000
               	fadd	d2, d0, d2
               	fmov	d3, #3.00000000
               	fadd	d3, d0, d3
               	ret

<big_of>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	mov	x2, #0x1                // =1
               	str	x2, [x1]
               	add	x2, x0, #0x1
               	str	x2, [x1, #0x8]
               	lsl	x2, x0, #1
               	add	x2, x2, #0x1
               	str	x2, [x1, #0x10]
               	add	x2, x0, x0, lsl #1
               	add	x2, x2, #0x1
               	str	x2, [x1, #0x18]
               	lsl	x2, x0, #2
               	add	x2, x2, #0x1
               	str	x2, [x1, #0x20]
               	add	x2, x0, x0, lsl #2
               	add	x2, x2, #0x1
               	str	x2, [x1, #0x28]
               	add	x2, x0, x0, lsl #1
               	lsl	x2, x2, #1
               	add	x2, x2, #0x1
               	str	x2, [x1, #0x30]
               	lsl	x17, x0, #3
               	sub	x2, x17, x0
               	add	x2, x2, #0x1
               	str	x2, [x1, #0x38]
               	lsl	x0, x0, #3
               	add	x0, x0, #0x1
               	str	x0, [x1, #0x40]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<turned>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x1, [sp, #0x8]
               	ldr	x2, [x0, #0x40]
               	str	x2, [x1]
               	ldr	x2, [x0, #0x38]
               	str	x2, [x1, #0x8]
               	ldr	x2, [x0, #0x30]
               	str	x2, [x1, #0x10]
               	ldr	x2, [x0, #0x28]
               	str	x2, [x1, #0x18]
               	ldr	x2, [x0, #0x20]
               	str	x2, [x1, #0x20]
               	ldr	x2, [x0, #0x18]
               	str	x2, [x1, #0x28]
               	ldr	x2, [x0, #0x10]
               	str	x2, [x1, #0x30]
               	ldr	x2, [x0, #0x8]
               	str	x2, [x1, #0x38]
               	ldr	x0, [x0]
               	str	x0, [x1, #0x40]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xe0
               	mov	x0, #0x4                // =4
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cmp	x0, #0x4
               	b.ne	<addr>
               	cmp	x1, #0x3
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, x1
               	mov	x1, x0
               	mov	x0, x16
               	bl	<addr>
               	cmp	x0, #0x3
               	b.ne	<addr>
               	cmp	x1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	str	w0, [sp]
               	fmov	d0, #3.00000000
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	w1, [sp]
               	fmov	d0, x0
               	fmov	d1, #2.00000000
               	fmul	d0, d0, d1
               	add	x0, x1, #0x1
               	bl	<addr>
               	str	w1, [sp]
               	fmov	d0, x0
               	fmov	d1, #2.00000000
               	fmul	d0, d0, d1
               	add	x0, x1, #0x1
               	bl	<addr>
               	str	w1, [sp]
               	fmov	d0, x0
               	fmov	d1, #12.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #2.50000000
               	bl	<addr>
               	fmov	d4, #2.50000000
               	fcmp	d0, d4
               	b.ne	<addr>
               	fmov	d0, #3.50000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	fmov	d0, #4.50000000
               	fcmp	d2, d0
               	b.ne	<addr>
               	fmov	d0, #5.50000000
               	fcmp	d3, d0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	x8, sp, #0x8
               	bl	<addr>
               	ldr	x0, [sp, #0x8]
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [sp, #0x10]
               	cmp	x1, #0x8
               	b.ne	<addr>
               	ldr	x2, [sp, #0x18]
               	cmp	x2, #0xf
               	b.ne	<addr>
               	ldr	x3, [sp, #0x20]
               	cmp	x3, #0x16
               	b.ne	<addr>
               	ldr	x4, [sp, #0x28]
               	cmp	x4, #0x1d
               	b.ne	<addr>
               	ldr	x5, [sp, #0x30]
               	cmp	x5, #0x24
               	b.ne	<addr>
               	ldr	x6, [sp, #0x38]
               	cmp	x6, #0x2b
               	b.ne	<addr>
               	ldr	x7, [sp, #0x40]
               	cmp	x7, #0x32
               	b.ne	<addr>
               	ldr	x8, [sp, #0x48]
               	cmp	x8, #0x39
               	b.ne	<addr>
               	stp	x0, x1, [sp, #0x50]
               	stp	x2, x3, [sp, #0x60]
               	stp	x4, x5, [sp, #0x70]
               	stp	x6, x7, [sp, #0x80]
               	str	x8, [sp, #0x90]
               	add	x0, sp, #0x50
               	add	x8, sp, #0x98
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x98]
               	ldp	x2, x3, [sp, #0xa8]
               	ldp	x4, x5, [sp, #0xb8]
               	ldp	x6, x7, [sp, #0xc8]
               	ldr	x8, [sp, #0xd8]
               	stp	x0, x1, [sp, #0x8]
               	stp	x2, x3, [sp, #0x18]
               	stp	x4, x5, [sp, #0x28]
               	stp	x6, x7, [sp, #0x38]
               	str	x8, [sp, #0x48]
               	cmp	x0, #0x39
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	x1, #0x32
               	b.ne	<addr>
               	cmp	x2, #0x2b
               	b.ne	<addr>
               	cmp	x3, #0x24
               	b.ne	<addr>
               	cmp	x4, #0x1d
               	b.ne	<addr>
               	cmp	x5, #0x16
               	b.ne	<addr>
               	cmp	x6, #0xf
               	b.ne	<addr>
               	cmp	x7, #0x8
               	b.ne	<addr>
               	cmp	x8, #0x1
               	b.ne	<addr>
               	ldp	x5, x6, [sp, #0x30]
               	ldp	x7, x8, [sp, #0x40]
               	stp	x0, x1, [sp, #0x50]
               	stp	x2, x3, [sp, #0x60]
               	stp	x4, x5, [sp, #0x70]
               	stp	x6, x7, [sp, #0x80]
               	str	x8, [sp, #0x90]
               	add	x0, sp, #0x50
               	add	x8, sp, #0x98
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x98]
               	ldp	x2, x3, [sp, #0xa8]
               	ldp	x4, x5, [sp, #0xb8]
               	ldp	x6, x7, [sp, #0xc8]
               	ldr	x8, [sp, #0xd8]
               	stp	x0, x1, [sp, #0x50]
               	stp	x2, x3, [sp, #0x60]
               	stp	x4, x5, [sp, #0x70]
               	stp	x6, x7, [sp, #0x80]
               	str	x8, [sp, #0x90]
               	add	x0, sp, #0x50
               	add	x8, sp, #0x98
               	bl	<addr>
               	ldp	x0, x2, [sp, #0x98]
               	ldp	x3, x4, [sp, #0xa8]
               	ldp	x5, x6, [sp, #0xb8]
               	ldp	x7, x8, [sp, #0xc8]
               	ldr	x1, [sp, #0xd8]
               	stp	x0, x2, [sp, #0x8]
               	stp	x3, x4, [sp, #0x18]
               	stp	x5, x6, [sp, #0x28]
               	stp	x7, x8, [sp, #0x38]
               	str	x1, [sp, #0x48]
               	cmp	x0, #0x39
               	b.ne	<addr>
               	cmp	x1, #0x1
               	b.ne	<addr>
               	stp	x0, x2, [sp, #0x50]
               	stp	x3, x4, [sp, #0x60]
               	stp	x5, x6, [sp, #0x70]
               	stp	x7, x8, [sp, #0x80]
               	str	x1, [sp, #0x90]
               	add	x0, sp, #0x50
               	add	x8, sp, #0x98
               	bl	<addr>
               	ldr	x0, [sp, #0x98]
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	mov	x1, #0x9                // =9
               	bl	<addr>
               	cmp	x0, #0x8
               	b.ne	<addr>
               	cmp	x1, #0x9
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
