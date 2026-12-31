
search_tables_trees_and_queues.aarch64:	file format elf64-littleaarch64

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

<cmp>:
               	ldrsw	x0, [x0]
               	ldrsw	x1, [x1]
               	sub	x0, x0, x1
               	ret

<collect>:
               	cmp	w1, #0x1
               	b.eq	<addr>
               	cmp	w1, #0x3
               	b.ne	<addr>
               	adrp	x2, <page>
               	ldrsw	x1, [x2, #0x60]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, x1, #0x1
               	str	w4, [x2, #0x60]
               	ldr	x0, [x0]
               	ldrsw	x0, [x0]
               	str	w0, [x3, x1, lsl #2]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	str	xzr, [sp, #0x18]
               	mov	x0, #0x1e               // =30
               	str	w0, [sp, #0x20]
               	mov	x0, #0x28               // =40
               	str	w0, [sp, #0x28]
               	add	x0, sp, #0x90
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0x30]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x0, #0x4
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x4
               	cmp	x1, x2
               	b.ne	<addr>
               	add	x0, x0, #0x8
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x8
               	cmp	x1, x2
               	b.ne	<addr>
               	add	x0, x0, #0xc
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0xc
               	cmp	x1, x2
               	b.ne	<addr>
               	add	x0, x0, #0x10
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	add	x0, x0, #0x14
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x14
               	cmp	x1, x2
               	b.ne	<addr>
               	add	x0, x0, #0x10
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x10
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	cbz	x0, <addr>
               	add	x0, sp, #0x28
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x18]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x60]
               	cmp	w0, #0x6
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0]
               	cmp	w1, #0xa
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x1e
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x14]
               	cmp	w0, #0x46
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x4
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x4
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	str	wzr, [x0, #0x60]
               	ldr	x0, [sp, #0x18]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x60]
               	cmp	w0, #0x5
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, #0x4]
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x4
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0xc
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x10
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x14
               	add	x1, sp, #0x18
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	ldr	x0, [sp, #0x18]
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	add	x1, sp, #0x90
               	add	x2, sp, #0x30
               	mov	x3, #0x4                // =4
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x28
               	b.ne	<addr>
               	ldr	x0, [sp, #0x30]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x90
               	add	x0, x1, #0x4
               	add	x2, sp, #0x30
               	mov	x3, #0x4                // =4
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	add	x1, sp, #0x90
               	add	x2, x1, #0x4
               	cmp	x0, x2
               	b.ne	<addr>
               	ldr	x0, [sp, #0x30]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	add	x2, sp, #0x30
               	mov	x3, #0x4                // =4
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	add	x1, sp, #0x90
               	add	x1, x1, #0xc
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x0, sp, #0x60
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x0, sp, #0x78
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	x0, [sp, #0x8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	x0, [sp]
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	ldr	x16, [sp, #0x8]
               	str	x16, [sp, #0x38]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x1, [sp, #0x40]
               	mov	x2, #0x1                // =1
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	bl	<addr>
               	cbnz	x0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	ldr	x16, [sp]
               	str	x16, [sp, #0x38]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x4
               	str	x1, [sp, #0x40]
               	mov	x2, #0x1                // =1
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	bl	<addr>
               	cbnz	x0, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x1, [sp, #0x38]
               	mov	x2, #0x0                // =0
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	bl	<addr>
               	cbz	x0, <addr>
               	ldr	x0, [x0, #0x8]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x1, [sp, #0x38]
               	mov	x2, #0x0                // =0
               	ldr	x1, [x0, #0x8]
               	ldr	x0, [x0]
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	ldr	x0, [sp, #0x8]
               	bl	<addr>
               	ldr	x0, [sp]
               	bl	<addr>
               	add	x0, sp, #0x48
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	add	x0, sp, #0x78
               	add	x1, sp, #0x48
               	bl	<addr>
               	add	x0, sp, #0x60
               	add	x1, sp, #0x48
               	bl	<addr>
               	add	x1, sp, #0x48
               	ldr	x2, [sp, #0x48]
               	add	x0, sp, #0x60
               	cmp	x2, x0
               	b.ne	<addr>
               	ldr	x2, [sp, #0x60]
               	add	x3, sp, #0x78
               	cmp	x2, x3
               	b.ne	<addr>
               	ldr	x2, [sp, #0x80]
               	cmp	x2, x0
               	b.ne	<addr>
               	ldr	x2, [sp, #0x68]
               	cmp	x2, x1
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	add	x0, sp, #0x48
               	ldr	x1, [sp, #0x48]
               	add	x2, sp, #0x78
               	cmp	x1, x2
               	b.ne	<addr>
               	ldr	x1, [sp, #0x80]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
