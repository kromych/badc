
addr_of_array_lvalue.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	sub	x0, x29, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	add	x0, x0, #0xc
               	stur	x0, [x29, #-0x8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2a               // =42
               	str	w1, [x0, #0x5c]
               	mov	x1, #0x7                // =7
               	str	w1, [x0, #0x2c]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsw	x2, [x1, #0xc]
               	cmp	w2, #0x4
               	b.ne	<addr>
               	cmp	w2, #0x4
               	b.ne	<addr>
               	ldrsw	x2, [x1, #0x4]
               	cmp	w2, #0x2
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w2, #0x2
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldursw	x2, [x29, #-0x28]
               	cmp	w2, #0x3
               	b.ne	<addr>
               	ldursw	x2, [x29, #-0x2c]
               	cmp	w2, #0x2
               	b.ne	<addr>
               	ldursw	x2, [x29, #-0x10]
               	cmp	w2, #0x6
               	b.ne	<addr>
               	ldursw	x2, [x29, #-0x18]
               	cmp	w2, #0x4
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	x2, [x29, #-0x8]
               	ldrsw	x2, [x2, #0x10]
               	cmp	w2, #0x5
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x2, [x4, #0x8]
               	cmp	w2, #0x9
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x2, <page>
               	ldr	x2, [x2, <lo12>]
               	ldrsw	x3, [x2, #0x8]
               	cmp	w3, #0x3
               	b.ne	<addr>
               	ldrsw	x3, [x2, #0xc]
               	cmp	w3, #0x4
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x2, [x2, #0xc]
               	cmp	w2, #0x4
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x2, <page>
               	ldr	x2, [x2, <lo12>]
               	ldrsw	x3, [x2, #0x5c]
               	cmp	w3, #0x2a
               	b.ne	<addr>
               	ldrsw	x2, [x2, #0x2c]
               	cmp	w2, #0x7
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x2, [x1, #0xc]
               	cmp	w2, #0x4
               	b.ne	<addr>
               	ldrsw	x2, [x0, #0x5c]
               	cmp	w2, #0x2a
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x2, x29, #0x40
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x16, [x3]
               	str	x16, [x2]
               	ldr	w16, [x3, #0x8]
               	str	w16, [x2, #0x8]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrsw	x2, [x2, #0x4]
               	cmp	w2, #0x6
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [x1, #0xc]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	adrp	x1, <page>
               	adrp	x2, <page>
               	ldrsw	x1, [x1, #0x1c]
               	ldr	x2, [x2, #0x28]
               	ldrsw	x2, [x2]
               	add	x1, x1, x2
               	cmp	w1, #0x3
               	b.eq	<addr>
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [x0, #0x5c]
               	cmp	w0, #0x2a
               	mov	x16, #0x17              // =23
               	csel	x0, x16, xzr, ne
               	cbz	x0, <addr>
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
