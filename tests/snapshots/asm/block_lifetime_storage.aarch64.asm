
block_lifetime_storage.aarch64:	file format elf64-littleaarch64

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

<volatiles>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x1                // =1
               	str	w0, [sp]
               	ldrsw	x0, [sp]
               	add	x0, x0, #0x1
               	str	w0, [sp]
               	ldrsw	x0, [sp]
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x1
               	str	w1, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x0, x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x8]
               	add	x0, sp, #0x8
               	adrp	x2, <page>
               	ldrsw	x3, [x0]
               	add	x3, x3, #0xa
               	str	w3, [x0]
               	ldrsw	x4, [sp, #0x8]
               	mov	x3, #0x2                // =2
               	str	w3, [sp, #0x8]
               	ldrsw	x5, [x0]
               	add	x5, x5, #0x14
               	str	w5, [x0]
               	ldrsw	x5, [sp, #0x8]
               	add	x5, x4, x5
               	mov	x4, #0x3                // =3
               	str	w4, [sp, #0x8]
               	ldrsw	x6, [x0]
               	add	x6, x6, #0x1e
               	str	w6, [x0]
               	ldrsw	x6, [sp, #0x8]
               	add	x6, x5, x6
               	mov	x5, #0x4                // =4
               	str	w5, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x7, [x0]
               	add	x7, x7, #0x28
               	str	w7, [x0]
               	ldrsw	x7, [sp, #0x8]
               	add	x6, x6, x7
               	cmp	w6, #0x6e
               	b.eq	<addr>
               	mov	x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x6, #0x5                // =5
               	str	w6, [sp]
               	mov	x6, sp
               	mov	x7, #0x6                // =6
               	str	w7, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x7, [x0]
               	add	x7, x7, #0x1
               	str	w7, [x0]
               	ldrsw	x7, [sp, #0x8]
               	cmp	w7, #0x7
               	b.eq	<addr>
               	mov	x0, x3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	x6, [x2, #0x20]
               	ldrsw	x2, [x6]
               	add	x2, x2, #0x64
               	str	w2, [x6]
               	ldrsw	x2, [sp]
               	cmp	w2, #0x69
               	b.ne	<addr>
               	mov	x2, #0x7                // =7
               	str	w2, [sp, #0x8]
               	adrp	x2, <page>
               	str	x0, [x2, #0x20]
               	ldrsw	x6, [x0]
               	lsl	x6, x6, #1
               	str	w6, [x0]
               	ldrsw	x7, [sp, #0x8]
               	mov	x6, #0x7788             // =30600
               	movk	x6, #0x5566, lsl #16
               	movk	x6, #0x3344, lsl #32
               	movk	x6, #0x1122, lsl #48
               	str	x6, [sp, #0x8]
               	adrp	x6, <page>
               	str	x0, [x6, #0x28]
               	ldr	x8, [x0]
               	eor	x8, x8, #0x1
               	str	x8, [x0]
               	ldr	x6, [x6, #0x28]
               	ldr	x6, [x6]
               	add	x6, x7, x6
               	mov	x7, #0x9                // =9
               	str	w7, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x7, [x0]
               	add	x7, x7, #0x1
               	str	w7, [x0]
               	ldrsw	x7, [sp, #0x8]
               	add	x6, x6, x7
               	mov	x17, #0x77a1            // =30625
               	movk	x17, #0x5566, lsl #16
               	movk	x17, #0x3344, lsl #32
               	movk	x17, #0x1122, lsl #48
               	cmp	x6, x17
               	b.eq	<addr>
               	mov	x0, x4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp, #0x8]
               	ldrsw	x4, [x0]
               	add	x4, x4, #0x1
               	str	w4, [x0]
               	ldrsw	x4, [sp, #0x8]
               	str	wzr, [sp, #0x8]
               	ldrsw	x6, [x0]
               	add	x6, x6, #0x2
               	str	w6, [x0]
               	ldrsw	x6, [sp, #0x8]
               	add	x4, x4, x6
               	str	w1, [sp, #0x8]
               	ldrsw	x6, [x0]
               	add	x6, x6, #0x1
               	str	w6, [x0]
               	ldrsw	x6, [sp, #0x8]
               	add	x4, x4, x6
               	str	w1, [sp, #0x8]
               	ldrsw	x1, [x0]
               	add	x1, x1, #0x2
               	str	w1, [x0]
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x4, x1
               	str	w3, [sp, #0x8]
               	ldrsw	x4, [x0]
               	add	x4, x4, #0x1
               	str	w4, [x0]
               	ldrsw	x4, [sp, #0x8]
               	add	x1, x1, x4
               	str	w3, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x2, [x0]
               	add	x2, x2, #0x2
               	str	w2, [x0]
               	ldrsw	x0, [sp, #0x8]
               	add	x0, x1, x0
               	cmp	w0, #0xf
               	b.eq	<addr>
               	mov	x0, x5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
