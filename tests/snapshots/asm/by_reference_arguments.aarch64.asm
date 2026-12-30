
by_reference_arguments.aarch64:	file format elf64-littleaarch64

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

<write_big>:
               	ldr	x9, [x0, #0x8]
               	add	x9, x9, x1
               	mov	x10, #-0x1              // =-1
               	str	x10, [x0]
               	and	x11, x0, #0x7
               	add	x0, x9, x11, lsl #8
               	ret

<keep>:
               	ret

<va_mixed>:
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
               	sub	sp, sp, #0x20
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x29, #0x10
               	mov	x16, x1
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
               	mov	x4, #0xa                // =10
               	mov	x5, #0x64               // =100
               	mov	x6, #0x3e8              // =1000
               	mov	x1, sp
               	mov	x2, x0
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.ge	<addr>
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x8
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x3, x16
               	ldrb	w7, [x3]
               	ldrb	w3, [x3, #0x2]
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x8, x16
               	ldr	w8, [x8, #0x8]
               	mov	x17, x1
               	str	x10, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x10, [x17, #0x8]
               	add	x10, x10, x16
               	add	x16, x16, #0x8
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x10
               	b	<addr>
               	ldr	x16, [x17]
               	add	x10, x16, #0x8
               	str	x10, [x17]
               	ldr	x16, [x16]
               	ldr	x10, [sp], #0x10
               	mov	x9, x16
               	ldr	x9, [x9, #0x8]
               	mul	x7, x7, x5
               	madd	x2, x2, x6, x7
               	madd	x2, x3, x4, x2
               	sxtw	x3, w8
               	add	x2, x2, x3
               	add	x2, x2, x9
               	add	x0, x0, #0x1
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.lt	<addr>
               	mov	x0, sp
               	mov	x0, x2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x110
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	cmp	x0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	str	x0, [sp, #0x38]
               	mov	x0, #0x6                // =6
               	str	x0, [sp, #0x40]
               	mov	x0, #0x7                // =7
               	str	x0, [sp, #0x48]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x68]
               	ldr	x0, [sp, #0x40]
               	str	x0, [sp, #0x70]
               	ldr	x0, [sp, #0x48]
               	str	x0, [sp, #0x78]
               	add	x0, sp, #0x68
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	mov	x1, #0xb                // =11
               	mov	x2, #0xc                // =12
               	stp	x0, x1, [sp, #0x80]
               	str	x2, [sp, #0x90]
               	add	x0, sp, #0x80
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0x98
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, sp, #0xb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x2, #0x10]
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0xb0]
               	str	x1, [sp, #0x98]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	blr	x1
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	add	x0, sp, #0xb0
               	blr	x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, sp, #0xc8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0xc8]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	blr	x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x4, sp, #0xe0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x4]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x4, #0x10]
               	add	x1, sp, #0xf8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, sp, #0x18
               	mov	x0, #0x4                // =4
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x18]
               	mov	x0, #0x6                // =6
               	str	w0, [sp, #0x20]
               	add	x6, sp, #0x28
               	mov	x3, #0x4                // =4
               	movk	x3, #0x5, lsl #32
               	str	x3, [sp, #0x28]
               	str	w0, [sp, #0x30]
               	str	x1, [sp]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x201              // =513
               	movk	x1, #0x3, lsl #16
               	mov	x5, #0x201              // =513
               	movk	x5, #0x3, lsl #16
               	ldr	w3, [x2, #0x8]
               	ldr	x2, [x2]
               	ldr	w7, [x6, #0x8]
               	ldr	x6, [x6]
               	bl	<addr>
               	mov	x17, #0x1b9a            // =7066
               	movk	x17, #0x2, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
