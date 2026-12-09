
variadic_hidden_result_pointer.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<vpair>:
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
               	sub	sp, sp, #0x60
               	str	x8, [sp, #0x8]
               	str	x0, [sp, #0x50]
               	str	x1, [sp, #0x58]
               	add	x0, sp, #0x30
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
               	mov	x17, #-0x70             // =-112
               	str	w17, [x16, #0x1c]
               	ldr	x0, [sp, #0x50]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x58]
               	str	x0, [sp, #0x18]
               	str	xzr, [sp, #0x20]
               	ldrsw	x0, [x29, #0x20]
               	add	x1, sp, #0x30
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
               	mov	x1, x16
               	ldr	x1, [x1]
               	add	x0, x0, x1
               	add	x0, x0, #0x3e8
               	str	x0, [sp, #0x28]
               	ldr	x0, [x29, #0x50]
               	str	x0, [sp, #0x20]
               	add	x0, sp, #0x30
               	add	x0, sp, #0x10
               	mov	x16, x0
               	ldr	x17, [sp, #0x8]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	mov	x0, x17
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<vquad>:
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
               	sub	sp, sp, #0x50
               	str	x8, [sp, #0x48]
               	ldr	x1, [x29, #0x10]
               	add	x0, sp, #0x8
               	add	x2, x29, #0x18
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x30             // =-48
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	add	x0, sp, #0x8
               	mov	x17, x0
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
               	ldr	x16, [x16]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	x2, [x0]
               	ldr	x3, [x0, #0x8]
               	ldr	x4, [x0, #0x10]
               	ldr	x5, [x0, #0x18]
               	add	x0, sp, #0x8
               	ldr	x0, [x1]
               	mov	x6, #0xa                // =10
               	madd	x2, x0, x6, x2
               	add	x0, sp, #0x28
               	str	x2, [sp, #0x28]
               	ldr	x2, [x1, #0x8]
               	mov	x6, #0xa                // =10
               	madd	x2, x2, x6, x3
               	str	x2, [sp, #0x30]
               	ldr	x2, [x1, #0x10]
               	mov	x3, #0xa                // =10
               	madd	x2, x2, x3, x4
               	str	x2, [sp, #0x38]
               	ldr	x1, [x1, #0x18]
               	mov	x2, #0xa                // =10
               	madd	x1, x1, x2, x5
               	ldrsw	x2, [x29, #0x18]
               	add	x1, x1, x2
               	str	x1, [sp, #0x40]
               	mov	x16, x0
               	ldr	x17, [sp, #0x48]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	mov	x0, x17
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	d0, #2.50000000
               	mov	x2, #0x3                // =3
               	mov	x3, #0x28               // =40
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x0, [sp, #0x10]
               	ldr	x1, [sp, #0x18]
               	ldr	x2, [sp, #0x20]
               	ldr	x3, [sp, #0x28]
               	cmp	x0, #0xb
               	b.ne	<addr>
               	cmp	x1, #0x16
               	b.ne	<addr>
               	fmov	d0, x2
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	cmp	x3, #0x413
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, sp
               	fmov	d0, #4.50000000
               	mov	x2, #0x5                // =5
               	mov	x3, #0x32               // =50
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x0, [sp, #0x10]
               	ldr	x1, [sp, #0x18]
               	ldr	x2, [sp, #0x20]
               	ldr	x3, [sp, #0x28]
               	cmp	x0, #0xb
               	b.ne	<addr>
               	cmp	x1, #0x16
               	b.ne	<addr>
               	fmov	d0, x2
               	fmov	d1, #4.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	cmp	x3, #0x41f
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	mov	x2, #0x3                // =3
               	mov	x3, #0x4                // =4
               	mov	x4, #0x5                // =5
               	mov	x5, #0x6                // =6
               	mov	x6, #0x7                // =7
               	mov	x7, #0x8                // =8
               	str	x0, [sp, #0x30]
               	str	x1, [sp, #0x38]
               	str	x2, [sp, #0x40]
               	str	x3, [sp, #0x48]
               	str	x4, [sp, #0x50]
               	str	x5, [sp, #0x58]
               	str	x6, [sp, #0x60]
               	str	x7, [sp, #0x68]
               	add	x0, sp, #0x30
               	mov	x1, #0x9                // =9
               	add	x2, sp, #0x50
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	x0, [sp, #0x10]
               	ldr	x1, [sp, #0x18]
               	ldr	x2, [sp, #0x20]
               	ldr	x3, [sp, #0x28]
               	cmp	x0, #0xf
               	b.ne	<addr>
               	cmp	x1, #0x1a
               	b.ne	<addr>
               	cmp	x2, #0x25
               	b.ne	<addr>
               	cmp	x3, #0x39
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
