
conditional_operations_raise_no_exception.aarch64:	file format elf64-littleaarch64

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

<root_f64>:
               	mov	x4, #0x0                // =0
               	mov	x3, x4
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fmov	d17, x4
               	fcmpe	d0, d17
               	b.lt	<addr>
               	fsqrt	d0, d0
               	str	d0, [x0, x3, lsl #3]
               	b	<addr>
               	ret

<chosen_f64>:
               	mov	x4, #0x0                // =0
               	mov	x3, x4
               	b	<addr>
               	str	d0, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fmov	d17, x4
               	fcmpe	d0, d17
               	b.lt	<addr>
               	fsqrt	d0, d0
               	b	<addr>
               	fmov	d0, #1.00000000
               	b	<addr>
               	ret

<share_f64>:
               	mov	x4, #0x0                // =0
               	fmov	d1, #4.00000000
               	mov	x3, x4
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fmov	d17, x4
               	fcmp	d0, d17
               	b.eq	<addr>
               	fdiv	d0, d1, d0
               	str	d0, [x0, x3, lsl #3]
               	b	<addr>
               	ret

<local_f64>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x140
               	mov	x4, x0
               	mov	x2, sp
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	stp	xzr, xzr, [x2, #0x20]
               	stp	xzr, xzr, [x2, #0x30]
               	stp	xzr, xzr, [x2, #0x40]
               	stp	xzr, xzr, [x2, #0x50]
               	stp	xzr, xzr, [x2, #0x60]
               	stp	xzr, xzr, [x2, #0x70]
               	stp	xzr, xzr, [x2, #0x80]
               	stp	xzr, xzr, [x2, #0x90]
               	stp	xzr, xzr, [x2, #0xa0]
               	stp	xzr, xzr, [x2, #0xb0]
               	stp	xzr, xzr, [x2, #0xc0]
               	stp	xzr, xzr, [x2, #0xd0]
               	stp	xzr, xzr, [x2, #0xe0]
               	stp	xzr, xzr, [x2, #0xf0]
               	stp	xzr, xzr, [x2, #0x100]
               	stp	xzr, xzr, [x2, #0x110]
               	stp	xzr, xzr, [x2, #0x120]
               	stp	xzr, xzr, [x2, #0x130]
               	mov	x3, #0x0                // =0
               	fmov	d1, #4.00000000
               	mov	x0, x3
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	d0, [x4, x0, lsl #3]
               	fmov	d17, x3
               	fcmp	d0, d17
               	b.eq	<addr>
               	fdiv	d0, d1, d0
               	str	d0, [x2, x0, lsl #3]
               	b	<addr>
               	mov	x0, #0x0                // =0
               	movi	d0, #0000000000000000
               	ldr	d1, [x2, x0, lsl #3]
               	fadd	d0, d0, d1
               	add	x1, x0, #0x1
               	ldr	d1, [x2, x1, lsl #3]
               	fadd	d0, d0, d1
               	add	x1, x0, #0x2
               	ldr	d1, [x2, x1, lsl #3]
               	fadd	d0, d0, d1
               	add	x1, x0, #0x3
               	ldr	d1, [x2, x1, lsl #3]
               	fadd	d0, d0, d1
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	add	sp, sp, #0x140
               	ldp	x29, x30, [sp], #0x10
               	ret

<shares_f64>:
               	mov	x3, #0x0                // =0
               	fmov	d0, #4.00000000
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d1, [x1, x3, lsl #3]
               	fdiv	d1, d0, d1
               	str	d1, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<roots_f64>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	fsqrt	d0, d0
               	str	d0, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<root_f32>:
               	mov	x3, #0x0                // =0
               	movi	d1, #0000000000000000
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	b.lt	<addr>
               	fsqrt	s0, s0
               	str	s0, [x0, x3, lsl #2]
               	b	<addr>
               	ret

<chosen_f32>:
               	mov	x3, #0x0                // =0
               	movi	d1, #0000000000000000
               	b	<addr>
               	str	s0, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	b.lt	<addr>
               	fsqrt	s0, s0
               	b	<addr>
               	fmov	s0, #1.00000000
               	b	<addr>
               	ret

<share_f32>:
               	mov	x3, #0x0                // =0
               	movi	d1, #0000000000000000
               	fmov	s2, #4.00000000
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fcmp	s0, s1
               	b.eq	<addr>
               	fdiv	s0, s2, s0
               	str	s0, [x0, x3, lsl #2]
               	b	<addr>
               	ret

<local_f32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xa0
               	mov	x3, sp
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	stp	xzr, xzr, [x3, #0x20]
               	stp	xzr, xzr, [x3, #0x30]
               	stp	xzr, xzr, [x3, #0x40]
               	stp	xzr, xzr, [x3, #0x50]
               	stp	xzr, xzr, [x3, #0x60]
               	stp	xzr, xzr, [x3, #0x70]
               	stp	xzr, xzr, [x3, #0x80]
               	stp	xzr, xzr, [x3, #0x90]
               	mov	x2, #0x0                // =0
               	movi	d0, #0000000000000000
               	fmov	s2, #4.00000000
               	b	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, w1
               	b.ge	<addr>
               	ldr	s1, [x0, x2, lsl #2]
               	fcmp	s1, s0
               	b.eq	<addr>
               	fdiv	s1, s2, s1
               	str	s1, [x3, x2, lsl #2]
               	b	<addr>
               	mov	x0, #0x0                // =0
               	movi	d0, #0000000000000000
               	ldr	s1, [x3, x0, lsl #2]
               	fadd	s0, s0, s1
               	add	x1, x0, #0x1
               	ldr	s1, [x3, x1, lsl #2]
               	fadd	s0, s0, s1
               	add	x1, x0, #0x2
               	ldr	s1, [x3, x1, lsl #2]
               	fadd	s0, s0, s1
               	add	x1, x0, #0x3
               	ldr	s1, [x3, x1, lsl #2]
               	fadd	s0, s0, s1
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret

<shares_f32>:
               	mov	x3, #0x0                // =0
               	fmov	s0, #4.00000000
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	s1, [x1, x3, lsl #2]
               	fdiv	s1, s0, s1
               	str	s1, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<roots_f32>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	fsqrt	s0, s0
               	str	s0, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x30]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mul	x2, x0, x3
               	lsr	x2, x2, #32
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cmp	x2, #0x0
               	mov	x16, #0x4               // =4
               	mov	x17, #-0x4              // =-4
               	csel	x5, x16, x17, ne
               	scvtf	d0, x5
               	str	d0, [x4, x0, lsl #3]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	cmp	x2, #0x0
               	mov	x16, #0x2               // =2
               	csel	x2, x16, x1, ne
               	scvtf	d0, x2
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	mov	x20, #0x1               // =1
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x2, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x0, x20, #0x2
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	sub	x0, x20, x0, lsr #32
               	lsl	x0, x0, #1
               	scvtf	d1, x0
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x0, x21
               	mov	x2, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x28
               	b.le	<addr>
               	mov	x23, #0x0               // =0
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mul	x2, x0, x3
               	lsr	x2, x2, #32
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cmp	x2, #0x0
               	mov	x16, #0x4               // =4
               	mov	x17, #-0x4              // =-4
               	csel	x5, x16, x17, ne
               	scvtf	s0, x5
               	str	s0, [x4, x0, lsl #2]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	cmp	x2, #0x0
               	mov	x16, #0x2               // =2
               	csel	x2, x16, x1, ne
               	scvtf	s0, x2
               	str	s0, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	mov	x20, #0x1               // =1
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x2, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x0, x20, #0x2
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	sub	x0, x20, x0, lsr #32
               	lsl	x0, x0, #1
               	scvtf	s1, x0
               	fcmp	s0, s1
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x0, x21
               	mov	x2, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x28
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	cbz	x23, <addr>
               	mov	x0, x23
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	add	x1, x0, #0xa
               	cmp	x0, #0x0
               	csel	x23, x1, xzr, ne
               	b	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x23, #0x5               // =5
               	b	<addr>
               	mov	x23, #0x4               // =4
               	b	<addr>
               	mov	x23, #0x3               // =3
               	b	<addr>
               	mov	x23, #0x2               // =2
               	b	<addr>
               	mov	x23, #0x1               // =1
               	b	<addr>
