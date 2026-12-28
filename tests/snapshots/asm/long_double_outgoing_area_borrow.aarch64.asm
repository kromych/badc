
long_double_outgoing_area_borrow.aarch64:	file format elf64-littleaarch64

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

<weigh10>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	add	x0, x0, x1, lsl #1
               	add	x1, x2, x2, lsl #1
               	add	x0, x0, x1
               	add	x0, x0, x3, lsl #2
               	add	x1, x4, x4, lsl #2
               	add	x0, x0, x1
               	mov	x1, #0x6                // =6
               	madd	x0, x5, x1, x0
               	mov	x1, #0x7                // =7
               	madd	x0, x6, x1, x0
               	add	x0, x0, x7, lsl #3
               	ldr	x1, [x29, #0x10]
               	add	x1, x1, x1, lsl #3
               	add	x0, x0, x1
               	ldr	x1, [x29, #0x18]
               	mov	x2, #0xa                // =10
               	madd	x0, x1, x2, x0
               	ldp	x29, x30, [sp], #0x10
               	ret

<mix>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	str	d8, [sp, #0x10]
               	stp	x20, x21, [sp, #0x20]
               	stp	x22, x23, [sp, #0x30]
               	stp	x24, x25, [sp, #0x40]
               	stp	x26, x27, [sp, #0x50]
               	str	x28, [sp, #0x60]
               	mov	x20, x1
               	add	x21, x0, x0, lsl #1
               	add	x22, x20, x20, lsl #2
               	add	x23, x0, x20
               	sub	x24, x0, x20
               	mul	x25, x0, x20
               	add	x26, x0, #0x7
               	add	x27, x20, #0x9
               	mov	x17, #0xb               // =11
               	mul	x28, x0, x17
               	mov	x17, #0xd               // =13
               	mul	x16, x20, x17
               	str	x16, [sp, #0xb8]
               	eor	x16, x0, x20
               	str	x16, [sp, #0xb0]
               	orr	x16, x0, #0x40
               	str	x16, [sp, #0xa8]
               	lsl	x16, x20, #3
               	str	x16, [sp, #0xa0]
               	mul	x16, x0, x0
               	str	x16, [sp, #0x98]
               	mul	x16, x20, x20
               	str	x16, [sp, #0x90]
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d8, d0
               	add	x0, x21, x22, lsl #1
               	add	x1, x23, x23, lsl #1
               	add	x0, x0, x1
               	add	x0, x0, x24, lsl #2
               	add	x1, x25, x25, lsl #2
               	add	x0, x0, x1
               	mov	x1, #0x6                // =6
               	madd	x0, x26, x1, x0
               	mov	x1, #0x7                // =7
               	madd	x0, x27, x1, x0
               	add	x0, x0, x28, lsl #3
               	ldr	x16, [sp, #0xb8]
               	add	x1, x16, x16, lsl #3
               	add	x0, x0, x1
               	mov	x1, #0xa                // =10
               	ldr	x16, [sp, #0xb0]
               	madd	x0, x16, x1, x0
               	mov	x1, #0xb                // =11
               	ldr	x16, [sp, #0xa8]
               	madd	x0, x16, x1, x0
               	mov	x1, #0xc                // =12
               	ldr	x16, [sp, #0xa0]
               	madd	x0, x16, x1, x0
               	mov	x1, #0xd                // =13
               	ldr	x16, [sp, #0x98]
               	madd	x0, x16, x1, x0
               	mov	x1, #0xe                // =14
               	ldr	x16, [sp, #0x90]
               	madd	x16, x16, x1, x0
               	str	x16, [sp, #0x88]
               	fmov	d0, #2.00000000
               	fmul	d0, d8, d0
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	ldr	x1, [sp, #0x70]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x1, [x0, #0x10]
               	ldr	x1, [sp, #0x78]
               	str	x1, [x0, #0x18]
               	ldr	x16, [sp, #0x90]
               	ldr	x17, [sp, #0x98]
               	sub	x0, x16, x17
               	ldr	x17, [sp, #0xa0]
               	add	x0, x0, x17
               	ldr	x17, [sp, #0xa8]
               	sub	x0, x0, x17
               	ldr	x17, [sp, #0xb0]
               	add	x0, x0, x17
               	ldr	x17, [sp, #0xb8]
               	sub	x0, x0, x17
               	add	x0, x0, x28
               	adrp	x1, <page>
               	ldr	x9, [x1, #0x60]
               	str	x0, [sp]
               	str	x20, [sp, #0x8]
               	mov	x0, x21
               	mov	x6, x27
               	mov	x5, x26
               	mov	x4, x25
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x22
               	ldr	x7, [sp, #0x88]
               	blr	x9
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x7, x0, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	ldr	x17, [sp, #0x88]
               	add	x0, x20, x17
               	fmov	d1, #4.00000000
               	fmul	d1, d8, d1
               	fcvtzs	x1, d1
               	add	x0, x0, x1
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	mov	x16, #0x1               // =1
               	csel	x1, x16, xzr, gt
               	add	x0, x0, x1
               	ldr	x28, [sp, #0x60]
               	ldp	x26, x27, [sp, #0x50]
               	ldp	x24, x25, [sp, #0x40]
               	ldp	x22, x23, [sp, #0x30]
               	ldp	x20, x21, [sp, #0x20]
               	ldr	d8, [sp, #0x10]
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	add	x2, x0, x0, lsl #1
               	add	x3, x1, x1, lsl #2
               	add	x12, x0, x1
               	sub	x4, x0, x1
               	mul	x13, x0, x1
               	add	x14, x0, #0x7
               	add	x15, x1, #0x9
               	mov	x17, #0xb               // =11
               	mul	x5, x0, x17
               	mov	x17, #0xd               // =13
               	mul	x6, x1, x17
               	eor	x7, x0, x1
               	orr	x8, x0, #0x40
               	lsl	x9, x1, #3
               	mul	x10, x0, x0
               	mul	x11, x1, x1
               	add	x20, x2, x3, lsl #1
               	add	x12, x12, x12, lsl #1
               	add	x20, x20, x12
               	add	x20, x20, x4, lsl #2
               	add	x13, x13, x13, lsl #2
               	add	x20, x20, x13
               	add	x14, x14, x14, lsl #1
               	lsl	x14, x14, #1
               	add	x20, x20, x14
               	lsl	x17, x15, #3
               	sub	x15, x17, x15
               	add	x20, x20, x15
               	add	x20, x20, x5, lsl #3
               	add	x21, x6, x6, lsl #3
               	add	x20, x20, x21
               	mov	x21, #0xa               // =10
               	madd	x20, x7, x21, x20
               	mov	x21, #0xb               // =11
               	madd	x20, x8, x21, x20
               	mov	x21, #0xc               // =12
               	madd	x20, x9, x21, x20
               	mov	x21, #0xd               // =13
               	madd	x20, x10, x21, x20
               	mov	x21, #0xe               // =14
               	madd	x20, x11, x21, x20
               	sub	x10, x11, x10
               	add	x9, x10, x9
               	sub	x8, x9, x8
               	add	x7, x8, x7
               	sub	x6, x7, x6
               	add	x5, x6, x5
               	add	x2, x2, x3, lsl #1
               	add	x2, x2, x12
               	add	x2, x2, x4, lsl #2
               	add	x2, x2, x13
               	add	x2, x2, x14
               	add	x2, x2, x15
               	add	x2, x2, x20, lsl #3
               	add	x3, x5, x5, lsl #3
               	add	x2, x2, x3
               	mov	x3, #0xa                // =10
               	madd	x2, x1, x3, x2
               	add	x2, x2, x20
               	add	x20, x2, #0x7
               	bl	<addr>
               	cmp	x0, x20
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x7, x0, #0x10
               	add	x0, sp, #0x10
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp], #0x30
               	ret
