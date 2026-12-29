
structures_through_helpers.aarch64:	file format elf64-littleaarch64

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

<pairs_by_hand>:
               	mov	x5, x0
               	mov	x2, #0x1                // =1
               	fmov	d6, #2.00000000
               	mov	x4, #0x0                // =0
               	fmov	d7, #0.50000000
               	mov	x0, x4
               	movi	d0, #0000000000000000
               	fmov	d1, #4.00000000
               	fmov	d3, #3.00000000
               	fmov	d4, #2.00000000
               	fmov	d2, #1.00000000
               	b	<addr>
               	fmadd	d5, d2, d6, d1
               	scvtf	d19, x0
               	fsub	d5, d5, d19
               	scvtf	d19, x2
               	fmadd	d5, d19, d7, d5
               	fadd	d0, d0, d5
               	add	x4, x4, #0x1
               	cmp	w4, w5
               	b.ge	<addr>
               	mov	x1, #0x1                // =1
               	scvtf	d5, x4
               	mov	x16, x2
               	mov	x2, x0
               	mov	x0, x16
               	fmov	d17, d1
               	fmov	d1, d4
               	fmov	d4, d17
               	fmov	d17, d2
               	fmov	d2, d3
               	fmov	d3, d17
               	add	x3, x0, #0x1
               	sxtw	x0, w3
               	cmp	w1, #0x1
               	b.ne	<addr>
               	fadd	d2, d2, d5
               	fsub	d1, d1, d5
               	add	x3, x1, #0x1
               	cmp	w1, #0x1
               	b.ne	<addr>
               	tbnz	w0, #0x0, <addr>
               	mov	x1, x3
               	mov	x16, x0
               	mov	x0, x2
               	mov	x2, x16
               	fmov	d17, d1
               	fmov	d1, d4
               	fmov	d4, d17
               	fmov	d17, d2
               	fmov	d2, d3
               	fmov	d3, d17
               	add	x3, x0, #0x1
               	sxtw	x0, w3
               	cmp	w1, #0x1
               	b.ne	<addr>
               	b	<addr>
               	ret

