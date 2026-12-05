
vectorize_slp_lanes.aarch64:	file format elf64-littleaarch64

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

<pair_fma_f64>:
               	ldr	q2, [x0]
               	ldr	q3, [x1]
               	fsub	v3.2d, v2.2d, v3.2d
               	fmls	v2.2d, v3.2d, v1.d[0]
               	ldr	d4, [x0, #0x10]
               	ldr	d5, [x1, #0x10]
               	fsub	d5, d4, d5
               	str	q2, [x0]
               	fmsub	d1, d5, d1, d4
               	str	d1, [x0, #0x10]
               	ldr	q1, [x1]
               	fmla	v1.2d, v3.2d, v0.d[0]
               	str	q1, [x1]
               	ldr	d1, [x1, #0x10]
               	fmadd	d0, d5, d0, d1
               	str	d0, [x1, #0x10]
               	ret

<quad_add_f64>:
               	ldr	q0, [x1]
               	ldr	q1, [x2]
               	fadd	v0.2d, v0.2d, v1.2d
               	str	q0, [x0]
               	ldr	q0, [x1, #0x10]
               	ldr	q1, [x2, #0x10]
               	fadd	v0.2d, v0.2d, v1.2d
               	str	q0, [x0, #0x10]
               	ret

<quad_shift_i32>:
               	ldr	q0, [x1]
               	ldr	q1, [x2]
               	sub	v0.4s, v0.4s, v1.4s
               	shl	v0.4s, v0.4s, #0x2
               	str	q0, [x0]
               	ret

<oct_shl_promo_i16>:
               	ldr	q0, [x1]
               	ldr	q1, [x2]
               	add	v0.8h, v0.8h, v1.8h
               	shl	v0.8h, v0.8h, #0x3
               	str	q0, [x0]
               	ret

<oct_shr_promo_i16>:
               	ldrsh	x3, [x1]
               	ldrsh	x4, [x2]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0]
               	ldrsh	x3, [x1, #0x2]
               	ldrsh	x4, [x2, #0x2]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0, #0x2]
               	ldrsh	x3, [x1, #0x4]
               	ldrsh	x4, [x2, #0x4]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0, #0x4]
               	ldrsh	x3, [x1, #0x6]
               	ldrsh	x4, [x2, #0x6]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0, #0x6]
               	ldrsh	x3, [x1, #0x8]
               	ldrsh	x4, [x2, #0x8]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0, #0x8]
               	ldrsh	x3, [x1, #0xa]
               	ldrsh	x4, [x2, #0xa]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0, #0xa]
               	ldrsh	x3, [x1, #0xc]
               	ldrsh	x4, [x2, #0xc]
               	add	x3, x3, x4
               	asr	x3, x3, #3
               	strh	w3, [x0, #0xc]
               	ldrsh	x1, [x1, #0xe]
               	ldrsh	x2, [x2, #0xe]
               	add	x1, x1, x2
               	asr	x1, x1, #3
               	strh	w1, [x0, #0xe]
               	ret

<copy_ptrs_and_store>:
               	ldr	q0, [x0]
               	mov	x0, v0.d[0]
               	str	q0, [x1]
               	ldr	x1, [x2]
               	add	x1, x1, #0x5
               	str	x1, [x0]
               	ldr	x1, [x2, #0x8]
               	add	x1, x1, #0x7
               	str	x1, [x0, #0x8]
               	ret

<cross_seed_interleave>:
               	add	x7, x2, #0x1
               	add	x3, x3, #0x1
               	str	x3, [x0, w7, uxtw #3]
               	ldr	x3, [x0]
               	add	x2, x2, #0x2
               	add	x4, x4, #0x1
               	str	x4, [x0, w2, uxtw #3]
               	ldr	x0, [x0, #0x8]
               	add	x2, x3, x5
               	str	x2, [x1]
               	add	x0, x0, x6
               	str	x0, [x1, #0x8]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x180
               	sub	x0, x29, #0xb0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0x98
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	fmov	d0, #0.25000000
               	fmov	d1, #0.50000000
               	bl	<addr>
               	ldur	d0, [x29, #-0xb0]
               	fmov	d1, #6.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldur	d1, [x29, #-0xa8]
               	fmov	d0, #12.00000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	ldur	d1, [x29, #-0xa0]
               	fmov	d2, #18.00000000
               	fcmp	d1, d2
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	d1, [x29, #-0x98]
               	fmov	d2, #4.00000000
               	fcmp	d1, d2
               	b.ne	<addr>
               	ldur	d1, [x29, #-0x90]
               	fmov	d2, #8.00000000
               	fcmp	d1, d2
               	b.ne	<addr>
               	ldur	d1, [x29, #-0x88]
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x29, #0x80
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x2, x29, #0x60
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x0, x29, #0x40
               	bl	<addr>
               	ldur	d1, [x29, #-0x40]
               	fmov	d0, #2.00000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	ldur	d1, [x29, #-0x38]
               	fmov	d2, #3.00000000
               	fcmp	d1, d2
               	b.ne	<addr>
               	ldur	d1, [x29, #-0x30]
               	fcmp	d1, d0
               	b.ne	<addr>
               	ldur	d0, [x29, #-0x28]
               	fmov	d1, #7.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x29, #0x180
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x2, x29, #0x170
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x0, x29, #0x160
               	bl	<addr>
               	ldrsw	x0, [sp, #0x20]
               	cmp	w0, #0x30
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x24]
               	cmn	w0, #0x28
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x28]
               	cmp	w0, #0x12c
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x2c]
               	cmp	w0, #0x1c
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x29, #0x150
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x2, x29, #0x140
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x0, x29, #0x130
               	bl	<addr>
               	ldrsh	x0, [sp, #0x50]
               	mov	x17, #0x1388            // =5000
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x52]
               	mov	x17, #-0x1388           // =-5000
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x54]
               	cmp	w0, #0x10
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x56]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsh	x0, [sp, #0x58]
               	mov	x17, #0x1d4c            // =7500
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x5a]
               	mov	x17, #-0x1d4c           // =-7500
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x5c]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x5e]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x120
               	sub	x1, x29, #0x150
               	sub	x2, x29, #0x140
               	bl	<addr>
               	ldrsh	x0, [sp, #0x64]
               	cmp	w0, #0x400
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x66]
               	cmp	w0, #0x80
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x6c]
               	cmp	w0, #0x40
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x6e]
               	cmp	w0, #0x80
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x110
               	stp	xzr, xzr, [x0]
               	sub	x1, x29, #0x100
               	stp	xzr, xzr, [x1]
               	stur	x0, [x29, #-0xf0]
               	stur	x1, [x29, #-0xe8]
               	sub	x1, x29, #0xe0
               	stp	xzr, xzr, [x1]
               	sub	x2, x29, #0xd0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x0, x29, #0xf0
               	bl	<addr>
               	ldur	x0, [x29, #-0xe0]
               	sub	x1, x29, #0x110
               	cmp	x0, x1
               	b.ne	<addr>
               	ldur	x0, [x29, #-0xd8]
               	sub	x1, x29, #0x100
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x70]
               	cmp	x0, #0xf
               	b.ne	<addr>
               	ldr	x0, [sp, #0x78]
               	cmp	x0, #0x1b
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0xc0
               	stp	xzr, xzr, [x1]
               	mov	x2, #0x0                // =0
               	mov	x3, #0x29               // =41
               	mov	x4, #0x3b               // =59
               	mov	x5, #0x3e8              // =1000
               	mov	x6, #0x7d0              // =2000
               	bl	<addr>
               	ldur	x0, [x29, #-0xc0]
               	cmp	x0, #0x44c
               	b.ne	<addr>
               	ldur	x0, [x29, #-0xb8]
               	cmp	x0, #0x7fa
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x180
               	ldp	x29, x30, [sp], #0x10
               	ret
