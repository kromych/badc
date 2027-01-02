
fp_sign_bit_operations.aarch64:	file format elf64-littleaarch64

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

<bitsf>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<off>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	w0, [sp, #0x8]
               	ldr	s0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<absd>:
               	fabs	d0, d0
               	ret

<negd>:
               	fneg	d0, d0
               	ret

<nabsd>:
               	fabs	d0, d0
               	fneg	d0, d0
               	ret

<absf>:
               	fabs	s0, s0
               	ret

<negf>:
               	fneg	s0, s0
               	ret

<sum_abs>:
               	mov	x3, x0
               	sxtw	x1, w1
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x4
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffffe
               	lsl	x4, x0, #3
               	mov	x2, #0x0                // =0
               	movi	d0, #0000000000000000
               	ldr	q1, [x3, x2]
               	fabs	v2.2d, v1.2d
               	fneg	v1.2d, v1.2d
               	fsub	v1.2d, v2.2d, v1.2d
               	mov	d2, v1.d[1]
               	fadd	d0, d0, d1
               	fadd	d0, d0, d2
               	add	x2, x2, #0x10
               	cmp	x2, x4
               	b.ne	<addr>
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	d1, [x3, x0, lsl #3]
               	fabs	d2, d1
               	fneg	d1, d1
               	fsub	d1, d2, d1
               	fadd	d0, d0, d1
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	ret
               	movi	d0, #0000000000000000
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x230
               	stp	x20, x21, [sp]
               	str	x22, [sp, #0x10]
               	mov	x22, #-0x8000000000000000 // =-9223372036854775808
               	mov	x20, #0x0               // =0
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	ldr	d0, [x21, x20, lsl #3]
               	bl	<addr>
               	fmov	x0, d0
               	ldr	x1, [x21, x20, lsl #3]
               	and	x1, x1, #0x7fffffffffffffff
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	d0, [x21, x20, lsl #3]
               	bl	<addr>
               	fmov	x0, d0
               	ldr	x1, [x21, x20, lsl #3]
               	eor	x1, x1, x22
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	d0, [x21, x20, lsl #3]
               	bl	<addr>
               	fmov	x0, d0
               	ldr	x1, [x21, x20, lsl #3]
               	orr	x1, x1, x22
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.lo	<addr>
               	mov	x20, #0x0               // =0
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	ldr	w0, [x21, x20, lsl #2]
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	mov	x1, x0
               	ldr	w0, [x21, x20, lsl #2]
               	and	x2, x0, #0x7fffffff
               	cmp	w1, w2
               	b.ne	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	ldr	w1, [x21, x20, lsl #2]
               	eor	x1, x1, #0x80000000
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x8
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	fmov	d0, #-0.50000000
               	fmov	d1, #0.25000000
               	add	x1, sp, #0x30
               	tst	x0, #0x1
               	fcsel	d2, d0, d1, ne
               	scvtf	d3, x0
               	fmul	d2, d2, d3
               	str	d2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	fmov	d3, #-0.50000000
               	fmov	d2, #0.25000000
               	fmov	d6, #0.50000000
               	movi	d1, #0000000000000000
               	b	<addr>
               	cmp	x1, #0x0
               	fcsel	d4, d3, d2, ne
               	scvtf	d5, x0
               	fmadd	d0, d4, d5, d0
               	fadd	d1, d1, d0
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.ge	<addr>
               	and	x1, x0, #0x1
               	cbz	x1, <addr>
               	scvtf	d0, x0
               	fmul	d0, d6, d0
               	b	<addr>
               	scvtf	d0, x0
               	fmul	d0, d2, d0
               	b	<addr>
               	str	d1, [sp, #0x28]
               	add	x0, sp, #0x30
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	ldr	d1, [sp, #0x28]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
