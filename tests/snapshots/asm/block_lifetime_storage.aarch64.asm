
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
               	mov	x2, #0x1                // =1
               	str	w2, [sp, #0x8]
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	ldrsw	x3, [x0]
               	add	x3, x3, #0xa
               	str	w3, [x0]
               	ldrsw	x4, [sp, #0x8]
               	mov	x3, #0x2                // =2
               	str	w3, [sp, #0x8]
               	str	x0, [x1, #0x20]
               	ldrsw	x5, [x0]
               	add	x5, x5, #0x14
               	str	w5, [x0]
               	ldrsw	x5, [sp, #0x8]
               	add	x5, x4, x5
               	mov	x4, #0x3                // =3
               	str	w4, [sp, #0x8]
               	str	x0, [x1, #0x20]
               	ldrsw	x6, [x0]
               	add	x6, x6, #0x1e
               	str	w6, [x0]
               	ldrsw	x6, [sp, #0x8]
               	add	x5, x5, x6
               	mov	x6, #0x4                // =4
               	str	w6, [sp, #0x8]
               	str	x0, [x1, #0x20]
               	ldrsw	x6, [x0]
               	add	x6, x6, #0x28
               	str	w6, [x0]
               	ldrsw	x6, [sp, #0x8]
               	add	x5, x5, x6
               	cmp	w5, #0x6e
               	b.eq	<addr>
               	mov	x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x5                // =5
               	str	w2, [sp]
               	mov	x2, sp
               	mov	x5, #0x6                // =6
               	str	w5, [sp, #0x8]
               	str	x0, [x1, #0x20]
               	ldrsw	x5, [x0]
               	add	x5, x5, #0x1
               	str	w5, [x0]
               	ldrsw	x5, [sp, #0x8]
               	cmp	w5, #0x7
               	b.eq	<addr>
               	mov	x0, x3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	x2, [x1, #0x20]
               	ldrsw	x5, [x2]
               	add	x5, x5, #0x64
               	str	w5, [x2]
               	ldrsw	x2, [sp]
               	cmp	w2, #0x69
               	b.ne	<addr>
               	mov	x2, #0x7                // =7
               	str	w2, [sp, #0x8]
               	str	x0, [x1, #0x20]
               	adrp	x2, <page>
               	ldr	x0, [x2, #0x20]
               	ldrsw	x1, [x0]
               	lsl	x1, x1, #1
               	str	w1, [x0]
               	ldrsw	x3, [sp, #0x8]
               	mov	x0, #0x7788             // =30600
               	movk	x0, #0x5566, lsl #16
               	movk	x0, #0x3344, lsl #32
               	movk	x0, #0x1122, lsl #48
               	str	x0, [sp, #0x8]
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	str	x0, [x1, #0x28]
               	ldr	x5, [x0]
               	eor	x5, x5, #0x1
               	str	x5, [x0]
               	ldr	x1, [x1, #0x28]
               	ldr	x1, [x1]
               	add	x1, x3, x1
               	mov	x3, #0x9                // =9
               	str	w3, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x3, [x0]
               	add	x3, x3, #0x1
               	str	w3, [x0]
               	ldrsw	x3, [sp, #0x8]
               	add	x1, x1, x3
               	mov	x17, #0x77a1            // =30625
               	movk	x17, #0x5566, lsl #16
               	movk	x17, #0x3344, lsl #32
               	movk	x17, #0x1122, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, x4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	mov	x3, x1
               	str	w1, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x4, [x0]
               	add	x4, x4, #0x1
               	str	w4, [x0]
               	ldrsw	x4, [sp, #0x8]
               	add	x3, x3, x4
               	str	w1, [sp, #0x8]
               	str	x0, [x2, #0x20]
               	ldrsw	x4, [x0]
               	add	x4, x4, #0x2
               	str	w4, [x0]
               	ldrsw	x4, [sp, #0x8]
               	add	x3, x3, x4
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	cmp	w3, #0xf
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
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
