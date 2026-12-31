
unprototyped_calls_pass_aggregates.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	d8, d9, [sp, #-0x40]!
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	fmov	s0, #0.50000000
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s1, [x0]
               	fcvt	d8, s1
               	ldr	s1, [x0, #0x4]
               	fadd	s0, s1, s0
               	fcvt	d9, s0
               	fmov	d0, #1.50000000
               	fcmp	d8, d0
               	b.ne	<addr>
               	fmov	d0, #3.00000000
               	fcmp	d9, d0
               	b.ne	<addr>
               	mov	x16, #0x42e70000        // =1122435072
               	fmov	s0, w16
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x10
               	ldp	x0, x1, [sp, #0x20]
               	stp	x0, x1, [sp, #0x10]
               	add	x0, sp, #0x20
               	mov	x1, #0xce0000000000     // =226499395321856
               	movk	x1, #0x4005, lsl #48
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x30]
               	ldp	d8, d9, [sp], #0x40
               	ret
               	adrp	x1, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	fmov	d0, #7.00000000
               	ldr	d1, [x1, #0x8]
               	fadd	d0, d0, d1
               	fmov	d1, #4.00000000
               	fadd	d0, d0, d1
               	ldr	s1, [x0]
               	fcvt	d1, s1
               	fadd	d0, d0, d1
               	ldr	s1, [x0, #0x4]
               	fcvt	d1, s1
               	fadd	d0, d0, d1
               	fadd	d0, d0, d8
               	fadd	d0, d0, d9
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x18]
               	fadd	d0, d0, d1
               	fmov	d1, #-3.00000000
               	fadd	d0, d0, d1
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x20]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x30]
               	ldp	d8, d9, [sp], #0x40
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldp	d8, d9, [sp], #0x40
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x30]
               	ldp	d8, d9, [sp], #0x40
               	ret

<make>:
               	mov	w0, w0
               	orr	x0, x0, x1, lsl #32
               	ret

<large>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x8, [sp]
               	ldr	x3, [sp]
               	sxtw	x0, w0
               	lsr	x2, x2, #32
               	fcvtzs	x4, d0
               	add	x0, x0, x4
               	ldr	x4, [x1, #0x20]
               	add	x0, x0, x4
               	add	x0, x0, w2, sxtw
               	str	x0, [x1, #0x8]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldr	x16, [x1, #0x20]
               	str	x16, [x3, #0x20]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<back>:
               	fcvt	s2, d2
               	fcvt	d0, s0
               	fadd	s1, s1, s2
               	fcvt	d1, s1
               	and	x0, x0, #0xff
               	scvtf	d2, x0
               	ret

<wide>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	fcvt	s0, d0
               	sxtw	x0, w0
               	scvtf	s1, x0
               	fadd	s0, s1, s0
               	and	x0, x1, #0xff
               	scvtf	s1, x0
               	fadd	s0, s0, s1
               	ldr	x0, [x2, #0x8]
               	scvtf	s1, x0
               	fadd	s0, s0, s1
               	bl	<addr>
               	str	q0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum>:
               	sxth	x3, w3
               	and	x0, x0, #0xff
               	scvtf	d5, x0
               	fmov	d6, x1
               	fadd	d5, d5, d6
               	sxtw	x0, w2
               	scvtf	d6, x0
               	fadd	d5, d5, d6
               	fcvt	d0, s0
               	fadd	d0, d5, d0
               	fcvt	d1, s1
               	fadd	d0, d0, d1
               	fadd	d0, d0, d2
               	fadd	d0, d0, d3
               	fadd	d0, d0, d4
               	scvtf	d1, x3
               	fadd	d0, d0, d1
               	ret

<many>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	add	x16, sp, #0x30
               	ldr	x17, [x29, #0x20]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x28]
               	str	x17, [x16, #0x8]
               	lsr	x8, x7, #32
               	ldr	x9, [x29, #0x10]
               	add	x0, x0, x1
               	add	x0, x0, x2
               	add	x0, x0, x3
               	add	x0, x0, x4
               	add	x0, x0, x5
               	add	x0, x0, x6
               	sxtw	x0, w0
               	fcvtzs	x1, d0
               	add	x0, x0, x1
               	sxtw	x1, w7
               	add	x0, x0, x1
               	sxtw	x1, w8
               	add	x0, x0, x1
               	ldr	x1, [x9, #0x8]
               	add	x0, x0, x1
               	ldrsh	x1, [x29, #0x18]
               	add	x0, x0, x1
               	ldrsw	x1, [sp, #0x38]
               	add	x0, x0, x1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
