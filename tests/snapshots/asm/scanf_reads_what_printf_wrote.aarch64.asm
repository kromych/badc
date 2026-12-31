
scanf_reads_what_printf_wrote.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x330
               	stp	x20, x21, [sp, #0x60]
               	str	wzr, [sp, #0xa8]
               	str	wzr, [sp, #0xb0]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x140]
               	mov	x0, #0xa00000000000     // =175921860444160
               	movk	x0, #0x4000, lsl #48
               	add	x1, sp, #0x70
               	stp	xzr, x0, [sp, #0x70]
               	mov	x0, #0x9156             // =37206
               	movk	x0, #0xc614, lsl #16
               	movk	x0, #0xdb7a, lsl #32
               	movk	x0, #0x8d94, lsl #48
               	mov	x2, #0x8f35             // =36661
               	movk	x2, #0xfc2f, lsl #16
               	movk	x2, #0x56e1, lsl #32
               	movk	x2, #0xbc1a, lsl #48
               	add	x3, sp, #0x80
               	stp	x0, x2, [sp, #0x80]
               	mov	x0, #0x3fff800000000000 // =4611545280939032576
               	add	x2, sp, #0x90
               	stp	xzr, x0, [sp, #0x90]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x148]
               	mov	x16, #0x2800            // =10240
               	movk	x16, #0xee6b, lsl #16
               	str	x16, [sp]
               	mov	x16, #0xbeef            // =48879
               	movk	x16, #0xdead, lsl #16
               	str	x16, [sp, #0x8]
               	mov	x16, #0x1ed             // =493
               	str	x16, [sp, #0x10]
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp, #0x18]
               	mov	x16, #0x71              // =113
               	str	x16, [sp, #0x20]
               	mov	x16, #0x1234            // =4660
               	str	x16, [sp, #0x28]
               	ldr	q2, [x1]
               	ldr	q3, [x3]
               	ldr	q4, [x2]
               	add	x0, sp, #0x130
               	mov	x1, #0x100              // =256
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #-0x64              // =-100
               	mov	x4, #-0x3039            // =-12345
               	mov	x5, #-0x7fffffff        // =-2147483647
               	mov	x6, #-0x2d2             // =-722
               	movk	x6, #0xb669, lsl #16
               	mov	x7, #0x1                // =1
               	movk	x7, #0x20, lsl #48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x130
               	bl	<addr>
               	add	x16, sp, #0xf0
               	str	x16, [sp]
               	add	x16, sp, #0xd0
               	str	x16, [sp, #0x8]
               	add	x16, sp, #0xf8
               	str	x16, [sp, #0x10]
               	add	x16, sp, #0x100
               	str	x16, [sp, #0x18]
               	add	x16, sp, #0x70
               	str	x16, [sp, #0x20]
               	add	x16, sp, #0x80
               	str	x16, [sp, #0x28]
               	add	x16, sp, #0x90
               	str	x16, [sp, #0x30]
               	add	x16, sp, #0x110
               	str	x16, [sp, #0x38]
               	add	x16, sp, #0xa0
               	str	x16, [sp, #0x40]
               	add	x16, sp, #0x108
               	str	x16, [sp, #0x48]
               	add	x16, sp, #0xa8
               	str	x16, [sp, #0x50]
               	add	x0, sp, #0x130
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xb8
               	add	x3, sp, #0xc0
               	add	x4, sp, #0xc8
               	add	x5, sp, #0xd8
               	add	x6, sp, #0xe0
               	add	x7, sp, #0xe8
               	bl	<addr>
               	mov	x20, x0
               	ldrsb	x3, [sp, #0xb8]
               	ldrsh	x4, [sp, #0xc0]
               	ldrsw	x5, [sp, #0xc8]
               	ldp	x6, x7, [sp, #0xd8]
               	ldr	s0, [sp, #0xf8]
               	fcvt	d0, s0
               	ldr	d1, [sp, #0x100]
               	add	x0, sp, #0x70
               	add	x1, sp, #0x80
               	add	x2, sp, #0x90
               	ldr	w16, [sp, #0xe8]
               	str	x16, [sp]
               	ldr	x16, [sp, #0xf0]
               	str	x16, [sp, #0x8]
               	ldrsw	x16, [sp, #0xd0]
               	str	x16, [sp, #0x10]
               	add	x16, sp, #0x110
               	str	x16, [sp, #0x18]
               	ldrb	w16, [sp, #0xa0]
               	str	x16, [sp, #0x20]
               	ldr	x16, [sp, #0x108]
               	str	x16, [sp, #0x28]
               	ldr	q2, [x0]
               	ldr	q3, [x1]
               	ldr	q4, [x2]
               	add	x0, sp, #0x230
               	mov	x1, #0x100              // =256
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldrsw	x21, [sp, #0xa8]
               	add	x0, sp, #0x130
               	bl	<addr>
               	cmp	w21, w0
               	cset	x21, eq
               	add	x0, sp, #0x130
               	add	x1, sp, #0x230
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	add	x3, sp, #0x230
               	mov	x1, x20
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x120
               	add	x3, sp, #0xa0
               	bl	<addr>
               	mov	x1, x0
               	ldrb	w3, [sp, #0xa0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, sp, #0x120
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xb0
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xb0
               	bl	<addr>
               	mov	x21, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xb0
               	bl	<addr>
               	mov	x3, x0
               	mov	x1, x20
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xc8
               	add	x3, sp, #0xd0
               	add	x4, sp, #0xb0
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xb0
               	bl	<addr>
               	mov	x2, x0
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x20, x21, [sp, #0x60]
               	add	sp, sp, #0x330
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	b	<addr>
