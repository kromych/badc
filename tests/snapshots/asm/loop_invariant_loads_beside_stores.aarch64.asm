
loop_invariant_loads_beside_stores.aarch64:	file format elf64-littleaarch64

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

<pull>:
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q5, [x0]
               	ldur	q0, [x0, #0x38]
               	fsub	v3.2d, v5.2d, v0.2d
               	ldr	d6, [x0, #0x10]
               	ldr	d0, [x0, #0x48]
               	fsub	d4, d6, d0
               	ldur	q1, [x0, #0x18]
               	ldr	d0, [x0, #0x68]
               	fmls	v1.2d, v3.2d, v0.d[0]
               	ldr	d2, [x0, #0x28]
               	fmsub	d21, d4, d0, d2
               	ldr	q2, [x0, #0x50]
               	ldr	d0, [x0, #0x30]
               	fmla	v2.2d, v3.2d, v0.d[0]
               	ldr	d3, [x0, #0x60]
               	fmadd	d3, d4, d0, d3
               	str	d3, [x0, #0x60]
               	ldr	q19, [x0, #0x70]
               	fsub	v3.2d, v5.2d, v19.2d
               	fmov	d22, d3
               	mov	d23, v3.d[1]
               	ldr	d20, [x0, #0x80]
               	fsub	d4, d6, d20
               	ldr	d7, [x0, #0xa0]
               	fmls	v1.2d, v3.2d, v7.d[0]
               	fmsub	d24, d4, d7, d21
               	ldr	d3, [x0, #0x88]
               	fmadd	d3, d22, d0, d3
               	str	d3, [x0, #0x88]
               	ldr	d3, [x0, #0x90]
               	fmadd	d3, d23, d0, d3
               	str	d3, [x0, #0x90]
               	ldr	d3, [x0, #0x98]
               	fmadd	d3, d4, d0, d3
               	str	d3, [x0, #0x98]
               	ldur	q3, [x0, #0xa8]
               	fsub	v4.2d, v5.2d, v3.2d
               	ldr	d3, [x0, #0xb8]
               	fsub	d21, d6, d3
               	ldr	d3, [x0, #0xd8]
               	fmls	v1.2d, v4.2d, v3.d[0]
               	fmsub	d22, d21, d3, d24
               	ldr	q3, [x0, #0xc0]
               	fmla	v3.2d, v4.2d, v0.d[0]
               	ldr	d4, [x0, #0xd0]
               	fmadd	d23, d21, d0, d4
               	ldr	q4, [x0, #0xe0]
               	fsub	v5.2d, v5.2d, v4.2d
               	fmov	d24, d4
               	fmov	d25, d5
               	mov	d26, v4.d[1]
               	mov	d27, v5.d[1]
               	ldr	d21, [x0, #0xf0]
               	fsub	d6, d6, d21
               	ldr	d21, [x0, #0x110]
               	fmls	v1.2d, v5.2d, v21.d[0]
               	stur	q1, [x0, #0x18]
               	fmsub	d1, d6, d21, d22
               	str	d1, [x0, #0x28]
               	ldr	d1, [x0, #0xf8]
               	fmadd	d21, d25, d0, d1
               	ldr	d1, [x0, #0x100]
               	fmadd	d22, d27, d0, d1
               	ldr	d1, [x0, #0x108]
               	fmadd	d0, d6, d0, d1
               	str	d0, [x0, #0x108]
               	ldur	q1, [x0, #0x38]
               	fsub	v0.2d, v1.2d, v19.2d
               	fmls	v2.2d, v0.2d, v7.d[0]
               	fsub	v5.2d, v1.2d, v4.2d
               	fmov	d25, d0
               	mov	d27, v0.d[1]
               	fmov	d28, d5
               	mov	d29, v5.d[1]
               	ldr	d6, [x0, #0x48]
               	fsub	d19, d6, d20
               	ldr	d0, [x0, #0x60]
               	fmsub	d20, d19, d7, d0
               	ldr	d7, [x0, #0x88]
               	ldr	d0, [x0, #0x68]
               	fmadd	d7, d25, d0, d7
               	str	d7, [x0, #0x88]
               	ldr	d7, [x0, #0x90]
               	fmadd	d7, d27, d0, d7
               	str	d7, [x0, #0x90]
               	ldr	d7, [x0, #0x98]
               	fmadd	d7, d19, d0, d7
               	str	d7, [x0, #0x98]
               	ldur	q7, [x0, #0xa8]
               	fsub	v1.2d, v1.2d, v7.2d
               	fmla	v3.2d, v1.2d, v0.d[0]
               	ldr	d7, [x0, #0xb8]
               	fsub	d7, d6, d7
               	ldr	d19, [x0, #0xd8]
               	fmls	v2.2d, v1.2d, v19.d[0]
               	fmsub	d19, d7, d19, d20
               	fmadd	d20, d7, d0, d23
               	ldr	d7, [x0, #0xf0]
               	fsub	d6, d6, d7
               	ldr	d1, [x0, #0x110]
               	fmls	v2.2d, v5.2d, v1.d[0]
               	str	q2, [x0, #0x50]
               	fmsub	d2, d6, d1, d19
               	str	d2, [x0, #0x60]
               	fmadd	d19, d28, d0, d21
               	fmadd	d2, d29, d0, d22
               	str	d2, [x0, #0x100]
               	ldr	d2, [x0, #0x108]
               	fmadd	d0, d6, d0, d2
               	str	d0, [x0, #0x108]
               	ldr	q0, [x0, #0x70]
               	fmov	d21, d0
               	mov	d22, v0.d[1]
               	ldur	q2, [x0, #0xa8]
               	fsub	v2.2d, v0.2d, v2.2d
               	fmov	d23, d2
               	mov	d25, v2.d[1]
               	ldr	d5, [x0, #0x80]
               	ldr	d0, [x0, #0xb8]
               	fsub	d6, d5, d0
               	ldr	d27, [x0, #0x88]
               	ldr	d0, [x0, #0xd8]
               	fmsub	d23, d23, d0, d27
               	ldr	d27, [x0, #0x90]
               	fmsub	d25, d25, d0, d27
               	ldr	d27, [x0, #0x98]
               	fmsub	d27, d6, d0, d27
               	ldr	d0, [x0, #0xa0]
               	fmla	v3.2d, v2.2d, v0.d[0]
               	fmadd	d20, d6, d0, d20
               	fsub	d2, d21, d24
               	fsub	d6, d22, d26
               	fsub	d5, d5, d7
               	fmsub	d21, d2, d1, d23
               	str	d21, [x0, #0x88]
               	fmsub	d21, d6, d1, d25
               	str	d21, [x0, #0x90]
               	fmsub	d21, d5, d1, d27
               	str	d21, [x0, #0x98]
               	fmadd	d19, d2, d0, d19
               	ldr	d2, [x0, #0x100]
               	fmadd	d6, d6, d0, d2
               	ldr	d2, [x0, #0x108]
               	fmadd	d5, d5, d0, d2
               	ldur	q0, [x0, #0xa8]
               	fsub	v0.2d, v0.2d, v4.2d
               	fmls	v3.2d, v0.2d, v1.d[0]
               	fmov	d4, d0
               	mov	d21, v0.d[1]
               	ldr	d0, [x0, #0xb8]
               	fsub	d2, d0, d7
               	str	q3, [x0, #0xc0]
               	fmsub	d0, d2, d1, d20
               	str	d0, [x0, #0xd0]
               	ldr	d0, [x0, #0xd8]
               	fmadd	d1, d4, d0, d19
               	str	d1, [x0, #0xf8]
               	fmadd	d1, d21, d0, d6
               	fmadd	d0, d2, d0, d5
               	stp	d1, d0, [x0, #0x100]
               	ret

<next_row>:
               	sxtw	x2, w0
               	tbnz	w2, #0x1f, <addr>
               	cmp	w2, #0xe
               	b.le	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, x2, #0x1
               	mov	x5, #0xa                // =10
               	mov	x2, x0
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	x6, [x3, x4, lsl #3]
               	add	x2, x2, x6
               	mul	x6, x0, x5
               	sxtw	x6, w6
               	str	x6, [x3, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<odd_even>:
               	sxtw	x2, w0
               	tbnz	w2, #0x1f, <addr>
               	cmp	w2, #0x7
               	b.le	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	lsl	x2, x2, #1
               	add	x4, x2, #0x1
               	mov	x2, x0
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	x5, [x3, x4, lsl #3]
               	add	x2, x2, x5
               	lsl	x5, x0, #1
               	str	x0, [x3, w5, sxtw #3]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<wrapped>:
               	sxtw	x3, w0
               	tbnz	w3, #0x1f, <addr>
               	cmp	w3, #0x7
               	b.le	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x5, #0x38               // =56
               	madd	x3, x3, x5, x4
               	add	x1, x1, #0x1
               	madd	x4, x1, x5, x4
               	mov	x1, x0
               	cmp	w0, w2
               	b.ge	<addr>
               	ldr	x5, [x3, #0x8]
               	add	x1, x1, x5
               	add	x5, x0, #0x64
               	sxtw	x5, w5
               	str	x5, [x4]
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x0, x1
               	ret

<zero_trip>:
               	mov	x2, #0x0                // =0
               	mov	x3, #0x38               // =56
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	movi	d0, #0000000000000000
               	cmp	w2, w1
               	b.ge	<addr>
               	ldr	d1, [x0, #0x30]
               	fadd	d0, d0, d1
               	madd	x5, x2, x3, x4
               	str	d0, [x5, #0x18]
               	add	x2, x2, #0x1
               	cmp	w2, w1
               	b.lt	<addr>
               	fcvtzs	x0, d0
               	ret

<through>:
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	movi	d0, #0000000000000000
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	d1, [x3, #0xa0]
               	fadd	d0, d0, d1
               	scvtf	d1, x0
               	str	d1, [x2]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	ret

<local_kept>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	cmp	w0, w1
               	b.ge	<addr>
               	add	x2, x2, #0x4
               	str	x2, [x3, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<local_escaped>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x3, x0
               	mov	x2, sp
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	add	x2, x2, #0x8
               	str	x2, [x3]
               	mov	x2, x0
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	x4, [sp, #0x8]
               	add	x2, x2, x4
               	ldr	x4, [x3]
               	str	x0, [x4]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	d0, [x1, #0x18]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldr	d1, [x2]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x20]
               	ldr	d1, [x2, #0x8]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x28]
               	ldr	d1, [x2, #0x10]
               	fcmp	d0, d1
               	b.eq	<addr>
               	add	x0, x0, #0x1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	d0, [x1, #0x50]
               	ldr	d1, [x2, #0x18]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x58]
               	ldr	d1, [x2, #0x20]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x60]
               	ldr	d1, [x2, #0x28]
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x3, #0x2                // =2
               	ldr	d0, [x1, #0x88]
               	ldr	d1, [x2, #0x30]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x90]
               	ldr	d1, [x2, #0x38]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x98]
               	ldr	d1, [x2, #0x40]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, x3
               	b	<addr>
               	mov	x4, #0x3                // =3
               	ldr	d0, [x1, #0xc0]
               	ldr	d1, [x2, #0x48]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0xc8]
               	ldr	d1, [x2, #0x50]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0xd0]
               	ldr	d1, [x2, #0x58]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, x4
               	b	<addr>
               	mov	x4, #0x4                // =4
               	ldr	d0, [x1, #0xf8]
               	ldr	d1, [x2, #0x60]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x100]
               	ldr	d1, [x2, #0x68]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x1, #0x108]
               	ldr	d1, [x2, #0x70]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, x4
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x0, [x1]
               	str	x0, [x1, #0x8]
               	str	x0, [x1, #0x10]
               	str	x0, [x1, #0x18]
               	str	x0, [x1, #0x20]
               	str	x0, [x1, #0x28]
               	str	x0, [x1, #0x30]
               	str	x0, [x1, #0x38]
               	str	x0, [x1, #0x40]
               	str	x0, [x1, #0x48]
               	str	x0, [x1, #0x50]
               	str	x0, [x1, #0x58]
               	str	x0, [x1, #0x60]
               	str	x0, [x1, #0x68]
               	str	x0, [x1, #0x70]
               	str	x0, [x1, #0x78]
               	mov	x0, x3
               	mov	x1, #0x6                // =6
               	bl	<addr>
               	cmp	x0, #0x40
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	xzr, [x2]
               	mov	x0, #0x1                // =1
               	str	x0, [x2, #0x8]
               	mov	x0, #0x2                // =2
               	str	x0, [x2, #0x10]
               	mov	x0, #0x3                // =3
               	str	x0, [x2, #0x18]
               	mov	x1, #0x4                // =4
               	str	x1, [x2, #0x20]
               	mov	x1, #0x5                // =5
               	str	x1, [x2, #0x28]
               	mov	x1, #0x6                // =6
               	str	x1, [x2, #0x30]
               	mov	x1, #0x7                // =7
               	str	x1, [x2, #0x38]
               	mov	x1, #0x8                // =8
               	str	x1, [x2, #0x40]
               	mov	x3, #0x9                // =9
               	str	x3, [x2, #0x48]
               	mov	x3, #0xa                // =10
               	str	x3, [x2, #0x50]
               	mov	x3, #0xb                // =11
               	str	x3, [x2, #0x58]
               	mov	x3, #0xc                // =12
               	str	x3, [x2, #0x60]
               	mov	x3, #0xd                // =13
               	str	x3, [x2, #0x68]
               	mov	x3, #0xe                // =14
               	str	x3, [x2, #0x70]
               	mov	x3, #0xf                // =15
               	str	x3, [x2, #0x78]
               	bl	<addr>
               	cmp	x0, #0x38
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x9                // =9
               	str	x1, [x0, #0xb0]
               	mov	x0, #0x3                // =3
               	mov	x1, #0x6db9             // =28089
               	movk	x1, #0xb6db, lsl #16
               	movk	x1, #0xdb6d, lsl #32
               	movk	x1, #0x6db6, lsl #48
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	cmp	x0, #0x138
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0xa0
               	fmov	d0, #11.00000000
               	str	d0, [x0]
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	fmov	d1, #14.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	cmp	x0, #0x10
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x10
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x8
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x4
               	b	<addr>
               	mov	x0, x4
               	b	<addr>
               	mov	x0, x4
               	b	<addr>
               	mov	x0, x4
               	b	<addr>
               	mov	x0, x3
               	b	<addr>
               	mov	x0, x3
               	b	<addr>
