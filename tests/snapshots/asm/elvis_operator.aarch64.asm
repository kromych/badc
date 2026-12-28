
elvis_operator.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x10
               	mov	x0, #0x0                // =0
               	str	w0, [sp]
               	mov	x1, #0x5                // =5
               	str	w1, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	cbz	x1, <addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp]
               	cbz	x1, <addr>
               	cmp	w1, #0x63
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x2, #0x1                // =1
               	str	w2, [x1, #0x20]
               	mov	x2, #0x1                // =1
               	str	w2, [x1, #0x20]
               	ldrsw	x1, [sp]
               	cbz	x1, <addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp]
               	cbz	x1, <addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x8]
               	cbz	x1, <addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp]
               	cbz	x1, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x8]
               	cmp	x1, #0x0
               	mov	x17, #0x63              // =99
               	csel	x1, x1, x17, ne
               	b	<addr>
               	ldrsw	x1, [sp]
               	cbnz	x1, <addr>
               	ldrsw	x1, [sp, #0x8]
               	b	<addr>
