
formatted_output_to_buffers_and_va_lists.aarch64:	file format elf64-littleaarch64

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

<format>:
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
               	add	x1, x29, #0x20
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x28             // =-40
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	ldr	x2, [x29, #0x20]
               	mov	x4, sp
               	add	x3, sp, #0x20
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x4, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<say>:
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
               	sub	sp, sp, #0x80
               	mov	x0, sp
               	add	x1, x29, #0x10
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	add	x0, sp, #0x20
               	mov	x1, sp
               	str	x9, [sp, #-0x10]!
               	ldr	x9, [x1]
               	str	x9, [x0]
               	ldr	x9, [x1, #0x8]
               	str	x9, [x0, #0x8]
               	ldr	x9, [x1, #0x10]
               	str	x9, [x0, #0x10]
               	ldr	x9, [x1, #0x18]
               	str	x9, [x0, #0x18]
               	ldr	x9, [sp], #0x10
               	ldr	x0, [x29, #0x10]
               	mov	x2, sp
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	x0, [x0]
               	ldr	x1, [x29, #0x10]
               	add	x3, sp, #0x20
               	add	x2, sp, #0x60
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	add	x0, sp, #0x20
               	mov	x0, sp
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2a               // =42
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x4, #0x7a               // =122
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	mov	x0, #0x2323             // =8995
               	movk	x0, #0x2323, lsl #16
               	movk	x0, #0x2323, lsl #32
               	movk	x0, #0x2323, lsl #48
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	stp	x0, x0, [sp, #0x40]
               	add	x0, sp, #0x10
               	mov	x1, #0x5                // =5
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0xe240             // =57920
               	movk	x3, #0x1, lsl #16
               	bl	<addr>
               	mov	x1, x0
               	ldrb	w3, [sp, #0x15]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, sp
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp]
               	fmov	d1, #4.50000000
               	ldr	q0, [x0]
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x5, #0x7a               // =122
               	mov	x6, #-0x5               // =-5
               	mov	x7, #0x12c              // =300
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
