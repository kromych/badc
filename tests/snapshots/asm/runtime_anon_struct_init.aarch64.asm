
runtime_anon_struct_init.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x90]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	str	wzr, [sp, #0x20]
               	add	x0, sp, #0x20
               	str	x0, [sp, #0x70]
               	mov	x0, #0x10               // =16
               	str	x0, [sp, #0x78]
               	ldr	x20, [sp, #0x70]
               	ldr	x21, [sp, #0x78]
               	add	x0, sp, #0x28
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x28]
               	str	x20, [sp, #0x30]
               	str	x21, [sp, #0x38]
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x40]
               	add	x1, sp, #0x50
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	mov	x1, #0x2                // =2
               	str	w1, [sp, #0x50]
               	str	x20, [sp, #0x58]
               	str	x21, [sp, #0x60]
               	mov	x1, #0x8                // =8
               	str	w1, [sp, #0x68]
               	bl	<addr>
               	mov	x22, x0
               	add	x0, sp, #0x50
               	bl	<addr>
               	ldrsw	x1, [x22]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldr	x1, [x22, #0x8]
               	cmp	x1, x20
               	b.ne	<addr>
               	ldr	x1, [x22, #0x10]
               	cmp	x1, x21
               	b.ne	<addr>
               	ldrsw	x1, [x22, #0x18]
               	cmp	w1, #0x7
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	add	x0, sp, #0x60
               	stp	xzr, xzr, [x0]
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x60]
               	str	x20, [sp, #0x68]
               	bl	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldr	x0, [x0, #0x8]
               	cmp	x0, x20
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x18               // =24
               	str	x0, [sp, #0x78]
               	ldr	x21, [sp, #0x78]
               	add	x0, sp, #0x48
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	str	xzr, [x0, #0x20]
               	mov	x1, #0x9                // =9
               	str	w1, [sp, #0x48]
               	mov	x1, #0x4                // =4
               	str	w1, [sp, #0x50]
               	str	x20, [sp, #0x58]
               	str	x21, [sp, #0x60]
               	mov	x1, #0x5                // =5
               	str	w1, [sp, #0x68]
               	bl	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x9
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	ldr	x1, [x0, #0x10]
               	cmp	x1, x20
               	b.ne	<addr>
               	ldr	x1, [x0, #0x18]
               	cmp	x1, x21
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x5
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	ldrsw	x1, [x0]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ldr	x1, [x0, #0x8]
               	cmp	x1, x20
               	b.ne	<addr>
               	ldr	x1, [x0, #0x10]
               	cmp	x1, x21
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x18]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
