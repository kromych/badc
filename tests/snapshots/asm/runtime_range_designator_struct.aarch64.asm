
runtime_range_designator_struct.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	adrp	x2, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x2, #0x20]
               	add	x1, sp, #0x10
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	stp	xzr, xzr, [x1, #0x20]
               	stp	xzr, xzr, [x1, #0x30]
               	ldrsw	x3, [x2, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	mov	x3, #0xd                // =13
               	str	w3, [sp, #0x10]
               	mov	x3, #0x9                // =9
               	str	x3, [sp, #0x18]
               	add	x3, x1, #0x10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	add	x3, x1, #0x20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	mov	x3, #0x5                // =5
               	str	w3, [sp, #0x40]
               	mov	x3, #0x6                // =6
               	str	x3, [sp, #0x48]
               	ldrsw	x2, [x2, #0x20]
               	cmp	w2, #0x1
               	b.eq	<addr>
               	mov	x0, #0x65               // =101
               	cbz	x0, <addr>
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x1                // =1
               	str	w2, [x1, #0x20]
               	str	w0, [x1, #0x20]
               	add	x2, sp, #0x30
               	stp	xzr, xzr, [x2]
               	stp	xzr, xzr, [x2, #0x10]
               	ldrsw	x3, [x1, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x1, #0x20]
               	mov	x3, #0x1d               // =29
               	movk	x3, #0x5, lsl #32
               	str	x3, [sp, #0x30]
               	ldr	x3, [sp, #0x30]
               	str	x3, [sp, #0x38]
               	str	x3, [sp, #0x40]
               	ldrsw	x1, [x1, #0x20]
               	cmp	w1, #0x1
               	b.eq	<addr>
               	mov	x0, #0x6a               // =106
               	cbz	x0, <addr>
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, x2, x0, lsl #3
               	ldrsw	x3, [x1]
               	cmp	w3, #0x1d
               	b.ne	<addr>
               	ldrsw	x1, [x1, #0x4]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldrsw	x0, [sp, #0x48]
               	cbnz	w0, <addr>
               	ldrsw	x0, [sp, #0x4c]
               	cbz	w0, <addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	add	x2, x1, x0, lsl #4
               	ldrsw	x3, [x2]
               	cmp	w3, #0xd
               	b.ne	<addr>
               	ldr	x2, [x2, #0x8]
               	cmp	x2, #0x9
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldrsw	x0, [sp, #0x40]
               	cmp	w0, #0x5
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x1, sp
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	stp	xzr, xzr, [x1, #0x20]
               	stp	xzr, xzr, [x1, #0x30]
               	stp	xzr, xzr, [x1, #0x40]
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x20]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x20]
               	mov	x2, #0xd                // =13
               	str	w2, [sp, #0x10]
               	mov	x2, #0x9                // =9
               	str	x2, [sp, #0x18]
               	add	x3, x1, #0x20
               	add	x2, x1, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x3]
               	add	x3, x1, #0x30
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x3]
               	mov	x2, #0x5                // =5
               	str	w2, [sp, #0x40]
               	mov	x2, #0x6                // =6
               	str	x2, [sp, #0x48]
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x67               // =103
               	b	<addr>
               	ldrsw	x0, [sp]
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x8]
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x0, #0x1                // =1
               	add	x2, x1, x0, lsl #4
               	ldrsw	x3, [x2]
               	cmp	w3, #0xd
               	b.ne	<addr>
               	ldr	x2, [x2, #0x8]
               	cmp	x2, #0x9
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.le	<addr>
               	ldrsw	x0, [sp, #0x40]
               	cmp	w0, #0x5
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	add	x0, sp, #0x20
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x20]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x20]
               	mov	x2, #0xd                // =13
               	str	w2, [sp, #0x20]
               	mov	x2, #0x1                // =1
               	str	x2, [sp, #0x28]
               	add	x2, x0, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x3, x0, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	stp	xzr, xzr, [x2]
               	ldrsw	x0, [x1, #0x20]
               	add	x0, x0, #0x1
               	str	w0, [x1, #0x20]
               	mov	x0, #0x11               // =17
               	str	w0, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0x38]
               	ldrsw	x0, [x1, #0x20]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x68               // =104
               	b	<addr>
               	ldrsw	x0, [sp, #0x20]
               	cmp	w0, #0xd
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x40]
               	cmp	w0, #0xd
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
