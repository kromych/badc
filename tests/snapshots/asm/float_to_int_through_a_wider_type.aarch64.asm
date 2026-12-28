
float_to_int_through_a_wider_type.aarch64:	file format elf64-littleaarch64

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

<int_of_long>:
               	fcvtzs	x0, d0
               	sxtw	x0, w0
               	ret

<int_of_long_f>:
               	fcvtzs	x0, s0
               	sxtw	x0, w0
               	ret

<int_of_ulong>:
               	fcvtzu	x0, d0
               	sxtw	x0, w0
               	ret

<int_of_uint>:
               	fcvtzs	x0, d0
               	sxtw	x0, w0
               	ret

<short_of_long>:
               	fcvtzs	x0, d0
               	sxth	x0, w0
               	ret

<short_of_uint>:
               	fcvtzs	x0, d0
               	sxth	x0, w0
               	ret

<short_of_int>:
               	fcvtzs	x0, d0
               	sxth	x0, w0
               	ret

<char_of_long>:
               	fcvtzs	x0, d0
               	sxtb	x0, w0
               	ret

<char_of_uint>:
               	fcvtzs	x0, d0
               	sxtb	x0, w0
               	ret

<uint_of_long>:
               	fcvtzs	x0, d0
               	mov	w0, w0
               	ret

<through_objects>:
               	fcvtzs	x0, d0
               	sxtw	x0, w0
               	ret

<element>:
               	fcvtzs	x1, d0
               	ldrsw	x0, [x0, w1, sxtw #2]
               	ret

<next_element>:
               	fcvtzs	x1, d0
               	add	x1, x1, #0x1
               	ldrsw	x0, [x0, w1, sxtw #2]
               	ret

<is_positive>:
               	fcvtzs	x0, d0
               	cmp	w0, #0x0
               	cset	x0, gt
               	ret

<both>:
               	cbz	w0, <addr>
               	fcvtzs	x0, d0
               	sxtw	x0, w0
               	ret
               	fcvtzs	x0, d0
               	b	<addr>

<int_of_double>:
               	fcvtzs	x0, d0
               	ret

<int_of_float>:
               	fcvtzs	x0, s0
               	ret

<element_of_double>:
               	fcvtzs	x1, d0
               	ldrsw	x0, [x0, x1, lsl #2]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x10]
               	str	d0, [sp]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x18]
               	str	d0, [sp, #0x8]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x20]
               	str	d0, [sp, #0x10]
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x30]
               	str	s0, [sp, #0x18]
               	ldr	d0, [sp]
               	bl	<addr>
               	mov	x17, #-0x538            // =-1336
               	movk	x17, #0xb2d0, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	s0, [sp, #0x18]
               	bl	<addr>
               	mov	x17, #-0xa200           // =-41472
               	movk	x17, #0xb2d0, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp]
               	bl	<addr>
               	mov	x17, #-0x538            // =-1336
               	movk	x17, #0xb2d0, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp]
               	bl	<addr>
               	mov	x17, #-0x538            // =-1336
               	movk	x17, #0xb2d0, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp]
               	bl	<addr>
               	cmn	x0, #0x538
               	b.ne	<addr>
               	ldr	d0, [sp]
               	bl	<addr>
               	cmn	x0, #0x538
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x28]
               	bl	<addr>
               	mov	x17, #0x1170            // =4464
               	cmp	x0, x17
               	b.ne	<addr>
               	fmov	d0, #-1.50000000
               	bl	<addr>
               	mov	x17, #0xffffffff        // =4294967295
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp]
               	bl	<addr>
               	cmn	x0, #0x38
               	b.ne	<addr>
               	ldr	d0, [sp]
               	bl	<addr>
               	cmn	x0, #0x38
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp]
               	bl	<addr>
               	mov	x17, #-0x538            // =-1336
               	movk	x17, #0xb2d0, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x8]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x14
               	b.ne	<addr>
               	ldr	d0, [sp, #0x8]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	mov	x17, #-0x538            // =-1336
               	movk	x17, #0xb2d0, lsl #16
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cmn	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x10]
               	bl	<addr>
               	cmn	x0, #0x7
               	b.ne	<addr>
               	fmov	s0, #-2.50000000
               	bl	<addr>
               	cmn	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	fmov	d0, #-1.50000000
               	bl	<addr>
               	cmp	w0, #0x14
               	cset	x0, ne
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
