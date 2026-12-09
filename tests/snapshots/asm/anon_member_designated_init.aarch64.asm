
anon_member_designated_init.aarch64:	file format elf64-littleaarch64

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

<opaque>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp, #0x8]
               	ldr	x0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x20, x21, [sp, #-0xc0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	str	wzr, [sp, #0x28]
               	mov	x0, #0x7                // =7
               	str	w0, [sp, #0x80]
               	mov	x0, #0x10               // =16
               	str	x0, [sp, #0x88]
               	add	x0, sp, #0x28
               	str	x0, [sp, #0x90]
               	ldrsw	x20, [sp, #0x80]
               	ldr	x21, [sp, #0x90]
               	ldr	x22, [sp, #0x88]
               	add	x0, sp, #0x98
               	stp	xzr, xzr, [x0]
               	str	xzr, [x0, #0x10]
               	str	w20, [sp, #0x98]
               	str	x21, [sp, #0xa0]
               	str	x22, [sp, #0xa8]
               	bl	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, w20
               	b.ne	<addr>
               	ldr	x1, [x0, #0x8]
               	cmp	x1, x21
               	b.ne	<addr>
               	ldr	x0, [x0, #0x10]
               	cmp	x0, x22
               	b.ne	<addr>
               	add	x0, sp, #0x30
               	stp	xzr, xzr, [x0]
               	str	xzr, [x0, #0x10]
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x30]
               	add	x1, sp, #0x28
               	str	x1, [sp, #0x38]
               	mov	x1, #0x8                // =8
               	str	x1, [sp, #0x40]
               	bl	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldr	x2, [x0, #0x8]
               	add	x1, sp, #0x28
               	cmp	x2, x1
               	b.ne	<addr>
               	ldr	x0, [x0, #0x10]
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	add	x0, sp, #0x60
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	mov	x2, #0x5                // =5
               	str	w2, [sp, #0x60]
               	str	x1, [sp, #0x68]
               	mov	x1, #0x4                // =4
               	str	x1, [sp, #0x70]
               	mov	x1, #0x9                // =9
               	str	w1, [sp, #0x78]
               	bl	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldr	x1, [x0, #0x8]
               	add	x2, sp, #0x28
               	cmp	x1, x2
               	b.ne	<addr>
               	ldr	x1, [x0, #0x10]
               	cmp	x1, #0x4
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x18]
               	cmp	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	bl	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldr	x0, [x0, #0x8]
               	cmp	x0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
