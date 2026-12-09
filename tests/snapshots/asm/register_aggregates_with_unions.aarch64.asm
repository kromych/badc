
register_aggregates_with_unions.aarch64:	file format elf64-littleaarch64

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

<make_int>:
               	mov	w0, w0
               	mov	x17, #0x5a00000000      // =386547056640
               	orr	x0, x0, x17
               	ret

<make_double>:
               	mov	x1, #0x7                // =7
               	fmov	x0, d0
               	ret

<step>:
               	cmp	x1, #0x7
               	b.ne	<addr>
               	fmov	d0, x0
               	fmov	d1, #2.00000000
               	sxtw	x0, w2
               	scvtf	d2, x0
               	fmadd	d0, d0, d1, d2
               	fmov	x0, d0
               	eor	x1, x1, x3
               	ret
               	sxtw	x2, w2
               	add	x0, x0, x2
               	b	<addr>

<swap_fi>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp, #0x8]
               	ldrsw	x0, [sp, #0xc]
               	scvtf	s0, x0
               	str	s0, [sp]
               	ldr	s0, [sp, #0x8]
               	fcvtzs	x0, s0
               	str	w0, [sp, #0x4]
               	ldr	x0, [sp]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<bump>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	lsr	x0, x1, #16
               	strh	w0, [sp, #0xa]
               	ldrb	w0, [sp]
               	add	x0, x0, #0x1
               	strb	w0, [sp]
               	ldr	s0, [sp, #0x4]
               	fmov	s1, #2.00000000
               	fmul	s0, s0, s1
               	str	s0, [sp, #0x4]
               	sxth	x0, w1
               	sub	x0, x0, #0x3
               	strh	w0, [sp, #0x8]
               	sxth	x1, w0
               	ldr	x0, [sp]
               	and	x1, x1, #0xffff
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<mix>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x3, sp, #0x10
               	str	x0, [sp, #0x10]
               	str	x1, [sp, #0x18]
               	mov	x0, sp
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	cbz	w2, <addr>
               	ldr	s0, [sp, #0x10]
               	ldrsw	x0, [sp, #0x14]
               	scvtf	s1, x0
               	fadd	s0, s0, s1
               	str	s0, [sp]
               	ldr	x0, [sp, #0x18]
               	add	x1, x0, x0, lsl #1
               	str	x1, [sp, #0x8]
               	ldr	x0, [sp]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	ldrsw	x1, [sp, #0x14]
               	add	x0, x0, x1
               	str	w0, [sp]
               	b	<addr>

<through>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, #0x0                // =0
               	adrp	x3, <page>
               	mov	x5, sp
               	b	<addr>
               	add	x2, x2, #0x1
               	mov	x0, x4
               	cmp	w2, w1
               	b.ge	<addr>
               	sub	x4, x0, #0x10
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x5]
               	ldur	x6, [x0, #-0x8]
               	cmp	x6, #0x7
               	b.ne	<addr>
               	ldrsw	x6, [x3, #0x20]
               	ldur	d0, [x0, #-0x10]
               	fcvtzs	x0, d0
               	add	x0, x6, x0
               	str	w0, [x3, #0x20]
               	b	<addr>
               	ldrsw	x6, [x3, #0x20]
               	ldursw	x0, [x0, #-0x10]
               	add	x0, x6, x0
               	str	w0, [x3, #0x20]
               	b	<addr>
               	mov	x1, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrsw	x1, [x0]
               	add	x1, x1, #0x1
               	str	w1, [x0]
               	ldr	x2, [x0]
               	ldr	x1, [x0, #0x8]
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	mov	x0, #-0x5               // =-5
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	mov	x2, x0
               	mov	x3, x1
               	cmn	w2, #0x5
               	b.ne	<addr>
               	ubfx	x0, x2, #32, #8
               	cmp	w0, #0x5a
               	b.ne	<addr>
               	cmp	x3, #0x3
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.25000000
               	str	x2, [sp, #0x8]
               	str	x3, [sp]
               	bl	<addr>
               	ldr	x2, [sp, #0x8]
               	ldr	x3, [sp]
               	fmov	d0, x0
               	fmov	d1, #1.25000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	cmp	x1, #0x7
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	fmov	d0, x0
               	fmov	d1, #-2.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	cmp	x1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x10               // =16
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	x0, [sp, #0x60]
               	str	x1, [sp, #0x68]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x2, x2, #0x8
               	mov	x3, #0x1                // =1
               	mov	x16, x2
               	mov	x2, x0
               	mov	x0, x16
               	mov	x16, x1
               	mov	x1, x3
               	mov	x3, x16
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x2, x2, #0x18
               	cmp	x0, x2
               	b.ne	<addr>
               	cmp	x1, #0x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x60
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x0, [x0]
               	bl	<addr>
               	str	x0, [sp, #0x68]
               	ldr	s0, [sp, #0x68]
               	fmov	s1, #9.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x6c]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x61               // =97
               	movk	x0, #0x3fc0, lsl #48
               	mov	x1, #0xa                // =10
               	bl	<addr>
               	str	x0, [sp, #0x60]
               	strh	w1, [sp, #0x68]
               	lsr	x0, x1, #16
               	strh	w0, [sp, #0x6a]
               	ldrb	w0, [sp, #0x60]
               	cmp	w0, #0x62
               	b.ne	<addr>
               	ldr	s0, [sp, #0x64]
               	fmov	s1, #3.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	sxth	x0, w1
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3f000000         // =1056964608
               	movk	x0, #0x2, lsl #32
               	mov	x1, #0x5                // =5
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	str	x0, [sp, #0x60]
               	str	x1, [sp, #0x68]
               	ldr	s0, [sp, #0x60]
               	fmov	s1, #2.50000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x64]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	cmp	x1, #0xf
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x28               // =40
               	movk	x0, #0x2, lsl #32
               	mov	x1, #-0x1               // =-1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	cmp	w0, #0x2a
               	b.ne	<addr>
               	cmn	x1, #0x3
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	x0, [sp, #0x30]
               	str	x1, [sp, #0x38]
               	fmov	d0, #2.00000000
               	bl	<addr>
               	str	x0, [sp, #0x40]
               	str	x1, [sp, #0x48]
               	mov	x0, #0x3                // =3
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	x0, [sp, #0x50]
               	str	x1, [sp, #0x58]
               	mov	x0, #0x4                // =4
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	add	x2, sp, #0x30
               	str	x0, [sp, #0x60]
               	str	x1, [sp, #0x68]
               	add	x0, x2, #0x40
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	str	x0, [sp, #0x20]
               	str	x1, [sp, #0x28]
               	ldrsw	x2, [sp, #0x20]
               	cmp	w2, #0x1
               	b.ne	<addr>
               	cmp	x1, #0x7
               	b.ne	<addr>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	cmp	w1, #0x9
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, sp, #0x10
               	str	x0, [x2]
               	fmov	d0, #2.00000000
               	str	d0, [sp, #0x18]
               	add	x1, sp, #0x28
               	add	x0, sp, #0x18
               	ldr	x16, [x0]
               	str	x16, [x1]
               	ldrb	w0, [sp, #0x18]
               	add	x0, x0, #0x1
               	strb	w0, [sp, #0x28]
               	mov	x0, x2
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
