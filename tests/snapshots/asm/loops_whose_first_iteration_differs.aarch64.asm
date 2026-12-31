
loops_whose_first_iteration_differs.aarch64:	file format elf64-littleaarch64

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

<every_nth>:
               	mov	x2, #0x0                // =0
               	sub	x4, x3, #0x1
               	mov	x3, x2
               	add	x3, x1, x3
               	cmp	x3, x1
               	b.lo	<addr>
               	cmp	x3, #0x40
               	b.hs	<addr>
               	mov	x1, #0x1                // =1
               	strb	w1, [x0, x3]
               	add	x1, x3, #0x1
               	add	x2, x2, #0x1
               	mov	x3, x4
               	add	x3, x1, x3
               	cmp	x3, x1
               	b.hs	<addr>
               	mov	x0, #0x3e8              // =1000
               	madd	x0, x2, x0, x1
               	ret

<separated>:
               	mov	x7, x0
               	mov	x2, #0x1                // =1
               	mov	x5, #0x0                // =0
               	mov	x0, x5
               	mov	x4, x5
               	b	<addr>
               	add	x4, x6, #0x1
               	ldrsw	x8, [x1, x0, lsl #2]
               	add	x8, x8, #0x30
               	strb	w8, [x7, x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x5
               	b.ge	<addr>
               	cbz	x2, <addr>
               	ldrsw	x2, [x1, x0, lsl #2]
               	cmp	w2, w3
               	b.eq	<addr>
               	mov	x6, x4
               	mov	x2, x5
               	b	<addr>
               	add	x6, x4, #0x1
               	mov	x8, #0x2c               // =44
               	strb	w8, [x7, x4]
               	ldrsw	x4, [x1, x0, lsl #2]
               	cmp	w4, w3
               	b.ne	<addr>
               	mov	x4, x6
               	strb	wzr, [x7, x4]
               	mov	x0, x4
               	ret
               	mvn	x0, x4
               	ret

<main>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	add	x20, sp, #0x30
               	stp	xzr, xzr, [x20]
               	stp	xzr, xzr, [x20, #0x10]
               	stp	xzr, xzr, [x20, #0x20]
               	stp	xzr, xzr, [x20, #0x30]
               	mov	x0, x20
               	mov	x1, #0x5                // =5
               	mov	x2, #0x40               // =64
               	mov	x3, #0x7                // =7
               	bl	<addr>
               	mov	x2, x0
               	mov	x3, #0x2366             // =9062
               	cmp	x2, x3
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	mov	x2, x1
               	ldrb	w3, [x20, x0]
               	cmp	x3, #0x0
               	csel	x3, x0, x1, ne
               	add	x2, x2, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	cmp	x2, #0x129
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x129              // =297
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x30
               	mov	x1, #0x40               // =64
               	mov	x2, #0x40               // =64
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	mov	x2, x0
               	cmp	x2, #0x40
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x30
               	mov	x1, #0x3                // =3
               	mov	x2, #0x40               // =64
               	mov	x3, #-0x1               // =-1
               	bl	<addr>
               	mov	x2, x0
               	cmp	x2, #0x3ec
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x3ec              // =1004
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x5                // =5
               	mov	x3, #0x9                // =9
               	bl	<addr>
               	sxtw	x2, w0
               	cmp	w2, #0x9
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x9                // =9
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x2, #0x0                // =0
               	ldrb	w0, [sp, #0x10]
               	cmp	w0, #0x33
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x11]
               	cmp	w0, #0x2c
               	cset	x0, eq
               	cbz	x0, <addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, #0x35
               	cset	x0, eq
               	cbz	x0, <addr>
               	ldrb	w0, [sp, #0x19]
               	cmp	w0, #0x0
               	cset	x2, eq
               	cmp	w2, #0x1
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x5                // =5
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	sxtw	x2, w0
               	cmp	w2, #0x4
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x5                // =5
               	mov	x3, #0x3                // =3
               	bl	<addr>
               	sxtw	x2, w0
               	mov	x3, #-0x1               // =-1
               	cmp	w2, w3
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret
               	mov	x0, x2
               	b	<addr>
               	mov	x0, x2
               	b	<addr>
