
if_converted_arms.aarch64:	file format elf64-littleaarch64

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

<makeq>:
               	neg	x1, x0
               	mov	w0, w0
               	orr	x0, x0, x1, lsl #32
               	ret

<narrow_compare_in_arm>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x0
               	mov	x0, #0x7                // =7
               	bl	<addr>
               	lsr	x1, x0, #32
               	cmp	w0, #0x7
               	cset	x0, eq
               	cmp	x20, #0x12
               	csel	x0, x0, xzr, eq
               	cmn	w1, #0x7
               	cset	x1, eq
               	cmp	x0, #0x0
               	csel	x0, x1, xzr, ne
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<late_operands>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	ldrsh	x8, [x29, #0x18]
               	ldrsw	x9, [x29, #0x20]
               	add	x8, x8, x8, lsl #1
               	sub	x9, x9, #0x1
               	ldrsb	x10, [x29, #0x10]
               	cmp	w10, #0x0
               	csel	x8, x8, x9, gt
               	add	x8, x8, x8, lsl #2
               	add	x6, x6, w8, sxtw
               	ldrsb	x8, [x29, #0x10]
               	add	x6, x6, x8
               	add	x0, x6, x0
               	add	x0, x0, x1
               	add	x0, x0, x2
               	add	x0, x0, x3
               	add	x0, x0, x4
               	add	x0, x0, x5
               	add	x0, x0, x7
               	ldp	x29, x30, [sp], #0x10
               	ret

<swap_if>:
               	tst	x2, #0x1
               	csel	x3, x1, x0, ne
               	csel	x0, x0, x1, ne
               	mov	x1, #0xa                // =10
               	madd	x0, x3, x1, x0
               	ret

<diamond>:
               	sub	x2, x1, x0
               	sub	x3, x0, x1
               	cmp	x0, x1
               	csel	x0, x2, x3, lt
               	ret

<count_below>:
               	mov	x4, x0
               	sxtw	x1, w1
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x8
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffffc
               	lsl	x5, x0, #2
               	mov	x3, #0x0                // =0
               	dup	v1.4s, w2
               	movi	v0.2d, #0000000000000000
               	ldr	q2, [x4, x3]
               	cmgt	v2.4s, v1.4s, v2.4s
               	sub	v0.4s, v0.4s, v2.4s
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	mov	w3, v0.s[0]
               	cmp	w0, w1
               	b.ge	<addr>
               	ldrsw	x6, [x4, x0, lsl #2]
               	cmp	w6, w2
               	cinc	x3, x3, lt
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x3
               	ret
               	mov	x3, x0
               	b	<addr>

<inc_unless>:
               	cmp	w1, #0x0
               	cinc	x0, x0, eq
               	ret

<scale>:
               	fmov	d1, #1.50000000
               	adrp	x16, <page>
               	ldr	d2, [x16, #0x40]
               	cmp	w0, #0x0
               	fcsel	d1, d1, d2, ne
               	fmul	d0, d1, d0
               	ret

<umax>:
               	cmp	w0, w1
               	csel	x0, x0, x1, hi
               	ret

<pick_ne>:
               	fcmp	d0, d1
               	csel	x0, x0, x1, ne
               	ret

<pick_eq>:
               	fcmp	d0, d1
               	csel	x0, x0, x1, eq
               	ret

<pick_lt>:
               	fcmpe	d0, d1
               	csel	x0, x0, x1, mi
               	ret

<on_byte>:
               	ldrsb	x0, [x0]
               	cmp	x0, #0x0
               	csel	x0, x1, x2, ne
               	ret

<on_int_zero>:
               	ldrsw	x0, [x0]
               	cmp	w0, #0x0
               	csel	x0, x2, x1, ne
               	ret

<on_long>:
               	ldr	x0, [x0]
               	cmp	x0, #0x0
               	csel	x0, x2, x1, ne
               	ret

<on_param>:
               	cmp	w0, #0x0
               	csel	x0, x2, x1, ne
               	ret

<load_then_store>:
               	ldrsb	x3, [x0]
               	strb	wzr, [x0]
               	cmp	w3, #0x0
               	csel	x0, x1, x2, ne
               	ret

<main>:
               	str	d8, [sp, #-0x90]!
               	stp	x20, x21, [sp, #0x10]
               	str	x22, [sp, #0x20]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	mov	x0, #0x12               // =18
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	mov	x0, #0x11               // =17
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	add	x0, sp, #0x58
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x1, #0x8                // =8
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	add	x0, sp, #0x58
               	mov	x1, #0x8                // =8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	fmov	d0, #2.00000000
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x48]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	fmov	d1, d0
               	fmov	d0, #1.00000000
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	str	xzr, [sp, #0x78]
               	ldr	d1, [sp, #0x78]
               	ldr	d2, [sp, #0x78]
               	fdiv	d8, d1, d2
               	fmov	d1, #2.00000000
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	fmov	d0, #1.00000000
               	fmov	d1, d0
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.ne	<addr>
               	fmov	d1, #1.00000000
               	fmov	d0, d8
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	fmov	d0, #1.00000000
               	fmov	d1, d0
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.ne	<addr>
               	fmov	d0, d8
               	fmov	d1, d8
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	fmov	d0, #2.00000000
               	fmov	d1, #1.00000000
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.ne	<addr>
               	fmov	d1, #1.00000000
               	fmov	d0, d8
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.ne	<addr>
               	fmov	d0, #1.00000000
               	fmov	d1, d8
               	mov	x0, #0x5                // =5
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w16, [x1]
               	strh	w16, [x0]
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	mov	x20, #0x0               // =0
               	add	x0, sp, #0x30
               	add	x0, x0, x20
               	mov	x21, #0x5               // =5
               	mov	x22, #0x7               // =7
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	cmp	x20, #0x0
               	mov	x16, #0x5               // =5
               	csel	x1, x16, x22, ne
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, sp, #0x38
               	add	x0, x0, x20, lsl #2
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	cmp	x20, #0x0
               	mov	x16, #0x7               // =7
               	csel	x1, x16, x21, ne
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, sp, #0x48
               	add	x0, x0, x20, lsl #3
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	cmp	x20, #0x0
               	mov	x16, #0x7               // =7
               	csel	x1, x16, x21, ne
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x21
               	bl	<addr>
               	cmp	x20, #0x0
               	csel	x1, x22, x21, ne
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x2
               	b.lt	<addr>
               	mov	x0, #0x3                // =3
               	strb	w0, [sp, #0x40]
               	add	x0, sp, #0x40
               	mov	x1, #0x5                // =5
               	mov	x2, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	ldrsb	x0, [sp, #0x40]
               	cbz	w0, <addr>
               	mov	x0, #0x14               // =20
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	mov	x0, #0x13               // =19
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	mov	x0, #0x12               // =18
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	mov	x0, #0x11               // =17
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x90
               	ret