<main>:
               	str	d8, [sp, #-0x30]!
               	str	x20, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x4, #0x1357             // =4951
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3039             // =12345
               	mov	x2, #0x4e6d             // =20077
               	movk	x2, #0x41c6, lsl #16
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	str	w4, [x3, x0, lsl #2]
               	add	x5, x0, #0x1
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	str	w4, [x3, x5, lsl #2]
               	add	x5, x0, #0x2
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	str	w4, [x3, x5, lsl #2]
               	add	x5, x0, #0x3
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	str	w4, [x3, x5, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	mov	x8, #0x0                // =0
               	mov	x13, #0x1f              // =31
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	add	x15, x9, #0x4
               	mov	x5, #0x1                // =1
               	sub	x20, x8, #0x1
               	mov	x4, #0x0                // =0
               	mov	x2, #0x0                // =0
               	mov	x10, #0x1               // =1
               	cmp	w5, w8
               	b.hi	<addr>
               	mov	x3, x10
               	mov	x7, x5
               	mov	x6, x9
               	cbnz	w3, <addr>
               	mov	x1, x9
               	mov	x3, x2
               	mov	x0, x8
               	mov	x11, x10
               	mov	x12, x2
               	cbz	x3, <addr>
               	ldr	w3, [x6]
               	sub	x7, x7, #0x1
               	ldr	w6, [x6, x7, lsl #2]
               	eor	x3, x3, x6
               	madd	x12, x12, x13, x3
               	cmp	x4, x0
               	csel	x3, x4, x0, lo
               	add	x1, x1, x3, lsl #2
               	sub	x0, x0, x3
               	add	x11, x11, #0x1
               	cmp	x5, x0
               	b.hi	<addr>
               	mov	x3, x10
               	mov	x7, x5
               	mov	x6, x1
               	cbnz	w3, <addr>
               	mov	x3, x2
               	b	<addr>
               	add	x1, x1, #0x4
               	sub	x14, x0, #0x1
               	cmp	x0, #0x0
               	csel	x1, x1, x2, ne
               	csel	x0, x14, x2, ne
               	cbnz	x3, <addr>
               	b	<addr>
               	mov	x3, x2
               	mov	x7, x2
               	mov	x6, x2
               	b	<addr>
               	add	x7, x12, x0
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	mov	x2, x0
               	sub	x3, x8, x0
               	cmp	x3, x5
               	b.lo	<addr>
               	ldr	w3, [x9, x0, lsl #2]
               	add	x6, x0, x5
               	sub	x6, x6, #0x1
               	ldr	w6, [x9, x6, lsl #2]
               	eor	x3, x3, x6
               	madd	x2, x2, x13, x3
               	add	x0, x0, #0x1
               	sub	x3, x8, x0
               	cmp	x4, x3
               	csel	x3, x4, x3, lo
               	add	x0, x0, x3
               	add	x1, x1, #0x1
               	sub	x3, x8, x0
               	cmp	x3, x5
               	b.hs	<addr>
               	sub	x0, x8, x0
               	add	x0, x2, x0
               	cmp	x7, x0
               	b.ne	<addr>
               	cmp	w11, w1
               	b.eq	<addr>
               	b	<addr>
               	cmp	w8, #0x0
               	csel	x1, x15, x2, ne
               	csel	x0, x20, x2, ne
               	b	<addr>
               	mov	x3, x2
               	mov	x7, x2
               	mov	x6, x2
               	b	<addr>
               	add	x4, x4, #0x2
               	cmp	w4, #0x9
               	b.lo	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x7
               	b.lo	<addr>
               	add	x8, x8, #0x1
               	cmp	w8, #0x28
               	b.ls	<addr>
               	mov	x20, #0x0               // =0
               	fmov	d4, #2.00000000
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	mov	x2, x0
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	fmov	d2, #3.00000000
               	fmov	d3, #4.00000000
               	movi	d8, #0000000000000000
               	b	<addr>
               	fmadd	d5, d0, d4, d3
               	sxtw	x3, w0
               	scvtf	d6, x3
               	fsub	d5, d5, d6
               	sxtw	x3, w1
               	scvtf	d6, x3
               	fmov	d7, #0.50000000
               	fmadd	d5, d6, d7, d5
               	fadd	d8, d8, d5
               	add	x2, x2, #0x1
               	cmp	w2, w20
               	b.ge	<addr>
               	add	x1, x1, #0x1
               	scvtf	d5, x2
               	fadd	d2, d2, d5
               	fsub	d1, d1, d5
               	tbz	w1, #0x0, <addr>
               	mov	x16, x1
               	mov	x1, x0
               	mov	x0, x16
               	fmov	d17, d3
               	fmov	d3, d1
               	fmov	d1, d17
               	fmov	d17, d2
               	fmov	d2, d0
               	fmov	d0, d17
               	b	<addr>
               	add	x0, x0, #0x1
               	b	<addr>
               	mov	x0, x20
               	bl	<addr>
               	fcmp	d8, d0
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x1e
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	fmov	d4, #2.00000000
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	fmov	d6, #0.50000000
               	mov	x2, x0
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	fmov	d2, #3.00000000
               	fmov	d3, #4.00000000
               	movi	d8, #0000000000000000
               	b	<addr>
               	fmadd	d5, d0, d4, d3
               	sxtw	x3, w0
               	scvtf	d7, x3
               	fsub	d5, d5, d7
               	sxtw	x3, w1
               	scvtf	d7, x3
               	fmadd	d5, d7, d6, d5
               	fadd	d8, d8, d5
               	add	x2, x2, #0x1
               	cmp	w2, w20
               	b.ge	<addr>
               	add	x1, x1, #0x1
               	scvtf	d5, x2
               	fadd	d2, d2, d5
               	fsub	d1, d1, d5
               	tbz	w1, #0x0, <addr>
               	mov	x16, x1
               	mov	x1, x0
               	mov	x0, x16
               	fmov	d17, d3
               	fmov	d3, d1
               	fmov	d1, d17
               	fmov	d17, d2
               	fmov	d2, d0
               	fmov	d0, d17
               	b	<addr>
               	add	x0, x0, #0x1
               	b	<addr>
               	mov	x0, x20
               	bl	<addr>
               	fmov	d1, d0
               	fmov	d0, d8
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
               	mov	x1, x8
               	mov	x2, x5
               	mov	x3, x4
               	mov	x5, x0
               	mov	x4, x7
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
