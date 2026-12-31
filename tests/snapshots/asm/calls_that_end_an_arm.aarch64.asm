
calls_that_end_an_arm.aarch64:	file format elf64-littleaarch64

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

<sc>:
               	add	x0, x0, x0, lsl #1
               	sxtb	x0, w0
               	ret

<uc>:
               	add	x0, x0, x0, lsl #2
               	and	x0, x0, #0xff
               	ret

<sh>:
               	mov	x17, #0x3e8             // =1000
               	mul	x0, x0, x17
               	sxth	x0, w0
               	ret

<in>:
               	lsl	x17, x0, #3
               	sub	x0, x17, x0
               	ret

<ll>:
               	mov	x17, #0xe807            // =59399
               	movk	x17, #0x4876, lsl #16
               	movk	x17, #0x17, lsl #32
               	mul	x0, x0, x17
               	ret

<fl>:
               	fmov	s1, #3.00000000
               	fdiv	s0, s0, s1
               	ret

<db>:
               	fmov	d1, #3.00000000
               	fdiv	d0, d0, d1
               	ret

<to_sc>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbz	w0, <addr>
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	mov	x0, x1
               	bl	<addr>
               	sxtb	x0, w0
               	ldp	x29, x30, [sp], #0x10
               	ret

<to_uc>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbz	w0, <addr>
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	mov	x0, x1
               	bl	<addr>
               	sxtb	x0, w0
               	and	x0, x0, #0xff
               	ldp	x29, x30, [sp], #0x10
               	ret

<to_in>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbnz	w0, <addr>
               	mov	x0, x1
               	bl	<addr>
               	sxtb	x0, w0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x0, x1
               	bl	<addr>
               	sxth	x0, w0
               	b	<addr>
               	cmp	w0, #0x2
               	b.ne	<addr>
               	mov	x0, x1
               	bl	<addr>
               	b	<addr>
               	mov	x0, x1
               	bl	<addr>
               	and	x0, x0, #0xff
               	b	<addr>

<to_un>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbz	w0, <addr>
               	mov	x0, x1
               	bl	<addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x1
               	bl	<addr>
               	sxth	x0, w0
               	b	<addr>

<to_ll>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sxtw	x1, w1
               	cbnz	w0, <addr>
               	mov	x0, x1
               	bl	<addr>
               	sxtw	x0, w0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x0, x1
               	bl	<addr>
               	b	<addr>
               	mov	x0, x1
               	bl	<addr>
               	mov	w0, w0
               	b	<addr>

<to_db>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbz	w0, <addr>
               	fcvt	d0, s0
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	bl	<addr>
               	fcvt	d0, s0
               	ldp	x29, x30, [sp], #0x10
               	ret

<to_fl>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	fcvt	d0, s0
               	bl	<addr>
               	fcvt	s0, d0
               	ldp	x29, x30, [sp], #0x10
               	ret

<set>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, #-0x1               // =-1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	cmp	w0, #0x3
               	b.lt	<addr>
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x1
               	bl	<addr>
               	sxtb	x2, w0
               	b	<addr>
               	mov	x0, x1
               	bl	<addr>
               	mov	x2, x0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	b	<addr>
               	cmp	w0, #0x1
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x17, [x0, #0x20]
               	str	x17, [sp, #0x8]
               	str	x1, [sp]
               	mov	x0, x1
               	bl	<addr>
               	ldr	x1, [sp]
               	ldr	x16, [sp, #0x8]
               	add	x0, x16, x0
               	adrp	x2, <page>
               	str	w0, [x2, #0x20]
               	add	x0, x1, #0x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>

<local>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x2, sp, #0x8
               	add	x3, x1, #0x1
               	stp	w1, w3, [sp, #0x8]
               	add	x3, x1, #0x2
               	str	w3, [sp, #0x10]
               	add	x3, x1, #0x3
               	str	w3, [sp, #0x14]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	x3, [sp, #0x18]
               	cbz	w0, <addr>
               	and	x0, x1, #0x3
               	ldrsw	x0, [x2, x0, lsl #2]
               	ldr	x1, [sp, #0x18]
               	blr	x1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	and	x1, x1, #0x3
               	sub	x0, x0, x1
               	ldrsw	x0, [x2, x0, lsl #2]
               	b	<addr>

<even>:
               	cbz	w0, <addr>
               	sub	x0, x0, #0x1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	ret

<odd>:
               	cbz	w0, <addr>
               	sub	x0, x0, #0x1
               	b	<addr>
               	mov	x0, #0x0                // =0
               	ret

<power>:
               	cbz	w0, <addr>
               	str	d8, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	fmov	d8, d0
               	sub	x0, x0, #0x1
               	fmov	d0, d8
               	bl	<addr>
               	fmul	d0, d8, d0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	d8, [sp], #0x20
               	ret
               	mov	x9, #0x3ff0000000000000 // =4607182418800017408
               	fmov	d0, x9
               	ret

<main>:
               	str	d8, [sp, #-0x70]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	stp	x26, x27, [sp, #0x40]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	mov	x0, #0x39               // =57
               	str	w0, [sp, #0x58]
               	mov	x20, #0x0               // =0
               	mov	x21, x20
               	b	<addr>
               	add	x21, x21, x0
               	add	x20, x20, #0x1
               	cmp	w20, #0x5
               	b.ge	<addr>
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	sxtb	x22, w0
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	and	x23, x0, #0xff
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	mov	w25, w0
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	mov	x26, x0
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x27, w0
               	ldrsw	x1, [sp, #0x58]
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x2, w0
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x20]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x0, x0, x20, lsl #6
               	ldr	x1, [x0]
               	cmp	x22, x1
               	cinc	x1, x21, ne
               	ldr	x4, [x0, #0x8]
               	cmp	x23, x4
               	cinc	x1, x1, ne
               	ldr	x4, [x0, #0x10]
               	cmp	x24, x4
               	cinc	x1, x1, ne
               	ldr	x4, [x0, #0x18]
               	cmp	x25, x4
               	cinc	x1, x1, ne
               	ldr	x4, [x0, #0x20]
               	cmp	x26, x4
               	cinc	x1, x1, ne
               	ldr	x4, [x0, #0x28]
               	cmp	x27, x4
               	cinc	x1, x1, ne
               	ldr	x4, [x0, #0x30]
               	cmp	x2, x4
               	cinc	x1, x1, ne
               	ldr	x0, [x0, #0x38]
               	cmp	x3, x0
               	cinc	x21, x1, ne
               	fmov	s8, #9.00000000
               	fmov	d0, d8
               	mov	x0, x20
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	mov	x0, #0x1                // =1
               	b.ne	<addr>
               	fmov	d0, d8
               	mov	x0, x20
               	bl	<addr>
               	fmov	s1, #3.00000000
               	fcmp	s0, s1
               	cset	x0, ne
               	b	<addr>
               	mov	x0, #0x3e8              // =1000
               	bl	<addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x3e8              // =1000
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x0                // =0
               	add	x20, x21, x0
               	fmov	d0, #1.50000000
               	mov	x0, #0x7                // =7
               	bl	<addr>
               	adrp	x16, <addr>
               	ldr	d1, [x16, #0x140]
               	fcmp	d0, d1
               	cinc	x0, x20, ne
               	ldp	x29, x30, [sp, #0x60]
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x70
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>
