
scanf_family_stores_c99_conversions_alike.aarch64:	file format elf64-littleaarch64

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

<v_string>:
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
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	mov	x3, sp
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<v_stream>:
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
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	mov	x3, sp
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<v_wide>:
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
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	mov	x3, sp
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x170]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x160]
               	add	x29, sp, #0x160
               	mov	x24, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x23, x0, x24, lsl #5
               	ldr	x1, [x23]
               	add	x0, sp, #0x60
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	ldr	x1, [x23, #0x8]
               	add	x0, sp, #0xe0
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	cmp	w20, #0x2
               	b.eq	<addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	cmp	w20, #0x6
               	b.ne	<addr>
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, #-0x5555555555555556 // =-6148914691236517206
               	str	x0, [sp, #0x50]
               	str	x0, [sp, #0x58]
               	cbz	x22, <addr>
               	cmp	w20, #0x6
               	b.ne	<addr>
               	mov	x1, x22
               	add	x0, sp, #0x60
               	bl	<addr>
               	cbz	x22, <addr>
               	mov	x0, x22
               	bl	<addr>
               	cmp	w20, #0x3
               	b.lt	<addr>
               	cmp	w20, #0x5
               	b.lt	<addr>
               	cmp	w20, #0x6
               	b.lt	<addr>
               	mov	x0, x22
               	add	x1, sp, #0xe0
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	cbz	x22, <addr>
               	mov	x0, x22
               	bl	<addr>
               	add	x1, sp, #0x40
               	add	x0, sp, #0x50
               	ldr	w16, [x0]
               	str	w16, [x1]
               	add	x1, sp, #0x48
               	ldr	x16, [x0]
               	str	x16, [x1]
               	ldrsw	x1, [x23, #0x14]
               	neg	x2, x1
               	cmp	w1, #0x0
               	csel	x22, x2, x1, lt
               	ldrsw	x1, [x23, #0x14]
               	cmn	w1, #0x4
               	b.ne	<addr>
               	ldr	s0, [sp, #0x40]
               	fcmp	s0, s0
               	cset	x1, ne
               	add	x2, sp, #0x50
               	ldrb	w0, [x2, w22, sxtw]
               	cmp	w0, #0xaa
               	mov	x0, #0x1                // =1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w22, #0x0
               	cset	x3, ne
               	cmp	w20, #0x4
               	csel	x3, x3, x0, ge
               	cbz	x3, <addr>
               	sub	x3, x22, #0x1
               	ldrb	w3, [x2, w3, sxtw]
               	cmp	w3, #0x0
               	cset	x3, eq
               	cbz	x3, <addr>
               	ldrb	w0, [x2, w22, sxtw]
               	cmp	w0, #0x0
               	cset	x0, eq
               	ldrsw	x2, [x23, #0x10]
               	cmp	w21, w2
               	b.ne	<addr>
               	cbz	w1, <addr>
               	cbnz	w0, <addr>
               	b	<addr>
               	mov	x3, x0
               	b	<addr>
               	cmn	w1, #0x8
               	b.ne	<addr>
               	ldr	d0, [sp, #0x48]
               	fcmp	d0, d0
               	cset	x1, ne
               	b	<addr>
               	ldr	x1, [x23, #0x18]
               	sxtw	x2, w22
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x1, eq
               	b	<addr>
               	add	x0, sp, #0x60
               	add	x1, sp, #0xe0
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	b	<addr>
               	cmp	w20, #0x4
               	b.lt	<addr>
               	add	x0, sp, #0x60
               	add	x1, sp, #0xe0
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	b	<addr>
               	ldr	x1, [x23, #0x8]
               	mov	x0, x22
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	b	<addr>
               	cmp	w20, #0x1
               	b.lt	<addr>
               	cmp	w20, #0x2
               	b.lt	<addr>
               	ldr	x1, [x23, #0x8]
               	mov	x0, x22
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	b	<addr>
               	ldp	x0, x1, [x23]
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	b	<addr>
               	ldp	x0, x1, [x23]
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x21, x0
               	b	<addr>
               	cbz	x22, <addr>
               	ldr	x0, [x23]
               	mov	x1, x22
               	bl	<addr>
               	b	<addr>
               	mov	x22, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x7
               	b.lt	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x26
               	b.lo	<addr>
               	str	wzr, [sp, #0x30]
               	str	wzr, [sp, #0x38]
               	str	xzr, [sp, #0x40]
               	str	wzr, [sp, #0x48]
               	add	x0, sp, #0xc0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x30
               	bl	<addr>
               	add	x0, sp, #0xc0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x40
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	add	x2, sp, #0x30
               	cmp	x0, x2
               	b.eq	<addr>
               	mov	x0, #0x64               // =100
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x3, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x30]
               	cmp	w0, #0x2a
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x38]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x65               // =101
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x140
               	add	x3, sp, #0x48
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x2
               	b.ne	<addr>
               	add	x0, sp, #0x140
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	w0, [sp, #0x48]
               	cmp	w0, #0x71
               	b.eq	<addr>
               	mov	x0, #0x66               // =102
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x140
               	add	x3, sp, #0x48
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x2
               	b.ne	<addr>
               	add	x0, sp, #0x140
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	w0, [sp, #0x48]
               	cmp	w0, #0x71
               	b.eq	<addr>
               	mov	x0, #0x67               // =103
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	str	xzr, [sp, #0x58]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x30
               	add	x3, sp, #0xc0
               	add	x4, sp, #0x58
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x30]
               	cmp	w0, #0xc
               	b.ne	<addr>
               	add	x0, sp, #0xc0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	d0, [sp, #0x58]
               	fmov	d1, #3.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x68               // =104
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	bl	<addr>
               	mov	x20, x0
               	cbz	x20, <addr>
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	tbz	x0, #0x3f, <addr>
               	mov	x0, #0x69               // =105
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x30]
               	cmp	w0, #0xc
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x61
               	b.eq	<addr>
               	mov	x0, #0x6a               // =106
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
               	add	x0, x24, #0x1
               	ldp	x29, x30, [sp, #0x160]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x170
               	ret
