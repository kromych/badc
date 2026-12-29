
runtime_range_designator_struct.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x50
               	adrp	x1, <page>
               	str	wzr, [x1, #0x20]
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	stp	xzr, xzr, [x0, #0x30]
               	ldrsw	x2, [x1, #0x20]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x20]
               	mov	x2, #0xd                // =13
               	str	w2, [sp, #0x10]
               	mov	x3, #0x9                // =9
               	str	x3, [sp, #0x18]
               	add	x4, x0, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x4]
               	add	x4, x0, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x4]
               	mov	x4, #0x5                // =5
               	str	w4, [sp, #0x40]
               	mov	x0, #0x6                // =6
               	str	x0, [sp, #0x48]
               	ldrsw	x5, [x1, #0x20]
               	cmp	w5, #0x1
               	b.eq	<addr>
               	mov	x0, #0x65               // =101
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x5, [sp, #0x10]
               	cmp	w5, #0xd
               	b.ne	<addr>
               	ldr	x5, [sp, #0x18]
               	cmp	x5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	ldrsw	x5, [sp, #0x20]
               	cmp	w5, #0xd
               	b.ne	<addr>
               	ldr	x5, [sp, #0x28]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	ldrsw	x5, [sp, #0x30]
               	cmp	w5, #0xd
               	b.ne	<addr>
               	ldr	x5, [sp, #0x38]
               	cmp	x5, #0x9
               	b.ne	<addr>
               	mov	x5, sp
               	stp	xzr, xzr, [x5]
               	stp	xzr, xzr, [x5, #0x10]
               	stp	xzr, xzr, [x5, #0x20]
               	stp	xzr, xzr, [x5, #0x30]
               	stp	xzr, xzr, [x5, #0x40]
               	ldrsw	x6, [x1, #0x20]
               	add	x6, x6, #0x1
               	str	w6, [x1, #0x20]
               	str	w2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	add	x6, x5, #0x20
               	add	x3, x5, #0x10
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x6]
               	add	x5, x5, #0x30
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x5]
               	str	w4, [sp, #0x40]
               	str	x0, [sp, #0x48]
               	ldrsw	x3, [x1, #0x20]
               	cmp	w3, #0x2
               	b.eq	<addr>
               	mov	x0, #0x67               // =103
               	b	<addr>
               	ldrsw	x3, [sp]
               	cbnz	w3, <addr>
               	ldr	x3, [sp, #0x8]
               	cbz	x3, <addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	ldrsw	x3, [sp, #0x10]
               	cmp	w3, #0xd
               	b.ne	<addr>
               	ldr	x3, [sp, #0x18]
               	cmp	x3, #0x9
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	ldrsw	x3, [sp, #0x20]
               	cmp	w3, #0xd
               	b.ne	<addr>
               	ldr	x3, [sp, #0x28]
               	cmp	x3, #0x9
               	b.ne	<addr>
               	ldrsw	x3, [sp, #0x30]
               	cmp	w3, #0xd
               	b.ne	<addr>
               	ldr	x3, [sp, #0x38]
               	cmp	x3, #0x9
               	b.ne	<addr>
               	add	x3, sp, #0x20
               	stp	xzr, xzr, [x3]
               	stp	xzr, xzr, [x3, #0x10]
               	stp	xzr, xzr, [x3, #0x20]
               	ldrsw	x4, [x1, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x1, #0x20]
               	str	w2, [sp, #0x20]
               	mov	x2, #0x1                // =1
               	str	x2, [sp, #0x28]
               	add	x2, x3, #0x10
               	add	x4, x3, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x4]
               	stp	xzr, xzr, [x2]
               	ldrsw	x2, [x1, #0x20]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x20]
               	mov	x2, #0x11               // =17
               	str	w2, [sp, #0x30]
               	mov	x2, #0x2                // =2
               	str	x2, [sp, #0x38]
               	ldrsw	x2, [x1, #0x20]
               	cmp	w2, #0x4
               	b.eq	<addr>
               	mov	x0, #0x68               // =104
               	b	<addr>
               	ldrsw	x2, [sp, #0x20]
               	cmp	w2, #0xd
               	b.ne	<addr>
               	ldr	x2, [sp, #0x28]
               	cmp	x2, #0x1
               	b.ne	<addr>
               	ldrsw	x2, [sp, #0x40]
               	cmp	w2, #0xd
               	b.ne	<addr>
               	ldr	x2, [sp, #0x48]
               	cmp	x2, #0x1
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	str	w0, [x1, #0x20]
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x1                // =1
               	str	w2, [x1, #0x20]
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
