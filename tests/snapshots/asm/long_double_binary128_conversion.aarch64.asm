
long_double_binary128_conversion.aarch64:	file format elf64-littleaarch64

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

<narrow>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x7, x0
               	ldr	q0, [x7]
               	bl	<addr>
               	ldp	x29, x30, [sp], #0x10
               	ret

<widen>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	ldr	x0, [sp, #0x10]
               	str	x0, [x20]
               	ldr	x0, [sp, #0x18]
               	str	x0, [x20, #0x8]
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<round_to_double>:
               	sxtw	x3, w3
               	mov	x4, #0xc                // =12
               	sub	x4, x4, x3
               	cmp	w3, #0x1
               	mov	x16, #0xb               // =11
               	csel	x5, x16, x4, ge
               	cmp	w3, #0x7ff
               	b.lt	<addr>
               	orr	x0, x0, #0x7ff0000000000000
               	ret
               	cmp	w5, #0x40
               	b.le	<addr>
               	ret
               	sxtw	x4, w5
               	lsr	x4, x1, x4
               	cmp	w5, #0x40
               	csel	x4, xzr, x4, eq
               	sub	x5, x5, #0x1
               	sxtw	x6, w5
               	lsr	x5, x1, x6
               	and	x7, x5, #0x1
               	mov	x5, #0x1                // =1
               	cbnz	w2, <addr>
               	lsl	x2, x5, x6
               	sub	x2, x2, #0x1
               	and	x1, x1, x2
               	cmp	x1, #0x0
               	cset	x5, ne
               	cbz	x7, <addr>
               	cbnz	x5, <addr>
               	tbz	w4, #0x0, <addr>
               	add	x4, x4, #0x1
               	cmp	w3, #0x1
               	b.ge	<addr>
               	orr	x0, x0, x4
               	ret
               	lsr	x1, x4, #53
               	cbz	x1, <addr>
               	lsr	x4, x4, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x7ff
               	b.lt	<addr>
               	orr	x0, x0, #0x7ff0000000000000
               	ret
               	orr	x0, x0, x3, lsl #52
               	and	x1, x4, #0xfffffffffffff
               	orr	x0, x0, x1
               	ret

<check_widen>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	fmov	d0, x20
               	add	x0, sp, #0x10
               	bl	<addr>
               	ldp	x4, x5, [sp, #0x10]
               	and	x3, x20, #0x8000000000000000
               	ubfx	x2, x20, #52, #11
               	and	x1, x20, #0xfffffffffffff
               	cmp	w2, #0x7ff
               	b.ne	<addr>
               	orr	x0, x3, #0x7fff000000000000
               	orr	x0, x0, x1, lsr #4
               	cmp	x1, #0x0
               	mov	x16, #0x800000000000    // =140737488355328
               	csel	x1, x16, xzr, ne
               	orr	x3, x0, x1
               	lsl	x0, x20, #60
               	cmp	x5, x3
               	cset	x1, eq
               	cmp	x4, x0
               	csel	x0, x1, xzr, eq
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	cbnz	w2, <addr>
               	cbnz	x1, <addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x2, #0x1                // =1
               	lsr	x0, x1, #52
               	cbnz	w0, <addr>
               	lsl	x1, x1, #1
               	sub	x2, x2, #0x1
               	lsr	x0, x1, #52
               	cbz	w0, <addr>
               	and	x1, x1, #0xfffffffffffff
               	sub	x0, x2, #0x3ff
               	mov	x17, #0x3fff            // =16383
               	add	x0, x0, x17
               	orr	x0, x3, x0, lsl #48
               	orr	x3, x0, x1, lsr #4
               	lsl	x0, x1, #60
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x60]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	str	x26, [sp, #0x30]
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x23, #0x0               // =0
               	mov	x26, #0x0               // =0
               	mov	x20, #0x0               // =0
               	lsl	x24, x26, #63
               	cmp	w20, #0x8
               	b.ge	<addr>
               	tst	x20, #0x1
               	mov	x16, #0xffffffffffff    // =281474976710655
               	csel	x0, x16, xzr, ne
               	cmp	w20, #0x8
               	b.ge	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x21, [x1, x20, lsl #3]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x1, [x1, x23, lsl #3]
               	orr	x1, x24, x1, lsl #48
               	orr	x22, x1, x0
               	stp	x21, x22, [sp, #0x40]
               	add	x0, sp, #0x40
               	bl	<addr>
               	fmov	x25, d0
               	and	x0, x22, #0x8000000000000000
               	ubfx	x3, x22, #48, #15
               	and	x1, x22, #0xffffffffffff
               	mov	x17, #0x7fff            // =32767
               	cmp	w3, w17
               	b.ne	<addr>
               	orr	x2, x1, x21
               	cbnz	x2, <addr>
               	orr	x0, x0, #0x7ff0000000000000
               	cmp	x25, x0
               	b.eq	<addr>
               	b	<addr>
               	orr	x0, x0, #0x7ff8000000000000
               	orr	x0, x0, x1, lsl #4
               	orr	x0, x0, x21, lsr #60
               	b	<addr>
               	cbz	w3, <addr>
               	lsl	x1, x1, #15
               	orr	x1, x1, #0x8000000000000000
               	orr	x1, x1, x21, lsr #49
               	and	x2, x21, #0x1ffffffffffff
               	cmp	x2, #0x0
               	cset	x2, ne
               	mov	x17, #0x3fff            // =16383
               	sub	x3, x3, x17
               	add	x3, x3, #0x3ff
               	bl	<addr>
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x2, [x1, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x21, x2, x2, lsl #17
               	str	x21, [x1, #0x10]
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	eor	x1, x1, x1, lsl #13
               	eor	x1, x1, x1, lsr #7
               	eor	x1, x1, x1, lsl #17
               	str	x1, [x0, #0x10]
               	lsr	x0, x1, #16
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x30
               	b.lt	<addr>
               	add	x26, x26, #0x1
               	cmp	w26, #0x2
               	b.lo	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x10
               	b.lo	<addr>
               	mov	x21, #0x0               // =0
               	mov	x24, #0x1000            // =4096
               	adrp	x23, <page>
               	ldr	x0, [x23, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x20, x0, x0, lsl #17
               	eor	x0, x20, x20, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x22, x0, x0, lsl #17
               	str	x22, [x23, #0x10]
               	stp	x22, x20, [sp, #0x40]
               	add	x0, sp, #0x40
               	bl	<addr>
               	fmov	x25, d0
               	and	x0, x20, #0x8000000000000000
               	ubfx	x3, x20, #48, #15
               	and	x1, x20, #0xffffffffffff
               	mov	x17, #0x7fff            // =32767
               	cmp	w3, w17
               	b.ne	<addr>
               	orr	x2, x1, x22
               	cbnz	x2, <addr>
               	orr	x0, x0, #0x7ff0000000000000
               	cmp	x25, x0
               	b.eq	<addr>
               	b	<addr>
               	orr	x0, x0, #0x7ff8000000000000
               	orr	x0, x0, x1, lsl #4
               	orr	x0, x0, x22, lsr #60
               	b	<addr>
               	cbz	w3, <addr>
               	lsl	x1, x1, #15
               	orr	x1, x1, #0x8000000000000000
               	orr	x1, x1, x22, lsr #49
               	and	x2, x22, #0x1ffffffffffff
               	cmp	x2, #0x0
               	cset	x2, ne
               	mov	x17, #0x3fff            // =16383
               	sub	x3, x3, x17
               	add	x3, x3, #0x3ff
               	bl	<addr>
               	cmp	x25, x0
               	b.ne	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, w24
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xfffffffffffff    // =4503599627370495
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8000000000000    // =2251799813685248
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x10000000000000   // =4503599627370496
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3ff0000000000000 // =4607182418800017408
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7fefffffffffffff // =9218868437227405311
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7ff0000000000000 // =9218868437227405312
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7ff0, lsl #48
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7ff4000000000000 // =9219994337134247936
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7ff8000000000000 // =9221120237041090560
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x8000000000000000 // =-9223372036854775808
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x7fffffffffffffff // =-9223372036854775807
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x10000000000000  // =-4503599627370496
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x20, #0x0               // =0
               	mov	x22, #0x1000            // =4096
               	adrp	x21, <page>
               	ldr	x0, [x21, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x21, #0x10]
               	and	x1, x0, #0x800fffffffffffff
               	tst	x20, #0x1
               	csel	x0, x1, x0, ne
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, w22
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
