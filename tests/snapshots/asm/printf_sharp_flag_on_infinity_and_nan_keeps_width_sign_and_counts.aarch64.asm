
printf_sharp_flag_on_infinity_and_nan_keeps_width_sign_and_counts.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x150
               	str	x20, [sp]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0xb
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0xb
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x4
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0xb
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0xb
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d0, s0
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldrb	w1, [sp, #0x110]
               	add	x0, sp, #0x110
               	cmp	w1, #0x2d
               	cinc	x20, x0, eq
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrb	w0, [x20, #0x3]
               	cbz	w0, <addr>
               	cmp	w0, #0x28
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d0, s0
               	fneg	d0, d0
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldrb	w1, [sp, #0x110]
               	add	x0, sp, #0x110
               	cmp	w1, #0x2d
               	cinc	x20, x0, eq
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrb	w0, [x20, #0x3]
               	cbz	w0, <addr>
               	cmp	w0, #0x28
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d0, s0
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldrb	w1, [sp, #0x110]
               	add	x0, sp, #0x110
               	cmp	w1, #0x2d
               	cinc	x20, x0, eq
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrb	w0, [x20, #0x3]
               	cbz	w0, <addr>
               	cmp	w0, #0x28
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d0, s0
               	fneg	d0, d0
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldrb	w1, [sp, #0x110]
               	add	x0, sp, #0x110
               	cmp	w1, #0x2d
               	cinc	x20, x0, eq
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrb	w0, [x20, #0x3]
               	cbz	w0, <addr>
               	cmp	w0, #0x28
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x19
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x3, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0xd
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x3, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d1, x16
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x7                // =7
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x9
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x3, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x2, x0
               	cmp	w2, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	str	wzr, [sp, #0x148]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x148
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x148]
               	cmp	w0, #0x5
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	ldrsw	x4, [sp, #0x148]
               	mov	x3, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	fmov	d0, #1.50000000
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x6
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x110
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x3
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x110
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x50
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x50
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x50
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x50
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #-0x10000000000000 // =-4503599627370496
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x4, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x50
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	add	x0, sp, #0x50
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	cmp	w20, #0x7
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	mov	x3, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x50
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	ldr	x20, [sp]
               	add	sp, sp, #0x150
               	ldp	x29, x30, [sp], #0x10
               	ret
